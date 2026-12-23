//! Projects Home (plan Blueprint 4): a sidebar with Home, All Projects, the folder tree with counts,
//! Tags, GitHub and Archived, and Templates and Typst Universe at its foot; the main panel shows the open
//! folder's folders and projects (or a list view) as tiles with PDF thumbnails or as a list, with sort,
//! search and an icon-size slider. Folders, tags and view preferences are 2.8's (spectrum-core).

// view builders: one element tree per method, kept on the view so they read like it; a menu's rows
// each clone what they act on
#![allow(
    clippy::too_many_lines,
    clippy::unused_self,
    clippy::many_single_char_names
)]

mod actions;
mod content;
mod customise;
mod gallery;
mod github;
mod keys;
mod projects;
mod select;
mod sheet_view;
mod sheets;
mod sidebar;
mod thumbs;
mod universe;

use crate::actions::{GoUpFolder, NewProject, OpenProject, ShowCommandPalette, ToggleSidebar};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window, div,
    prelude::*, px,
};
pub use projects::{
    Item, Kind, ProjectCard, home_order, load_projects, new_project, new_project_in, newest_in,
    time_ago,
};
pub(crate) use sheets::{shared, templates, templates_dir};

/// The folders that can't be a project: the drive, home, Desktop, Documents, Downloads, the data and
/// projects folders and sync apps' own folders (2.8's `resolveExistingFolder`).
pub fn refused_folders(paths: &AppPaths) -> Vec<std::path::PathBuf> {
    let mut refused = vec![paths.data_dir.clone(), paths.projects_dir.clone()];
    if let Some(home) = std::env::home_dir() {
        for name in ["Desktop", "Downloads", "Documents"] {
            refused.push(home.join(name));
        }
        refused.extend(
            spectrum_core::paths::detect_sync_roots(&home)
                .into_iter()
                .map(|r| r.path),
        );
        refused.push(home);
    }
    refused
}
use spectrum_core::folders::{self, HomePrefs, Layout, ProjectFolders};
use spectrum_core::settings::{load_app_settings, update_app_settings};
use spectrum_core::{AppPaths, CoreError, UserNotice};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::{InputEvent, InputState};
use spectrum_ui::slider::{SliderEvent, SliderState, SliderValue};
use spectrum_ui::{
    PalettePill, SpectrumIcon, TITLE_BAR_HEIGHT, TitleBar, Tone, fuzzy, shortcut_label,
    show_notice, spectrum_mark,
};
use spectrum_ui::{tr, tr_fill};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A folder as people say it: `~/Documents/Spectrum`, not the full home path.
pub(crate) fn tilde(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf))
    {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

pub enum HomeEvent {
    Open(PathBuf),
}

/// What the main panel shows: Home (at the top or in a folder) or one of the list views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Home(Option<String>),
    All,
    Archived,
    Tag(String),
    GitHub,
}

pub struct HomeView {
    focus_handle: FocusHandle,
    paths: AppPaths,
    /// Every listed project but template working copies, archived ones included.
    projects: Vec<ProjectCard>,
    tree: ProjectFolders,
    tag_colours: BTreeMap<String, String>,
    prefs: HomePrefs,
    place: Place,
    loaded: bool,
    search: Entity<InputState>,
    icon_size: Entity<SliderState>,
    sheet: Option<sheets::Sheet>,
    /// The multi-selection (P11) and the item its ⇧-clicks run from.
    selected: Vec<folders::Item>,
    anchor: Option<folders::Item>,
    /// The keyboard's cursor over the tiles, where each tile last painted, and their scroll (AX3).
    cursor: Option<usize>,
    tiles: std::rc::Rc<std::cell::RefCell<Vec<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    items_scroll: gpui_kit::ScrollHandle,
    /// The GitHub view's repositories (session 8b).
    github: github::GitHubView,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<HomeEvent> for HomeView {}

impl Focusable for HomeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl HomeView {
    pub fn new(paths: AppPaths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let placeholder = tr(cx, K::SearchProjects);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let search_sub = cx.subscribe_in(
            &search,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.clear_selection();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.open_first(window, cx),
                _ => {}
            },
        );
        let prefs = folders::load_prefs(&paths);
        let icon_size = cx.new(|_| {
            SliderState::new()
                .min(0.75)
                .max(2.)
                .step(0.25)
                .default_value({
                    #[allow(clippy::cast_possible_truncation, reason = "0.75 to 2")]
                    let size = prefs.icon_size as f32;
                    size
                })
        });
        let size_sub = cx.subscribe(&icon_size, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(SliderValue::Single(v))
            | SliderEvent::Release(SliderValue::Single(v))) = event
            else {
                return;
            };
            this.prefs.icon_size = f64::from(*v);
            if matches!(event, SliderEvent::Release(_)) {
                this.save_prefs(cx);
            }
            cx.notify();
        });
        let settings = load_app_settings(&paths.settings_file()).unwrap_or_default();
        let place = match settings.open_on {
            spectrum_core::settings::OpenOn::All => Place::All,
            spectrum_core::settings::OpenOn::Home => Place::Home(None),
        };
        let this = Self {
            focus_handle,
            tree: ProjectFolders::clean(&settings.project_folders),
            tag_colours: settings.tag_colours,
            paths,
            projects: Vec::new(),
            prefs,
            place,
            loaded: false,
            search,
            icon_size,
            sheet: None,
            selected: Vec::new(),
            anchor: None,
            cursor: None,
            tiles: std::rc::Rc::default(),
            items_scroll: gpui_kit::ScrollHandle::new(),
            github: github::GitHubView::default(),
            subscriptions: vec![search_sub, size_sub],
        };
        this.reload(window, cx);
        this
    }

    /// Reads the project list afresh, then the thumbnails.
    pub(crate) fn reload(&self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn({
                    let paths = paths.clone();
                    // the folders and tag colours too: another computer's may have just arrived
                    async move {
                        let settings = load_app_settings(&paths.settings_file());
                        (load_projects(&paths), settings)
                    }
                })
                .await;
            let (loaded, settings) = loaded;
            let Ok(projects) = this.update_in(cx, |this, window, cx| {
                this.loaded = true;
                if let Ok(settings) = settings {
                    this.tree = ProjectFolders::clean(&settings.project_folders);
                    this.tag_colours = settings.tag_colours;
                }
                cx.notify();
                match loaded {
                    Ok(projects) => {
                        this.projects.clone_from(&projects);
                        projects
                    }
                    Err(notice) => {
                        show_notice(window, cx, &notice, Tone::Error);
                        Vec::new()
                    }
                }
            }) else {
                return;
            };
            let shown = cx.update(|_, cx| thumbs::shown(cx)).unwrap_or_default();
            let thumbs = cx
                .background_executor()
                .spawn(thumbs::load_thumbnails(paths, projects, shown))
                .await;
            let _ = this.update(cx, |_, cx| {
                thumbs::show(thumbs, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Where Home is (for tests and the switcher's "Back to …").
    pub fn place(&self) -> &Place {
        &self.place
    }

    pub fn go(&mut self, place: Place, cx: &mut Context<Self>) {
        if place == Place::GitHub {
            self.load_github(cx);
        }
        self.place = place;
        self.clear_selection();
        self.cursor = None;
        cx.notify();
    }

    /// Opens Home at a folder (`None`: the top).
    pub fn open_folder(&mut self, folder: Option<String>, cx: &mut Context<Self>) {
        self.go(Place::Home(folder), cx);
    }

    /// Opens a sheet over Home, for tests (Customise Folder, the gallery).
    pub fn show_customise(&mut self, folder: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_customise(folder.to_owned(), window, cx);
    }

    pub fn show_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_gallery(window, cx);
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_owned()
    }

    /// The projects a search matches, in every folder (2.8 searches across Home).
    fn found(&self, query: &str, archived: bool) -> Vec<&ProjectCard> {
        let pool: Vec<&ProjectCard> = self
            .projects
            .iter()
            .filter(|p| p.archived == archived)
            .collect();
        let names: Vec<&str> = pool.iter().map(|p| p.name.as_str()).collect();
        fuzzy::rank(query, &names, false)
            .into_iter()
            .map(|m| pool[m.index])
            .collect()
    }

    fn open_project(&mut self, project: &ProjectCard, window: &mut Window, cx: &mut Context<Self>) {
        if project.damaged {
            let (file, root) = (self.paths.registry_file(), project.path.clone());
            self.background(
                window,
                cx,
                move || spectrum_core::project::open_folder(&file, &root),
                |_, (root, _), _, cx| cx.emit(HomeEvent::Open(root)),
            );
        } else if project.missing {
            let notice = UserNotice::new(
                tr_fill(cx, K::CantOpenProject, &[("name", &project.name)]),
                tr_fill(cx, K::FolderNotAt, &[("path", &tilde(&project.path))]),
            )
            .with_action(tr(cx, K::ChooseLocate));
            show_notice(window, cx, &notice, Tone::Error);
        } else {
            cx.emit(HomeEvent::Open(project.path.clone()));
        }
    }

    fn open_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let first = if query.is_empty() {
            None
        } else {
            self.found(&query, self.place == Place::Archived)
                .first()
                .map(|p| (*p).clone())
        };
        if let Some(first) = first {
            self.open_project(&first, window, cx);
        }
    }

    fn on_open(&mut self, _: &OpenProject, window: &mut Window, cx: &mut Context<Self>) {
        self.open_existing(window, cx);
    }

    #[cfg(test)]
    pub(crate) fn has_sheet(&self) -> bool {
        self.sheet.is_some()
    }

    fn on_new(&mut self, _: &NewProject, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_blank(window, cx);
    }

    fn on_go_up(&mut self, _: &GoUpFolder, _: &mut Window, cx: &mut Context<Self>) {
        if let Place::Home(Some(id)) = &self.place {
            let parent = self.tree.folder(id).and_then(|f| f.parent.clone());
            self.open_folder(parent, cx);
        }
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
        self.save_prefs(cx);
        cx.notify();
    }

    /// The open folder's layout and sort, or the list views' layout.
    fn layout(&self) -> Layout {
        match &self.place {
            Place::Home(at) => self.prefs.home_view(at.as_deref()).0,
            _ => self.prefs.layout,
        }
    }

    pub(crate) fn save_prefs(&self, cx: &mut Context<Self>) {
        let (paths, prefs) = (self.paths.clone(), self.prefs.clone());
        crate::saving::save_or_say(cx, move || {
            folders::save_prefs(&paths, &prefs).map_err(|e| e.notice())
        });
    }

    /// Changes the folder tree here and in the settings file. The change is made to the file's own
    /// tree, not written over it, so folders that arrived from another computer or window stay.
    pub(crate) fn change_tree(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl Fn(&mut ProjectFolders) + Send + 'static,
    ) {
        f(&mut self.tree);
        let file = self.paths.settings_file();
        cx.notify();
        self.background(
            window,
            cx,
            move || folders::update_folders(&file, f),
            |this, saved, _, cx| {
                this.tree = saved;
                cx.notify();
            },
        );
    }

    /// Changes the tag colours here and in the settings file, as [`Self::change_tree`] does.
    pub(crate) fn change_tag_colours(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl Fn(&mut BTreeMap<String, String>) + Send + 'static,
    ) {
        f(&mut self.tag_colours);
        let file = self.paths.settings_file();
        cx.notify();
        self.background(
            window,
            cx,
            move || update_app_settings(&file, |s| f(&mut s.tag_colours)),
            |this, saved, _, cx| {
                this.tag_colours = saved.tag_colours;
                cx.notify();
            },
        );
    }

    /// Runs blocking `job` off the UI thread, then `done` with its result; an error shows as a notice.
    pub(crate) fn background<T: Send + 'static>(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<T, CoreError> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_executor().spawn(async move { job() }).await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(value) => done(this, value, window, cx),
                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
            });
        })
        .detach();
    }

    /// The title bar (Blueprint 4): the Spectrum mark, "Spectrum / Projects / Home / …" (each part
    /// opens its folder), the palette pill and + New.
    fn title_bar(
        &self,
        theme: &SpectrumTheme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> TitleBar {
        let mut crumbs: Vec<(SharedString, Option<Place>)> =
            vec![(tr(cx, K::CrumbProjects).into(), None)];
        match &self.place {
            Place::Home(at) => {
                crumbs.push((tr(cx, K::PlaceHome).into(), Some(Place::Home(None))));
                for f in self.tree.path(at.as_deref()) {
                    crumbs.push((f.name.clone().into(), Some(Place::Home(Some(f.id.clone())))));
                }
            }
            Place::All => crumbs.push((tr(cx, K::PlaceAll).into(), None)),
            Place::Archived => crumbs.push((tr(cx, K::PlaceArchived).into(), None)),
            Place::Tag(tag) => crumbs.push((tag.clone().into(), None)),
            Place::GitHub => crumbs.push(("GitHub".into(), None)),
        }
        let last = crumbs.len() - 1;
        let trail = crumbs.into_iter().enumerate().map(|(ix, (label, to))| {
            let hover = theme.text;
            // a deep trail shortens each crumb with an ellipsis rather than pushing the pill off
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().flex_none().text_color(theme.text_tertiary).child("/"))
                .child(
                    div()
                        .id(("crumb", ix))
                        .min_w_0()
                        .truncate()
                        .when(ix == last, |d| d.text_color(theme.text_secondary))
                        .when(ix != last, |d| d.text_color(theme.text_tertiary))
                        .when_some(to.filter(|_| ix != last), |d, to| {
                            d.occlude()
                                .cursor_pointer()
                                .hover(move |s| s.text_color(hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.go(to.clone(), cx);
                                }))
                        })
                        .child(label),
                )
        });
        TitleBar::new()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(theme.bg_app)
            .border_color(theme.border)
            .child(
                crate::window_state::title_row(window)
                    .child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .child(spectrum_mark(theme, 19.))
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text)
                                    .child("Spectrum"),
                            )
                            .children(trail),
                    )
                    .child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .pl(px(8.))
                            .pr(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            // Home's palette holds commands only; Quick Open's files belong to a project
                            .child(
                                PalettePill::new("palette-pill", tr(cx, K::SearchCommandsPill))
                                    .keys(shortcut_label(
                                        &ShowCommandPalette,
                                        &["Spectrum Home"],
                                        window,
                                    ))
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(Box::new(ShowCommandPalette), cx);
                                    }),
                            )
                            .child(self.new_button(theme, cx)),
                    ),
            )
    }
}

impl Render for HomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let title = self.title_bar(&theme, window, cx);
        let main = self.content(&theme, window, cx);
        let sheet = self.render_sheet(&theme, window, cx);
        div()
            .id("home")
            .track_focus(&self.focus_handle)
            .key_context("Home")
            .on_action(cx.listener(Self::on_new))
            .on_action(cx.listener(Self::on_open))
            .on_action(cx.listener(Self::on_go_up))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_key_down(cx.listener(Self::selection_key))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg_app)
            .text_color(theme.text)
            .child(title)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(!self.prefs.sidebar_collapsed, |d| {
                        d.child(self.sidebar(&theme, cx))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .py(px(8.))
                            .pr(px(8.))
                            .when(self.prefs.sidebar_collapsed, |d| d.pl(px(8.)))
                            .child(main),
                    ),
            )
            .children(sheet)
    }
}

/// `SpectrumIcon` for a project's kind.
pub(crate) fn kind_icon(kind: Kind) -> SpectrumIcon {
    match kind {
        Kind::Latex => SpectrumIcon::EngineLatex,
        Kind::Typst => SpectrumIcon::EngineTypst,
        Kind::Markdown => SpectrumIcon::EngineMarkdown,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;
    use spectrum_theme::{ColourStyle, ThemeMode};

    /// settings-01: folders made on another computer arrive while Home shows.
    #[gpui_kit::test]
    fn a_folder_change_keeps_folders_that_just_arrived(cx: &mut gpui_kit::TestAppContext) {
        cx.executor().allow_parking();
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().to_path_buf();
        let paths = AppPaths::new(data.clone(), data.join("logs"), data.join("Spectrum"));
        let file = paths.settings_file();
        cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
        let mut home = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| HomeView::new(paths, window, cx));
            home = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        });
        let home = home.unwrap();
        let cx = gpui_kit::VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.run_until_parked();
        // as `use_followed` does once the settings repository's are taken in
        folders::update_folders(&file, |t| drop(t.add("From A", None))).unwrap();
        cx.update(|window, cx| home.update(cx, |h, cx| h.reload(window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| {
            home.update(cx, |h, cx| {
                h.change_tree(window, cx, |t| drop(t.add("From B", None)));
            });
        });
        cx.run_until_parked();
        let tree = folders::load_folders(&file).unwrap();
        let names: Vec<&str> = tree
            .children(None)
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(names, ["From A", "From B"]);
    }
}
