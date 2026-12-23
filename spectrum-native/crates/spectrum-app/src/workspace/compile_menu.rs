//! Compile's menu (2.8's `compileItems`, redesigned as a calm card in the plan's system): the other documents
//! to compile once, the engine (or Typst version, or Markdown's PDF engine), auto compile, the bibliography
//! tool, fast draft mode, Only the open chapter, Trust this project, page colour, the syntax check and the
//! precompiled preamble, then Stop, Recompile from scratch, Recompile all and Typst's exports. A project's own
//! choice can go back to the app's default or become it.

use super::compile::{ENGINES, slashed};
use super::{CompileAsk, WorkspaceView};
use crate::actions::{CompileOpenDocument, CompileProject};
use gpui_kit::{
    AnyElement, Context, FocusHandle, FontWeight, IntoElement, KeyDownEvent, ParentElement, Role,
    ScrollHandle, Styled, Window, div, prelude::*, px,
};
use serde_json::Value;
use spectrum_compile::TypstExport;
use spectrum_core::settings::{BibTool, CompileEngine, MarkdownEngine};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::menu::{MenuKey, MenuNav, MenuRow, MenuStep};
use spectrum_ui::{SpectrumIcon, TITLE_BAR_HEIGHT, card, icon, shortcut_label, tr, tr_fill};

const MENU_WIDTH: f32 = 272.;
/// The kit's own right margin for messages.
const NOTICE_RIGHT: f32 = 16.;

/// "As you type" (Typst only), as 2.8 stores it.
const AS_YOU_TYPE: f64 = 0.3;

/// What kind of document the compile target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetKind {
    Latex,
    Typst,
    Markdown,
}

pub(super) fn target_kind(rel: Option<&std::path::Path>) -> TargetKind {
    match rel
        .and_then(|r| r.extension())
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("typ") => TargetKind::Typst,
        Some("md" | "markdown") => TargetKind::Markdown,
        _ => TargetKind::Latex,
    }
}

type Pick = Box<dyn Fn(&mut WorkspaceView, &mut Window, &mut Context<WorkspaceView>)>;

/// One line of the menu.
enum Line {
    Heading(&'static str),
    Item {
        label: String,
        ticked: bool,
        enabled: bool,
        keys: Option<String>,
        pick: Pick,
    },
    Note(String),
    Rule,
}

/// The menu's highlight and focus: the keys act as in the app's other menus.
pub(super) struct MenuKeys {
    focus: FocusHandle,
    /// What had the focus before the menu took it.
    before: Option<FocusHandle>,
    nav: MenuNav,
    scroll: ScrollHandle,
}

impl MenuKeys {
    pub fn new(cx: &gpui_kit::App) -> Self {
        Self {
            focus: cx.focus_handle(),
            before: None,
            nav: MenuNav::default(),
            scroll: ScrollHandle::new(),
        }
    }
}

/// The menu's lines, as the keyboard sees them.
fn menu_rows(lines: &[Line]) -> Vec<MenuRow> {
    lines
        .iter()
        .map(|line| match line {
            Line::Item { enabled, .. } => MenuRow::Item { enabled: *enabled },
            _ => MenuRow::Decoration,
        })
        .collect()
}

fn item(
    label: impl Into<String>,
    ticked: bool,
    pick: impl Fn(&mut WorkspaceView, &mut Window, &mut Context<WorkspaceView>) + 'static,
) -> Line {
    Line::Item {
        label: label.into(),
        ticked,
        enabled: true,
        keys: None,
        pick: Box::new(pick),
    }
}

fn disabled(line: Line, off: bool) -> Line {
    match line {
        Line::Item {
            label,
            ticked,
            keys,
            pick,
            ..
        } => Line::Item {
            label,
            ticked,
            enabled: !off,
            keys,
            pick,
        },
        other => other,
    }
}

impl WorkspaceView {
    /// One compile setting: its choices, the one in use ticked; once the project has its own, Use the default
    /// and Use for all projects.
    fn choice(
        &self,
        lines: &mut Vec<Line>,
        key: &'static str,
        heading: K,
        choices: &[(Value, String)],
        cx: &gpui_kit::App,
    ) {
        let current = serde_json::to_value(&self.options)
            .ok()
            .and_then(|o| o.get(key).cloned());
        let fallback = serde_json::to_value(&self.settings.compile_defaults)
            .ok()
            .and_then(|o| o.get(key).cloned());
        let name_of = |value: &Option<Value>| {
            choices
                .iter()
                .find(|(v, _)| Some(v) == value.as_ref())
                .map_or_else(
                    || value.as_ref().map(ToString::to_string).unwrap_or_default(),
                    |(_, l)| l.clone(),
                )
        };
        lines.push(Line::Heading(tr(cx, heading)));
        for (value, label) in choices {
            let ticked = current.as_ref() == Some(value);
            let value = value.clone();
            lines.push(item(label.clone(), ticked, move |this, _, cx| {
                this.set_compile_option(
                    key,
                    Some(value.clone()).filter(|v| key != "typstVersion" || v != ""),
                    cx,
                );
            }));
        }
        if self.project_compile.contains_key(key) {
            lines.push(item(
                tr_fill(cx, K::CmUseDefault, &[("name", &name_of(&fallback))]),
                false,
                move |this, _, cx| this.set_compile_option(key, None, cx),
            ));
            if current != fallback {
                lines.push(item(
                    tr(cx, K::CmUseForAll),
                    false,
                    move |this, window, cx| {
                        this.use_for_all_projects(key, window, cx);
                    },
                ));
            }
        }
        lines.push(Line::Rule);
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the menu, line by line, in 2.8's order"
    )]
    fn menu_lines(&self, window: &Window, cx: &gpui_kit::App) -> Vec<Line> {
        let mut lines = Vec::new();
        let target = self.compile_target();
        let kind = target_kind(target.as_deref());
        let running = self.compiling;
        let (info, docs) = (&self.menu_info, self.documents());
        // with other documents, they come first: picking one compiles it once (CE2)
        if docs.len() > 1 {
            lines.push(Line::Heading(tr(cx, K::CmCompile)));
            let open = self.open_file.clone();
            let compile_keys = shortcut_label(&CompileProject, &["Spectrum Workspace"], window);
            let open_keys = shortcut_label(&CompileOpenDocument, &["Spectrum Workspace"], window);
            for doc in docs {
                let keys = if Some(doc) == target.as_ref() {
                    compile_keys.clone()
                } else if Some(doc) == open.as_ref() {
                    open_keys.clone()
                } else {
                    None
                };
                let picked = doc.clone();
                lines.push(Line::Item {
                    label: slashed(doc),
                    ticked: false,
                    enabled: !running,
                    keys: keys.filter(|k| !k.is_empty()),
                    pick: Box::new(move |this, window, cx| {
                        this.compile_menu = false;
                        this.show_pdf_pane(cx);
                        this.compile_with(
                            CompileAsk {
                                doc: Some(picked.clone()),
                                ..CompileAsk::default()
                            },
                            window,
                            cx,
                        );
                    }),
                });
            }
            lines.push(Line::Rule);
        }
        let uses_tex = kind == TargetKind::Latex
            || (kind == TargetKind::Markdown
                && self.options.markdown_engine == MarkdownEngine::Latex);
        if kind == TargetKind::Markdown {
            self.choice(
                &mut lines,
                "markdownEngine",
                K::CmPdfEngine,
                &[
                    (serde_json::json!(MarkdownEngine::Latex), "LaTeX".into()),
                    (serde_json::json!(MarkdownEngine::Typst), "Typst".into()),
                ],
                cx,
            );
        }
        if uses_tex {
            let engines: Vec<_> = ENGINES
                .iter()
                .map(|&(engine, label)| {
                    let label = if engine == CompileEngine::Auto {
                        tr(cx, K::Automatic)
                    } else {
                        label
                    };
                    (serde_json::json!(engine), label.to_owned())
                })
                .collect();
            self.choice(&mut lines, "engine", K::CmCompiler, &engines, cx);
        } else {
            let mut versions = vec![(
                Value::String(String::new()),
                match &info.typst_built_in {
                    Some(v) => tr_fill(cx, K::CmTypstDefaultBuiltIn, &[("version", v)]),
                    None => tr(cx, K::CmDefault).to_owned(),
                },
            )];
            versions.extend(
                info.typst
                    .iter()
                    .filter(|v| Some(*v) != info.typst_built_in.as_ref())
                    .map(|v| (Value::String(v.clone()), format!("Typst {v}"))),
            );
            self.choice(&mut lines, "typstVersion", K::CmTypstVersion, &versions, cx);
        }
        // On keeps the project's pause, else the app's, else 2 s
        let pause = [
            self.options.auto_compile,
            self.settings.compile_defaults.auto_compile,
        ]
        .into_iter()
        .find(|&n| n >= 1.)
        .unwrap_or(2.);
        let mut auto = vec![
            (serde_json::json!(0.0), tr(cx, K::CmOff).into()),
            (serde_json::json!(pause), tr(cx, K::CmOn).into()),
        ];
        if kind == TargetKind::Typst {
            auto.push((
                serde_json::json!(AS_YOU_TYPE),
                tr(cx, K::CmAsYouType).into(),
            ));
        }
        self.choice(&mut lines, "autoCompile", K::CmAutoCompile, &auto, cx);
        if kind == TargetKind::Latex {
            self.choice(
                &mut lines,
                "bibTool",
                K::CmBibTool,
                &[
                    (
                        serde_json::json!(BibTool::Auto),
                        tr(cx, K::Automatic).into(),
                    ),
                    (serde_json::json!(BibTool::Bibtex), "BibTeX".into()),
                    (serde_json::json!(BibTool::Biber), "Biber".into()),
                ],
                cx,
            );
        }
        if uses_tex {
            self.choice(
                &mut lines,
                "draft",
                K::CmDraft,
                &[
                    (serde_json::json!(false), tr(cx, K::CmOff).into()),
                    (serde_json::json!(true), tr(cx, K::CmDraftOn).into()),
                ],
                cx,
            );
        }
        lines.push(Line::Heading(tr(cx, K::CmOptions)));
        if kind == TargetKind::Latex {
            let on = self.chapter_only;
            lines.push(item(tr(cx, K::CmChapterOnly), on, move |this, _, cx| {
                this.set_chapter_only(!on, cx);
            }));
        }
        if uses_tex && let Some(trusted) = info.trusted {
            lines.push(item(tr(cx, K::CmTrust), trusted, |this, window, cx| {
                this.toggle_trust(window, cx);
            }));
        }
        lines.push(item(
            tr(cx, K::CmPageColour),
            self.compiles_with_page_colour(),
            |this, _, cx| this.toggle_page_colour(cx),
        ));
        if kind == TargetKind::Latex {
            let check = self.settings.compile_defaults.syntax_check;
            lines.push(item(tr(cx, K::CmSyntaxCheck), check, move |this, _, cx| {
                this.set_app_compile_switch("syntaxCheck", !check, cx);
            }));
            let precompile = self.settings.compile_defaults.precompile;
            lines.push(item(
                tr(cx, K::CmPrecompile),
                precompile,
                move |this, _, cx| {
                    this.set_app_compile_switch("precompile", !precompile, cx);
                },
            ));
        }
        if let Some(recipe) = info.recipe.as_ref().filter(|_| kind == TargetKind::Latex) {
            lines.push(Line::Note(tr_fill(cx, K::CmRecipe, &[("recipe", recipe)])));
        }
        lines.push(Line::Rule);
        lines.push(disabled(
            item(tr(cx, K::CmStop), false, |this, _, cx| {
                this.compile_menu = false;
                this.stop_compile(cx);
            }),
            !running,
        ));
        lines.push(disabled(
            item(tr(cx, K::CmFresh), false, |this, window, cx| {
                this.compile_menu = false;
                this.show_pdf_pane(cx);
                this.compile_with(
                    CompileAsk {
                        fresh: true,
                        ..CompileAsk::default()
                    },
                    window,
                    cx,
                );
            }),
            running,
        ));
        if docs.len() > 1 {
            lines.push(disabled(
                item(tr(cx, K::CmRecompileAll), false, |this, window, cx| {
                    this.show_pdf_pane(cx);
                    this.recompile_all(window, cx);
                }),
                running,
            ));
        }
        if kind == TargetKind::Typst {
            lines.push(Line::Rule);
            lines.push(Line::Heading(tr(cx, K::CmExport)));
            for (format, line) in [
                (TypstExport::PdfA, K::CmExportPdfA),
                (TypstExport::PdfUa, K::CmExportPdfUa),
                (TypstExport::Png, K::CmExportPng),
                (TypstExport::Svg, K::CmExportSvg),
                (TypstExport::Html, K::CmExportHtml),
            ] {
                lines.push(item(tr(cx, line), false, move |this, window, cx| {
                    this.export_typst(format, window, cx);
                }));
            }
        }
        if matches!(lines.last(), Some(Line::Rule)) {
            lines.pop();
        }
        lines
    }

    /// The menu just opened takes the keys; opened from the keyboard, it starts on its first item.
    pub(super) fn focus_compile_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.compile_menu {
            return;
        }
        let rows = menu_rows(&self.menu_lines(window, cx));
        let keys = &mut self.compile_menu_keys;
        keys.nav.clear();
        if window.last_input_was_keyboard() {
            let _ = keys.nav.apply(&rows, MenuKey::Home);
        }
        keys.before = window.focused(cx);
        keys.focus.focus(window, cx);
    }

    /// The menu closed with the keys still in it: they go back where they were.
    pub(super) fn leave_compile_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &mut self.compile_menu_keys;
        if self.compile_menu || !keys.focus.is_focused(window) {
            return;
        }
        let back = keys
            .before
            .take()
            .unwrap_or_else(|| self.focus_handle.clone());
        window.defer(cx, move |window, cx| back.focus(window, cx));
    }

    fn on_compile_menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = MenuKey::from_keystroke(&event.keystroke) else {
            return;
        };
        let mut lines = self.menu_lines(window, cx);
        let Some(step) = self.compile_menu_keys.nav.apply(&menu_rows(&lines), key) else {
            return;
        };
        cx.stop_propagation();
        match step {
            MenuStep::Selected(ix) => self.compile_menu_keys.scroll.scroll_to_item(ix),
            MenuStep::Chosen(ix) => {
                if let Line::Item { pick, .. } = lines.swap_remove(ix) {
                    pick(self, window, cx);
                }
            }
            MenuStep::Dismiss => self.compile_menu = false,
        }
        cx.notify();
    }

    /// The menu card under Compile's chevron.
    pub(super) fn compile_menu_card(
        &self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (hover, tick) = (theme.bg_hover, theme.text_secondary);
        let (selected, ring) = (theme.bg_selected, theme.accent);
        let highlight = self.compile_menu_keys.nav.selected();
        let rows: Vec<AnyElement> = self
            .menu_lines(window, cx)
            .into_iter()
            .enumerate()
            .map(|(ix, line)| match line {
                Line::Heading(text) => div()
                    .px(px(8.))
                    .pt(px(6.))
                    .pb(px(2.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_tertiary)
                    .child(text)
                    .into_any_element(),
                Line::Note(text) => div()
                    .px(px(8.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(text)
                    .into_any_element(),
                Line::Rule => div()
                    .my(px(4.))
                    .h(px(1.))
                    .bg(theme.border)
                    .into_any_element(),
                Line::Item {
                    label,
                    ticked,
                    enabled,
                    keys,
                    pick,
                } => div()
                    .id(("compile-menu", ix))
                    .role(Role::MenuItem)
                    .aria_selected(highlight == Some(ix))
                    .when(ticked, |d| {
                        d.aria_toggled(gpui_kit::accesskit::Toggled::True)
                    })
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .when(highlight == Some(ix), |d| d.bg(selected).border_color(ring))
                    .h(px(28.))
                    .px(px(8.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .text_size(px(13.))
                    .when(!enabled, |d| d.text_color(theme.text_tertiary))
                    .when(enabled, |d| {
                        d.hover(move |s| s.bg(hover))
                            .cursor_pointer()
                            // the pointer takes over from the keys' highlight
                            .on_mouse_move(cx.listener(|this, _, _, cx| {
                                if this.compile_menu_keys.nav.selected().is_some() {
                                    this.compile_menu_keys.nav.clear();
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                pick(this, window, cx);
                                cx.notify();
                            }))
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(14.))
                            .when(ticked, |d| d.child(icon(SpectrumIcon::Check, 14., tick))),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .children(keys.map(|k| {
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(k)
                    }))
                    .into_any_element(),
            })
            .collect();
        // while the menu is up, messages come in beside it and not over its rows
        window.use_keyed_state("notices-aside", cx, |_, cx| {
            let aside = |right: f32, cx: &mut gpui_kit::App| {
                gpui_kit::component::Theme::update(cx, |k| {
                    k.notification.margins.right = px(right);
                });
            };
            cx.defer(move |cx| aside(MENU_WIDTH + 20., cx));
            cx.on_release(move |(), cx| aside(NOTICE_RIGHT, cx))
                .detach();
        });
        card(theme)
            .id("compile-menu-card")
            .role(Role::Menu)
            .key_context("SpectrumMenu")
            .track_focus(&self.compile_menu_keys.focus)
            .track_scroll(&self.compile_menu_keys.scroll)
            .on_key_down(cx.listener(Self::on_compile_menu_key))
            .absolute()
            .top(px(TITLE_BAR_HEIGHT + 2.))
            .right(px(10.))
            .w(px(MENU_WIDTH))
            .max_h(window.viewport_size().height - px(TITLE_BAR_HEIGHT + 16.))
            .overflow_y_scroll()
            .p(px(4.))
            .flex()
            .flex_col()
            .occlude()
            .shadow_md()
            .text_color(theme.text)
            .children(rows)
    }
}
