//! Find references (⇧F12, 2.8's `findReferences`): where the label, citation key or command at
//! the cursor is used, from TexLab or Tinymist, listed under the editor. A row goes there.

use super::WorkspaceView;
use super::lsp_items::position;
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, AppContext as _, Context, FontWeight, IntoElement, ParentElement as _, Styled as _,
    Window, div, prelude::*, px,
};
use spectrum_lsp::lsp_types::{
    PartialResultParams, ReferenceContext, ReferenceParams, TextDocumentIdentifier,
    TextDocumentPositionParams, WorkDoneProgressParams, request::References,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::{Tone, show_notice, tr, tr_fill};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One place the thing at the cursor is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub rel: PathBuf,
    /// From 0.
    pub line: usize,
    /// UTF-16 units into the line, as the server counts.
    pub column: usize,
    /// The line, trimmed.
    pub text: String,
}

/// The server's places as rows, each with its line's text (`read` gives a file's text, once).
fn usages(
    places: Vec<(PathBuf, usize, usize)>,
    read: impl Fn(&Path) -> Option<String>,
) -> Vec<Usage> {
    let mut lines: HashMap<PathBuf, Vec<String>> = HashMap::new();
    places
        .into_iter()
        .map(|(rel, line, column)| {
            let file = lines.entry(rel.clone()).or_insert_with(|| {
                read(&rel)
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect()
            });
            let text = file.get(line).map_or("", |l| l.trim()).to_owned();
            Usage {
                rel,
                line,
                column,
                text,
            }
        })
        .collect()
}

impl WorkspaceView {
    /// ⇧F12 at `offset` in the open file `ix`: asks its server, then lists what it found.
    pub(super) fn find_references(
        &mut self,
        ix: usize,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((server, uri, _)) = self.doc_server(ix) else {
            self.missing_server_notice(
                ix,
                spectrum_ui::i18n::editor::Key::FindReferences,
                window,
                cx,
            );
            return;
        };
        let server = server.clone();
        let params = ReferenceParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: position(self.docs[ix].document.read(cx).buffer(), offset),
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
            context: ReferenceContext {
                include_declaration: true,
            },
        };
        self.lang.other = Some(cx.spawn_in(window, async move |this, cx| {
            let answer =
                spawn_tokio(async move { server.request::<References>(params).await }).await;
            let locations = match answer {
                Ok(Ok(found)) => found.unwrap_or_default(),
                Ok(Err(error)) => {
                    let _ = this.update_in(cx, |_, window, cx| {
                        let notice = spectrum_core::UserNotice::new(
                            tr(cx, T::CouldntFindReferences),
                            error.to_string(),
                        );
                        show_notice(window, cx, &notice, Tone::Error);
                    });
                    return;
                }
                Err(_) => return,
            };
            let Ok((places, open, root)) = this.update(cx, |this, cx| {
                let places: Vec<_> = locations
                    .into_iter()
                    .filter_map(|l| {
                        let rel = this.rel_of_uri(&l.uri)?;
                        Some((
                            rel,
                            l.range.start.line as usize,
                            l.range.start.character as usize,
                        ))
                    })
                    .collect();
                let open: HashMap<PathBuf, String> = this
                    .docs
                    .iter()
                    .filter(|d| places.iter().any(|(rel, ..)| *rel == d.rel))
                    .map(|d| (d.rel.clone(), d.document.read(cx).buffer().text()))
                    .collect();
                (places, open, this.root.clone())
            }) else {
                return;
            };
            let found = cx
                .background_spawn(async move {
                    usages(places, |rel| {
                        open.get(rel)
                            .cloned()
                            .or_else(|| std::fs::read_to_string(root.join(rel)).ok())
                    })
                })
                .await;
            let _ = this.update(cx, |this, cx| this.show_usages(found, cx));
        }));
    }

    /// Lists `found` under the editor (none: "No references found").
    pub fn show_usages(&mut self, found: Vec<Usage>, cx: &mut Context<Self>) {
        self.usages = Some(found);
        cx.notify();
    }

    /// The listed places, while the list is open.
    pub fn usages(&self) -> Option<&[Usage]> {
        self.usages.as_deref()
    }

    pub fn close_usages(&mut self, cx: &mut Context<Self>) {
        self.usages = None;
        cx.notify();
    }

    /// Goes to the `i`th listed place.
    pub fn go_to_usage(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(usage) = self.usages.as_ref().and_then(|u| u.get(i)).cloned() else {
            return;
        };
        let jump = match self.doc_index(&usage.rel) {
            Some(ix) => {
                let buffer = self.docs[ix].document.read(cx).buffer();
                let at = super::lsp_items::offset(
                    buffer,
                    spectrum_lsp::lsp_types::Position {
                        line: u32::try_from(usage.line).unwrap_or(u32::MAX),
                        character: u32::try_from(usage.column).unwrap_or(u32::MAX),
                    },
                );
                super::Jump::Range(at..at)
            }
            None => super::Jump::Line(usage.line),
        };
        self.jump_to(&usage.rel, jump, window, cx);
    }

    /// ⇧F12's list under the editor, as 2.8's: a count, Done, and a row a place.
    pub(super) fn usages_panel(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let found = self.usages.as_ref()?;
        let hover = theme.bg_hover;
        let title = match found.len() {
            0 => tr(cx, T::NoReferences).to_owned(),
            1 => tr(cx, T::OneReference).to_owned(),
            n => tr_fill(cx, T::References, &[("count", &n)]),
        };
        let rows = found.iter().enumerate().map(|(i, usage)| {
            let name = usage
                .rel
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            div()
                .id(("usage", i))
                .flex()
                .gap(px(10.))
                .px(px(6.))
                .py(px(3.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(
                    // a long file name is cut short, rather than pushing the row out of the pane
                    div()
                        .flex_none()
                        .max_w(px(150.))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_color(theme.text_secondary)
                        .child(format!("{name}:{}", usage.line + 1)),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .font_family(spectrum_theme::editor_font_family())
                        .text_color(theme.text)
                        .child(usage.text.clone()),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.go_to_usage(i, window, cx)))
        });
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .max_h(px(168.))
                .border_t_1()
                .border_color(theme.border)
                .bg(theme.bg_code)
                .text_size(px(12.5))
                .child(
                    div()
                        .h(px(30.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_secondary)
                                .child(title),
                        )
                        .child(
                            div()
                                .id("usages-close")
                                .h(px(22.))
                                .px(px(9.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .text_color(theme.text)
                                .hover(move |s| s.bg(hover))
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .child(tr(cx, T::Done))
                                .on_click(cx.listener(|this, _, _, cx| this.close_usages(cx))),
                        ),
                )
                .child(
                    div()
                        .id("usages-list")
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(6.))
                        .pb(px(6.))
                        .flex()
                        .flex_col()
                        .children(rows),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_takes_its_lines_text_and_each_file_is_read_once() {
        let reads = std::cell::Cell::new(0);
        let found = usages(
            vec![
                ("main.tex".into(), 2, 6),
                ("chapters/one.tex".into(), 0, 0),
                ("main.tex".into(), 0, 1),
                ("main.tex".into(), 9, 0),
            ],
            |rel| {
                reads.set(reads.get() + 1);
                Some(if rel == Path::new("main.tex") {
                    "\\section{A}\\label{sec:a}\n\n  See \\ref{sec:a}.\n".to_owned()
                } else {
                    "Back to \\ref{sec:a}\r\n".to_owned()
                })
            },
        );
        assert_eq!(reads.get(), 2);
        let texts: Vec<_> = found.iter().map(|u| u.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "See \\ref{sec:a}.",
                "Back to \\ref{sec:a}",
                "\\section{A}\\label{sec:a}",
                ""
            ]
        );
        assert_eq!((found[0].line, found[0].column), (2, 6));
    }
}
