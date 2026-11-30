//! The live preview of a Markdown document, in the PDF's place (2.8's `MarkdownPreview`): drawn
//! from the text as it is typed, with display maths drawn by the bundled Typst (the Assistant's
//! maths), references numbered, the project's pictures and Mermaid diagrams (the picture Spectrum
//! keeps for each in `.spectrum/mermaid`). It follows the editor's scroll, and a double click goes
//! to the line. The PDF stays the document; this is for writing.

use super::md_text::{self, Meta};
use crate::assistant::markdown::{self, MathsView};
use gpui_kit::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ObjectFit, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Task, Window, div, img,
    prelude::*, px,
};
use pulldown_cmark::{Event, Options, Parser};
use spectrum_editor::EditorView;
use spectrum_theme::SpectrumTheme;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub enum MarkdownPreviewEvent {
    /// A double click: the source line (1-based) to go to.
    GoToLine(usize),
}

/// One top-level piece of the document, read off the UI thread.
#[derive(Debug, Clone)]
enum Piece {
    /// Markdown the Assistant's renderer draws.
    Text(String),
    /// A picture alone in its paragraph: the file (when it is in the project) and its alt text.
    Picture(Option<PathBuf>, String),
    /// A Mermaid block: the picture Spectrum keeps of it, else its code.
    Mermaid(Option<PathBuf>, String),
    /// Display maths with its number.
    Equation(String, String),
    Caption(String),
}

#[derive(Debug, Clone)]
struct Block {
    /// Source line, 1-based.
    line: usize,
    piece: Piece,
    /// "Figure 2: caption" under a picture or diagram.
    figure: Option<String>,
}

enum Maths {
    Drawing,
    Ready(Arc<gpui_kit::Image>, (f32, f32)),
    Failed,
}

pub struct MarkdownPreview {
    root: PathBuf,
    doc: PathBuf,
    version: Option<u64>,
    meta: Meta,
    blocks: Vec<Block>,
    scroll: ScrollHandle,
    top_line: usize,
    maths: HashMap<String, Maths>,
    /// Mermaid blocks being drawn (`None`) or that Mermaid couldn't draw (why), by their code.
    mermaid: HashMap<String, Option<String>>,
    typst: Option<PathBuf>,
    read_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<MarkdownPreviewEvent> for MarkdownPreview {}

/// The picture Spectrum keeps of a Mermaid block: `.spectrum/mermaid/<sha1 of the code, its white
/// space collapsed>.png`, as the compile's crossref filter reads it.
fn mermaid_picture(root: &Path, code: &str) -> PathBuf {
    use sha1::{Digest, Sha1};
    let collapsed = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let hash = Sha1::digest(collapsed.as_bytes());
    let hex = hash.iter().fold(String::new(), |mut s, b| {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
        s
    });
    root.join(".spectrum")
        .join("mermaid")
        .join(format!("{hex}.png"))
}

/// Draws, with `draw`, the Mermaid blocks of `doc` (project-relative) and of the files its front
/// matter includes that have no kept picture yet; a warning at the block for each it couldn't draw
/// (2.8's `drawMarkdownMermaid` before a compile). Blocking.
pub(crate) fn draw_mermaid(
    root: &Path,
    doc: &Path,
    draw: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Vec<spectrum_compile::Diagnostic> {
    let main = std::fs::read_to_string(root.join(doc)).unwrap_or_default();
    let mut files = vec![(doc.to_path_buf(), main.clone())];
    for rel in crate::insights::markdown_includes(&main, doc) {
        if let Ok(text) = std::fs::read_to_string(root.join(&rel)) {
            files.push((rel, text));
        }
    }
    let mut problems = Vec::new();
    for (rel, text) in files {
        for (code, line) in md_text::mermaid_blocks(&text) {
            let picture = mermaid_picture(root, &code);
            if picture.is_file() {
                continue;
            }
            let drawn = draw(&code).and_then(|png| {
                spectrum_core::write_atomic(&picture, &png).map_err(|e| e.to_string())
            });
            if let Err(why) = drawn {
                problems.push(spectrum_compile::Diagnostic {
                    path: Some(rel.clone()),
                    line: Some(line),
                    column: None,
                    severity: spectrum_compile::Severity::Warning,
                    message: format!("Mermaid couldn’t draw this diagram: {why}"),
                    kind: spectrum_compile::DiagnosticKind::General,
                    context: None,
                });
            }
        }
    }
    problems
}

/// A picture's file in the project, from the document's folder; `None` for one outside it or on
/// the web (never fetched).
fn project_picture(root: &Path, doc: &Path, src: &str) -> Option<PathBuf> {
    let src = src.split_whitespace().next().unwrap_or("");
    if src.is_empty() || src.contains("://") || src.starts_with("//") || src.starts_with("data:") {
        return None;
    }
    let mut parts: Vec<String> = doc
        .parent()
        .map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    for part in src.split('/') {
        match part {
            ".." => {
                parts.pop()?;
            }
            "" | "." => {}
            p => parts.push(p.replace("%20", " ")),
        }
    }
    let path = parts
        .iter()
        .fold(root.to_path_buf(), |p, part| p.join(part));
    path.is_file().then_some(path)
}

/// The document's top-level pieces with their lines. Blocking (reads which pictures exist).
fn read_blocks(root: &Path, doc: &Path, text: &str) -> (Meta, Vec<Block>) {
    let prepared = md_text::prepare(text);
    let source = &prepared.markdown;
    let line_of = |at: usize| source[..at.min(source.len())].matches('\n').count() + 1;
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_MATH;
    let mut ranges = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    start = range.start;
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    ranges.push(start..range.end);
                }
            }
            _ if depth == 0 => ranges.push(range),
            _ => {}
        }
    }
    let mut blocks = Vec::new();
    let mut captions = prepared.captions.clone();
    for range in ranges {
        let line = line_of(range.start);
        let slice = source[range].trim_end().to_owned();
        let figure = prepared
            .figures
            .get(&line)
            .map(|(n, caption)| format!("Figure {n}: {caption}"));
        // captions of tables come just before the table's own line, or after it
        let piece = if let Some(code) = slice
            .strip_prefix("```mermaid")
            .or_else(|| slice.strip_prefix("~~~mermaid"))
        {
            let code = code.trim_end_matches(['`', '~']).trim().to_owned();
            let picture = mermaid_picture(root, &code);
            Piece::Mermaid(picture.is_file().then_some(picture), code)
        } else if figure.is_some() && slice.starts_with("![") {
            let alt = slice[2..].split(']').next().unwrap_or("").to_owned();
            let src = slice
                .split("](")
                .nth(1)
                .and_then(|s| s.split(')').next())
                .unwrap_or("");
            Piece::Picture(project_picture(root, doc, src), alt)
        } else if let Some(number) = prepared.equations.get(&line)
            && slice.starts_with("$$")
        {
            let tex = slice.trim_matches('$').trim().to_owned();
            Piece::Equation(tex, number.clone())
        } else {
            Piece::Text(slice)
        };
        // a caption whose line is before this block goes first
        let before: Vec<usize> = captions.keys().copied().filter(|l| *l < line).collect();
        let mut before = before;
        before.sort_unstable();
        for l in before {
            if let Some(caption) = captions.remove(&l) {
                blocks.push(Block {
                    line: l,
                    piece: Piece::Caption(caption),
                    figure: None,
                });
            }
        }
        blocks.push(Block {
            line,
            piece,
            figure,
        });
    }
    let mut rest: Vec<(usize, String)> = captions.into_iter().collect();
    rest.sort();
    blocks.extend(rest.into_iter().map(|(line, caption)| Block {
        line,
        piece: Piece::Caption(caption),
        figure: None,
    }));
    (prepared.meta, blocks)
}

impl MarkdownPreview {
    pub fn new(
        root: PathBuf,
        doc: PathBuf,
        editor: &Entity<EditorView>,
        typst: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let follow = cx.observe(editor, |this: &mut Self, editor, cx| {
            this.follow(&editor, cx);
        });
        let mut this = Self {
            root,
            doc,
            version: None,
            meta: Meta::default(),
            blocks: Vec::new(),
            scroll: ScrollHandle::new(),
            top_line: 0,
            maths: HashMap::new(),
            mermaid: HashMap::new(),
            typst,
            read_task: Task::ready(()),
            _subscriptions: vec![follow],
        };
        this.follow(editor, cx);
        this
    }

    /// The Typst that draws display maths.
    pub fn set_typst(&mut self, typst: PathBuf) {
        self.typst = Some(typst);
        self.maths.retain(|_, m| !matches!(m, Maths::Failed));
    }

    /// The document the preview shows.
    pub fn doc(&self) -> &Path {
        &self.doc
    }

    /// The editor changed: the text is read again (a moment after typing), the view follows its
    /// scroll.
    fn follow(&mut self, editor: &Entity<EditorView>, cx: &mut Context<Self>) {
        let (version, top, text) = {
            let view = editor.read(cx);
            let document = view.document().read(cx);
            let version = document.buffer().version();
            let text = (self.version != Some(version)).then(|| document.buffer().text());
            (version, view.top_line(), text)
        };
        if let Some(text) = text {
            self.version = Some(version);
            let (root, doc) = (self.root.clone(), self.doc.clone());
            let first = self.blocks.is_empty();
            self.read_task = cx.spawn(async move |this, cx| {
                if !first {
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;
                }
                let read = cx
                    .background_executor()
                    .spawn(async move { read_blocks(&root, &doc, &text) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    (this.meta, this.blocks) = read;
                    this.scroll_to_line(this.top_line);
                    cx.notify();
                });
            });
        }
        if top != self.top_line {
            self.top_line = top;
            self.scroll_to_line(top);
            cx.notify();
        }
    }

    /// Brings the block at the editor's top line to the top of the preview.
    fn scroll_to_line(&self, top: usize) {
        let header = usize::from(self.has_header());
        let at = self
            .blocks
            .iter()
            .rposition(|b| b.line <= top + 1)
            .map_or(0, |ix| ix + header);
        if top == 0 {
            self.scroll.scroll_to_item(0);
        } else {
            self.scroll.scroll_to_top_of_item(at);
        }
    }

    fn has_header(&self) -> bool {
        !self.meta.title.is_empty() || !self.meta.authors.is_empty() || !self.meta.date.is_empty()
    }

    /// Draws `tex` once: a display formula, or by its [`markdown::inline_key`] one in a sentence.
    fn draw_maths(&mut self, tex: &str, colour: &str, cx: &mut Context<Self>) {
        let key = format!("{colour}{tex}");
        let (tex, inline) = match tex.strip_prefix('\0') {
            Some(tex) => (tex, true),
            None => (tex, false),
        };
        if self.maths.contains_key(&key) {
            return;
        }
        let Some(typst) = self.typst.clone() else {
            self.maths.insert(key, Maths::Failed);
            return;
        };
        self.maths.insert(key.clone(), Maths::Drawing);
        let (tex, colour) = (tex.to_owned(), colour.to_owned());
        let drawing = cx.background_executor().spawn(async move {
            let typst_maths = crate::assistant::maths::tex_to_typst(&tex)
                .ok_or_else(|| "not translated".to_owned())?;
            let document = if inline {
                crate::assistant::maths::inline_document(&typst_maths, &colour)
            } else {
                crate::assistant::maths::document(&typst_maths, &colour)
            };
            crate::assistant::maths::render(&typst, &document)
        });
        cx.spawn(async move |this, cx| {
            let state = match drawing.await {
                Ok(svg) => crate::assistant::maths::svg_size(&svg).map_or(Maths::Failed, |size| {
                    Maths::Ready(
                        Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Svg, svg)),
                        size,
                    )
                }),
                Err(_) => Maths::Failed,
            };
            let _ = this.update(cx, |this, cx| {
                this.maths.insert(key, state);
                cx.notify();
            });
        })
        .detach();
    }
}

impl MarkdownPreview {
    /// Draws a Mermaid block without a kept picture once, into the picture a compile keeps.
    fn draw_mermaid_block(&mut self, code: &str, cx: &mut Context<Self>) {
        if self.mermaid.contains_key(code) {
            return;
        }
        self.mermaid.insert(code.to_owned(), None);
        let picture = mermaid_picture(&self.root, code);
        let (source, keep) = (code.to_owned(), picture.clone());
        let drawing = cx.background_executor().spawn(async move {
            spectrum_diagram::studios::graphs::mermaid::draw_png(&source)
                .and_then(|png| spectrum_core::write_atomic(&keep, &png).map_err(|e| e.to_string()))
        });
        let code = code.to_owned();
        cx.spawn(async move |this, cx| {
            let drawn = drawing.await;
            let _ = this.update(cx, |this, cx| {
                match drawn {
                    Ok(()) => {
                        this.mermaid.remove(&code);
                        for block in &mut this.blocks {
                            if matches!(&block.piece, Piece::Mermaid(None, c) if *c == code) {
                                block.piece = Piece::Mermaid(Some(picture.clone()), code.clone());
                            }
                        }
                    }
                    Err(why) => {
                        this.mermaid.insert(code, Some(why));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for MarkdownPreview {
    #[allow(clippy::too_many_lines, reason = "each kind of block, in one place")]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let colour = crate::assistant::hex_of(theme.text);
        // every formula in view is drawn once
        let mut wanted: Vec<String> = Vec::new();
        let parsed: Vec<Option<Vec<markdown::Block>>> = self
            .blocks
            .iter()
            .map(|b| match &b.piece {
                Piece::Text(text) => {
                    let blocks = markdown::parse(text);
                    wanted.extend(markdown::display_maths(&blocks));
                    wanted.extend(
                        markdown::inline_maths(&blocks)
                            .iter()
                            .map(|tex| markdown::inline_key(tex)),
                    );
                    Some(blocks)
                }
                Piece::Equation(tex, _) => {
                    wanted.push(tex.clone());
                    None
                }
                _ => None,
            })
            .collect();
        for tex in &wanted {
            self.draw_maths(tex, &colour, cx);
        }
        let undrawn: Vec<String> = self
            .blocks
            .iter()
            .filter_map(|b| match &b.piece {
                Piece::Mermaid(None, code) => Some(code.clone()),
                _ => None,
            })
            .collect();
        for code in &undrawn {
            self.draw_mermaid_block(code, cx);
        }
        let maths = |tex: &str| match self.maths.get(&format!("{colour}{tex}")) {
            Some(Maths::Ready(image, size)) => MathsView::Image(image.clone(), *size),
            _ => MathsView::Source,
        };
        let caption = |text: String| {
            div()
                .pt(px(4.))
                .flex()
                .justify_center()
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(text)
        };
        let mut children: Vec<AnyElement> = Vec::new();
        if self.has_header() {
            children.push(
                div()
                    .id("md-title")
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .when(!self.meta.title.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.meta.title.clone()),
                        )
                    })
                    .when(!self.meta.authors.is_empty(), |d| {
                        d.child(div().child(self.meta.authors.join(", ")))
                    })
                    .when(!self.meta.date.is_empty(), |d| {
                        d.child(
                            div()
                                .text_color(theme.text_secondary)
                                .child(self.meta.date.clone()),
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, e: &gpui_kit::MouseDownEvent, _, cx| {
                            if e.click_count == 2 {
                                cx.emit(MarkdownPreviewEvent::GoToLine(1));
                            }
                        }),
                    )
                    .into_any_element(),
            );
        }
        for (ix, (block, parsed)) in self.blocks.iter().zip(parsed).enumerate() {
            let line = block.line;
            let body: AnyElement = match (&block.piece, parsed) {
                (Piece::Text(_), Some(blocks)) => div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(markdown::render(
                        &format!("md-{ix}"),
                        &blocks,
                        &theme,
                        &maths,
                    ))
                    .into_any_element(),
                (Piece::Picture(Some(path), _) | Piece::Mermaid(Some(path), _), _) => div()
                    .flex()
                    .justify_center()
                    .child(
                        img(path.clone())
                            .w_full()
                            .h(px(240.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element(),
                (Piece::Picture(None, alt), _) => div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.text_tertiary)
                    .child(if alt.is_empty() {
                        "Picture".to_owned()
                    } else {
                        alt.clone()
                    })
                    .into_any_element(),
                (Piece::Mermaid(None, code), _) => div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(markdown::render(
                        &format!("md-{ix}"),
                        &[markdown::Block::Code {
                            lang: "mermaid".into(),
                            text: code.clone(),
                        }],
                        &theme,
                        &maths,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(match self.mermaid.get(code) {
                                Some(Some(why)) => {
                                    format!("Mermaid couldn’t draw this diagram: {why}")
                                }
                                _ => "Drawing this diagram with Mermaid…".to_owned(),
                            }),
                    )
                    .into_any_element(),
                (Piece::Equation(tex, number), _) => div()
                    .flex()
                    .items_center()
                    .child(div().flex_1().min_w_0().children(markdown::render(
                        &format!("md-{ix}"),
                        &[markdown::Block::Maths(tex.clone())],
                        &theme,
                        &maths,
                    )))
                    .child(
                        div()
                            .flex_none()
                            .text_color(theme.text_secondary)
                            .child(format!("({number})")),
                    )
                    .into_any_element(),
                (Piece::Caption(text), _) => caption(text.clone()).into_any_element(),
                (Piece::Text(_), None) => div().into_any_element(),
            };
            children.push(
                div()
                    .id(("md-block", ix))
                    .flex()
                    .flex_col()
                    .child(body)
                    .children(block.figure.clone().map(caption))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |_, e: &gpui_kit::MouseDownEvent, _, cx| {
                            if e.click_count == 2 {
                                cx.emit(MarkdownPreviewEvent::GoToLine(line));
                            }
                        }),
                    )
                    .into_any_element(),
            );
        }
        let empty = children.is_empty();
        div()
            .id("md-preview")
            .size_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .bg(theme.bg_subtle)
            .p(px(12.))
            .child(
                div()
                    .w_full()
                    .max_w(px(760.))
                    .mx_auto()
                    .p(px(24.))
                    .rounded(px(12.))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .text_color(theme.text)
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .when(empty, |d| {
                        d.child(
                            div()
                                .text_color(theme.text_tertiary)
                                .child(SharedString::from("Nothing to preview yet.")),
                        )
                    })
                    .children(children),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_keep_their_source_lines_and_figures() {
        let root = std::env::temp_dir();
        let text = "# Title\n\nSome text.\n\n![A cat](cat.png)\n\n$$ x^2 $$ {#eq:sq}\n\n```mermaid\ngraph TD; A-->B\n```\n";
        let (_, blocks) = read_blocks(&root, Path::new("notes/doc.md"), text);
        let lines: Vec<usize> = blocks.iter().map(|b| b.line).collect();
        assert_eq!(lines, [1, 3, 5, 7, 9]);
        assert!(matches!(&blocks[2].piece, Piece::Picture(None, alt) if alt == "A cat"));
        assert_eq!(blocks[2].figure.as_deref(), Some("Figure 1: A cat"));
        assert!(matches!(&blocks[3].piece, Piece::Equation(tex, n) if tex == "x^2" && n == "1"));
        assert!(
            matches!(&blocks[4].piece, Piece::Mermaid(None, code) if code == "graph TD; A-->B")
        );
    }

    #[test]
    fn pictures_resolve_from_the_documents_folder_inside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("figs")).unwrap();
        std::fs::write(dir.path().join("figs/a b.png"), b"x").unwrap();
        let doc = Path::new("chapters/one.md");
        assert_eq!(
            project_picture(dir.path(), doc, "../figs/a%20b.png"),
            Some(dir.path().join("figs").join("a b.png"))
        );
        assert_eq!(project_picture(dir.path(), doc, "../../escape.png"), None);
        assert_eq!(
            project_picture(dir.path(), doc, "https://x.org/a.png"),
            None
        );
        let mermaid = mermaid_picture(dir.path(), "graph TD;\n  A-->B");
        assert_eq!(mermaid, mermaid_picture(dir.path(), "graph TD; A-->B"));
    }

    #[test]
    fn a_compile_draws_the_mermaid_blocks_of_the_document_and_its_includes_once() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("notes")).unwrap();
        std::fs::write(
            dir.path().join("notes/main.md"),
            "---\ninclude: part.md\n---\n\n```mermaid\ngraph TD; A-->B\n```\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("notes/part.md"),
            "Text.\n\n```{.mermaid caption=\"Bad\"}\nnot a diagram\n```\n",
        )
        .unwrap();
        let calls = std::cell::Cell::new(0);
        let draw = |code: &str| {
            calls.set(calls.get() + 1);
            if code.starts_with("graph") {
                Ok(b"png".to_vec())
            } else {
                Err("Parse error".to_owned())
            }
        };
        let warnings = draw_mermaid(dir.path(), Path::new("notes/main.md"), &draw);
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings[0].path.as_deref(),
            Some(Path::new("notes/part.md"))
        );
        assert_eq!(warnings[0].line, Some(3));
        assert!(warnings[0].message.ends_with("Parse error"));
        assert_eq!(
            std::fs::read(mermaid_picture(dir.path(), "graph TD; A-->B")).unwrap(),
            b"png"
        );
        // a kept picture isn't drawn again
        draw_mermaid(dir.path(), Path::new("notes/main.md"), &draw);
        assert_eq!(calls.get(), 3);
    }
}
