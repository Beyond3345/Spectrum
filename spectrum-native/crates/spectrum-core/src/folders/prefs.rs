//! How the Projects page shows: 2.8's `spectrum-projects-view` window-storage value, kept in
//! `DATA_DIR/projects-view.json` in the same shape. The first read takes 2.8's value from
//! `legacy-storage.json` (session 1e copied it there), so the page opens as 2.8 left it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AppPaths, CoreError, json};

/// 2.8's window-storage key.
pub const PREFS_KEY: &str = "spectrum-projects-view";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    List,
    Grid,
}

/// Home's sort, per folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HomeSort {
    #[serde(rename = "name")]
    Name,
    #[serde(rename = "updatedAt")]
    Updated,
    #[serde(rename = "createdAt")]
    Created,
}

impl HomeSort {
    pub const ALL: [Self; 3] = [Self::Name, Self::Updated, Self::Created];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Updated => "Date changed",
            Self::Created => "Date created",
        }
    }
}

/// A folder's own layout and sort on Home; missing parts are Home's defaults (grid, by name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HomeView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<HomeSort>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    Name,
    Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateField {
    #[serde(rename = "updatedAt")]
    Updated,
    #[serde(rename = "createdAt")]
    Created,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    Asc,
    Desc,
}

/// 2.8's `Prefs`: the list views' (All projects, a tag, Archived) layout and sort, the sidebar, and each
/// Home folder's view (`""` is Home itself).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HomePrefs {
    pub layout: Layout,
    pub sort_key: SortKey,
    pub date_field: DateField,
    pub sort_dir: SortDir,
    pub sidebar_collapsed: bool,
    pub tags_open: bool,
    /// Sidebar folders showing without the folders inside them.
    pub closed_folders: Vec<String>,
    pub home: BTreeMap<String, HomeView>,
    /// How large icons are, 1 being Goodnotes' size (2.8's slider: 0.75 to 2 in steps of 0.25).
    pub icon_size: f64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for HomePrefs {
    fn default() -> Self {
        Self {
            layout: Layout::List,
            sort_key: SortKey::Date,
            date_field: DateField::Updated,
            sort_dir: SortDir::Desc,
            sidebar_collapsed: false,
            tags_open: true,
            closed_folders: Vec::new(),
            home: BTreeMap::new(),
            icon_size: 1.0,
            extra: BTreeMap::new(),
        }
    }
}

impl HomePrefs {
    /// A folder's view on Home, defaults filled in.
    pub fn home_view(&self, folder: Option<&str>) -> (Layout, HomeSort) {
        let view = self
            .home
            .get(folder.unwrap_or(""))
            .copied()
            .unwrap_or_default();
        (
            view.layout.unwrap_or(Layout::Grid),
            view.sort.unwrap_or(HomeSort::Name),
        )
    }

    pub fn set_home_view(&mut self, folder: Option<&str>, layout: Layout, sort: HomeSort) {
        self.home.insert(
            folder.unwrap_or("").to_owned(),
            HomeView {
                layout: Some(layout),
                sort: Some(sort),
            },
        );
    }

    fn parse(text: &str) -> Self {
        match serde_json::from_str(text) {
            Ok(Value::Object(mut map)) => {
                // 2.6's Get started card, which the setup page replaced
                map.remove("getStartedHidden");
                json::lenient(map)
            }
            _ => Self::default(),
        }
    }
}

fn prefs_file(paths: &AppPaths) -> std::path::PathBuf {
    paths.data_dir.join("projects-view.json")
}

/// The Projects page's view: this file's, else 2.8's, else the defaults. Never fails: it's a convenience.
pub fn load_prefs(paths: &AppPaths) -> HomePrefs {
    let file = prefs_file(paths);
    if let Ok(text) = std::fs::read_to_string(&file) {
        return HomePrefs::parse(&text);
    }
    legacy_prefs(&paths.legacy_storage_file()).unwrap_or_default()
}

fn legacy_prefs(file: &Path) -> Option<HomePrefs> {
    let stored: BTreeMap<String, Value> =
        serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    Some(HomePrefs::parse(stored.get(PREFS_KEY)?.as_str()?))
}

pub fn save_prefs(paths: &AppPaths, prefs: &HomePrefs) -> Result<(), CoreError> {
    let file = prefs_file(paths);
    let lock = json::lock_for(&file);
    let _held = lock.lock();
    json::write_pretty(&file, prefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_2_8s_view_then_keeps_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(dir.path().into(), dir.path().into(), dir.path().into());
        assert_eq!(load_prefs(&paths), HomePrefs::default());
        let stored = serde_json::json!({ PREFS_KEY: r#"{"layout":"grid","iconSize":1.3,"getStartedHidden":true,"home":{"":{"sort":"updatedAt"},"f1":{"layout":"list"}},"sortDir":"sideways","later":1}"# });
        std::fs::write(paths.legacy_storage_file(), stored.to_string()).unwrap();
        let mut prefs = load_prefs(&paths);
        assert_eq!(prefs.layout, Layout::Grid);
        assert!((prefs.icon_size - 1.3).abs() < f64::EPSILON);
        assert_eq!(prefs.sort_dir, SortDir::Desc);
        assert_eq!(prefs.home_view(None), (Layout::Grid, HomeSort::Updated));
        assert_eq!(prefs.home_view(Some("f1")), (Layout::List, HomeSort::Name));
        assert!(!prefs.extra.contains_key("getStartedHidden"));
        prefs.set_home_view(Some("f1"), Layout::Grid, HomeSort::Created);
        save_prefs(&paths, &prefs).unwrap();
        let again = load_prefs(&paths);
        assert_eq!(
            again.home_view(Some("f1")),
            (Layout::Grid, HomeSort::Created)
        );
        assert_eq!(again.extra["later"], 1);
    }
}
