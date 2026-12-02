//! The syntax check before compiling (LS7, 2.8's `syntaxCheckPasses`): the document's `.tex` files (it
//! and what it pulls in, open files as they are now) read off the UI thread for braces left open or
//! closing nothing and environments ended by another's `\end`. With none the compile goes ahead; with
//! some a sheet lists them, each going to its line, with Cancel (to the first, as 2.8) and Compile anyway.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui_kit::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, px,
};
use spectrum_editor::{Language, code_environments, includes, latex_problems, resolve_include};
use spectrum_i18n::Locale;
use spectrum_i18n::shell::Key as K;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{IconName, PillButton, icon, locale, sheet, sheet_actions, tr, tr_fill};

use super::compile::{CompileAsk, slashed};
use super::{Jump, WorkspaceView};

/// How many the sheet lists before "and N more" (2.8 listed six).
const LISTED: usize = 6;

/// One mistake, where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxFinding {
    pub file: PathBuf,
    /// From 0.
    pub line: usize,
    pub message: String,
}

/// The check running and the question it left.
#[derive(Default)]
pub(super) struct SyntaxCheck {
    task: Option<Task<()>>,
    ask: Option<SyntaxAsk>,
}

struct SyntaxAsk {
    /// The compile waiting for the answer, already marked checked.
    compile: CompileAsk,
    doc: PathBuf,
    found: Vec<SyntaxFinding>,
}

fn is_tex(rel: &Path) -> bool {
    rel.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"))
}

/// The mistakes in `doc` and the `.tex` files it pulls in, in reading order; `read` gives a file's text.
/// Pure and blocking; the messages are in `locale`.
pub fn document_problems(
    doc: &Path,
    files: &HashSet<PathBuf>,
    read: &mut dyn FnMut(&Path) -> Option<String>,
    locale: Locale,
) -> Vec<SyntaxFinding> {
    let mut texts: Vec<(PathBuf, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![doc.to_path_buf()];
    // depth first, children in their order: pushed last first
    while let Some(rel) = stack.pop() {
        if texts.len() >= 500 || !is_tex(&rel) || !seen.insert(rel.clone()) {
            continue;
        }
        let Some(text) = read(&rel) else { continue };
        let mut children: Vec<PathBuf> = includes(Language::Latex, &text)
            .into_iter()
            .filter_map(|i| resolve_include(Language::Latex, &rel, doc, &i.name, files))
            .collect();
        children.reverse();
        stack.extend(children);
        texts.push((rel, text));
    }
    // a code environment one file defines is code in all of them
    let code: Vec<String> = texts
        .iter()
        .flat_map(|(_, text)| code_environments(text))
        .collect();
    texts
        .iter()
        .flat_map(|(rel, text)| {
            latex_problems(text, &code, locale)
                .into_iter()
                .map(|p| SyntaxFinding {
                    file: rel.clone(),
                    line: p.line,
                    message: p.message,
                })
        })
        .collect()
}

impl WorkspaceView {
    /// Starts the check for a non-automatic LaTeX compile of `main`; `true` when there's nothing to
    /// check. The compile follows the check: at once with no mistakes, else after the sheet's answer.
    pub(super) fn syntax_check_passes(
        &mut self,
        main: &Path,
        ask: &CompileAsk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !is_tex(main) {
            return true;
        }
        // the open files as they are now, the rest from disk
        let open: HashMap<PathBuf, String> = self
            .docs
            .iter()
            .filter(|d| is_tex(&d.rel))
            .map(|d| (d.rel.clone(), d.document.read(cx).buffer().text()))
            .collect();
        let files: HashSet<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let (root, doc, locale) = (self.root.clone(), main.to_path_buf(), locale(cx));
        let work = cx.background_executor().spawn(async move {
            let mut read = |rel: &Path| {
                open.get(rel)
                    .cloned()
                    .or_else(|| std::fs::read_to_string(root.join(rel)).ok())
            };
            let found = document_problems(&doc, &files, &mut read, locale);
            (doc, found)
        });
        let compile = CompileAsk {
            checked: true,
            ..ask.clone()
        };
        self.syntax.ask = None;
        self.syntax.task = Some(cx.spawn_in(window, async move |this, cx| {
            let (doc, found) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if found.is_empty() {
                    this.compile_with(compile, window, cx);
                } else {
                    this.syntax.ask = Some(SyntaxAsk {
                        compile,
                        doc,
                        found,
                    });
                    cx.notify();
                }
            });
        }));
        false
    }

    /// What the sheet asks about, for tests and snapshots: the document and its mistakes.
    pub fn syntax_question(&self) -> Option<(&Path, &[SyntaxFinding])> {
        self.syntax
            .ask
            .as_ref()
            .map(|a| (a.doc.as_path(), a.found.as_slice()))
    }

    /// Goes to mistake `ix` (Cancel goes to the first), and the compile doesn't happen.
    pub fn syntax_go(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.syntax.ask.take() else {
            return;
        };
        if let Some(found) = ask.found.get(ix) {
            self.jump_to(&found.file, Jump::Line(found.line), window, cx);
        }
        cx.notify();
    }

    /// Compile anyway.
    pub fn syntax_compile_anyway(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ask) = self.syntax.ask.take() {
            self.compile_with(ask.compile, window, cx);
        }
        cx.notify();
    }

    /// The sheet, while it asks.
    pub(super) fn syntax_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ask = self.syntax.ask.as_ref()?;
        let count = ask.found.len();
        let name = ask
            .doc
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let lead = if count == 1 {
            tr_fill(cx, K::SyntaxLeadOne, &[("name", &name)])
        } else {
            tr_fill(cx, K::SyntaxLeadMany, &[("n", &count), ("name", &name)])
        };
        let rows = ask.found.iter().take(LISTED).enumerate().map(|(ix, f)| {
            div()
                .id(("syntax-problem", ix))
                .mx(px(12.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(10.))
                .flex()
                .items_start()
                .gap(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(theme.bg_hover))
                .on_click(cx.listener(move |this, _, window, cx| this.syntax_go(ix, window, cx)))
                .child(
                    div()
                        .pt(px(1.))
                        .child(icon(IconName::TriangleAlert, 14., theme.red)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.text)
                                .child(f.message.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text_tertiary)
                                .child(tr_fill(
                                    cx,
                                    K::SyntaxWhere,
                                    &[("file", &slashed(&f.file)), ("line", &(f.line + 1))],
                                )),
                        ),
                )
        });
        let more = (count > LISTED).then(|| {
            div()
                .px(px(20.))
                .pt(px(4.))
                .text_size(px(11.5))
                .text_color(theme.text_tertiary)
                .child(tr_fill(cx, K::SyntaxMore, &[("n", &(count - LISTED))]))
        });
        // the list scrolls in a short window; the lead and the buttons stay
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .px(px(20.))
                    .pb(px(8.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(theme.text_secondary)
                    .child(lead),
            )
            .child(
                div()
                    .id("syntax-problems")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows)
                    .children(more),
            )
            .child(sheet_actions([
                PillButton::secondary("syntax-cancel", tr(cx, spectrum_i18n::ui::Key::Cancel))
                    .on_click(cx.listener(|this, _, window, cx| this.syntax_go(0, window, cx)))
                    .into_any_element(),
                PillButton::primary("syntax-anyway", tr(cx, K::SyntaxCompileAnyway))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.syntax_compile_anyway(window, cx);
                    }))
                    .into_any_element(),
            ]));
        let this = cx.entity().downgrade();
        // dismissed: as Cancel
        let dismiss = move |window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| this.syntax_go(0, window, cx));
        };
        Some(
            sheet(
                "syntax-sheet",
                theme,
                460.,
                tr(cx, K::SyntaxTitle),
                dismiss,
                body,
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_and_what_it_pulls_in_are_checked_in_reading_order() {
        let texts: HashMap<PathBuf, String> = [
            (
                "main.tex",
                "\\documentclass{article}\n\\lstnewenvironment{py}{}{}\n\\begin{document}\n\\input{intro}\n\\section{B\n\\end{document}\n",
            ),
            ("intro.tex", "Intro }\n\\begin{py}\n{\n\\end{py}\n"),
            ("unused.tex", "{\n"),
            ("notes.md", "{"),
        ]
        .into_iter()
        .map(|(k, v)| (PathBuf::from(k), v.to_owned()))
        .collect();
        let files: HashSet<PathBuf> = texts.keys().cloned().collect();
        let found = document_problems(
            Path::new("main.tex"),
            &files,
            &mut |rel| texts.get(rel).cloned(),
            Locale::EnAu,
        );
        let places: Vec<(&str, usize)> = found
            .iter()
            .map(|f| (f.file.to_str().unwrap_or_default(), f.line))
            .collect();
        assert_eq!(places, [("main.tex", 4), ("intro.tex", 0)]);
        assert_eq!(found[1].message, "A } that closes nothing");
    }
}
