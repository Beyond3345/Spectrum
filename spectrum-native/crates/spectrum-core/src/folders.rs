//! The folders on Home (2.8's `folders.ts`): a tree kept in the settings as `projectFolders`, so 2.8 and 3.0
//! read and write the same value. Moving a project into a folder changes its placement only, never its
//! folder on disk. A project is in one folder at most, by its id.

mod prefs;
mod symbols;

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use prefs::{
    DateField, HomePrefs, HomeSort, HomeView, Layout, PREFS_KEY, SortDir, SortKey, load_prefs,
    save_prefs,
};
pub use symbols::FOLDER_SYMBOLS;

use crate::project::sanitise_folder_name;
use crate::settings::{load_app_settings, update_app_settings};
use crate::{CoreError, random};

/// A folder's colour: Finder's tag colours, in its order. None is the plain folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderColour {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Grey,
}

impl FolderColour {
    pub const ALL: [Self; 7] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Grey,
    ];

    /// Finder's name for it, in Australian English.
    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
            Self::Grey => "Grey",
        }
    }

    fn parse(value: &Value) -> Option<Self> {
        serde_json::from_value(value.clone()).ok()
    }
}

/// One folder. `symbol` or `emoji` is drawn on its front, one or the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectFolder {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<FolderColour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
}

/// What goes on a folder's front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderMark {
    None,
    Symbol(String),
    Emoji(String),
}

/// A project or a folder being moved (2.8's `p:<id>` and `f:<id>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Item {
    Project(String),
    Folder(String),
}

/// The tree: the folders, and which folder each project is in (by project id).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProjectFolders {
    pub folders: Vec<ProjectFolder>,
    pub placement: BTreeMap<String, String>,
}

/// One emoji: a flag, a keycap, or a pictograph with its variation, skin tone, tags and joined parts.
static EMOJI: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:\p{Regional_Indicator}{2}|[#*0-9]\x{FE0F}?\x{20E3}|",
        r"\p{Extended_Pictographic}\x{FE0F}?\p{Emoji_Modifier}?[\x{E0020}-\x{E007F}]*",
        r"(?:\x{200D}\p{Extended_Pictographic}\x{FE0F}?\p{Emoji_Modifier}?)*)$"
    ))
    .ok()
});

/// One emoji, as 2.8 accepts on a folder (at most 16 UTF-16 units).
pub fn is_folder_emoji(value: &str) -> bool {
    value.encode_utf16().count() <= 16 && EMOJI.as_ref().is_some_and(|re| re.is_match(value))
}

pub fn is_folder_symbol(value: &str) -> bool {
    FOLDER_SYMBOLS
        .iter()
        .any(|(_, names)| names.contains(&value))
}

/// Names as 2.8 sorts them (`localeCompare` with numeric and base sensitivity): case aside, digits by value.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = it.next_if(char::is_ascii_digit) {
                        digits.push(c);
                    }
                    digits.trim_start_matches('0').to_owned()
                };
                let (x, y) = (take(&mut a), take(&mut b));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

impl ProjectFolders {
    /// A stored or shared tree, checked as 2.8's `cleanFolders`: folders without an id or a name go, a folder
    /// whose parent has gone (or that sits inside itself) moves to the top, and a placement in a folder that
    /// has gone is dropped. Placements of projects this computer doesn't list stay.
    pub fn clean(value: &Value) -> Self {
        let mut folders: Vec<ProjectFolder> = Vec::new();
        for raw in value
            .get("folders")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let text = |key: &str| raw.get(key).and_then(Value::as_str);
            let (Some(id), Some(name)) = (text("id"), text("name")) else {
                continue;
            };
            if id.is_empty() || name.trim().is_empty() || folders.iter().any(|f| f.id == id) {
                continue;
            }
            let symbol = text("symbol").filter(|s| is_folder_symbol(s));
            let emoji = text("emoji").filter(|e| symbol.is_none() && is_folder_emoji(e));
            folders.push(ProjectFolder {
                id: id.to_owned(),
                name: name.trim().to_owned(),
                parent: text("parent").map(str::to_owned),
                colour: raw.get("colour").and_then(FolderColour::parse),
                symbol: symbol.map(str::to_owned),
                emoji: emoji.map(str::to_owned),
            });
        }
        let ids: Vec<String> = folders.iter().map(|f| f.id.clone()).collect();
        for f in &mut folders {
            if f.parent.as_ref().is_some_and(|p| !ids.contains(p)) {
                f.parent = None;
            }
        }
        // a loop is broken at the first of its folders, which goes to the top
        for ix in 0..folders.len() {
            let own = folders[ix].id.clone();
            let mut seen = Vec::new();
            let mut at = folders[ix].parent.clone();
            while let Some(p) = at {
                if p == own {
                    folders[ix].parent = None;
                    break;
                }
                if seen.contains(&p) {
                    break;
                }
                at = folders
                    .iter()
                    .find(|f| f.id == p)
                    .and_then(|f| f.parent.clone());
                seen.push(p);
            }
        }
        let placement = value
            .get("placement")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(project, folder)| {
                let folder = folder.as_str()?;
                ids.iter()
                    .any(|id| id == folder)
                    .then(|| (project.clone(), folder.to_owned()))
            })
            .collect();
        Self { folders, placement }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn folder(&self, id: &str) -> Option<&ProjectFolder> {
        self.folders.iter().find(|f| f.id == id)
    }

    /// The folder a project is in; `None` is Home's top.
    pub fn place_of(&self, project: &str) -> Option<&str> {
        self.placement.get(project).map(String::as_str)
    }

    /// The folders directly inside `parent` (`None`: the top), by name.
    pub fn children(&self, parent: Option<&str>) -> Vec<&ProjectFolder> {
        let mut out: Vec<&ProjectFolder> = self
            .folders
            .iter()
            .filter(|f| f.parent.as_deref() == parent)
            .collect();
        out.sort_by(|a, b| by_name(&a.name, &b.name));
        out
    }

    /// A new folder in `parent`; returns its id.
    pub fn add(&mut self, name: &str, parent: Option<&str>) -> Result<String, CoreError> {
        let id = random::uuid_v4()?;
        self.folders.push(ProjectFolder {
            id: id.clone(),
            name: name.trim().to_owned(),
            parent: parent.map(str::to_owned),
            colour: None,
            symbol: None,
            emoji: None,
        });
        Ok(id)
    }

    fn edit(&mut self, id: &str, f: impl FnOnce(&mut ProjectFolder)) {
        if let Some(folder) = self.folders.iter_mut().find(|f| f.id == id) {
            f(folder);
        }
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        self.edit(id, |f| name.trim().clone_into(&mut f.name));
    }

    /// `None` takes the colour away.
    pub fn set_colour(&mut self, id: &str, colour: Option<FolderColour>) {
        self.edit(id, |f| f.colour = colour);
    }

    pub fn set_mark(&mut self, id: &str, mark: FolderMark) {
        self.edit(id, |f| {
            (f.symbol, f.emoji) = match mark {
                FolderMark::None => (None, None),
                FolderMark::Symbol(s) => (Some(s), None),
                FolderMark::Emoji(e) => (None, Some(e)),
            };
        });
    }

    /// The folders from the top down to `id`, its own last; empty for the top or a folder that has gone.
    pub fn path(&self, id: Option<&str>) -> Vec<&ProjectFolder> {
        let mut path: Vec<&ProjectFolder> = Vec::new();
        let mut at = id.and_then(|id| self.folder(id));
        while let Some(f) = at {
            if path.iter().any(|p| p.id == f.id) {
                break;
            }
            path.insert(0, f);
            at = f.parent.as_deref().and_then(|p| self.folder(p));
        }
        path
    }

    /// `id` is `ancestor` or somewhere inside it.
    pub fn is_within(&self, id: &str, ancestor: &str) -> bool {
        self.path(Some(id)).iter().any(|f| f.id == ancestor)
    }

    /// Puts a project in a folder, or in none.
    pub fn place_project(&mut self, project: &str, folder: Option<&str>) {
        match folder {
            Some(folder) => {
                self.placement.insert(project.to_owned(), folder.to_owned());
            }
            None => {
                self.placement.remove(project);
            }
        }
    }

    /// Moves projects and folders into a folder or to the top. A folder can't go into itself or a folder
    /// inside it: that one stays where it is.
    pub fn move_items(&mut self, items: &[Item], to: Option<&str>) {
        for item in items {
            match item {
                Item::Project(id) => self.place_project(id, to),
                Item::Folder(id) => {
                    if to.is_some_and(|to| self.is_within(to, id)) {
                        continue;
                    }
                    self.edit(id, |f| f.parent = to.map(str::to_owned));
                }
            }
        }
    }

    /// The folder goes; its projects and folders move up into its parent (to the top if it had none).
    pub fn delete(&mut self, id: &str) {
        let Some(gone) = self.folder(id).cloned() else {
            return;
        };
        self.folders.retain(|f| f.id != id);
        for f in &mut self.folders {
            if f.parent.as_deref() == Some(id) {
                f.parent.clone_from(&gone.parent);
            }
        }
        let moved: Vec<String> = self
            .placement
            .iter()
            .filter(|(_, folder)| folder.as_str() == id)
            .map(|(project, _)| project.clone())
            .collect();
        for project in moved {
            self.place_project(&project, gone.parent.as_deref());
        }
    }

    /// How many of `projects` each folder holds, with those in the folders inside it.
    pub fn counts<'a>(
        &self,
        projects: impl IntoIterator<Item = &'a str>,
    ) -> HashMap<String, usize> {
        let mut counts = HashMap::new();
        for project in projects {
            for f in self.path(self.place_of(project)) {
                *counts.entry(f.id.clone()).or_insert(0) += 1;
            }
        }
        counts
    }

    /// Where a new project made in the open folder goes on disk: `base/<folder>/<folder inside>`.
    pub fn project_location(&self, base: &Path, at: Option<&str>) -> PathBuf {
        let mut dir = base.to_path_buf();
        for f in self.path(at) {
            dir.push(sanitise_folder_name(&f.name));
        }
        dir
    }
}

/// The tree in the settings file.
pub fn load_folders(settings_file: &Path) -> Result<ProjectFolders, CoreError> {
    Ok(ProjectFolders::clean(
        &load_app_settings(settings_file)?.project_folders,
    ))
}

/// Changes the tree in the settings file, one change at a time; returns the tree as saved.
pub fn update_folders(
    settings_file: &Path,
    f: impl FnOnce(&mut ProjectFolders),
) -> Result<ProjectFolders, CoreError> {
    let mut out = ProjectFolders::default();
    update_app_settings(settings_file, |settings| {
        let mut tree = ProjectFolders::clean(&settings.project_folders);
        f(&mut tree);
        settings.project_folders = tree.to_value();
        out = tree;
    })?;
    Ok(out)
}

/// The tag colours, 2.8's `TAG_COLOUR_NAMES`.
pub const TAG_COLOURS: [&str; 7] = ["blue", "green", "orange", "red", "yellow", "purple", "teal"];

/// The colour chosen for a tag, or the one 2.8 picks from its name.
pub fn tag_colour<'a>(tag: &str, chosen: &'a BTreeMap<String, String>) -> &'a str {
    if let Some(c) = chosen
        .get(tag)
        .filter(|c| TAG_COLOURS.contains(&c.as_str()))
    {
        return c;
    }
    // 2.8: [...tag].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7)
    let hash = tag.chars().fold(7u32, |h, c| {
        let mut unit = [0u16; 2];
        let first = c.encode_utf16(&mut unit)[0];
        h.wrapping_mul(31).wrapping_add(u32::from(first))
    });
    TAG_COLOURS[hash as usize % TAG_COLOURS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tree() -> ProjectFolders {
        ProjectFolders::clean(&json!({
            "folders": [
                { "id": "a", "name": " Y2T1 ", "parent": null, "colour": "blue" },
                { "id": "b", "name": "Notes", "parent": "a", "colour": "purple", "symbol": "book" },
                { "id": "c", "name": "Ankie", "parent": "a", "emoji": "🧪", "symbol": "not-a-symbol" },
                { "id": "", "name": "no id" },
                { "id": "d", "name": "   " },
                { "id": "e", "name": "Orphan", "parent": "gone", "colour": "chartreuse" },
                { "id": "l1", "name": "Loop 1", "parent": "l2" },
                { "id": "l2", "name": "Loop 2", "parent": "l1" }
            ],
            "placement": { "p1": "b", "p2": "a", "p3": "gone", "p4": 7 }
        }))
    }

    #[test]
    fn cleans_as_2_8_does() {
        let t = tree();
        let ids: Vec<_> = t.folders.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "e", "l1", "l2"]);
        assert_eq!(t.folder("a").unwrap().name, "Y2T1");
        assert_eq!(t.folder("b").unwrap().symbol.as_deref(), Some("book"));
        assert_eq!(t.folder("c").unwrap().emoji.as_deref(), Some("🧪"));
        assert_eq!(t.folder("e").unwrap().parent, None);
        assert_eq!(t.folder("e").unwrap().colour, None);
        assert_eq!(t.folder("l1").unwrap().parent, None);
        assert_eq!(t.folder("l2").unwrap().parent.as_deref(), Some("l1"));
        assert_eq!(t.placement.len(), 2);
        // round trip in 2.8's shape: parent null kept, empty marks left out
        let v = t.to_value();
        assert_eq!(
            v["folders"][0],
            json!({ "id": "a", "name": "Y2T1", "parent": null, "colour": "blue" })
        );
        assert_eq!(ProjectFolders::clean(&v), t);
    }

    #[test]
    fn moves_counts_and_deletes() {
        let mut t = tree();
        let names: Vec<_> = t
            .children(Some("a"))
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(names, ["Ankie", "Notes"]);
        let counts = t.counts(["p1", "p2", "p9"]);
        assert_eq!(counts["a"], 2);
        assert_eq!(counts["b"], 1);
        // a folder can't go inside itself
        t.move_items(&[Item::Folder("a".into())], Some("b"));
        assert_eq!(t.folder("a").unwrap().parent, None);
        t.move_items(
            &[Item::Folder("b".into()), Item::Project("p9".into())],
            Some("c"),
        );
        assert_eq!(t.path(Some("b")).len(), 3);
        assert_eq!(t.place_of("p9"), Some("c"));
        t.delete("c");
        assert_eq!(t.folder("b").unwrap().parent.as_deref(), Some("a"));
        assert_eq!(t.place_of("p9"), Some("a"));
        t.delete("a");
        assert_eq!(t.place_of("p9"), None);
        assert_eq!(
            t.project_location(Path::new("/base"), Some("b")),
            PathBuf::from("/base/Notes")
        );
    }

    #[test]
    fn marks_colours_and_settings_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let mut id = String::new();
        update_folders(&file, |t| {
            id = t.add("Thesis", None).unwrap();
            t.set_colour(&id, Some(FolderColour::Green));
            t.set_mark(&id, FolderMark::Emoji("🇦🇺".into()));
        })
        .unwrap();
        let t = load_folders(&file).unwrap();
        assert_eq!(t.folder(&id).unwrap().emoji.as_deref(), Some("🇦🇺"));
        assert!(is_folder_emoji("👩🏽‍🔬") && is_folder_emoji("1️⃣"));
        assert!(!is_folder_emoji("ab") && !is_folder_emoji("🙂🙂🙂🙂🙂🙂🙂🙂🙂"));
        assert_eq!(
            FOLDER_SYMBOLS.iter().map(|(_, n)| n.len()).sum::<usize>(),
            195
        );
    }

    #[test]
    fn names_sort_naturally_and_tags_get_2_8s_colours() {
        let mut names = ["item 10", "Item 9", "apple", "Banana"];
        names.sort_by(|a, b| by_name(a, b));
        assert_eq!(names, ["apple", "Banana", "Item 9", "item 10"]);
        let chosen = BTreeMap::from([("Thesis".to_owned(), "purple".to_owned())]);
        assert_eq!(tag_colour("Thesis", &chosen), "purple");
        // node: TAG_COLOUR_NAMES[[..."IEEE 2026"].reduce((h,c)=>(h*31+c.charCodeAt(0))>>>0,7)%7]
        assert_eq!(tag_colour("IEEE 2026", &chosen), "yellow");
    }
}
