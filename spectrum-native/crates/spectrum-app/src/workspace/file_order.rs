//! The Files tree's own order (F7): each folder's names in the order they were dragged into, kept in
//! `project.json`'s `fileOrder` as 2.8 keeps it (`{"": ["main.tex", …], "chapters": […]}`, slash
//! paths, `""` the project's top). Names a folder's list doesn't hold follow it, files first, by name.

use super::compile::slashed;
use serde_json::{Map, Value};
use spectrum_core::UserNotice;
use spectrum_core::project::{read_meta, write_meta};
use std::collections::BTreeMap;
use std::path::Path;

pub type FileOrder = BTreeMap<String, Vec<String>>;

/// The saved order from `project.json`'s `fileOrder`; a key that isn't a list of names is left out.
pub fn from_meta(map: &Map<String, Value>) -> FileOrder {
    map.iter()
        .filter_map(|(folder, names)| {
            let names = names.as_array()?;
            Some((
                folder.clone(),
                names
                    .iter()
                    .filter_map(|n| n.as_str().map(str::to_owned))
                    .collect(),
            ))
        })
        .collect()
}

/// Where `name` sits in `folder`'s saved list (`None`: not in it, so after every name that is).
pub fn rank(order: &FileOrder, folder: &Path, name: &str) -> Option<usize> {
    order.get(&slashed(folder))?.iter().position(|n| n == name)
}

fn parent(rel: &Path) -> &Path {
    rel.parent().unwrap_or(Path::new(""))
}

fn name(rel: &Path) -> String {
    rel.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The order after `from` became `to` (2.8's `move` and inline rename in `FileTree.tsx`).
/// `placed`: the drop asked for a place, so `to`'s folder gets a list of its own: `shown` (its
/// names as the tree shows them now) with the moved name before `before`, or last. Otherwise a
/// rename in place: the name changes where its folder's list holds it. Either way a folder's own
/// lists (its subfolders') follow it to its new path.
pub fn after_move(
    order: &mut FileOrder,
    from: &Path,
    to: &Path,
    placed: Option<(&[String], Option<&str>)>,
) {
    let (old_name, new_name) = (name(from), name(to));
    let (old_parent, new_parent) = (slashed(parent(from)), slashed(parent(to)));
    if old_parent != new_parent
        && let Some(list) = order.get_mut(&old_parent)
    {
        list.retain(|n| *n != old_name);
    }
    match placed {
        Some((shown, before)) => {
            let mut names: Vec<String> = shown
                .iter()
                .filter(|n| **n != old_name && **n != new_name)
                .cloned()
                .collect();
            let at = before
                .and_then(|b| names.iter().position(|n| n == b))
                .unwrap_or(names.len());
            names.insert(at, new_name);
            order.insert(new_parent, names);
        }
        None if old_parent == new_parent => {
            if let Some(list) = order.get_mut(&new_parent) {
                for n in list.iter_mut().filter(|n| **n == old_name) {
                    n.clone_from(&new_name);
                }
            }
        }
        None => {}
    }
    let (from_key, to_key) = (slashed(from), slashed(to));
    let moved: Vec<String> = order
        .keys()
        .filter(|k| **k == from_key || k.starts_with(&format!("{from_key}/")))
        .cloned()
        .collect();
    for key in moved {
        if let Some(list) = order.remove(&key) {
            order.insert(format!("{to_key}{}", &key[from_key.len()..]), list);
        }
    }
}

/// Applies `after_move` to the order in `project.json` (read again, so a pull's change isn't lost), and the
/// move to its main file, and writes it back; the order as saved. A project without `project.json` keeps none. Blocking.
pub fn record_move(
    root: &Path,
    from: &Path,
    to: &Path,
    placed: Option<(&[String], Option<&str>)>,
) -> Result<FileOrder, UserNotice> {
    let Some(mut meta) = read_meta(root).map_err(|e| e.notice())? else {
        return Ok(FileOrder::new());
    };
    let mut order = from_meta(&meta.file_order);
    let before = order.clone();
    after_move(&mut order, from, to, placed);
    if order != before {
        // keys this version couldn't read stay as they were
        for key in before.keys() {
            meta.file_order.remove(key);
        }
        for (key, names) in &order {
            meta.file_order.insert(key.clone(), names.clone().into());
        }
    }
    let main = meta.main_file.as_deref().map(Path::new);
    let main = main.and_then(|m| super::files::main_after_move(m, from, to));
    if let Some(main) = &main {
        meta.main_file = Some(slashed(main));
    }
    if order != before || main.is_some() {
        write_meta(root, &meta).map_err(|e| e.notice())?;
    }
    Ok(order)
}

/// The order saved in `project.json`, or none. Blocking.
pub fn read(root: &Path) -> FileOrder {
    read_meta(root)
        .ok()
        .flatten()
        .map(|m| from_meta(&m.file_order))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn order(pairs: &[(&str, &[&str])]) -> FileOrder {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
            .collect()
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn reads_2_8s_file_order_and_skips_what_isnt_a_list() {
        let map: Map<String, Value> = serde_json::from_str(
            r#"{"": ["refs.bib", "main.tex"], "chapters": ["b.tex", 3, "a.tex"], "bad": "x"}"#,
        )
        .unwrap();
        let o = from_meta(&map);
        assert_eq!(
            o,
            order(&[
                ("", &["refs.bib", "main.tex"]),
                ("chapters", &["b.tex", "a.tex"])
            ])
        );
        assert_eq!(rank(&o, Path::new(""), "main.tex"), Some(1));
        assert_eq!(rank(&o, Path::new("chapters"), "c.tex"), None);
        assert_eq!(rank(&o, Path::new("figures"), "a.png"), None);
    }

    #[test]
    fn a_reorder_places_the_name_before_the_row_dropped_on() {
        let mut o = FileOrder::new();
        let shown = names(&["main.tex", "intro.tex", "refs.bib"]);
        after_move(
            &mut o,
            Path::new("refs.bib"),
            Path::new("refs.bib"),
            Some((&shown, Some("main.tex"))),
        );
        assert_eq!(o, order(&[("", &["refs.bib", "main.tex", "intro.tex"])]));
        // dropped on its own folder's empty space: last
        after_move(
            &mut o,
            Path::new("main.tex"),
            Path::new("main.tex"),
            Some((&shown, None)),
        );
        assert_eq!(o[""], names(&["intro.tex", "refs.bib", "main.tex"]));
    }

    #[test]
    fn a_move_leaves_the_old_folder_and_joins_the_new_one() {
        let mut o = order(&[
            ("", &["b.tex", "a.tex", "chapters"]),
            ("chapters", &["x.tex"]),
        ]);
        let shown = names(&["x.tex", "y.tex"]);
        after_move(
            &mut o,
            Path::new("a.tex"),
            Path::new("chapters/a.tex"),
            Some((&shown, Some("y.tex"))),
        );
        assert_eq!(
            o,
            order(&[
                ("", &["b.tex", "chapters"]),
                ("chapters", &["x.tex", "a.tex", "y.tex"])
            ])
        );
    }

    #[test]
    fn a_folder_takes_its_own_lists_with_it() {
        let mut o = order(&[
            ("", &["parts", "main.tex"]),
            ("parts", &["b.tex", "sub"]),
            ("parts/sub", &["z.tex"]),
            ("partsx", &["keep.tex"]),
        ]);
        let shown = names(&["c.tex"]);
        after_move(
            &mut o,
            Path::new("parts"),
            Path::new("chapters/parts"),
            Some((&shown, None)),
        );
        assert_eq!(
            o,
            order(&[
                ("", &["main.tex"]),
                ("chapters", &["c.tex", "parts"]),
                ("chapters/parts", &["b.tex", "sub"]),
                ("chapters/parts/sub", &["z.tex"]),
                ("partsx", &["keep.tex"]),
            ])
        );
    }

    #[test]
    fn a_rename_keeps_the_names_place() {
        let mut o = order(&[("ch", &["b.tex", "a.tex"])]);
        after_move(
            &mut o,
            Path::new("ch/a.tex"),
            Path::new("ch/intro.tex"),
            None,
        );
        assert_eq!(o, order(&[("ch", &["b.tex", "intro.tex"])]));
        // an unordered folder stays unordered
        after_move(&mut o, Path::new("x.tex"), Path::new("y.tex"), None);
        assert!(!o.contains_key(""));
    }

    #[test]
    fn recording_a_move_keeps_project_json_whole() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".spectrum")).unwrap();
        std::fs::write(
            root.join(".spectrum/project.json"),
            r#"{"id":"p1","name":"P","fileOrder":{"odd":7,"":["a.tex","b.tex"]},"later":true}"#,
        )
        .unwrap();
        let shown = names(&["a.tex", "b.tex"]);
        let saved = record_move(
            root,
            &PathBuf::from("b.tex"),
            &PathBuf::from("b.tex"),
            Some((&shown, Some("a.tex"))),
        )
        .unwrap();
        assert_eq!(saved, order(&[("", &["b.tex", "a.tex"])]));
        assert_eq!(read(root), saved);
        let json: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".spectrum/project.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(json["fileOrder"]["odd"], 7);
        assert_eq!(json["later"], true);
        assert_eq!(json["name"], "P");
        // the main file follows its folder, but not to a name no document has
        let main = |from: &str, to: &str| {
            record_move(root, Path::new(from), Path::new(to), None).unwrap();
            read_meta(root).unwrap().unwrap().main_file
        };
        let mut meta = read_meta(root).unwrap().unwrap();
        meta.main_file = Some("paper/main.tex".into());
        write_meta(root, &meta).unwrap();
        assert_eq!(main("pap", "x").as_deref(), Some("paper/main.tex"));
        assert_eq!(main("paper", "a/b").as_deref(), Some("a/b/main.tex"));
        assert_eq!(
            main("a/b/main.tex", "a/b/main.txt").as_deref(),
            Some("a/b/main.tex")
        );
        // no project.json: nothing kept, nothing written
        let bare = tempfile::tempdir().unwrap();
        assert!(
            record_move(bare.path(), Path::new("a"), Path::new("b"), None)
                .unwrap()
                .is_empty()
        );
        assert!(!bare.path().join(".spectrum").exists());
    }
}
