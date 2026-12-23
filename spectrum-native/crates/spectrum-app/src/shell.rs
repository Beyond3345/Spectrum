//! The window's root: Home, a project's workspace or the theme preview, with the Command Palette
//! and Quick Open over whichever is showing.

use crate::actions::{
    CheckForUpdates, CheckGrammar, CloseTab, CompileOpenDocument, CompileProject, InsertFigure,
    InsertTable, MoveFileToBin, NewFile, NewFolder, NewProject, OpenSettingsPane, OpenToolsTab,
    QuickOpen, RecompileAll, RecompileFromScratch, RefreshFiles, RenameFile, SaveCheckpoint,
    SaveFile, ShowCommandPalette, ShowEditorAndPdf, ShowEditorOnly, ShowPdfOnly, ShowProjects,
    ShowSettings, ShowSetupPage, ShowThemePreview, StopCompile, SyncWithGitHub, ToggleInsights,
    ToggleReferences, ToggleSidebar, ToggleTools, UseDarkAppearance, UseLightAppearance,
    UseSimpleColours, UseSpectrumColours, UseSystemAppearance,
};
use crate::first_run::{FirstRunEvent, FirstRunView};
use crate::home::{HomeEvent, HomeView};
use crate::settings::{SettingsEvent, SettingsView};
use crate::switcher::SwitchTo;
use crate::theme_preview::ThemePreviewView;
use crate::workspace::{WorkspaceEvent, WorkspaceView};
use gpui_kit::Hsla;
use gpui_kit::{
    Action, AnyView, App, AppContext, Context, Entity, FocusHandle, Focusable, Global, IntoElement,
    ParentElement, Render, Styled, Subscription, Task, Window, div, prelude::*,
};
use spectrum_core::{AppPaths, AppSettings};
use spectrum_i18n::shell::Key as K;
use spectrum_i18n::{Locale, Message};
use spectrum_theme::{ColourStyle, SidebarTab, SpectrumTheme, ThemeMode, ToolbarSlot, ToolsTab};
use spectrum_ui::tr;
use spectrum_ui::{
    Icon, IconName, PaletteEvent, PaletteItem, PaletteText, PaletteView, SpectrumIcon,
    shortcut_label,
};
use std::borrow::Cow;
use std::path::PathBuf;

mod appearance;
mod os;

/// Which screen a command makes sense on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    Home,
    Workspace,
    ThemePreview,
    FirstRun,
}

/// A palette row's icon colour: one of the workspace's calm pastels, or plain grey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Toolbar(ToolbarSlot),
    Tab(SidebarTab),
    /// Compile's Calm Slate.
    Compile,
    Plain,
}

impl Tint {
    pub fn colour(self, theme: &SpectrumTheme) -> Hsla {
        match self {
            Self::Toolbar(slot) => theme.toolbar(slot).fg,
            Self::Tab(tab) => theme.sidebar_tab(tab).fg,
            Self::Compile => theme.accent_muted,
            Self::Plain => theme.text_tertiary,
        }
    }
}

/// A command the palette lists: its name, group, icon, action and where it applies.
pub struct Command {
    pub label: Cow<'static, str>,
    pub section: &'static str,
    pub icon: Icon,
    pub tint: Tint,
    pub action: Box<dyn Action>,
    pub on: &'static [ScreenKind],
}

const ALL: &[ScreenKind] = &[
    ScreenKind::Home,
    ScreenKind::Workspace,
    ScreenKind::ThemePreview,
    ScreenKind::FirstRun,
];
const WORKSPACE: &[ScreenKind] = &[ScreenKind::Workspace];
const BIN_LABEL: K = if cfg!(windows) {
    K::CmdMoveToRecycleBin
} else {
    K::CmdMoveToBin
};

/// Every command, in the palette's order before anything is typed. Icons are the line set's
/// (Blueprint 10); Bin and Refresh use the kit's Lucide, which the 92 don't cover.
// one flat list, a row a command
#[allow(clippy::too_many_lines)]
pub fn commands(locale: Locale) -> Vec<Command> {
    let c = |label: K,
             section: K,
             icon: Icon,
             tint: Tint,
             action: Box<dyn Action>,
             on: &'static [ScreenKind]| Command {
        label: label.text(locale).into(),
        section: section.text(locale),
        icon,
        tint,
        action,
        on,
    };
    let appearance = |label, action: Box<dyn Action>| {
        c(
            label,
            K::SectionAppearance,
            SpectrumIcon::Appearance.into(),
            Tint::Plain,
            action,
            ALL,
        )
    };
    let files = Tint::Tab(SidebarTab::Files);
    let mut all = vec![
        c(
            K::CmdGoToFile,
            K::SectionFiles,
            SpectrumIcon::Search.into(),
            files,
            Box::new(QuickOpen),
            WORKSPACE,
        ),
        c(
            K::CmdNewFile,
            K::SectionFiles,
            SpectrumIcon::FileText.into(),
            files,
            Box::new(NewFile),
            WORKSPACE,
        ),
        c(
            K::CmdNewFolder,
            K::SectionFiles,
            SpectrumIcon::Folder.into(),
            Tint::Plain,
            Box::new(NewFolder),
            WORKSPACE,
        ),
        c(
            K::CmdDrawDiagram,
            K::SectionInsert,
            SpectrumIcon::Diagram.into(),
            Tint::Plain,
            Box::new(crate::actions::DrawDiagram),
            WORKSPACE,
        ),
        c(
            K::CmdRenameFile,
            K::SectionFiles,
            SpectrumIcon::Editor.into(),
            Tint::Plain,
            Box::new(RenameFile),
            WORKSPACE,
        ),
        c(
            BIN_LABEL,
            K::SectionFiles,
            SpectrumIcon::Trash.into(),
            Tint::Plain,
            Box::new(MoveFileToBin),
            WORKSPACE,
        ),
        c(
            K::CmdRefreshFiles,
            K::SectionFiles,
            SpectrumIcon::Refresh.into(),
            Tint::Plain,
            Box::new(RefreshFiles),
            WORKSPACE,
        ),
        c(
            K::CmdCompile,
            K::SectionProject,
            SpectrumIcon::Compile.into(),
            Tint::Compile,
            Box::new(CompileProject),
            WORKSPACE,
        ),
        c(
            K::CmdCompileOpen,
            K::SectionProject,
            SpectrumIcon::Compile.into(),
            Tint::Compile,
            Box::new(CompileOpenDocument),
            WORKSPACE,
        ),
        c(
            K::CmdStopCompile,
            K::SectionProject,
            IconName::Square.into(),
            Tint::Compile,
            Box::new(StopCompile),
            WORKSPACE,
        ),
        c(
            K::CmdRecompileFromScratch,
            K::SectionProject,
            SpectrumIcon::Refresh.into(),
            Tint::Compile,
            Box::new(RecompileFromScratch),
            WORKSPACE,
        ),
        c(
            K::CmdRecompileAll,
            K::SectionProject,
            SpectrumIcon::Refresh.into(),
            Tint::Compile,
            Box::new(RecompileAll),
            WORKSPACE,
        ),
        c(
            K::Save,
            K::SectionFiles,
            SpectrumIcon::FileText.into(),
            files,
            Box::new(SaveFile),
            WORKSPACE,
        ),
        c(
            K::CmdSaveCheckpoint,
            K::SectionProject,
            SpectrumIcon::Checkpoint.into(),
            Tint::Plain,
            Box::new(SaveCheckpoint),
            WORKSPACE,
        ),
        c(
            K::CmdCloseTab,
            K::SectionFiles,
            SpectrumIcon::FileText.into(),
            Tint::Plain,
            Box::new(CloseTab),
            WORKSPACE,
        ),
        c(
            K::CmdShowEditorOnly,
            K::SectionView,
            SpectrumIcon::LayoutEditor.into(),
            Tint::Plain,
            Box::new(ShowEditorOnly),
            WORKSPACE,
        ),
        c(
            K::CmdShowEditorAndPdf,
            K::SectionView,
            SpectrumIcon::LayoutSplit.into(),
            Tint::Plain,
            Box::new(ShowEditorAndPdf),
            WORKSPACE,
        ),
        c(
            K::CmdShowPdfOnly,
            K::SectionView,
            SpectrumIcon::LayoutPdf.into(),
            Tint::Plain,
            Box::new(ShowPdfOnly),
            WORKSPACE,
        ),
        c(
            K::CmdInsertFigure,
            K::SectionInsert,
            SpectrumIcon::Figure.into(),
            Tint::Toolbar(ToolbarSlot::Figure),
            Box::new(InsertFigure),
            WORKSPACE,
        ),
        c(
            K::CmdInsertTable,
            K::SectionInsert,
            SpectrumIcon::Table.into(),
            Tint::Toolbar(ToolbarSlot::Table),
            Box::new(InsertTable),
            WORKSPACE,
        ),
        c(
            K::CmdToggleTools,
            K::SectionView,
            SpectrumIcon::Tools.into(),
            Tint::Toolbar(ToolbarSlot::Tools),
            Box::new(ToggleTools),
            WORKSPACE,
        ),
        c(
            K::CmdToggleReferences,
            K::SectionView,
            SpectrumIcon::Cite.into(),
            Tint::Plain,
            Box::new(ToggleReferences),
            WORKSPACE,
        ),
        c(
            K::CmdCheckGrammar,
            K::SectionView,
            SpectrumIcon::Grammar.into(),
            Tint::Plain,
            Box::new(CheckGrammar),
            WORKSPACE,
        ),
        c(
            K::CmdToggleInsights,
            K::SectionView,
            SpectrumIcon::Insights.into(),
            Tint::Plain,
            Box::new(ToggleInsights),
            WORKSPACE,
        ),
        c(
            K::CmdSyncGithub,
            K::SectionProject,
            SpectrumIcon::Github.into(),
            Tint::Plain,
            Box::new(SyncWithGitHub),
            WORKSPACE,
        ),
        c(
            K::CmdToggleSidebar,
            K::SectionView,
            SpectrumIcon::Sidebar.into(),
            Tint::Plain,
            Box::new(ToggleSidebar),
            WORKSPACE,
        ),
        c(
            K::CmdShowProjects,
            K::SectionApp,
            SpectrumIcon::Home.into(),
            Tint::Plain,
            Box::new(ShowProjects),
            &[
                ScreenKind::Workspace,
                ScreenKind::ThemePreview,
                ScreenKind::FirstRun,
            ],
        ),
        c(
            K::Settings,
            K::SectionApp,
            SpectrumIcon::Settings.into(),
            Tint::Plain,
            Box::new(ShowSettings),
            &[
                ScreenKind::Home,
                ScreenKind::Workspace,
                ScreenKind::ThemePreview,
            ],
        ),
        c(
            K::CmdCheckUpdates,
            K::SectionApp,
            SpectrumIcon::Download.into(),
            Tint::Plain,
            Box::new(CheckForUpdates),
            ALL,
        ),
        c(
            K::CmdShowSetup,
            K::SectionApp,
            SpectrumIcon::Settings.into(),
            Tint::Plain,
            Box::new(ShowSetupPage),
            &[ScreenKind::Home, ScreenKind::Workspace],
        ),
        c(
            K::CmdNewProject,
            K::SectionProjects,
            SpectrumIcon::AllProjects.into(),
            Tint::Plain,
            Box::new(NewProject),
            &[ScreenKind::Home],
        ),
        appearance(K::CmdLightAppearance, Box::new(UseLightAppearance)),
        appearance(K::CmdDarkAppearance, Box::new(UseDarkAppearance)),
        appearance(K::CmdSystemAppearance, Box::new(UseSystemAppearance)),
        appearance(K::CmdSpectrumColours, Box::new(UseSpectrumColours)),
        appearance(K::CmdSimpleColours, Box::new(UseSimpleColours)),
        appearance(K::CmdThemePreview, Box::new(ShowThemePreview)),
    ];
    // CP1: one row per Settings pane and one per Tools tab, after the shell's own commands.
    all.extend(settings_panes(locale));
    all.extend(tools_tabs(locale));
    all
}

/// Every Settings pane as a palette row: "Settings: Appearance" and so on, each opening Settings on
/// that pane. Available wherever Settings can open.
fn settings_panes(locale: Locale) -> impl Iterator<Item = Command> {
    crate::settings::catalogue::Pane::ALL
        .into_iter()
        .map(move |pane| Command {
            label: Cow::Owned(K::CmdSettingsPane.fill(locale, &[("pane", &pane.name(locale))])),
            section: K::SectionSettings.text(locale),
            icon: SpectrumIcon::Settings.into(),
            tint: Tint::Plain,
            action: Box::new(OpenSettingsPane { pane }),
            on: &[
                ScreenKind::Home,
                ScreenKind::Workspace,
                ScreenKind::ThemePreview,
            ],
        })
}

/// Every Tools panel tab as a palette row: "Tools: Logs" and so on, each opening the panel on that
/// tab. Only in a project, where the panel exists.
fn tools_tabs(locale: Locale) -> impl Iterator<Item = Command> {
    ToolsTab::ALL.into_iter().map(move |tab| Command {
        label: Cow::Owned(K::CmdToolsTab.fill(
            locale,
            &[("tab", &crate::locale::tools_tab(tab).text(locale))],
        )),
        section: K::SectionTools.text(locale),
        icon: match tab {
            ToolsTab::Logs => SpectrumIcon::Logs,
            ToolsTab::Review => SpectrumIcon::Review,
            ToolsTab::Versions => SpectrumIcon::Checkpoint,
            ToolsTab::Github => SpectrumIcon::Github,
        }
        .into(),
        tint: Tint::Toolbar(ToolbarSlot::Tools),
        action: Box::new(OpenToolsTab { tab }),
        on: WORKSPACE,
    })
}

/// The commands that make sense on `screen`.
pub fn commands_for(screen: ScreenKind, locale: Locale) -> Vec<Command> {
    commands(locale)
        .into_iter()
        .filter(|c| c.on.contains(&screen))
        .collect()
}

enum Screen {
    Home(Entity<HomeView>),
    Workspace(Entity<WorkspaceView>),
    ThemePreview(Entity<ThemePreviewView>),
    FirstRun(Entity<FirstRunView>),
}

/// The app's folders, for views that read settings (the workspace's aux sweep).
pub struct Paths(pub AppPaths);

impl Global for Paths {}

enum Picked {
    Command(Vec<Box<dyn Action>>),
    /// Quick Open's files and headings, and after `>` the commands.
    Place(Vec<(PathBuf, Option<usize>)>, Vec<Box<dyn Action>>),
}

pub struct ShellView {
    paths: AppPaths,
    /// The settings follow under way or waiting (session 8b), and when the last one ran.
    following: Option<gpui_kit::Task<()>>,
    followed_at: Option<std::time::Instant>,
    /// "Use the same settings on each computer", to tell when it is turned on.
    sync_settings: bool,
    _follow: Vec<Subscription>,
    screen: Screen,
    palette: Option<(Entity<PaletteView>, Picked)>,
    screen_sub: Option<Subscription>,
    palette_sub: Option<Subscription>,
    settings: Option<(Entity<SettingsView>, Subscription)>,
    /// The Settings last closed, see [`Self::close_settings`].
    closed_settings: Option<(Entity<SettingsView>, Subscription)>,
    /// Keeps the window's size and place once it rests (session 10a).
    keep_bounds: Task<()>,
    _appearance: Subscription,
    _bounds: Subscription,
}

impl ShellView {
    pub fn new(paths: AppPaths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings =
            spectrum_core::settings::load_app_settings(&paths.settings_file()).unwrap_or_default();
        Self::with_settings(paths, &settings, window, cx)
    }

    /// Construct the shell with the same settings snapshot used for the initial theme.
    pub fn with_settings(
        paths: AppPaths,
        settings: &AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // System appearance follows the OS live
        let appearance = cx.observe_window_appearance(window, |_, _, cx| {
            let theme = cx.global::<SpectrumTheme>();
            if theme.mode == ThemeMode::System {
                SpectrumTheme::apply(theme.mode, theme.style, cx);
            }
        });
        cx.set_global(Paths(paths.clone()));
        crate::settings::apply::apply_rest(settings, cx);
        let home = cx.new(|cx| HomeView::new(paths.clone(), window, cx));
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            // the window came forward: the other computers' settings, at most every 30 s
            let recent = this
                .followed_at
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(30));
            if window.is_window_active() {
                crate::settings::apply::refresh_transparency(cx);
                // the kit reads Reduce Motion only at launch on macOS and Windows
                gpui_kit::base::apply_system_reduce_motion(cx);
                if !recent {
                    this.follow_settings(false, std::time::Duration::ZERO, window, cx);
                    if let Screen::Workspace(w) = &this.screen {
                        w.update(cx, WorkspaceView::zotero_follow);
                    }
                }
            }
        });
        let bounds = cx.observe_window_bounds(window, Self::bounds_changed);
        let mut this = Self {
            paths,
            following: None,
            followed_at: None,
            sync_settings: settings.sync_settings,
            _follow: vec![activation],
            screen: Screen::Home(home.clone()),
            palette: None,
            screen_sub: None,
            palette_sub: None,
            settings: None,
            closed_settings: None,
            keep_bounds: os::idle(),
            _appearance: appearance,
            _bounds: bounds,
        };
        this.watch_home(&home, window, cx);
        if this.signed_in_once() {
            // what an earlier quit only committed goes to GitHub now (G5)
            let registry = this.paths.registry_file();
            crate::github::hub(cx).update(cx, |hub, cx| hub.resume(registry, cx));
            this.follow_settings(false, std::time::Duration::ZERO, window, cx);
        }
        this
    }

    /// GitHub was signed in to on this computer at some time (github.json names the account), so there is
    /// something to resume or follow. A plain look at the folder: nothing asks the keystore.
    fn signed_in_once(&self) -> bool {
        self.paths.data_dir.join("github.json").exists()
    }

    /// Settings that follow the user (G17): after `pause`, the settings repository is brought up to date
    /// and the newest settings another computer shared are taken in and applied. `theirs_first`: the
    /// switch was just turned on, so the other computers' settings win.
    pub fn follow_settings(
        &mut self,
        theirs_first: bool,
        pause: std::time::Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.signed_in_once() {
            return;
        }
        self.followed_at = Some(std::time::Instant::now());
        let paths = self.paths.clone();
        self.following = Some(cx.spawn_in(window, async move |this, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let done =
                crate::runtime::spawn_tokio(crate::github::follow::follow(paths, theirs_first))
                    .await;
            match done {
                Ok(Ok(followed)) => {
                    if let Some(settings) = followed.settings {
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.use_followed(settings, window, cx);
                        });
                    }
                }
                Ok(Err(err)) => tracing::warn!(%err, "the settings didn't follow"),
                Err(err) => tracing::warn!(%err, "the settings didn't follow"),
            }
        }));
    }

    /// Another computer's settings, taken in: applied as a change made in Settings is.
    fn use_followed(
        &mut self,
        settings: spectrum_core::AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_settings = settings.sync_settings;
        crate::settings::apply::apply(&settings, cx);
        if let Some((view, _)) = &self.settings {
            let shown = settings.clone();
            view.update(cx, |v, cx| v.take_settings(shown, cx));
        }
        if let Screen::Workspace(w) = &self.screen {
            w.update(cx, |w, cx| w.use_settings(settings, window, cx));
        }
        if let Screen::Home(home) = &self.screen {
            home.update(cx, |h, cx| h.reload(window, cx));
        }
    }

    fn watch_home(&mut self, home: &Entity<HomeView>, window: &mut Window, cx: &mut Context<Self>) {
        self.screen_sub = Some(cx.subscribe_in(home, window, |this, _, event, window, cx| {
            let HomeEvent::Open(root) = event;
            this.open_project(root.clone(), window, cx);
        }));
    }

    /// Shows Home, reading the project list afresh.
    pub fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.leave_project(window, cx) {
            return;
        }
        let home = cx.new(|cx| HomeView::new(self.paths.clone(), window, cx));
        self.watch_home(&home, window, cx);
        self.screen = Screen::Home(home);
        cx.notify();
    }

    /// Home with its New project sheet open, from any other screen.
    fn new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.close_settings(window, cx);
        }
        if !matches!(self.screen, Screen::Home(_)) {
            self.show_home(window, cx);
        }
        if let Screen::Home(home) = &self.screen {
            home.update(cx, |home, cx| home.begin_blank(window, cx));
        }
    }

    /// Shows the setup page (on a fresh computer's first start, or asked for again).
    pub fn show_first_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.leave_project(window, cx) {
            return;
        }
        let page = cx.new(|cx| FirstRunView::new(self.paths.clone(), window, cx));
        self.screen_sub = Some(
            cx.subscribe_in(&page, window, |this, _, event, window, cx| {
                this.finish_first_run(cx);
                match event {
                    FirstRunEvent::Leave => this.show_home(window, cx),
                    FirstRunEvent::Templates => this.new_project(window, cx),
                    FirstRunEvent::Opened(root) => this.open_project(root.clone(), window, cx),
                }
            }),
        );
        self.screen = Screen::FirstRun(page);
        cx.notify();
    }

    /// The setup page was left: it doesn't open by itself again.
    fn finish_first_run(&self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.background_executor()
            .spawn(async move {
                if let Err(err) = spectrum_core::setup::finish_first_run(&paths) {
                    tracing::warn!(%err, "can't record that the setup page was left");
                }
            })
            .detach();
    }

    /// The setup page, if it is showing.
    pub fn first_run(&self) -> Option<Entity<FirstRunView>> {
        match &self.screen {
            Screen::FirstRun(v) => Some(v.clone()),
            _ => None,
        }
    }

    /// Opens the project in `root` in the workspace.
    pub fn open_project(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.leave_project(window, cx) {
            return;
        }
        let workspace = cx.new(|cx| WorkspaceView::new(root, window, cx));
        workspace.update(cx, WorkspaceView::zotero_follow);
        self.screen_sub = Some(cx.subscribe_in(
            &workspace,
            window,
            |this, _, event, window, cx| match event {
                WorkspaceEvent::ShowProjects => this.show_home(window, cx),
                WorkspaceEvent::Failed(notice) => {
                    spectrum_ui::show_notice(window, cx, notice, spectrum_ui::Tone::Error);
                }
                WorkspaceEvent::Switch(SwitchTo::Project(root)) => {
                    this.open_project(root.clone(), window, cx);
                }
                WorkspaceEvent::Switch(SwitchTo::Folder(folder)) => {
                    this.show_home(window, cx);
                    if let Screen::Home(home) = &this.screen {
                        let folder = folder.clone();
                        home.update(cx, |h, cx| h.open_folder(folder, cx));
                    }
                }
            },
        ));
        self.screen = Screen::Workspace(workspace);
        cx.notify();
    }

    fn kind(&self) -> ScreenKind {
        match self.screen {
            Screen::Home(_) => ScreenKind::Home,
            Screen::Workspace(_) => ScreenKind::Workspace,
            Screen::ThemePreview(_) => ScreenKind::ThemePreview,
            Screen::FirstRun(_) => ScreenKind::FirstRun,
        }
    }

    fn screen_focus(&self, cx: &App) -> Option<FocusHandle> {
        match &self.screen {
            Screen::Home(v) => Some(v.focus_handle(cx)),
            Screen::Workspace(v) => Some(v.focus_handle(cx)),
            Screen::FirstRun(v) => Some(v.focus_handle(cx)),
            Screen::ThemePreview(_) => None,
        }
    }

    /// Opens the Command Palette (also Cmd+Shift+P).
    pub fn show_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (items, actions, text) = self.commands(window, cx);
        self.open_palette(items, Picked::Command(actions), text, None, window, cx);
    }

    /// The palette's commands for the screen showing, their actions and its words.
    fn commands(
        &self,
        window: &Window,
        cx: &App,
    ) -> (Vec<PaletteItem>, Vec<Box<dyn Action>>, PaletteText) {
        let kind = self.kind();
        let contexts: &[&str] = match kind {
            ScreenKind::Home => &["Spectrum Home"],
            ScreenKind::Workspace => &["Spectrum Workspace FileTree"],
            ScreenKind::ThemePreview | ScreenKind::FirstRun => &["Spectrum"],
        };
        let mut commands = commands_for(kind, spectrum_ui::locale(cx));
        if !self.workspace().is_some_and(|w| w.read(cx).is_compiling()) {
            commands.retain(|c| !c.action.partial_eq(&StopCompile));
        }
        let theme = cx.global::<SpectrumTheme>();
        let items = commands
            .iter()
            .map(|c| PaletteItem {
                label: c.label.as_ref().into(),
                detail: c.section.into(),
                shortcut: shortcut_label(c.action.as_ref(), contexts, window).map(Into::into),
                icon: Some((c.icon, c.tint.colour(theme))),
            })
            .collect();
        let actions = commands.into_iter().map(|c| c.action).collect();
        let text = PaletteText {
            placeholder: tr(cx, K::PaletteCommandPlaceholder),
            empty: tr(cx, K::PaletteCommandEmpty),
            icon: SpectrumIcon::ChevronRight.into(),
            paths: false,
        };
        (items, actions, text)
    }

    /// Opens Quick Open over the project's files (also Cmd+P).
    pub fn quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Workspace(workspace) = &self.screen else {
            return;
        };
        let (paths, items) = workspace
            .read(cx)
            .quick_open_items(cx.global::<SpectrumTheme>(), spectrum_ui::locale(cx));
        let text = PaletteText {
            placeholder: tr(cx, K::QuickOpenPlaceholder),
            empty: tr(cx, K::QuickOpenEmpty),
            icon: SpectrumIcon::Search.into(),
            paths: true,
        };
        let (commands, actions, command_text) = self.commands(window, cx);
        self.open_palette(
            items,
            Picked::Place(paths, actions),
            text,
            Some((commands, command_text)),
            window,
            cx,
        );
    }

    fn open_palette(
        &mut self,
        items: Vec<PaletteItem>,
        picked: Picked,
        text: PaletteText,
        commands: Option<(Vec<PaletteItem>, PaletteText)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = cx.new(|cx| {
            let palette = PaletteView::new(items, text, window, cx);
            match commands {
                Some((items, text)) => palette.with_commands(items, text),
                None => palette,
            }
        });
        self.palette_sub = Some(cx.subscribe_in(&palette, window, Self::on_palette));
        self.palette = Some((palette, picked));
        cx.notify();
    }

    /// Home, if it is showing.
    pub fn home(&self) -> Option<Entity<HomeView>> {
        match &self.screen {
            Screen::Home(h) => Some(h.clone()),
            _ => None,
        }
    }

    /// The open project's workspace, if one is showing.
    pub fn workspace(&self) -> Option<Entity<WorkspaceView>> {
        match &self.screen {
            Screen::Workspace(w) => Some(w.clone()),
            _ => None,
        }
    }

    /// Opens Settings over the screen (also Cmd/Ctrl+, , the palette and the sidebars' Settings row),
    /// on `pane` when given.
    pub fn show_settings(
        &mut self,
        pane: Option<crate::settings::catalogue::Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = if let Some((view, _)) = &self.settings {
            view.clone()
        } else {
            // one that is still signing in or downloading comes back, to finish and show how far it is
            let kept = self
                .closed_settings
                .take()
                .filter(|(view, _)| view.read(cx).has_work());
            let (view, sub) = if let Some((view, sub)) = kept {
                let file = self.paths.settings_file();
                if let Ok(settings) = spectrum_core::settings::load_app_settings(&file) {
                    view.update(cx, |v, cx| v.take_settings(settings, cx));
                }
                (view, sub)
            } else {
                let view = cx.new(|cx| SettingsView::new(self.paths.clone(), window, cx));
                let sub = cx.subscribe_in(&view, window, Self::on_settings);
                (view, sub)
            };
            self.settings = Some((view.clone(), sub));
            view
        };
        let project = match &self.screen {
            Screen::Workspace(w) => Some(w.read(cx).root().to_path_buf()),
            _ => None,
        };
        view.update(cx, |v, cx| v.set_project(project, cx));
        if let Some(pane) = pane {
            view.update(cx, |v, cx| v.show(pane, window, cx));
        }
        view.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Settings, while open.
    pub fn settings(&self) -> Option<Entity<SettingsView>> {
        self.settings.as_ref().map(|(v, _)| v.clone())
    }

    fn on_settings(
        &mut self,
        _: &Entity<SettingsView>,
        event: &SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SettingsEvent::Changed(settings) => {
                let settings = (**settings).clone();
                // 2 s after the last change, this computer's settings go to the others; turned on just
                // now, theirs come first
                let turned_on = settings.sync_settings && !self.sync_settings;
                self.sync_settings = settings.sync_settings;
                self.follow_settings(turned_on, std::time::Duration::from_secs(2), window, cx);
                crate::settings::apply::apply(&settings, cx);
                match &self.screen {
                    Screen::Workspace(w) => {
                        w.update(cx, |w, cx| w.use_settings(settings, window, cx));
                    }
                    Screen::FirstRun(page) => {
                        page.update(cx, |p, cx| p.use_settings(&settings, cx));
                    }
                    Screen::Home(_) | Screen::ThemePreview(_) => {}
                }
            }
            SettingsEvent::EnginesChanged => {
                if let Screen::FirstRun(page) = &self.screen {
                    page.update(cx, FirstRunView::reload);
                }
            }
            SettingsEvent::Close => self.close_settings(window, cx),
            SettingsEvent::ShowProjects => {
                self.close_settings(window, cx);
                if !matches!(self.screen, Screen::Home(_)) {
                    self.show_home(window, cx);
                }
            }
            SettingsEvent::ShowSetupPage => {
                self.close_settings(window, cx);
                self.show_first_run(window, cx);
            }
        }
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Done, Escape and Home leave the focus in the field being typed in: its text is taken first.
        // The closed view is kept until Settings opens again, so what it is still saving (a key on
        // its way to the keychain) is heard and applied.
        self.closed_settings = self.settings.take();
        if let Some((view, _)) = &self.closed_settings {
            view.update(cx, |v, cx| v.commit_typed(window, cx));
        }
        if let Some(focus) = self.screen_focus(cx) {
            focus.focus(window, cx);
        }
        cx.notify();
    }

    /// The palette open now, for tests.
    pub fn palette(&self) -> Option<Entity<PaletteView>> {
        self.palette.as_ref().map(|(p, _)| p.clone())
    }

    fn on_palette(
        &mut self,
        _: &Entity<PaletteView>,
        event: &PaletteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, picked)) = self.palette.take() else {
            return;
        };
        self.palette_sub = None;
        cx.notify();
        let focus = self.screen_focus(cx);
        if let Some(focus) = &focus {
            focus.focus(window, cx);
        }
        let (ix, actions) = match (event, picked) {
            (PaletteEvent::Confirmed(ix), Picked::Place(places, _)) => {
                if let (Some(place), Screen::Workspace(w)) = (places.get(*ix), &self.screen) {
                    w.update(cx, |w, cx| w.go_to_place(place, window, cx));
                }
                return;
            }
            (PaletteEvent::Confirmed(ix), Picked::Command(actions))
            | (PaletteEvent::Command(ix), Picked::Place(_, actions)) => (ix, actions),
            _ => return,
        };
        if let Some(action) = actions.get(*ix) {
            let action = action.boxed_clone();
            // after the frame without the palette, so the action starts from the screen
            cx.defer_in(window, move |_, window, cx| match focus {
                Some(focus) => focus.dispatch_action(action.as_ref(), window, cx),
                None => window.dispatch_action(action, cx),
            });
        }
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen: AnyView = match &self.screen {
            Screen::Home(v) => v.clone().into(),
            Screen::Workspace(v) => v.clone().into(),
            Screen::ThemePreview(v) => v.clone().into(),
            Screen::FirstRun(v) => v.clone().into(),
        };
        let theme = cx.global::<SpectrumTheme>();
        div()
            .key_context("Spectrum")
            .on_action(cx.listener(|this, _: &ShowCommandPalette, window, cx| {
                this.show_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &QuickOpen, window, cx| this.quick_open(window, cx)))
            .on_action(cx.listener(|this, _: &ShowProjects, window, cx| this.show_home(window, cx)))
            // Home answers it itself; this is every other screen's
            .on_action(cx.listener(|this, _: &NewProject, window, cx| this.new_project(window, cx)))
            .on_action(cx.listener(|this, _: &ShowSettings, window, cx| {
                let pane = cx.try_global::<crate::settings::OpenAt>().map(|o| o.0);
                if pane.is_some() {
                    cx.remove_global::<crate::settings::OpenAt>();
                }
                this.show_settings(pane, window, cx);
            }))
            .on_action(cx.listener(|this, e: &OpenSettingsPane, window, cx| {
                this.show_settings(Some(e.pane), window, cx);
            }))
            .on_action(cx.listener(|this, e: &OpenToolsTab, window, cx| {
                if let Screen::Workspace(workspace) = &this.screen {
                    workspace.update(cx, |w, cx| w.open_tools_tab(e.tab, window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ShowSetupPage, window, cx| {
                this.show_first_run(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowThemePreview, window, cx| {
                if !this.leave_project(window, cx) {
                    return;
                }
                this.screen = Screen::ThemePreview(cx.new(|cx| ThemePreviewView::new(window, cx)));
                this.screen_sub = None;
                cx.notify();
            }))
            .on_action(|_: &UseLightAppearance, _, cx| {
                Self::set_theme(Some(ThemeMode::Light), None, cx);
            })
            .on_action(|_: &UseDarkAppearance, _, cx| {
                Self::set_theme(Some(ThemeMode::Dark), None, cx);
            })
            .on_action(|_: &UseSystemAppearance, _, cx| {
                Self::set_theme(Some(ThemeMode::System), None, cx);
            })
            .on_action(|_: &UseSpectrumColours, _, cx| {
                Self::set_theme(None, Some(ColourStyle::Spectrum), cx);
            })
            .on_action(|_: &UseSimpleColours, _, cx| {
                Self::set_theme(None, Some(ColourStyle::Simple), cx);
            })
            .relative()
            .size_full()
            // the see-through window: the canvas lets the desktop show through its edges
            .bg(theme.bg_app.opacity(
                cx.try_global::<crate::settings::apply::LookPrefs>()
                    .map_or(1.0, |l| l.canvas_alpha()),
            ))
            .child(screen)
            .children(self.settings.as_ref().map(|(s, _)| s.clone()))
            // the Update sheet (session 10e), over any screen
            .children(crate::update::sheet(theme, cx))
            .children(self.palette.as_ref().map(|(p, _)| p.clone()))
    }
}

#[cfg(test)]
mod tests;
