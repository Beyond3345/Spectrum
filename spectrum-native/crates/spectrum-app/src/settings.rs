//! The Settings window (Blueprint 3): a rail of 18 panes in five colour bands with a search box over
//! it, and the chosen pane's flat labelled rows. It opens over whatever is showing (the workspace
//! keeps its state underneath) from the sidebars' Settings row, the palette and Cmd/Ctrl+, .
//!
//! Every change is written at once through `spectrum_core::settings::update_app_settings` (atomic,
//! unknown fields kept) and handed to the shell (`SettingsEvent::Changed`), which applies it live.

pub(crate) mod agents;
pub mod apply;
pub mod catalogue;
mod engines;
mod languages;
mod lists;
pub(crate) mod mcp;
pub(crate) mod mcp_check;
mod mcp_setup;
mod opening;
mod people;
mod providers;
pub(crate) mod providers_view;
mod rows;
mod shortcuts;
mod skills;
mod system;
#[cfg(test)]
mod tests;

use catalogue::{Band, Field, Kind, Pane, Section};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, ParentElement, Render, ScrollHandle, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
pub(crate) use lists::tag_colour;
use spectrum_core::settings::{AppSettings, update_app_settings};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_i18n::settings::Key as S;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::{Input, InputEvent, InputState, TextareaState};
use spectrum_ui::{
    IconButton, SpectrumIcon, TITLE_BAR_HEIGHT, TitleBar, Tone, icon, show_notice, tr,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

gpui_kit::actions!(settings, [CloseSettings]);

/// The pane the next `ShowSettings` opens on (the setup page's cards ask for one).
pub struct OpenAt(pub Pane);

impl gpui_kit::Global for OpenAt {}

/// What Settings tells the shell.
#[derive(Debug, Clone)]
pub enum SettingsEvent {
    /// The settings as now saved: apply them.
    Changed(Box<AppSettings>),
    Close,
    ShowProjects,
    ShowSetupPage,
}

/// What a text field does with its text when Return is pressed or it loses focus.
type Commit = Rc<dyn Fn(&mut SettingsView, String, &mut Window, &mut Context<SettingsView>)>;

/// Whether a field belongs to a form with its own Save (a skill's file, a new skill, a snippet, a
/// persona). What is typed there isn't in the settings yet, so it stays when the other fields are
/// made afresh, until its form is saved or left.
fn is_form(id: &str) -> bool {
    ["skill-", "snippet-", "persona-"]
        .iter()
        .any(|form| id.starts_with(form))
}

/// Changes made in Settings that aren't in `settings.json` yet, in the order they were made.
type Unwritten = Arc<Mutex<Vec<Box<dyn Fn(&mut AppSettings) + Send + Sync>>>>;

/// Writes the changes not yet in the file. They are taken under the file's lock, so writes started
/// together still land in order, and one that finds nothing left writes nothing.
fn write_changes(
    file: &std::path::Path,
    unwritten: &Unwritten,
) -> Result<(), spectrum_core::CoreError> {
    update_app_settings(file, |settings| {
        let changes =
            std::mem::take(&mut *unwritten.lock().unwrap_or_else(PoisonError::into_inner));
        for change in changes {
            change(settings);
        }
    })
    .map(drop)
}

pub struct SettingsView {
    pub(crate) paths: AppPaths,
    pub(crate) settings: AppSettings,
    /// The open project, whose own skill choices the Skills pane can change.
    project: Option<std::path::PathBuf>,
    pane: Pane,
    search: Entity<InputState>,
    found: Option<Vec<(Pane, Vec<usize>)>>,
    inputs: HashMap<SharedString, Entity<InputState>>,
    areas: HashMap<SharedString, Entity<TextareaState>>,
    /// Each field's commit by its id, for [`Self::commit_typed`].
    commits: HashMap<SharedString, Commit>,
    /// The panes' own state: what was looked up, what is being edited.
    pub(crate) state: system::PaneState,
    unwritten: Unwritten,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    subscriptions: Vec<Subscription>,
    /// The UI language the fields were made in.
    locale: spectrum_i18n::Locale,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SettingsView {
    pub fn new(paths: AppPaths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings =
            spectrum_core::settings::load_app_settings(&paths.settings_file()).unwrap_or_default();
        let placeholder = tr(cx, S::SearchPanes);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscriptions = vec![cx.subscribe_in(
            &search,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let query = input.read(cx).value().to_string();
                    this.set_query(&query, window, cx);
                }
            },
        )];
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut this = Self {
            paths,
            settings,
            project: None,
            pane: Pane::Appearance,
            search,
            found: None,
            inputs: HashMap::new(),
            areas: HashMap::new(),
            commits: HashMap::new(),
            state: system::PaneState::default(),
            unwritten: Unwritten::default(),
            focus_handle,
            scroll: ScrollHandle::new(),
            subscriptions,
            locale: spectrum_ui::locale(cx),
        };
        this.load(Pane::Appearance, window, cx);
        this
    }

    pub fn pane(&self) -> Pane {
        self.pane
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// Shows `pane`, looking up what it shows (tools, downloads, accounts) in the background.
    pub fn show(&mut self, pane: Pane, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane != pane {
            self.commit_typed(window, cx);
            self.stop_recording(cx);
            self.pane = pane;
            self.refresh_fields();
            self.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
            self.load(pane, window, cx);
        }
        cx.notify();
    }

    /// Types `query` into the search box (tests) and shows what it finds.
    pub fn search_for(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |s, cx| s.set_value(query.to_owned(), window, cx));
        self.set_query(query, window, cx);
    }

    fn set_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_recording(cx);
        if query.trim().is_empty() {
            self.found = None;
        } else {
            let found = catalogue::search(query, spectrum_ui::locale(cx));
            if let Some((first, _)) = found.first()
                && !found.iter().any(|(p, _)| *p == self.pane)
            {
                self.show(*first, window, cx);
            }
            self.found = Some(found);
        }
        cx.notify();
    }

    /// The panes the search found, with the rows that matched; `None` with no search.
    pub fn found(&self) -> Option<&[(Pane, Vec<usize>)]> {
        self.found.as_deref()
    }

    /// Changes the settings: here at once, then in `settings.json` (in order, one write after another),
    /// and tells the shell so it applies them. The write goes on when Settings is closed meanwhile.
    pub fn change(
        &mut self,
        f: impl Fn(&mut AppSettings) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        f(&mut self.settings);
        self.unwritten
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Box::new(f));
        let (file, unwritten) = (self.paths.settings_file(), self.unwritten.clone());
        cx.spawn(async move |_, cx| {
            let saved = cx
                .background_spawn(async move { write_changes(&file, &unwritten) })
                .await;
            if let Err(err) = saved {
                tracing::warn!(%err, "can't save the settings");
                cx.update(|cx| {
                    if let Some(window) = cx.active_window() {
                        let _ = window.update(cx, |_, window, cx| {
                            show_notice(window, cx, &err.notice(), Tone::Error);
                        });
                    }
                });
            }
        })
        .detach();
        cx.emit(SettingsEvent::Changed(Box::new(self.settings.clone())));
        cx.notify();
    }

    /// Hands the text of the field being typed in to its commit, as leaving the field does. Done,
    /// Escape, Home and quitting don't take the focus out of it first.
    pub(crate) fn commit_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inputs = self.inputs.iter().map(|(id, i)| {
            let i = i.read(cx);
            (id, i.focus_handle(cx), i.value().to_string())
        });
        let areas = self.areas.iter().map(|(id, a)| {
            let a = a.read(cx);
            (id, a.focus_handle(cx), a.value().to_string())
        });
        let typed = inputs
            .chain(areas)
            .find(|(_, focus, _)| focus.is_focused(window))
            .and_then(|(id, _, text)| Some((self.commits.get(id)?.clone(), text)));
        if let Some((commit, text)) = typed {
            commit(self, text, window, cx);
        }
    }

    /// Quitting: the field being typed in is committed and every change written, on this thread.
    pub(crate) fn flush_now(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), spectrum_core::CoreError> {
        self.commit_typed(window, cx);
        write_changes(&self.paths.settings_file(), &self.unwritten)
    }

    /// Whether something the user started here is still going: a sign-in to GitHub, an engine's download.
    pub(crate) fn has_work(&self) -> bool {
        self.state.device_cancel.is_some() || self.state.downloading.is_some()
    }

    /// Another computer's settings were taken in (the settings repository): shown here at once. They
    /// are saved already, so nothing is written or told to the shell.
    pub fn take_settings(&mut self, settings: AppSettings, cx: &mut Context<Self>) {
        self.settings = settings;
        self.refresh_fields();
        cx.notify();
    }

    /// Another pane is shown, or the settings were replaced as a whole (restore defaults, another
    /// computer's): the fields read them afresh. A form's fields stay ([`is_form`]).
    pub(crate) fn refresh_fields(&mut self) {
        self.inputs.retain(|id, _| is_form(id));
        self.areas.retain(|id, _| is_form(id));
    }

    /// Done, Escape and Home: asks first when a skill's file has text that isn't saved.
    fn leave(&mut self, event: SettingsEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.leaving_skill_file(window, cx, move |_, _, cx| cx.emit(event.clone()));
    }

    /// A text field for `id`, made once with `value`; Return or leaving it hands its text to `commit`.
    #[allow(clippy::too_many_arguments)] // the field's id, text, look and what it does
    pub(crate) fn input(
        &mut self,
        id: impl Into<SharedString>,
        value: &str,
        placeholder: &str,
        masked: bool,
        commit: Commit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let id = id.into();
        if let Some(input) = self.inputs.get(&id) {
            return input.clone();
        }
        let placeholder = placeholder.to_owned();
        let value = value.to_owned();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .masked(masked)
                .default_value(value)
        });
        self.commits.insert(id.clone(), commit.clone());
        let subscription =
            cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let text = input.read(cx).value().to_string();
                    commit(this, text, window, cx);
                }
            });
        self.subscriptions.push(subscription);
        self.inputs.insert(id, input.clone());
        input
    }

    /// A several-line field for `id`, made once with `value`; leaving it hands its text to `commit`.
    pub(crate) fn textarea(
        &mut self,
        id: impl Into<SharedString>,
        value: &str,
        placeholder: &str,
        commit: Commit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        let id = id.into();
        if let Some(area) = self.areas.get(&id) {
            return area.clone();
        }
        let (placeholder, value) = (placeholder.to_owned(), value.to_owned());
        let area = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 12)
                .placeholder(placeholder)
                .default_value(value)
        });
        self.commits.insert(id.clone(), commit.clone());
        let subscription = cx.subscribe_in(&area, window, move |this, area, event, window, cx| {
            if matches!(event, InputEvent::Blur) {
                let text = area.read(cx).value().to_string();
                commit(this, text, window, cx);
            }
        });
        self.subscriptions.push(subscription);
        self.areas.insert(id, area.clone());
        area
    }

    /// The text in a field made by [`Self::input`] or [`Self::textarea`] (a form's Save reads them).
    pub(crate) fn typed(&self, id: &str, cx: &App) -> String {
        self.inputs
            .get(id)
            .map(|i| i.read(cx).value().to_string())
            .or_else(|| self.areas.get(id).map(|a| a.read(cx).value().to_string()))
            .unwrap_or_default()
    }

    /// Forgets the fields whose id starts with `prefix`, so they are made afresh.
    pub(crate) fn forget_fields(&mut self, prefix: &str) {
        self.inputs.retain(|id, _| !id.starts_with(prefix));
        self.areas.retain(|id, _| !id.starts_with(prefix));
    }

    /// Looks up what a pane shows that isn't in the settings.
    fn load(&mut self, pane: Pane, window: &mut Window, cx: &mut Context<Self>) {
        match pane {
            Pane::System => {
                self.load_proxy(cx);
                self.check_tools(false, cx);
            }
            Pane::Engines => self.load_engines(cx),
            Pane::Language => {
                self.load_dictionary(cx);
                self.load_languages(cx);
            }
            Pane::GitHub => self.load_github(cx),
            Pane::Projects => self.load_computer(cx),
            Pane::Zotero => self.load_zotero(cx),
            Pane::Agents => {
                self.load_mcp(cx);
                self.load_agents(cx);
            }
            Pane::Skills => self.load_skills(cx),
            _ => {}
        }
        let _ = window;
    }

    /// Tells the person something went wrong (or right).
    pub(crate) fn say(window: &mut Window, cx: &mut App, notice: &UserNotice, tone: Tone) {
        show_notice(window, cx, notice, tone);
    }

    #[allow(clippy::too_many_lines)] // the bands and their panes, as drawn
    fn rail(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = self.pane;
        let found = self.found.clone();
        let locale = spectrum_ui::locale(cx);
        let mut list = div()
            .id("settings-rail-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.));
        for band in Band::ALL {
            let panes: Vec<(Pane, Option<String>)> = Pane::ALL
                .into_iter()
                .filter(|p| p.band() == band)
                .filter_map(|p| match &found {
                    None => Some((p, None)),
                    Some(found) => found.iter().find(|(f, _)| *f == p).map(|(_, rows)| {
                        let label = rows.first().map(|ix| {
                            catalogue::fields(p, locale)
                                .get(*ix)
                                .map(|f| f.label.to_owned())
                                .unwrap_or_default()
                        });
                        (p, label)
                    }),
                })
                .collect();
            if panes.is_empty() {
                continue;
            }
            let calm = theme.toolbar(band.slot());
            list = list.child(
                div()
                    .pt(px(8.))
                    .pb(px(2.))
                    .pl(px(8.))
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(calm.text)
                    .child(band.name(locale).to_uppercase()),
            );
            for (pane, matched) in panes {
                let on = pane == selected;
                let hover = theme.bg_hover;
                list = list.child(
                    div()
                        .id(SharedString::from(format!("settings-pane-{pane:?}")))
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.5))
                        .text_color(if on { theme.text } else { theme.text_secondary })
                        .when(on, |d| d.bg(calm.active))
                        .when(!on, |d| d.hover(move |s| s.bg(hover)))
                        .cursor_pointer()
                        .child(icon(pane.icon(), 14., calm.fg))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(pane.name(locale))
                                .when_some(matched, |d, label| {
                                    d.child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(theme.text_tertiary)
                                            .line_clamp(2)
                                            .child(label),
                                    )
                                }),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.show(pane, window, cx);
                        })),
                );
            }
        }
        if found.as_ref().is_some_and(Vec::is_empty) {
            list = list.child(
                div()
                    .p(px(8.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .child(tr(cx, S::NoMatch)),
            );
        }
        div()
            .flex_none()
            .w(px(225.))
            .h_full()
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .bg(theme.bg_app)
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .h(px(28.))
                    .rounded(px(8.))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .child(icon(SpectrumIcon::Search, 13., theme.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .child(Input::new(&self.search).appearance(false)),
                    ),
            )
            .child(list)
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let pane = self.pane;
        let calm = theme.toolbar(pane.band().slot());
        let locale = spectrum_ui::locale(cx);
        let matched: Vec<usize> = self
            .found
            .as_ref()
            .and_then(|f| f.iter().find(|(p, _)| *p == pane))
            .map(|(_, rows)| rows.clone())
            .unwrap_or_default();
        let mut body = div().flex().flex_col();
        for (ix, field) in catalogue::fields(pane, locale).into_iter().enumerate() {
            let found = matched.contains(&ix);
            body = body.child(self.row(&field, ix, found, &theme, window, cx));
        }
        div()
            .id("settings-content")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(22.))
            .py(px(18.))
            .child(
                div()
                    .max_w(px(760.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .mb(px(10.))
                            .child(icon(pane.icon(), 15., calm.fg))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text)
                                    .child(pane.name(locale)),
                            ),
                    )
                    .child(body),
            )
            .into_any_element()
    }

    fn row(
        &mut self,
        field: &Field,
        ix: usize,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Kind::Section(section) = field.kind {
            return self.section(section, field, found, theme, window, cx);
        }
        rows::field_row(self, field, ix, found, theme, window, cx)
    }

    fn section(
        &mut self,
        section: Section,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match section {
            Section::Shortcuts => self.shortcuts_section(false, theme, cx),
            Section::ToolKeys => self.shortcuts_section(true, theme, cx),
            Section::Proxy => self.proxy_section(field, found, theme, window, cx),
            Section::Tools => self.tools_section(field, found, theme, cx),
            Section::Folders => self.folders_section(theme, cx),
            Section::ProjectsFolder => {
                self.projects_folder_section(field, found, theme, window, cx)
            }
            Section::About => self.about_section(field, found, theme, cx),
            Section::OpeningFiles => self.opening_section(field, found, theme, cx),
            Section::EditorColours => self.colours_section(field, found, theme, window, cx),
            Section::Typst => self.typst_section(field, found, theme, cx),
            Section::Pandoc => self.pandoc_section(field, found, theme, cx),
            Section::Biber => self.biber_section(field, found, theme, cx),
            Section::Languages => self.languages_section(field, found, theme, window, cx),
            Section::LanguageTool => self.languagetool_section(field, found, theme, cx),
            Section::Dictionary => self.dictionary_section(field, found, theme, window, cx),
            Section::Snippets => self.snippets_section(theme, window, cx),
            Section::ClearCheckpoints => self.checkpoints_section(field, found, theme, cx),
            Section::GitHub => self.github_section(field, found, theme, window, cx),
            Section::ComputerName => self.computer_section(field, found, theme, window, cx),
            Section::Providers => self.providers_section(theme, window, cx),
            Section::Models => self.models_section(theme, window, cx),
            Section::Prices => self.prices_section(field, found, theme, window, cx),
            Section::Mcp => self.mcp_section(field, found, theme, window, cx),
            Section::Personas => self.personas_section(theme, window, cx),
            Section::PinnedSources => self.pinned_section(field, found, theme, cx),
            Section::Zotero => self.zotero_section(field, found, theme, cx),
            Section::Skills => self.skills_section(theme, window, cx),
            Section::LocalAgents => self.local_agents_section(field, found, theme, window, cx),
            Section::NotYet => rows::not_yet(field, found, theme, cx),
        }
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        // the language changed while Settings is open: the search field's hint follows it
        let placeholder = tr(cx, S::SearchPanes);
        if self.search.read(cx).presentation().placeholder() != placeholder {
            self.search
                .update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
        }
        // and the fields made in the old language are made afresh
        let locale = spectrum_ui::locale(cx);
        if self.locale != locale {
            self.locale = locale;
            self.refresh_fields();
            self.state.models_filter = None;
            self.state.skills.search = None;
            self.state.languages.search = None;
        }
        let rail = self.rail(&theme, cx);
        let content = self.content(window, cx);
        let title = TitleBar::new()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(theme.bg_app)
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text)
                    .child(
                        IconButton::plain("settings-home", SpectrumIcon::Home, &theme)
                            .tooltip(tr(cx, spectrum_i18n::shell::Key::TipProjects))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.leave(SettingsEvent::ShowProjects, window, cx);
                            })),
                    )
                    .child(icon(SpectrumIcon::Settings, 14., theme.text_tertiary))
                    .child(tr(cx, S::Title)),
            )
            .child(div().pr(px(10.)).child(
                spectrum_ui::PillButton::secondary("settings-done", tr(cx, S::Done)).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.leave(SettingsEvent::Close, window, cx);
                    }),
                ),
            ));
        div()
            .id("settings")
            .track_focus(&self.focus_handle)
            .key_context("Settings")
            .on_action(cx.listener(|this, _: &CloseSettings, window, cx| {
                this.leave(SettingsEvent::Close, window, cx);
            }))
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .bg(theme.bg_panel)
            .occlude()
            .child(title)
            .child(div().flex_1().min_h_0().flex().child(rail).child(content))
            .children(self.state.licences.then(|| self.licences_sheet(&theme, cx)))
    }
}
