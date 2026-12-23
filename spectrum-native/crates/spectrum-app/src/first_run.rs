//! The setup page (Blueprint 11, 2.8's `FirstRunPage`): fills the window the first time Spectrum starts on
//! a computer, never for someone updating from 2.8 (`spectrum_core::setup`). Three equal engine cards with
//! their live status, two equal optional AI cards and a first project. Skip, Continue or a first project
//! leave it for good; quitting leaves it due.

mod status;

use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, IntoElement,
    ParentElement, PathPromptOptions, Render, SharedString, Styled, Window, div, img, prelude::*,
    px,
};
use spectrum_core::{AppPaths, project};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme, ToolbarSlot};
use spectrum_ui::{Icon, SpectrumIcon, TITLE_BAR_HEIGHT, TitleBar, Tone, icon, panel, show_notice};
use spectrum_ui::{tr, tr_fill};
use std::path::PathBuf;

pub use status::{EngineStatus, tex_name};

pub enum FirstRunEvent {
    /// Skip or Continue.
    Leave,
    /// Templates…: Home's New project (the template gallery is session 1d's).
    Templates,
    /// A folder taken as a project from Open a folder….
    Opened(PathBuf),
}

pub struct FirstRunView {
    focus_handle: FocusHandle,
    paths: AppPaths,
    /// `None` while the engines are looked for.
    status: Option<EngineStatus>,
}

impl EventEmitter<FirstRunEvent> for FirstRunView {}

impl Focusable for FirstRunView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// The app icon, served by spectrum-ui's assets.
const APP_ICON: &str = "icons/app/128x128@2x.png";

impl FirstRunView {
    pub fn new(paths: AppPaths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut this = Self {
            focus_handle,
            paths,
            status: None,
        };
        this.reload(cx);
        this
    }

    /// Looks the engines and the model up (again): Settings, opened from a card, may have changed them.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let detect = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async move { status::detect(&detect) })
                .await;
            let _ = this.update(cx, |this, cx| this.set_status(status, cx));
        })
        .detach();
    }

    /// The settings changed: whether a model is set.
    pub fn use_settings(
        &mut self,
        settings: &spectrum_core::settings::AppSettings,
        cx: &mut Context<Self>,
    ) {
        if let Some(status) = &mut self.status {
            status.model = status::has_model(settings);
            cx.notify();
        }
    }

    /// What the cards say; `None` while the engines are looked for.
    pub fn status(&self) -> Option<&EngineStatus> {
        self.status.as_ref()
    }

    /// What the cards say (snapshot tests set it; the page looks it up itself).
    pub fn set_status(&mut self, status: EngineStatus, cx: &mut Context<Self>) {
        self.status = Some(status);
        cx.notify();
    }

    fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr(cx, K::Open).into()),
        });
        let registry = self.paths.registry_file();
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(folders))) = picked.await else {
                return;
            };
            let Some(folder) = folders.into_iter().next() else {
                return;
            };
            let opened = cx
                .background_executor()
                .spawn(async move { project::open_folder(&registry, &folder) })
                .await;
            let _ = this.update_in(cx, |_, window, cx| match opened {
                Ok((root, _)) => cx.emit(FirstRunEvent::Opened(root)),
                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
            });
        })
        .detach();
    }

    /// Opens Settings on the pane a card names (Engines, Providers, Agents).
    fn settings(pane: &'static str, window: &mut Window, cx: &mut App) {
        if let Some(pane) = crate::settings::catalogue::Pane::ALL
            .into_iter()
            .find(|p| p.name(spectrum_i18n::Locale::EnAu) == pane)
        {
            cx.set_global(crate::settings::OpenAt(pane));
        }
        window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
    }
}

/// A small bordered label (the plan's `.tag`), clickable when given an id.
fn tag(theme: &SpectrumTheme, label: impl Into<SharedString>) -> gpui_kit::Div {
    tag_box(theme).child(label.into())
}

fn tag_box(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(7.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        // the plan's `.tag` is mono
        .font_family(spectrum_theme::editor_font_family())
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_secondary)
}

fn link_tag(
    id: &'static str,
    theme: &SpectrumTheme,
    leading: Option<Icon>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = label.into();
    let hover = theme.bg_hover;
    tag_box(theme)
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .children(leading.map(|i| icon(i, 13., theme.text_secondary)))
        .child(label)
        .on_click(move |_, window, cx| on_click(window, cx))
}

/// A step: a subtle 12 px card with a header line (title and a tag on the right).
fn step(theme: &SpectrumTheme, title: &'static str, right: impl IntoElement) -> gpui_kit::Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(RADIUS_CARD))
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(14.))
                .child(div().font_weight(FontWeight::BOLD).child(title))
                .child(right),
        )
}

/// One of a step's equal cards: panel surface, 10 px corners.
fn inner_card(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(12.))
        .py(px(11.))
        .rounded(px(RADIUS_CONTROL))
        .bg(theme.bg_panel)
        .border_1()
        .border_color(theme.border)
}

/// "✓ Ready" in sage, or a quiet grey state; colour always with a word.
fn state(theme: &SpectrumTheme, ready: bool, label: &'static str) -> impl IntoElement {
    let colour = if ready {
        theme.toolbar(ToolbarSlot::Diagram).text
    } else {
        theme.text_tertiary
    };
    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(colour)
        .when(ready, |d| d.child(icon(SpectrumIcon::Check, 12., colour)))
        .child(label)
}

fn card_text(theme: &SpectrumTheme, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(12.5))
        .line_height(px(17.))
        .text_color(theme.text_secondary)
        .child(text.into())
}

impl FirstRunView {
    fn engine_card(
        theme: &SpectrumTheme,
        brand: SpectrumIcon,
        name: &'static str,
        slot: ToolbarSlot,
        (ready, label): (bool, &'static str),
        text: String,
    ) -> AnyElement {
        let colour = theme.toolbar(slot);
        inner_card(theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon(brand, 17., colour.fg))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(colour.text)
                                    .child(name),
                            ),
                    )
                    .child(state(theme, ready, label)),
            )
            .child(card_text(theme, text))
            .into_any_element()
    }

    fn engines(&self, theme: &SpectrumTheme, cx: &App) -> impl IntoElement + use<> {
        let t = |key| tr(cx, key).to_owned();
        let looking = (false, "");
        let (ready, built_in, not_found) = (
            tr(cx, K::StateReady),
            tr(cx, K::StateBuiltIn),
            tr(cx, K::StateNotFound),
        );
        let (latex, typst, markdown) = match &self.status {
            None => (
                (looking, t(K::LookingTex)),
                (looking, t(K::LookingTypst)),
                (looking, t(K::LookingPandoc)),
            ),
            Some(s) => (
                match (&s.tex, s.tectonic) {
                    (Some(name), _) if name == status::UNNAMED_TEX => {
                        ((true, ready), t(K::TexFoundUnnamed))
                    }
                    (Some(name), _) => ((true, ready), tr_fill(cx, K::TexFound, &[("name", name)])),
                    (None, true) => ((true, built_in), t(K::TectonicBuiltIn)),
                    (None, false) => ((false, not_found), t(K::InstallTex)),
                },
                match &s.typst {
                    Some(v) => (
                        (true, built_in),
                        tr_fill(cx, K::TypstBuiltIn, &[("version", v)]),
                    ),
                    None => ((false, not_found), t(K::NoTypst)),
                },
                (
                    (true, ready),
                    t(if s.pandoc {
                        K::MarkdownPandoc
                    } else {
                        K::MarkdownNoPandoc
                    }),
                ),
            ),
        };
        step(
            theme,
            tr(cx, K::StepEngines),
            link_tag(
                "engines-settings",
                theme,
                None,
                tr(cx, K::SettingsEngines),
                |w, cx| {
                    Self::settings("Engines", w, cx);
                },
            ),
        )
        .child(
            div()
                .flex()
                .gap(px(10.))
                .child(Self::engine_card(
                    theme,
                    SpectrumIcon::EngineLatex,
                    "LaTeX",
                    ToolbarSlot::Figure,
                    latex.0,
                    latex.1,
                ))
                .child(Self::engine_card(
                    theme,
                    SpectrumIcon::EngineTypst,
                    "Typst",
                    ToolbarSlot::Jyutping,
                    typst.0,
                    typst.1,
                ))
                .child(Self::engine_card(
                    theme,
                    SpectrumIcon::EngineMarkdown,
                    "Markdown",
                    ToolbarSlot::Grammar,
                    markdown.0,
                    markdown.1,
                )),
        )
    }

    fn ai_card(
        theme: &SpectrumTheme,
        (glyph, name, slot): (SpectrumIcon, &'static str, ToolbarSlot),
        text: &'static str,
        (id, pane): (&'static str, &'static str),
        done: bool,
        cx: &App,
    ) -> AnyElement {
        let colour = theme.toolbar(slot);
        let label = tr(
            cx,
            if pane == "Providers" {
                K::SettingsProviders
            } else {
                K::SettingsAgents
            },
        );
        inner_card(theme)
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(icon(glyph, 18., colour.fg))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(colour.text)
                                    .child(name),
                            ),
                    )
                    .when(done, |d| d.child(state(theme, true, tr(cx, K::StateSetUp)))),
            )
            .child(card_text(theme, text))
            .child(
                div()
                    .flex()
                    .child(link_tag(id, theme, None, label, move |w, cx| {
                        Self::settings(pane, w, cx);
                    })),
            )
            .into_any_element()
    }

    fn ai(&self, theme: &SpectrumTheme, cx: &App) -> impl IntoElement + use<> {
        let model = self.status.as_ref().is_some_and(|s| s.model);
        step(theme, tr(cx, K::StepAi), tag(theme, tr(cx, K::TagOptional))).child(
            div()
                .flex()
                .gap(px(10.))
                .child(Self::ai_card(
                    theme,
                    (
                        SpectrumIcon::Providers,
                        tr(cx, K::ModelsProviders),
                        ToolbarSlot::Assistant,
                    ),
                    tr(cx, K::ModelsProvidersText),
                    ("providers-settings", "Providers"),
                    model,
                    cx,
                ))
                .child(Self::ai_card(
                    theme,
                    (
                        SpectrumIcon::Agent,
                        tr(cx, K::LocalAgentsMcp),
                        ToolbarSlot::Agent,
                    ),
                    tr(cx, K::LocalAgentsText),
                    ("agents-settings", "Agents"),
                    false,
                    cx,
                )),
        )
    }

    fn first_project(theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let blue = theme.toolbar(ToolbarSlot::Grammar);
        let templates = cx.listener(|_, (): &(), _, cx| cx.emit(FirstRunEvent::Templates));
        let open = cx.listener(|this, (): &(), window, cx| this.open_folder(window, cx));
        div()
            .w_full()
            .flex()
            .gap(px(14.))
            .px(px(16.))
            .py(px(12.))
            .rounded(px(RADIUS_CARD))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_none()
                    .size(px(36.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(blue.active)
                    .child(icon(SpectrumIcon::FileText, 19., blue.fg)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .child(tr(cx, K::FirstProject)),
                    )
                    .child(card_text(theme, tr(cx, K::FirstProjectText)))
                    .child(
                        div()
                            .pt(px(6.))
                            .flex()
                            .gap(px(8.))
                            .child(link_tag(
                                "first-templates",
                                theme,
                                Some(SpectrumIcon::AllProjects.into()),
                                tr(cx, K::TemplatesLink),
                                move |w, cx| templates(&(), w, cx),
                            ))
                            .child(link_tag(
                                "first-open-folder",
                                theme,
                                Some(SpectrumIcon::Folder.into()),
                                tr(cx, K::OpenAFolder),
                                move |w, cx| open(&(), w, cx),
                            )),
                    ),
            )
    }

    fn primary(theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let fill: Hsla = theme.accent_muted;
        div()
            .id("first-run-continue")
            .px(px(28.))
            .h(px(34.))
            .flex()
            .items_center()
            .rounded_full()
            .bg(fill)
            .hover(move |s| s.bg(fill.opacity(0.9)))
            .text_color(theme.accent_muted_label)
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(tr(cx, K::Continue))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(FirstRunEvent::Leave)))
    }
}

impl Render for FirstRunView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let hover = theme.bg_hover;
        let title = TitleBar::new()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(theme.bg_app)
            .border_color(theme.border)
            // Blueprint 11's title bar holds only Skip: no version in a title bar (standing rule)
            .child(div())
            .child(
                div()
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    // no Esc: Esc isn't Skip, the page stays until skipped or finished (as in 2.8)
                    .child(
                        div()
                            .id("first-run-skip")
                            .px(px(10.))
                            .h(px(26.))
                            .flex()
                            .items_center()
                            .rounded(px(RADIUS_CONTROL))
                            .text_size(px(13.))
                            .text_color(theme.text_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(tr(cx, K::Skip))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(FirstRunEvent::Leave))),
                    ),
            );
        let column = div()
            .w_full()
            .max_w(px(640.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.))
            .child(img(APP_ICON).size(px(52.)).flex_none())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child(tr(cx, K::Welcome)),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(theme.text_secondary)
                            .child(tr(cx, K::WelcomeText)),
                    ),
            )
            .child(self.engines(&theme, cx))
            .child(self.ai(&theme, cx))
            .child(Self::first_project(&theme, cx))
            .child(div().pt(px(6.)).child(Self::primary(&theme, cx)));
        div()
            .id("first-run")
            .track_focus(&self.focus_handle)
            .key_context("FirstRun")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg_app)
            .text_color(theme.text)
            .child(title)
            .child(
                div().flex_1().min_h_0().p(px(8.)).child(
                    panel(&theme).size_full().child(
                        div()
                            .id("first-run-body")
                            .size_full()
                            .overflow_y_scroll()
                            .flex()
                            .justify_center()
                            .px(px(28.))
                            .pt(px(18.))
                            .pb(px(28.))
                            .child(column),
                    ),
                ),
            )
    }
}
