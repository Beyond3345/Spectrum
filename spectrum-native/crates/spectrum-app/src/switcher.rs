//! The workspace header's project switcher (2.8's `ProjectSwitcher`): Home's folders and projects in
//! Home's order, each folder a submenu opened in place, the open project ticked, and "Back to <folder>"
//! for Home at the project's folder. It opens at Home or at the project's folder (Settings › Projects ›
//! Project switcher opens at). The list is read off the UI thread when the workspace opens.

use crate::home::{Item, home_order, newest_in};
use crate::home::{Kind, ProjectCard, load_projects};
use gpui_kit::{App, Context, Window};
use spectrum_core::AppPaths;
use spectrum_core::folders::{self, DateField, HomePrefs, HomeSort, ProjectFolders};
use spectrum_core::settings::{SwitcherOpensAt, load_app_settings};
use spectrum_ui::SpectrumIcon;
use spectrum_ui::menu::{PopupMenu, PopupMenuItem, menu_icon};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What the switcher lists, read once per workspace.
#[derive(Debug, Clone)]
pub struct SwitcherData {
    projects: Vec<ProjectCard>,
    tree: ProjectFolders,
    prefs: HomePrefs,
    /// The open project's id.
    current: String,
    opens_at_folder: bool,
}

/// Runs a row's choice.
pub type OnPick = Rc<dyn Fn(SwitchTo, &mut Window, &mut App)>;

/// What a switcher row asks the shell to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchTo {
    Project(PathBuf),
    /// Home at a folder (`None`: the top).
    Folder(Option<String>),
}

impl SwitcherData {
    /// Blocking: the registry, the folder tree and Home's sorts.
    pub fn load(paths: &AppPaths, root: &Path) -> Self {
        let projects = load_projects(paths).unwrap_or_default();
        let settings = load_app_settings(&paths.settings_file()).unwrap_or_default();
        let current = projects
            .iter()
            .find(|p| p.path == root)
            .map(|p| p.id.clone())
            .unwrap_or_default();
        Self {
            projects,
            tree: ProjectFolders::clean(&settings.project_folders),
            prefs: folders::load_prefs(paths),
            current,
            opens_at_folder: settings.switcher_opens_at == SwitcherOpensAt::Folder,
        }
    }

    /// The folder the open project is in.
    pub fn home_folder(&self) -> Option<String> {
        self.tree.place_of(&self.current).map(str::to_owned)
    }

    /// The folder's name for "Back to …" (Home at the top).
    pub fn folder_name(&self) -> String {
        self.home_folder()
            .and_then(|id| self.tree.folder(&id).map(|f| f.name.clone()))
            .unwrap_or_else(|| "Home".into())
    }

    /// The folders and projects in `at`, in Home's order: never archived, missing or template copies,
    /// but always the open one.
    fn level(&self, at: Option<&str>) -> Vec<Item> {
        let shown: Vec<&ProjectCard> = self
            .projects
            .iter()
            .filter(|p| p.id == self.current || (!p.missing && !p.archived))
            .collect();
        let sort = self.prefs.home_view(at).1;
        let field = if sort == HomeSort::Created {
            DateField::Created
        } else {
            DateField::Updated
        };
        let newest = newest_in(&self.tree, &shown, field);
        let here = shown
            .into_iter()
            .filter(|p| self.tree.place_of(&p.id) == at)
            .collect();
        home_order(self.tree.children(at), here, sort, &newest)
    }
}

fn kind_icon(kind: Kind) -> SpectrumIcon {
    crate::home::kind_icon(kind)
}

/// The switcher's menu at `at`, its folders as submenus.
pub fn menu(
    data: &Rc<SwitcherData>,
    at: Option<&str>,
    on_pick: &OnPick,
    menu: PopupMenu,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let mut menu = menu
        .min_w(gpui_kit::px(240.))
        .max_h(gpui_kit::px(480.))
        .scrollable(true);
    let back = data.folder_name();
    let folder = data.home_folder();
    let pick = on_pick.clone();
    menu = menu
        .item(
            PopupMenuItem::new(format!("Back to {back}"))
                .icon(menu_icon(SpectrumIcon::Home))
                .on_click(move |_, window, cx| pick(SwitchTo::Folder(folder.clone()), window, cx)),
        )
        .separator();
    // opening at the project's folder: Home's top is one submenu away
    if at.is_some() {
        let (d, p) = (data.clone(), on_pick.clone());
        menu = menu.submenu_with_icon(
            Some(menu_icon(SpectrumIcon::Home)),
            "Home",
            window,
            cx,
            move |m, w, cx| self::menu_level(&d, None, &p, m, w, cx),
        );
        menu = menu.separator();
    }
    menu_level(data, at, on_pick, menu, window, cx)
}

fn menu_level(
    data: &Rc<SwitcherData>,
    at: Option<&str>,
    on_pick: &OnPick,
    mut menu: PopupMenu,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let items = data.level(at);
    if items.is_empty() {
        return menu.item(PopupMenuItem::new("No projects here").disabled(true));
    }
    for item in items {
        match item {
            Item::Folder(f) => {
                let (d, p, id) = (data.clone(), on_pick.clone(), f.id.clone());
                menu = menu.submenu_with_icon(
                    Some(menu_icon(SpectrumIcon::Folder)),
                    f.name.clone(),
                    window,
                    cx,
                    move |m, w, cx| menu_level(&d, Some(&id), &p, m, w, cx),
                );
            }
            Item::Project(p) => {
                let here = p.id == data.current;
                let pick = on_pick.clone();
                let root = p.path.clone();
                menu = menu.item(
                    PopupMenuItem::new(p.name.clone())
                        .icon(menu_icon(kind_icon(p.kind())))
                        .checked(here)
                        .on_click(move |_, window, cx| {
                            if !here {
                                pick(SwitchTo::Project(root.clone()), window, cx);
                            }
                        }),
                );
            }
        }
    }
    menu
}

/// Where the switcher opens.
pub fn start(data: &SwitcherData) -> Option<String> {
    if data.opens_at_folder {
        data.home_folder()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_core::folders::update_folders;

    #[test]
    fn lists_a_folder_in_homes_order_with_the_open_project() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(
            dir.path().join("d"),
            dir.path().join("l"),
            dir.path().join("S"),
        );
        let a = crate::home::new_project(&paths, "Beta").unwrap();
        let b = crate::home::new_project(&paths, "Alpha").unwrap();
        let id_a = spectrum_core::project::read_meta(&a).unwrap().unwrap().id;
        update_folders(&paths.settings_file(), |t| {
            let f = t.add("Work", None).unwrap();
            t.place_project(&id_a, Some(&f));
        })
        .unwrap();
        let data = SwitcherData::load(&paths, &a);
        assert_eq!(data.folder_name(), "Work");
        let top = data.level(None);
        assert!(matches!(&top[0], Item::Folder(f) if f.name == "Work"));
        assert!(matches!(&top[1], Item::Project(p) if p.path == b));
        assert_eq!(start(&data), None);
        let inside = data.level(data.home_folder().as_deref());
        assert_eq!(inside.len(), 1);
    }
}
