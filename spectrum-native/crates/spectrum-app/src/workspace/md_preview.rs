//! The live preview of a Markdown document, in the PDF's place (2.8's `MarkdownPreview`): drawn
//! from the text as it is typed, with display maths drawn by the bundled Typst (the Assistant's
//! maths), references numbered, the project's pictures and Mermaid diagrams (the picture Spectrum
//! keeps for each in `.spectrum/mermaid`). It follows the editor's scroll, and a double click goes
//! to the line. The PDF stays the document; this is for writing.

use super::md_text::{self, Meta};
use crate::assistant::markdown::{self, MathsView};
use gpui_kit::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ObjectFit, ParentElement, Render, ScrollHandle, StatefulInteractiveElement,
    Styled, StyledImage, Subscription, Task, Window, div, img, prelude::*, px,
};
use pulldown_cmark::{Event, Options, Parser};
use spectrum_editor::EditorView;
use spectrum_i18n::editor::Key as T;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{tr, tr_fill};
use std::collections::{HashMap, HashSet};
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
    Text(Vec<markdown::Block>),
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
    /// The document's formulas in its order, each with its block's line.
    formulas: Vec<(usize, String)>,
    /// The formulas drawn or being drawn, in `colour`.
    maths: HashMap<String, Maths>,
    colour: String,
    /// How many formulas are being drawn.
    at_work: usize,
    /// Mermaid blocks that Mermaid couldn't draw (why), by their code.
    mermaid: HashMap<String, String>,
    mermaid_task: Task<()>,
    /// Mermaid's command line, a process for each picture; a test's stand-in.
    draw_mermaid: fn(&str) -> Result<Vec<u8>, String>,
    /// The Mermaid pictures made here, by their code: one the text no longer has goes.
    drew: Vec<(String, PathBuf)>,
    typst: Option<PathBuf>,
    read_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// How many formulas are drawn at once.
const AT_ONCE: usize = 4;
/// How long typing rests before a changed Mermaid block is drawn.
const MERMAID_PAUSE: Duration = Duration::from_secs(1);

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
                    message: spectrum_core::notice_fill(T::MdMermaidFailed, &[("why", &why)]),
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
            Piece::Text(markdown::parse(&slice))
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

/// Every formula of the blocks: a display one as it is, one in a sentence by its [`markdown::inline_key`].
fn formulas_of(blocks: &[Block]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for block in blocks {
        match &block.piece {
            Piece::Text(parsed) => {
                let inline = markdown::inline_maths(parsed);
                let inline = inline.iter().map(|tex| markdown::inline_key(tex));
                let all = markdown::display_maths(parsed).into_iter().chain(inline);
                found.extend(all.map(|tex| (block.line, tex)));
            }
            Piece::Equation(tex, _) => found.push((block.line, tex.clone())),
            _ => {}
        }
    }
    found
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
            formulas: Vec::new(),
            maths: HashMap::new(),
            colour: String::new(),
            at_work: 0,
            mermaid: HashMap::new(),
            mermaid_task: Task::ready(()),
            draw_mermaid: spectrum_diagram::studios::graphs::mermaid::draw_png,
            drew: Vec::new(),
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
                    this.formulas = formulas_of(&this.blocks);
                    let wanted: HashSet<&str> =
                        this.formulas.iter().map(|(_, tex)| tex.as_str()).collect();
                    this.maths.retain(|tex, _| wanted.contains(tex.as_str()));
                    this.draw_diagrams(first, cx);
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

    /// Draws the formulas that aren't yet, a few at a time and those from the editor's top line on first: each
    /// is a Typst process.
    fn draw_formulas(&mut self, cx: &mut Context<Self>) {
        while self.at_work < AT_ONCE {
            let shown = self.formulas.iter().position(|(l, _)| *l > self.top_line);
            let (before, after) = self.formulas.split_at(shown.unwrap_or(0));
            let next = after
                .iter()
                .chain(before.iter().rev())
                .find(|(_, tex)| !self.maths.contains_key(tex));
            let Some(tex) = next.map(|(_, tex)| tex.clone()) else {
                break;
            };
            self.draw_maths(tex, cx);
        }
    }

    /// Draws one formula of the list.
    fn draw_maths(&mut self, key: String, cx: &mut Context<Self>) {
        let (tex, inline) = match key.strip_prefix('\0') {
            Some(tex) => (tex.to_owned(), true),
            None => (key.clone(), false),
        };
        let Some(typst) = self.typst.clone() else {
            self.maths.insert(key, Maths::Failed);
            return;
        };
        self.maths.insert(key.clone(), Maths::Drawing);
        self.at_work += 1;
        let colour = self.colour.clone();
        let drawn_in = colour.clone();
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
                this.at_work -= 1;
                // gone from the text, or for another theme: let go
                if this.colour == drawn_in && this.maths.contains_key(&key) {
                    this.maths.insert(key, state);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl MarkdownPreview {
    /// Draws the Mermaid blocks without a kept picture, one after another, into the pictures a compile keeps:
    /// at once when the document opens, else after a pause in the typing. A picture made here whose block has
    /// changed since is removed (a compile draws it again if another document has it).
    fn draw_diagrams(&mut self, first: bool, cx: &mut Context<Self>) {
        let codes: HashSet<&str> = self
            .blocks
            .iter()
            .filter_map(|b| match &b.piece {
                Piece::Mermaid(_, code) => Some(code.as_str()),
                _ => None,
            })
            .collect();
        self.mermaid.retain(|code, _| codes.contains(code.as_str()));
        let gone: Vec<PathBuf> = self
            .drew
            .extract_if(.., |(code, _)| !codes.contains(code.as_str()))
            .map(|(_, picture)| picture)
            .collect();
        let undrawn: Vec<String> = self
            .blocks
            .iter()
            .filter_map(|b| match &b.piece {
                Piece::Mermaid(None, code) if !self.mermaid.contains_key(code) => {
                    Some(code.clone())
                }
                _ => None,
            })
            .collect();
        if gone.is_empty() && undrawn.is_empty() {
            self.mermaid_task = Task::ready(());
            return;
        }
        let (root, draw) = (self.root.clone(), self.draw_mermaid);
        self.mermaid_task = cx.spawn(async move |this, cx| {
            let background = cx.background_executor().clone();
            background
                .spawn(async move {
                    for picture in gone {
                        let _ = std::fs::remove_file(picture);
                    }
                })
                .await;
            if !first {
                background.timer(MERMAID_PAUSE).await;
            }
            for code in undrawn {
                let picture = mermaid_picture(&root, &code);
                let (source, keep) = (code.clone(), picture.clone());
                let drawn = background
                    .spawn(async move {
                        draw(&source).and_then(|png| {
                            spectrum_core::write_atomic(&keep, &png).map_err(|e| e.to_string())
                        })
                    })
                    .await;
                let kept = this.update(cx, |this, cx| {
                    match drawn {
                        Ok(()) => {
                            for block in &mut this.blocks {
                                if matches!(&block.piece, Piece::Mermaid(None, c) if *c == code) {
                                    block.piece =
                                        Piece::Mermaid(Some(picture.clone()), code.clone());
                                }
                            }
                            this.drew.push((code, picture));
                        }
                        Err(why) => {
                            this.mermaid.insert(code, why);
                        }
                    }
                    cx.notify();
                });
                if kept.is_err() {
                    break;
                }
            }
        });
    }
}

impl Render for MarkdownPreview {
    #[allow(clippy::too_many_lines, reason = "each kind of block, in one place")]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let colour = crate::assistant::hex_of(theme.text);
        if self.colour != colour {
            self.colour = colour;
            self.maths.clear();
        }
        self.draw_formulas(cx);
        let maths = |tex: &str| match self.maths.get(tex) {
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
        for (ix, block) in self.blocks.iter().enumerate() {
            let line = block.line;
            let body: AnyElement = match &block.piece {
                Piece::Text(blocks) => div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(markdown::render(
                        &format!("md-{ix}"),
                        blocks,
                        &theme,
                        &maths,
                        None,
                    ))
                    .into_any_element(),
                Piece::Picture(Some(path), _) | Piece::Mermaid(Some(path), _) => div()
                    .flex()
                    .justify_center()
                    .child(
                        img(path.clone())
                            // as wide as the pane, and no taller than that makes it
                            .w_full()
                            .h_full()
                            .max_h(px(240.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element(),
                Piece::Picture(None, alt) => div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.text_tertiary)
                    .child(if alt.is_empty() {
                        tr(cx, T::MdPicture).to_owned()
                    } else {
                        alt.clone()
                    })
                    .into_any_element(),
                Piece::Mermaid(None, code) => div()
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
                        None,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(match self.mermaid.get(code) {
                                Some(why) => tr_fill(cx, T::MdMermaidFailed, &[("why", why)]),
                                _ => tr(cx, T::MdMermaidDrawing).to_owned(),
                            }),
                    )
                    .into_any_element(),
                Piece::Equation(tex, number) => div()
                    .flex()
                    .items_center()
                    .child(div().flex_1().min_w_0().children(markdown::render(
                        &format!("md-{ix}"),
                        &[markdown::Block::Maths(tex.clone())],
                        &theme,
                        &maths,
                        None,
                    )))
                    .child(
                        div()
                            .flex_none()
                            .text_color(theme.text_secondary)
                            .child(format!("({number})")),
                    )
                    .into_any_element(),
                Piece::Caption(text) => caption(text.clone()).into_any_element(),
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
                                .child(tr(cx, T::MdNothingYet)),
                        )
                    })
                    .children(children),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::open;
    use gpui_kit::TestAppContext;

    /// workspace-30: with a stand-in for Typst.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn formulas_are_drawn_a_few_at_a_time_and_old_ones_let_go(cx: &mut TestAppContext) {
        let formulas = |n: std::ops::Range<usize>| {
            n.map(|n| format!("$$ x_{{{n}}} $$"))
                .collect::<Vec<_>>()
                .join("\n\n")
        };
        let mut t = open(&[("notes.md", &formulas(0..40))], cx);
        let typst = t.root.join("typst.sh");
        std::fs::write(
            &typst,
            "#!/bin/sh\ncat > /dev/null\necho '<svg width=\"9pt\" height=\"9pt\"></svg>'\n",
        )
        .unwrap();
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&typst, mode).unwrap();
        let editor = t.update(|w, _, _| w.editor()).unwrap();
        let root = t.root.clone();
        let preview = t.cx.update(|window, cx| {
            let preview = cx
                .new(|cx| MarkdownPreview::new(root, "notes.md".into(), &editor, Some(typst), cx));
            let shown = preview.clone();
            window.replace_root(cx, |window, cx| {
                gpui_kit::base::Root::new(shown, window, cx)
            });
            preview
        });
        let drawn = |p: &MarkdownPreview| {
            p.maths
                .values()
                .filter(|m| matches!(m, Maths::Ready(..)))
                .count()
        };
        let seen = preview.clone();
        t.wait("the text", move |_, cx| !seen.read(cx).formulas.is_empty());
        t.cx.update(|_, cx| {
            preview.update(cx, |p, cx| {
                p.maths.clear();
                p.draw_formulas(cx);
                assert!(
                    p.at_work > 0 && p.at_work <= AT_ONCE,
                    "{} at once",
                    p.at_work
                );
            });
        });
        let seen = preview.clone();
        t.wait("the formulas", move |_, cx| drawn(seen.read(cx)) == 40);
        // the text has two of them left
        t.update(|w, _, cx| {
            super::super::documents::replace_text(&w.docs[0].document, &formulas(0..2), cx);
        });
        let seen = preview.clone();
        t.wait("the old formulas to go", move |_, cx| {
            seen.read(cx).maths.len() == 2
        });
    }

    /// workspace-30
    #[gpui_kit::test]
    fn a_diagram_being_typed_leaves_no_pictures(cx: &mut TestAppContext) {
        let block = |end: &str| format!("```mermaid\ngraph TD; A-->{end}\n```\n");
        let mut t = open(&[("notes.md", &block("B"))], cx);
        let editor = t.update(|w, _, _| w.editor()).unwrap();
        let root = t.root.clone();
        let preview = t.cx.update(|window, cx| {
            let preview = cx.new(|cx| {
                let mut p = MarkdownPreview::new(root, "notes.md".into(), &editor, None, cx);
                p.draw_mermaid = |_| Ok(b"png".to_vec());
                p
            });
            let shown = preview.clone();
            window.replace_root(cx, |window, cx| {
                gpui_kit::base::Root::new(shown, window, cx)
            });
            preview
        });
        let has = |p: &MarkdownPreview, end: &str| {
            let end = format!("-->{end}");
            p.blocks
                .iter()
                .any(|b| matches!(&b.piece, Piece::Mermaid(Some(_), code) if code.ends_with(&end)))
        };
        let seen = preview.clone();
        t.wait("the first picture", move |_, cx| has(seen.read(cx), "B"));
        for end in ["Be", "Bee", "Beef"] {
            t.update(|w, _, cx| {
                super::super::documents::replace_text(&w.docs[0].document, &block(end), cx);
            });
            // longer than a pause between words
            for _ in 0..30 {
                t.cx.run_until_parked();
                t.cx.executor().advance_clock(Duration::from_millis(10));
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let seen = preview.clone();
        t.wait("the last picture", move |_, cx| has(seen.read(cx), "Beef"));
        let kept = std::fs::read_dir(t.root.join(".spectrum/mermaid"))
            .unwrap()
            .count();
        assert_eq!(kept, 1, "pictures nothing names stay");
    }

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
