//! Projects: ordinary folders anywhere on disk, each with its metadata in `.spectrum/project.json`, listed in
//! `DATA_DIR/registry.json` (2.8's `projectService.js`).

mod aux_sweep;
mod import;
mod main_file;
mod manage;
pub mod migrate_21;
pub mod mirror;
mod open_file;
pub mod refs;
pub mod search;
mod tree;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub use aux_sweep::{SkipReason, SweepReport, aux_dir, sweep_external_aux};
pub use import::{extract_arxiv, extract_zip};
pub use main_file::{conflict_copies, detect_main_file};
pub use manage::{
    check_open_folder, duplicate_project, is_present, relocate_project, remove_project,
    rename_project, set_archived, set_tags, thumbnail_file, thumbnail_target, update_meta,
};
pub use open_file::{OPENABLE, open_file, openable};
pub use tree::{EntryKind, TreeEntry, is_hidden_path, scan_tree};

use crate::{CoreError, json, random};

/// The app's folder inside every project.
pub const APP_DIR: &str = ".spectrum";

pub fn meta_file(root: &Path) -> PathBuf {
    root.join(APP_DIR).join("project.json")
}

/// `.spectrum/project.json`. Keys this version doesn't know (a later one's, `layout`) stay in `extra`, so the
/// file comes through a save here whole.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    /// ISO 8601, as JavaScript's `toISOString`.
    pub created_at: String,
    pub updated_at: String,
    pub tags: Vec<String>,
    pub archived: bool,
    pub file_order: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_file: Option<String>,
    /// The project is a working copy of that template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_draft: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_saved_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_hash: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl ProjectMeta {
    /// Metadata from parsed JSON, filled in as 2.8's `normaliseMeta` does. `None` for a non-object.
    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(map) = value else {
            return None;
        };
        let mut meta: Self = json::lenient(map);
        meta.normalise();
        Some(meta)
    }

    fn normalise(&mut self) {
        if self.name.is_empty() {
            "Untitled".clone_into(&mut self.name);
        }
        if self.created_at.is_empty() {
            self.created_at = now_iso();
        }
        if self.updated_at.is_empty() {
            self.updated_at.clone_from(&self.created_at);
        }
        for field in [
            &mut self.main_file,
            &mut self.template_draft,
            &mut self.template_saved_at,
            &mut self.template_hash,
        ] {
            if field.as_deref() == Some("") {
                *field = None;
            }
        }
    }

    /// 2.8 takes a folder for a project only when its id is `[A-Za-z0-9_-]+`.
    pub fn has_valid_id(&self) -> bool {
        !self.id.is_empty()
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }
}

/// The project's metadata; `None` when the folder has no `project.json`.
pub fn read_meta(root: &Path) -> Result<Option<ProjectMeta>, CoreError> {
    let file = meta_file(root);
    Ok(json::read_object(&file)?.and_then(|map| ProjectMeta::from_value(Value::Object(map))))
}

/// [`read_meta`] for the steps a person takes to get a project back (Open folder, Locate…): a
/// `project.json` that isn't JSON is set aside as `project.json.damaged` and read as none, so the step
/// writes a new one. Never done just to list projects: a sync app may be half-way through writing the file.
pub(crate) fn read_meta_or_set_aside(root: &Path) -> Result<Option<ProjectMeta>, CoreError> {
    match read_meta(root) {
        Err(CoreError::Unreadable { path }) => {
            fs::rename(&path, path.with_extension("json.damaged"))
                .map_err(|e| CoreError::io("couldn't move", &path, e))?;
            Ok(None)
        }
        other => other,
    }
}

/// What a project whose `project.json` is gone or was set aside starts again with: the list's name, tags
/// and archived flag, in its author's layout (nothing in it is moved about).
pub(crate) fn meta_from_entry(entry: &RegistryEntry) -> ProjectMeta {
    let mut meta = ProjectMeta {
        name: entry.name.clone(),
        created_at: entry.added_at.clone(),
        tags: entry.tags.clone(),
        archived: entry.archived,
        ..ProjectMeta::default()
    };
    meta.extra.insert("layout".into(), Value::from(2));
    meta
}

pub fn write_meta(root: &Path, meta: &ProjectMeta) -> Result<(), CoreError> {
    let file = meta_file(root);
    let lock = json::lock_for(&file);
    let _held = lock.lock();
    json::write_pretty(&file, meta)
}

/// `DATA_DIR/registry.json`: every project's folder, and the name, tags and archived flag a missing folder
/// still lists with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registry {
    pub version: u32,
    pub projects: Vec<RegistryEntry>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            version: 1,
            projects: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RegistryEntry {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub tags: Vec<String>,
    pub archived: bool,
    pub added_at: String,
    /// `inPlace` (1.10's) and the like.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Registry {
    fn from_map(mut map: Map<String, Value>) -> Self {
        // entry by entry, so one odd entry can't empty the list (and the next save lose every project)
        let projects = match map.remove("projects") {
            Some(Value::Array(items)) => items
                .into_iter()
                .filter_map(|item| match item {
                    Value::Object(entry) => Some(json::lenient::<RegistryEntry>(entry)),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let mut registry: Self = json::lenient(map);
        registry.projects = projects;
        registry
    }
}

/// The project list; empty when there is none yet; `CoreError::Unreadable` when the file can't be read.
pub fn load_registry(file: &Path) -> Result<Registry, CoreError> {
    let lock = json::lock_for(file);
    let _held = lock.lock();
    Ok(json::read_object(file)?
        .map(Registry::from_map)
        .unwrap_or_default())
}

/// Reads the list, lets `f` change it and writes it back (only when changed), one change at a time.
pub fn update_registry<R>(file: &Path, f: impl FnOnce(&mut Registry) -> R) -> Result<R, CoreError> {
    let lock = json::lock_for(file);
    let _held = lock.lock();
    let before = json::read_object(file)?
        .map(Registry::from_map)
        .unwrap_or_default();
    let mut next = before.clone();
    let result = f(&mut next);
    if next != before {
        json::write_pretty(file, &next)?;
    }
    Ok(result)
}

/// Lists the project (replacing any entry with its id or folder), keeping when it was first added.
pub fn register(file: &Path, root: &Path, meta: &ProjectMeta) -> Result<(), CoreError> {
    update_registry(file, |registry| {
        let previous = registry.projects.iter().find(|p| p.id == meta.id).cloned();
        registry
            .projects
            .retain(|p| p.id != meta.id && p.path != root);
        registry.projects.push(RegistryEntry {
            id: meta.id.clone(),
            path: root.to_path_buf(),
            name: meta.name.clone(),
            tags: meta.tags.clone(),
            archived: meta.archived,
            added_at: previous
                .as_ref()
                .map_or_else(now_iso, |p| p.added_at.clone()),
            extra: previous.map(|p| p.extra).unwrap_or_default(),
        });
    })
}

/// A display name as a folder name that works on macOS and Windows (2.8's `sanitiseFolderName`).
pub fn sanitise_folder_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| {
            !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                && !c.is_ascii_control()
        })
        .collect();
    // and a leading ~, which Synology passes by and OneDrive refuses
    let clean = clean.trim().trim_start_matches(['.', '~']).trim();
    // Windows drops a trailing dot or space, and CON, AUX and the like are device names
    let short: String = clean.chars().take(100).collect();
    let short = short.trim().trim_end_matches(['.', ' ']);
    let stem = short
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let device = crate::names::is_reserved_device(&stem);
    if short.is_empty() {
        "Untitled".to_owned()
    } else if device {
        let (head, tail) = short.split_at(stem.len());
        format!("{head}_{tail}")
    } else {
        short.to_owned()
    }
}

/// Creates `<parent>/<base>`, or `<base> 2`, `<base> 3`… when that is taken.
pub fn make_unique_folder(parent: &Path, base: &str) -> Result<PathBuf, CoreError> {
    for n in 1u32.. {
        let candidate = parent.join(if n == 1 {
            base.to_owned()
        } else {
            format!("{base} {n}")
        });
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(CoreError::io("couldn't create", &candidate, err)),
        }
    }
    Err(CoreError::io(
        "couldn't create",
        parent,
        io::Error::other("no free folder name"),
    ))
}

/// Makes a project folder in `parent`, fills it with `populate` (an import, a template), then writes its
/// metadata and lists it. On failure nothing is left behind.
pub fn create_project(
    registry_file: &Path,
    parent: &Path,
    name: &str,
    populate: impl FnOnce(&Path) -> Result<(), CoreError>,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    if !parent.is_absolute() {
        return Err(CoreError::NotAbsolute(parent.to_path_buf()));
    }
    fs::create_dir_all(parent).map_err(|e| CoreError::io("couldn't create", parent, e))?;
    let parent =
        crate::paths::real_path(parent).map_err(|e| CoreError::io("couldn't find", parent, e))?;
    let display: String = name.trim().chars().take(200).collect();
    let display = if display.is_empty() {
        "Untitled".to_owned()
    } else {
        display
    };
    let root = make_unique_folder(&parent, &sanitise_folder_name(&display))?;
    let made = (|| {
        populate(&root)?;
        let now = now_iso();
        let mut meta = ProjectMeta {
            id: random::uuid_v4()?,
            name: display,
            created_at: now.clone(),
            updated_at: now,
            main_file: detect_main_file(&root, &[])?,
            ..ProjectMeta::default()
        };
        // made now, so in the folders its author chose (2.1's layout never moves it)
        meta.extra.insert("layout".into(), Value::from(2));
        write_meta(&root, &meta)?;
        register(registry_file, &root, &meta)?;
        Ok(meta)
    })();
    match made {
        Ok(meta) => Ok((root, meta)),
        Err(err) => {
            let _ = fs::remove_dir_all(&root);
            Err(err)
        }
    }
}

/// Takes an existing folder as a project in place (2.8's `openFolder`): its `project.json` kept, or one
/// written for a folder that was never a project, and listed. A Finder copy of a listed project gets an id
/// of its own. Returns the folder (its real path) and its metadata.
// ponytail: 2.8 also refused a sync app's cloud copy and a folder inside another project; Home's Open
// folder (session 1d) adds those checks
pub fn open_folder(
    registry_file: &Path,
    folder: &Path,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    let root =
        crate::paths::real_path(folder).map_err(|e| CoreError::io("couldn't find", folder, e))?;
    if !root.is_dir() {
        return Err(CoreError::io(
            "couldn't open",
            &root,
            io::Error::other("not a folder"),
        ));
    }
    let found = read_meta_or_set_aside(&root)?;
    let registry = load_registry(registry_file)?;
    let mut id = found
        .as_ref()
        .filter(|m| m.has_valid_id())
        .map(|m| m.id.clone());
    // a copy, when the listed folder is still there with this id; a folder that was moved or renamed
    // (the listed one is gone, or is no longer this project) stays the project it was
    let still_there = |listed: &Path, own: &str| match read_meta(listed) {
        Ok(Some(meta)) => meta.id == own,
        Ok(None) => false,
        Err(_) => true,
    };
    if let Some(own) = &id
        && registry
            .projects
            .iter()
            .any(|p| &p.id == own && p.path != root && still_there(&p.path, own))
    {
        id = None;
    }
    let listed = registry.projects.iter().find(|p| p.path == root);
    let id = match id.or_else(|| listed.map(|p| p.id.clone())) {
        Some(id) => id,
        None => random::uuid_v4()?,
    };
    let folder_name = root.file_name().map_or_else(
        || "Untitled".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut meta = found.clone().unwrap_or_else(|| {
        // listed here, its project.json gone or set aside: as the list has it
        if let Some(entry) = listed {
            return ProjectMeta {
                id: id.clone(),
                ..meta_from_entry(entry)
            };
        }
        let mut fresh = ProjectMeta::default();
        // a folder that was never a project is in its author's layout, as a new project is
        fresh.extra.insert("layout".into(), Value::from(2));
        fresh
    });
    if meta.id != id || meta.name.is_empty() {
        meta.name = folder_name;
    }
    meta.id = id;
    meta.template_draft = None;
    meta.normalise();
    if meta.main_file.is_none() {
        meta.main_file = detect_main_file(&root, &[])?;
    }
    if found.as_ref() != Some(&meta) {
        write_meta(&root, &meta)?;
    }
    register(registry_file, &root, &meta)?;
    Ok((root, meta))
}

/// Now as JavaScript's `new Date().toISOString()`: `2026-11-28T09:30:00.000Z`.
pub(crate) fn now_iso() -> String {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = since.as_secs();
    let days = i64::try_from(secs / 86_400).unwrap_or_default();
    let rem = secs % 86_400;
    // Howard Hinnant's civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        since.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn folder_names_work_everywhere() {
        assert_eq!(sanitise_folder_name("  ~.My: Thesis?.  "), "My Thesis");
        assert_eq!(sanitise_folder_name("con.tex"), "con_.tex");
        assert_eq!(sanitise_folder_name("COM1"), "COM1_");
        assert_eq!(sanitise_folder_name("computer"), "computer");
        assert_eq!(sanitise_folder_name("///"), "Untitled");
    }

    #[test]
    fn meta_keeps_unknown_keys_and_fills_gaps() {
        let meta = ProjectMeta::from_value(json!({
            "id": "abc", "name": "", "createdAt": "2020-01-01T00:00:00.000Z", "layout": 2, "mainFile": "",
            "tags": "oops"
        }))
        .unwrap();
        assert_eq!(meta.name, "Untitled");
        assert_eq!(meta.updated_at, "2020-01-01T00:00:00.000Z");
        assert_eq!(meta.main_file, None);
        assert_eq!(meta.tags, Vec::<String>::new());
        assert_eq!(meta.extra["layout"], json!(2));
        assert!(meta.has_valid_id());
    }

    #[test]
    fn creates_lists_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let registry = dir.path().join("data").join("registry.json");
        let parent = dir.path().join("Spectrum");
        let (root, meta) = create_project(&registry, &parent, " Paper ", |root| {
            fs::write(
                root.join("paper.tex"),
                "\\documentclass{article}\\begin{document}\\end{document}",
            )
            .map_err(|e| CoreError::io("write", root, e))
        })
        .unwrap();
        assert!(root.ends_with("Paper"));
        assert_eq!(meta.main_file.as_deref(), Some("paper.tex"));
        assert_eq!(read_meta(&root).unwrap().unwrap(), meta);
        let listed = load_registry(&registry).unwrap();
        assert_eq!(listed.projects.len(), 1);
        assert_eq!(listed.projects[0].path, root);

        let failed = create_project(&registry, &parent, "Paper", |_| {
            Err(CoreError::ArxivPdfOnly)
        });
        assert!(failed.is_err());
        assert!(!parent.join("Paper 2").exists());
    }

    #[test]
    fn opens_a_folder_in_place_and_gives_a_copy_its_own_id() {
        let dir = tempfile::tempdir().unwrap();
        let registry = dir.path().join("registry.json");
        let paper = dir.path().join("paper");
        fs::create_dir_all(&paper).unwrap();
        fs::write(
            paper.join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\nx\n\\end{document}\n",
        )
        .unwrap();
        let (root, meta) = open_folder(&registry, &paper).unwrap();
        assert_eq!(meta.name, "paper");
        assert_eq!(meta.main_file.as_deref(), Some("main.tex"));
        assert!(meta.has_valid_id());
        // again: the same project
        assert_eq!(open_folder(&registry, &paper).unwrap().1.id, meta.id);
        // a Finder copy carries the original's project.json
        let copy = dir.path().join("paper copy");
        fs::create_dir_all(copy.join(APP_DIR)).unwrap();
        fs::copy(meta_file(&root), meta_file(&copy)).unwrap();
        let (_, copied) = open_folder(&registry, &copy).unwrap();
        assert_ne!(copied.id, meta.id);
        assert_eq!(copied.name, "paper copy");
        assert_eq!(load_registry(&registry).unwrap().projects.len(), 2);
    }

    /// core-05: renamed or moved in Finder, then opened again.
    #[test]
    fn a_folder_moved_in_finder_is_still_the_same_project() {
        let dir = tempfile::tempdir().unwrap();
        let registry = dir.path().join("registry.json");
        let paper = dir.path().join("thesis");
        fs::create_dir_all(&paper).unwrap();
        let (root, mut meta) = open_folder(&registry, &paper).unwrap();
        meta.name = "PhD thesis".into();
        write_meta(&root, &meta).unwrap();
        register(&registry, &root, &meta).unwrap();
        let moved = dir.path().join("thesis-2026");
        fs::rename(&root, &moved).unwrap();
        let (at, again) = open_folder(&registry, &moved).unwrap();
        assert_eq!(
            (again.id.as_str(), again.name.as_str()),
            (meta.id.as_str(), "PhD thesis")
        );
        let listed = load_registry(&registry).unwrap().projects;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, at);
    }

    /// settings-07: the text is fine, only `project.json` can't be read; opening the folder gets it back.
    #[test]
    fn a_damaged_project_json_is_set_aside_and_written_from_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let registry = dir.path().join("registry.json");
        let paper = dir.path().join("thesis");
        fs::create_dir_all(paper.join("figures")).unwrap();
        let (root, mut meta) = open_folder(&registry, &paper).unwrap();
        meta.name = "PhD thesis".into();
        meta.tags = vec!["phd".into()];
        write_meta(&root, &meta).unwrap();
        register(&registry, &root, &meta).unwrap();
        fs::write(meta_file(&root), "{\"id\": \"").unwrap();
        // Home's Open existing folder looks at the layout first
        assert_eq!(migrate_21::migrate(&root, || Ok(())).unwrap(), 0);
        let (_, again) = open_folder(&registry, &root).unwrap();
        assert_eq!(
            (
                again.id.as_str(),
                again.name.as_str(),
                again.tags.as_slice()
            ),
            (meta.id.as_str(), "PhD thesis", &["phd".to_owned()][..])
        );
        // nothing of the project is moved about as an old project's would be
        assert_eq!(again.extra.get("layout"), Some(&Value::from(2)));
        assert_eq!(
            fs::read_to_string(meta_file(&root).with_extension("json.damaged")).unwrap(),
            "{\"id\": \""
        );
        assert_eq!(read_meta(&root).unwrap().unwrap(), again);
    }

    #[test]
    fn registry_survives_an_odd_entry() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("registry.json");
        let stored = json!({ "version": 1, "projects": [
            { "id": "a", "path": "/x/a", "name": "A", "tags": "bad", "addedAt": "t", "inPlace": true },
            { "id": "b", "path": "/x/b", "name": "B", "tags": [], "archived": false, "addedAt": "t" }
        ]});
        fs::write(&file, stored.to_string()).unwrap();
        let registry = load_registry(&file).unwrap();
        assert_eq!(registry.projects.len(), 2);
        assert_eq!(registry.projects[0].extra["inPlace"], json!(true));
    }

    #[test]
    fn iso_time_has_javascripts_shape() {
        let now = now_iso();
        assert_eq!(now.len(), 24);
        assert!(now.ends_with('Z') && now.as_bytes()[10] == b'T');
        assert!(now.as_str() > "2025-01-01");
    }
}
