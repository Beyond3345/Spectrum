//! The project list Home shows: the registry's entries with their folders' metadata (2.8's
//! `listProjects` / `describe`), the order Home and the list views put them in, and the blank project
//! New makes. Blocking IO: background only.

use spectrum_core::folders::{
    DateField, HomePrefs, HomeSort, ProjectFolder, ProjectFolders, SortDir, SortKey, by_name,
};
use spectrum_core::project::{self, ProjectMeta};
use spectrum_core::{AppPaths, CoreError, UserNotice};

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// What a project is written in, by its main file; one without one yet is LaTeX, as it compiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Latex,
    Typst,
    Markdown,
}

impl Kind {
    pub fn of(main_file: Option<&str>) -> Self {
        let ext = main_file
            .and_then(|f| Path::new(f).extension())
            .map(|e| e.to_string_lossy().to_lowercase());
        match ext.as_deref() {
            Some("typ") => Self::Typst,
            Some("md" | "markdown") => Self::Markdown,
            _ => Self::Latex,
        }
    }

    /// The short mark on a card (2.8's `KindMark`).
    pub fn mark(self) -> &'static str {
        match self {
            Self::Latex => "TeX",
            Self::Typst => "Typ",
            Self::Markdown => "MD",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Latex => "LaTeX",
            Self::Typst => "Typst",
            Self::Markdown => "Markdown",
        }
    }
}

/// A project as Home lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCard {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub created_at: String,
    pub updated_at: String,
    pub main_file: Option<String>,
    pub tags: Vec<String>,
    pub archived: bool,
    /// The folder was moved or deleted outside the app; the registry still lists it.
    pub missing: bool,
    /// Its folder is there, but its `project.json` is damaged or gone (`missing` too): opening writes a new one.
    pub damaged: bool,
}

impl ProjectCard {
    pub fn kind(&self) -> Kind {
        Kind::of(self.main_file.as_deref())
    }

    /// The PDF the last compile left beside the main file.
    pub fn pdf(&self) -> Option<PathBuf> {
        let main = self.main_file.as_deref()?;
        let pdf = self.path.join(Path::new(main).with_extension("pdf"));
        pdf.is_file().then_some(pdf)
    }

    fn date(&self, field: DateField) -> Option<i64> {
        parse_iso(match field {
            DateField::Updated => &self.updated_at,
            DateField::Created => &self.created_at,
        })
    }
}

/// Every listed project but template working copies (the gallery offers those), by name.
pub fn load_projects(paths: &AppPaths) -> Result<Vec<ProjectCard>, UserNotice> {
    let registry = project::load_registry(&paths.registry_file()).map_err(|e| e.notice())?;
    let mut cards: Vec<ProjectCard> = registry
        .projects
        .into_iter()
        .filter_map(|entry| {
            let meta = project::read_meta(&entry.path).ok().flatten();
            let missing = meta.is_none();
            let meta = meta.unwrap_or_else(|| ProjectMeta {
                name: entry.name.clone(),
                created_at: entry.added_at.clone(),
                updated_at: entry.added_at.clone(),
                tags: entry.tags.clone(),
                archived: entry.archived,
                ..ProjectMeta::default()
            });
            let damaged = missing && entry.path.is_dir();
            meta.template_draft.is_none().then_some(ProjectCard {
                id: entry.id,
                name: meta.name,
                path: entry.path,
                created_at: meta.created_at,
                updated_at: meta.updated_at,
                main_file: meta.main_file,
                tags: meta.tags,
                archived: meta.archived,
                missing,
                damaged,
            })
        })
        .collect();
    cards.sort_by(|a, b| by_name(&a.name, &b.name));
    Ok(cards)
}

/// One thing on Home: a folder or a project.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Folder(ProjectFolder),
    Project(ProjectCard),
}

impl Item {
    /// The key a move or a selection names it by.
    pub fn key(&self) -> spectrum_core::folders::Item {
        match self {
            Self::Folder(f) => spectrum_core::folders::Item::Folder(f.id.clone()),
            Self::Project(p) => spectrum_core::folders::Item::Project(p.id.clone()),
        }
    }
}

/// Each folder's newest project date (with the folders inside it), for sorting folders by date.
pub fn newest_in(
    tree: &ProjectFolders,
    projects: &[&ProjectCard],
    field: DateField,
) -> HashMap<String, i64> {
    let mut newest: HashMap<String, i64> = HashMap::new();
    for p in projects {
        let Some(t) = p.date(field) else { continue };
        for f in tree.path(tree.place_of(&p.id)) {
            let e = newest.entry(f.id.clone()).or_insert(t);
            *e = (*e).max(t);
        }
    }
    newest
}

fn field_of(sort: HomeSort) -> DateField {
    if sort == HomeSort::Created {
        DateField::Created
    } else {
        DateField::Updated
    }
}

/// Home's order (2.8's `homeOrder`): the folders, then the projects, each by name or newest first.
pub fn home_order(
    folders: Vec<&ProjectFolder>,
    projects: Vec<&ProjectCard>,
    sort: HomeSort,
    newest: &HashMap<String, i64, impl std::hash::BuildHasher>,
) -> Vec<Item> {
    let field = field_of(sort);
    let mut folders = folders;
    let mut projects = projects;
    if sort == HomeSort::Name {
        folders.sort_by(|a, b| by_name(&a.name, &b.name));
        projects.sort_by(|a, b| by_name(&a.name, &b.name));
    } else {
        folders.sort_by_key(|f| std::cmp::Reverse(newest.get(&f.id).copied().unwrap_or(0)));
        projects.sort_by_key(|p| std::cmp::Reverse(p.date(field).unwrap_or(0)));
    }
    folders
        .into_iter()
        .map(|f| Item::Folder(f.clone()))
        .chain(projects.into_iter().map(|p| Item::Project(p.clone())))
        .collect()
}

/// A list view's order (All projects, a tag, Archived): 2.8's Name, or Modified / Created newest or
/// oldest first.
pub fn list_order(projects: &mut [&ProjectCard], prefs: &HomePrefs) {
    projects.sort_by(|a, b| {
        let order = match prefs.sort_key {
            SortKey::Name => by_name(&a.name, &b.name),
            SortKey::Date => a
                .date(prefs.date_field)
                .cmp(&b.date(prefs.date_field))
                .then_with(|| by_name(&a.name, &b.name)),
        };
        match (prefs.sort_key, prefs.sort_dir) {
            (SortKey::Date | SortKey::Name, SortDir::Desc) => order.reverse(),
            _ => order,
        }
    });
}

/// 2.8's first template, "Simple document": what a blank LaTeX project is filled with.
const BLANK_MAIN: &str = include_str!("../../../../../templates/simple-document/main.tex");
const BLANK_BIB: &str = include_str!("../../../../../templates/simple-document/references.bib");

/// Makes a project called `name` in the projects folder and lists it. Returns its folder.
pub fn new_project(paths: &AppPaths, name: &str) -> Result<PathBuf, UserNotice> {
    new_project_in(paths, &paths.projects_dir, name)
}

/// The same, in `parent` (the open Home folder's place on disk).
pub fn new_project_in(paths: &AppPaths, parent: &Path, name: &str) -> Result<PathBuf, UserNotice> {
    let (root, _) = project::create_project(&paths.registry_file(), parent, name, |root| {
        write(root, "main.tex", BLANK_MAIN)?;
        write(root, "references.bib", BLANK_BIB)
    })
    .map_err(|e| e.notice())?;
    Ok(root)
}

fn write(root: &Path, name: &str, text: &str) -> Result<(), CoreError> {
    let file = root.join(name);
    fs::write(&file, text).map_err(|source| CoreError::Io {
        action: "couldn't write",
        path: file,
        source,
    })
}

/// Seconds since 1970 of an ISO time as JavaScript writes it (`2026-11-28T09:30:00.000Z`).
pub(crate) fn parse_iso(iso: &str) -> Option<i64> {
    let num = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

use spectrum_i18n::Message as _;
use spectrum_i18n::shell::Key as K;

/// Each unit's size and its words for one and for more.
const UNITS: [(i64, K, K); 6] = [
    (60, K::MinuteAgo, K::MinutesAgo),
    (3600, K::HourAgo, K::HoursAgo),
    (86_400, K::DayAgo, K::DaysAgo),
    (604_800, K::WeekAgo, K::WeeksAgo),
    (2_629_800, K::MonthAgo, K::MonthsAgo),
    (31_557_600, K::YearAgo, K::YearsAgo),
];

/// How long ago, as 2.8's Home says it ("Just now", "3 days ago"), in the UI's language; empty for
/// a bad time.
pub fn time_ago(iso: &str, now: SystemTime) -> String {
    let Some(then) = parse_iso(iso) else {
        return String::new();
    };
    let now = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let secs = now - then;
    let locale = crate::locale::current();
    if secs < 60 {
        return K::JustNow.text(locale).to_owned();
    }
    let (size, one, many) = UNITS
        .iter()
        .rev()
        .find(|(size, _, _)| secs >= *size)
        .copied()
        .unwrap_or(UNITS[0]);
    let n = secs / size;
    (if n == 1 { one } else { many }).fill(locale, &[("n", &n)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    fn names(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .map(|i| match i {
                Item::Folder(f) => format!("f:{}", f.name),
                Item::Project(p) => format!("p:{}", p.name),
            })
            .collect()
    }

    fn paths(dir: &Path) -> AppPaths {
        AppPaths::new(dir.join("data"), dir.join("logs"), dir.join("Spectrum"))
    }

    fn card(id: &str, name: &str, updated: &str) -> ProjectCard {
        ProjectCard {
            id: id.into(),
            name: name.into(),
            path: PathBuf::from("/x").join(id),
            created_at: "2026-01-01T00:00:00.000Z".into(),
            updated_at: updated.into(),
            main_file: Some("main.typ".into()),
            tags: Vec::new(),
            archived: false,
            missing: false,
            damaged: false,
        }
    }

    #[test]
    fn lists_new_projects_by_name_and_flags_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let paths = paths(dir.path());
        let thesis = new_project(&paths, "thesis-2026").unwrap();
        new_project(&paths, "Algebra notes").unwrap();
        assert!(thesis.join("main.tex").is_file());

        let cards = load_projects(&paths).unwrap();
        let names: Vec<_> = cards.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Algebra notes", "thesis-2026"]);
        assert_eq!(cards[1].kind(), Kind::Latex);
        assert!(!cards[1].missing && cards[1].pdf().is_none());

        // the folder is there, its project.json isn't one any more
        fs::write(project::meta_file(&thesis), "{ not json").unwrap();
        assert!(load_projects(&paths).unwrap()[1].damaged);

        fs::remove_dir_all(&thesis).unwrap();
        let cards = load_projects(&paths).unwrap();
        assert!(cards[1].missing && !cards[1].damaged);
        assert_eq!(cards[1].name, "thesis-2026");
    }

    #[test]
    fn no_registry_is_an_empty_list() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_projects(&paths(dir.path())).unwrap(), []);
    }

    #[test]
    fn home_puts_folders_first_and_sorts_by_date_with_the_folders_inside() {
        let tree = ProjectFolders::clean(&json!({
            "folders": [
                { "id": "a", "name": "Y2T1", "parent": null },
                { "id": "b", "name": "Notes", "parent": "a" },
                { "id": "c", "name": "Archive box", "parent": null }
            ],
            "placement": { "p1": "b" }
        }));
        let p1 = card("p1", "Signals", "2026-11-28T00:00:00.000Z");
        let p2 = card("p2", "Biasing", "2026-11-01T00:00:00.000Z");
        let p3 = card("p3", "Algebra", "2026-10-01T00:00:00.000Z");
        let all = [&p1, &p2, &p3];
        let newest = newest_in(&tree, &all, DateField::Updated);
        let top: Vec<&ProjectCard> = vec![&p2, &p3];
        let by_name = home_order(tree.children(None), top.clone(), HomeSort::Name, &newest);
        assert_eq!(
            names(&by_name),
            ["f:Archive box", "f:Y2T1", "p:Algebra", "p:Biasing"]
        );
        let by_date = home_order(tree.children(None), top, HomeSort::Updated, &newest);
        assert_eq!(
            names(&by_date),
            ["f:Y2T1", "f:Archive box", "p:Biasing", "p:Algebra"]
        );

        let mut prefs = HomePrefs::default();
        let mut list = vec![&p3, &p1, &p2];
        list_order(&mut list, &prefs);
        assert_eq!(list[0].name, "Signals");
        prefs.sort_dir = SortDir::Asc;
        list_order(&mut list, &prefs);
        assert_eq!(list[0].name, "Algebra");
        assert_eq!(Kind::of(Some("notes.MD")), Kind::Markdown);
    }

    #[test]
    fn says_how_long_ago() {
        let at = |s: u64| UNIX_EPOCH + Duration::from_secs(s);
        let base = parse_iso("2026-11-28T09:30:00.000Z").unwrap();
        let base = u64::try_from(base).unwrap();
        let iso = "2026-11-28T09:30:00.000Z";
        assert_eq!(time_ago(iso, at(base + 5)), "Just now");
        assert_eq!(time_ago(iso, at(base + 60)), "1 minute ago");
        assert_eq!(time_ago(iso, at(base + 3 * 86_400)), "3 days ago");
        assert_eq!(time_ago(iso, at(base + 400 * 86_400)), "1 year ago");
        assert_eq!(time_ago("not a date", at(base)), "");
        assert_eq!(parse_iso("1970-01-02T00:00:00Z"), Some(86_400));
    }

    /// B-324: a click on the card of a project whose `project.json` is damaged repairs and opens it.
    #[gpui_kit::test]
    fn a_damaged_project_opens_repaired(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::AppContext as _;
        let t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
        let base = t.root.parent().unwrap().to_path_buf();
        let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
        let thesis = new_project(&paths, "Thesis").unwrap();
        fs::write(project::meta_file(&thesis), "{ not json").unwrap();
        let card = load_projects(&paths).unwrap().remove(0);
        let home =
            t.cx.update(|window, cx| cx.new(|cx| crate::home::HomeView::new(paths, window, cx)));
        let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
        let _sub = t.cx.update(|_, cx| {
            let opened = opened.clone();
            cx.subscribe(&home, move |_, event: &crate::home::HomeEvent, _| {
                let crate::home::HomeEvent::Open(root) = event;
                *opened.borrow_mut() = Some(root.clone());
            })
        });
        t.cx.update(|window, cx| home.update(cx, |h, cx| h.open_project(&card, window, cx)));
        for _ in 0..400 {
            t.cx.run_until_parked();
            if opened.borrow().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let opened = opened.borrow().clone();
        assert_eq!(opened, Some(fs::canonicalize(&thesis).unwrap()));
        let meta = project::read_meta(&thesis).unwrap().unwrap();
        assert_eq!((meta.name.as_str(), meta.id), ("Thesis", card.id));
    }
}
