//! Compile's menu (2.8's `compileItems`, redesigned as a calm card in the plan's system): the other documents
//! to compile once, the engine (or Typst version, or Markdown's PDF engine), auto compile, the bibliography
//! tool, fast draft mode, Only the open chapter, Trust this project, page colour, the syntax check and the
//! precompiled preamble, then Stop, Recompile from scratch, Recompile all and Typst's exports. A project's own
//! choice can go back to the app's default or become it.

use super::compile::{ENGINES, slashed};
use super::{CompileAsk, WorkspaceView};
use crate::actions::{CompileOpenDocument, CompileProject};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled, Window, div, prelude::*,
    px,
};
use serde_json::Value;
use spectrum_compile::TypstExport;
use spectrum_core::settings::{BibTool, MarkdownEngine};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{SpectrumIcon, TITLE_BAR_HEIGHT, card, icon, shortcut_label};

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
        heading: &'static str,
        choices: &[(Value, String)],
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
        lines.push(Line::Heading(heading));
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
                format!("Use the default ({})", name_of(&fallback)),
                false,
                move |this, _, cx| this.set_compile_option(key, None, cx),
            ));
            if current != fallback {
                lines.push(item(
                    "Use for all projects",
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
    fn menu_lines(&self, window: &Window) -> Vec<Line> {
        let mut lines = Vec::new();
        let target = self.compile_target();
        let kind = target_kind(target.as_deref());
        let running = self.compiling;
        let info = &self.menu_info;
        // with other documents, they come first: picking one compiles it once (CE2)
        if info.docs.len() > 1 {
            lines.push(Line::Heading("Compile"));
            let open = self.open_file.clone();
            let compile_keys = shortcut_label(&CompileProject, &["Spectrum Workspace"], window);
            let open_keys = shortcut_label(&CompileOpenDocument, &["Spectrum Workspace"], window);
            for doc in &info.docs {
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
                "PDF engine (this project)",
                &[
                    (serde_json::json!(MarkdownEngine::Latex), "LaTeX".into()),
                    (serde_json::json!(MarkdownEngine::Typst), "Typst".into()),
                ],
            );
        }
        if uses_tex {
            let engines: Vec<_> = ENGINES
                .iter()
                .map(|&(engine, label)| (serde_json::json!(engine), label.to_owned()))
                .collect();
            self.choice(&mut lines, "engine", "Compiler (this project)", &engines);
        } else {
            let mut versions = vec![(
                Value::String(String::new()),
                match &info.typst_built_in {
                    Some(v) => format!("Default (Typst {v}, built in)"),
                    None => "Default".to_owned(),
                },
            )];
            versions.extend(
                info.typst
                    .iter()
                    .filter(|v| Some(*v) != info.typst_built_in.as_ref())
                    .map(|v| (Value::String(v.clone()), format!("Typst {v}"))),
            );
            self.choice(
                &mut lines,
                "typstVersion",
                "Typst version (this project)",
                &versions,
            );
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
            (serde_json::json!(0.0), "Off".into()),
            (serde_json::json!(pause), "On".into()),
        ];
        if kind == TargetKind::Typst {
            auto.push((serde_json::json!(AS_YOU_TYPE), "As you type".into()));
        }
        self.choice(&mut lines, "autoCompile", "Auto compile", &auto);
        if kind == TargetKind::Latex {
            self.choice(
                &mut lines,
                "bibTool",
                "Bibliography tool",
                &[
                    (serde_json::json!(BibTool::Auto), "Automatic".into()),
                    (serde_json::json!(BibTool::Bibtex), "BibTeX".into()),
                    (serde_json::json!(BibTool::Biber), "Biber".into()),
                ],
            );
        }
        if uses_tex {
            self.choice(
                &mut lines,
                "draft",
                "Fast draft mode",
                &[
                    (serde_json::json!(false), "Off".into()),
                    (
                        serde_json::json!(true),
                        "On: one pass, images as boxes".into(),
                    ),
                ],
            );
        }
        lines.push(Line::Heading("Options"));
        if kind == TargetKind::Latex {
            let on = self.chapter_only;
            lines.push(item("Only the open chapter", on, move |this, _, cx| {
                this.set_chapter_only(!on, cx);
            }));
        }
        if uses_tex && let Some(trusted) = info.trusted {
            lines.push(item("Trust this project", trusted, |this, window, cx| {
                this.toggle_trust(window, cx);
            }));
        }
        lines.push(item(
            "Compile with page colour",
            self.compiles_with_page_colour(),
            |this, _, cx| this.toggle_page_colour(cx),
        ));
        if kind == TargetKind::Latex {
            let check = self.settings.compile_defaults.syntax_check;
            lines.push(item(
                "Syntax check before compiling",
                check,
                move |this, _, cx| {
                    this.set_app_compile_switch("syntaxCheck", !check, cx);
                },
            ));
            let precompile = self.settings.compile_defaults.precompile;
            lines.push(item(
                "Precompile the preamble",
                precompile,
                move |this, _, cx| {
                    this.set_app_compile_switch("precompile", !precompile, cx);
                },
            ));
        }
        if let Some(recipe) = info.recipe.as_ref().filter(|_| kind == TargetKind::Latex) {
            lines.push(Line::Note(format!("Build recipe: {recipe}")));
        }
        lines.push(Line::Rule);
        lines.push(disabled(
            item("Stop compilation", false, |this, _, cx| {
                this.compile_menu = false;
                this.stop_compile(cx);
            }),
            !running,
        ));
        lines.push(disabled(
            item("Recompile from scratch", false, |this, window, cx| {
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
        if info.docs.len() > 1 {
            lines.push(disabled(
                item("Recompile all", false, |this, window, cx| {
                    this.show_pdf_pane(cx);
                    this.recompile_all(window, cx);
                }),
                running,
            ));
        }
        if kind == TargetKind::Typst {
            lines.push(Line::Rule);
            lines.push(Line::Heading("Export"));
            for (format, line) in [
                (TypstExport::PdfA, "PDF/A-2b (for archiving)"),
                (TypstExport::PdfUa, "PDF/UA-1 (accessible)"),
                (TypstExport::Png, "PNG (one image per page)"),
                (TypstExport::Svg, "SVG (one image per page)"),
                (TypstExport::Html, "HTML (experimental)"),
            ] {
                lines.push(item(line, false, move |this, window, cx| {
                    this.export_typst(format, window, cx);
                }));
            }
        }
        if matches!(lines.last(), Some(Line::Rule)) {
            lines.pop();
        }
        lines
    }

    /// The menu card under Compile's chevron.
    pub(super) fn compile_menu_card(
        &self,
        theme: &SpectrumTheme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (hover, tick) = (theme.bg_hover, theme.text_secondary);
        let rows: Vec<AnyElement> = self
            .menu_lines(window)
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
        card(theme)
            .id("compile-menu-card")
            .absolute()
            .top(px(TITLE_BAR_HEIGHT + 2.))
            .right(px(10.))
            .w(px(272.))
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
