//! The Assistant's answers as GPUI blocks (the plan's Simplification Matrix: pulldown-cmark, not a web
//! view): headings, paragraphs with emphasis, code and links, lists, quotes, tables, code blocks
//! highlighted by the editor's grammars, and display maths drawn once to an image.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, FontStyle, FontWeight, HighlightStyle, InteractiveText, IntoElement, ParentElement,
    SharedString, StrikethroughStyle, Styled, StyledText, UnderlineStyle, div, prelude::*, px,
};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use spectrum_editor::{Buffer, HighlightRole, HighlightSpan, Language, Syntax};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{CopyButton, IconLabel as _};

use crate::memo::{Memo, memo};

/// How a stretch of a paragraph looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    Bold,
    Italic,
    Strike,
    Code,
    Link,
    Maths,
}

/// A paragraph's text with its looks and links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Inline {
    pub text: String,
    pub looks: Vec<(Range<usize>, Look)>,
    pub links: Vec<(Range<usize>, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block {
    Paragraph(Inline),
    Heading(u8, Inline),
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Code {
        lang: String,
        text: String,
    },
    Quote(Vec<Block>),
    Table {
        head: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
    Maths(String),
    Rule,
}

/// One line of [`dollar_maths`]: a backslash takes the character after it with it (`\\[6pt]` ends a matrix's
/// row), and what is between backticks is code.
fn dollar_line(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(at) = rest.find(['\\', '`']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let mut take = 1;
        if rest.starts_with('`') {
            let ticks = rest.len() - rest.trim_start_matches('`').len();
            // to the next run of as many backticks; without one they are only characters
            take = ticks;
            let mut from = ticks;
            while let Some(next) = rest[from..].find('`') {
                let start = from + next;
                let run = rest.len() - start - rest[start..].trim_start_matches('`').len();
                from = start + run;
                if run == ticks {
                    take = from;
                    break;
                }
            }
        } else if let Some(next) = rest[1..].chars().next() {
            take += next.len_utf8();
            let dollars = match next {
                '[' | ']' => "$$",
                '(' | ')' => "$",
                _ => "",
            };
            if !dollars.is_empty() {
                out.push_str(dollars);
                rest = &rest[take..];
                continue;
            }
        }
        out.push_str(&rest[..take]);
        rest = &rest[take..];
    }
    out.push_str(rest);
}

/// `\[…\]` and `\(…\)` as the dollar signs pulldown-cmark knows, outside code.
fn dollar_maths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fenced = false;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            out.push_str(line);
        } else {
            dollar_line(line, &mut out);
        }
    }
    out
}

enum Open {
    Blocks(Vec<Block>),
    List(Option<u64>, Vec<Vec<Block>>),
    Code(String, String),
    Table(Vec<Inline>, Vec<Vec<Inline>>, Vec<Inline>),
}

struct Builder {
    stack: Vec<Open>,
    /// The paragraph, heading (with its level) or table cell being written.
    current: Option<(Inline, Option<u8>)>,
    /// Where each open look and link began in the paragraph's text.
    looks: Vec<(usize, Look, Option<String>)>,
}

impl Builder {
    fn push_block(&mut self, block: Block) {
        match self.stack.last_mut() {
            Some(Open::Blocks(blocks)) => blocks.push(block),
            Some(Open::List(_, items)) => {
                if items.is_empty() {
                    items.push(Vec::new());
                }
                if let Some(item) = items.last_mut() {
                    item.push(block);
                }
            }
            _ => {}
        }
    }

    /// The paragraph being written, opening one where text arrives without one (a tight list's item).
    fn inline(&mut self) -> &mut Inline {
        &mut self
            .current
            .get_or_insert_with(|| (Inline::default(), None))
            .0
    }

    fn close_inline(&mut self) {
        if let Some((inline, level)) = self
            .current
            .take()
            .filter(|(i, _)| !i.text.trim().is_empty())
        {
            let block = match level {
                Some(level) => Block::Heading(level, inline),
                None => Block::Paragraph(inline),
            };
            self.push_block(block);
        }
    }

    fn open_look(&mut self, look: Look, url: Option<String>) {
        let at = self.inline().text.len();
        self.looks.push((at, look, url));
    }

    fn text(&mut self, text: &str, look: Option<Look>) {
        let inline = self.inline();
        let start = inline.text.len();
        inline.text.push_str(text);
        if let Some(look) = look {
            let end = inline.text.len();
            inline.looks.push((start..end, look));
        }
    }
}

/// The blocks of a Markdown answer.
// one arm per Markdown event, read top to bottom
#[allow(clippy::too_many_lines)]
pub(crate) fn parse(markdown: &str) -> Vec<Block> {
    let source = dollar_maths(markdown);
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_MATH;
    let mut b = Builder {
        stack: vec![Open::Blocks(Vec::new())],
        current: None,
        looks: Vec::new(),
    };
    for event in Parser::new_ext(&source, options) {
        match event {
            Event::Start(Tag::Paragraph) => {
                b.close_inline();
                b.current = Some((Inline::default(), None));
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                };
                b.close_inline();
                b.current = Some((Inline::default(), Some(level)));
            }
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) => b.close_inline(),
            Event::Start(Tag::List(start)) => {
                b.close_inline();
                b.stack.push(Open::List(start, Vec::new()));
            }
            Event::Start(Tag::Item) => {
                if let Some(Open::List(_, items)) = b.stack.last_mut() {
                    items.push(Vec::new());
                }
            }
            Event::End(TagEnd::List(_)) => {
                b.close_inline();
                if let Some(Open::List(start, items)) = b.stack.pop() {
                    b.push_block(Block::List { start, items });
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                b.close_inline();
                b.stack.push(Open::Blocks(Vec::new()));
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                b.close_inline();
                if let Some(Open::Blocks(blocks)) = b.stack.pop() {
                    b.push_block(Block::Quote(blocks));
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                b.close_inline();
                let lang = match kind {
                    pulldown_cmark::CodeBlockKind::Fenced(lang) => lang.to_string(),
                    pulldown_cmark::CodeBlockKind::Indented => String::new(),
                };
                b.stack.push(Open::Code(lang, String::new()));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(Open::Code(lang, text)) = b.stack.pop() {
                    let text = text.strip_suffix('\n').unwrap_or(&text).to_owned();
                    b.push_block(Block::Code { lang, text });
                }
            }
            Event::Start(Tag::Table(_)) => {
                b.close_inline();
                b.stack
                    .push(Open::Table(Vec::new(), Vec::new(), Vec::new()));
            }
            Event::End(TagEnd::TableHead) => {
                if let Some(Open::Table(head, _, cells)) = b.stack.last_mut() {
                    *head = std::mem::take(cells);
                }
            }
            Event::Start(Tag::TableCell) => b.current = None,
            Event::End(TagEnd::TableCell) => {
                let cell = b
                    .current
                    .take()
                    .map(|(inline, _)| inline)
                    .unwrap_or_default();
                if let Some(Open::Table(_, _, cells)) = b.stack.last_mut() {
                    cells.push(cell);
                }
            }
            Event::End(TagEnd::TableRow) => {
                if let Some(Open::Table(_, rows, cells)) = b.stack.last_mut() {
                    rows.push(std::mem::take(cells));
                }
            }
            Event::End(TagEnd::Table) => {
                if let Some(Open::Table(head, rows, _)) = b.stack.pop() {
                    b.push_block(Block::Table { head, rows });
                }
            }
            Event::Start(Tag::Emphasis) => b.open_look(Look::Italic, None),
            Event::Start(Tag::Strong) => b.open_look(Look::Bold, None),
            Event::Start(Tag::Strikethrough) => b.open_look(Look::Strike, None),
            Event::Start(Tag::Link { dest_url, .. }) => {
                b.open_look(Look::Link, Some(dest_url.to_string()));
            }
            Event::End(
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link,
            ) => {
                if let Some((start, look, url)) = b.looks.pop() {
                    let inline = b.inline();
                    let range = start..inline.text.len();
                    inline.looks.push((range.clone(), look));
                    if let Some(url) = url {
                        inline.links.push((range, url));
                    }
                }
            }
            Event::Text(text) => {
                if let Some(Open::Code(_, code)) = b.stack.last_mut() {
                    code.push_str(&text);
                } else {
                    b.text(&text, None);
                }
            }
            Event::Code(code) => b.text(&code, Some(Look::Code)),
            Event::InlineMath(tex) => b.text(&tex, Some(Look::Maths)),
            Event::DisplayMath(tex) => {
                b.close_inline();
                b.push_block(Block::Maths(tex.trim().to_owned()));
            }
            Event::SoftBreak => b.text(" ", None),
            Event::HardBreak => b.text("\n", None),
            Event::Rule => {
                b.close_inline();
                b.push_block(Block::Rule);
            }
            Event::Html(html) | Event::InlineHtml(html) => b.text(&html, None),
            _ => {}
        }
    }
    b.close_inline();
    while b.stack.len() > 1 {
        match b.stack.pop() {
            Some(Open::List(start, items)) => b.push_block(Block::List { start, items }),
            Some(Open::Blocks(blocks)) => b.push_block(Block::Quote(blocks)),
            Some(Open::Code(lang, text)) => b.push_block(Block::Code { lang, text }),
            Some(Open::Table(head, rows, _)) => b.push_block(Block::Table { head, rows }),
            None => {}
        }
    }
    match b.stack.pop() {
        Some(Open::Blocks(blocks)) => blocks,
        _ => Vec::new(),
    }
}

/// What a display formula looks like now: its image, or its source while it's drawn or when it
/// can't be.
pub(crate) enum MathsView {
    /// The picture and its width and height in pixels.
    Image(std::sync::Arc<gpui_kit::Image>, (f32, f32)),
    Source,
}

fn highlights(inline: &Inline, theme: &SpectrumTheme) -> Vec<(Range<usize>, HighlightStyle)> {
    inline
        .looks
        .iter()
        .map(|(range, look)| {
            let style = match look {
                Look::Bold => HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..HighlightStyle::default()
                },
                Look::Italic => HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    ..HighlightStyle::default()
                },
                Look::Strike => HighlightStyle {
                    strikethrough: Some(StrikethroughStyle {
                        thickness: px(1.),
                        color: Some(theme.text_secondary),
                    }),
                    ..HighlightStyle::default()
                },
                Look::Code => HighlightStyle {
                    background_color: Some(theme.bg_subtle),
                    color: Some(theme.text),
                    ..HighlightStyle::default()
                },
                Look::Link => HighlightStyle {
                    color: Some(theme.accent),
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(theme.accent.opacity(0.5)),
                        wavy: false,
                    }),
                    ..HighlightStyle::default()
                },
                Look::Maths => HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    color: Some(theme.purple),
                    ..HighlightStyle::default()
                },
            };
            (range.clone(), style)
        })
        .collect()
}

fn inline_element(id: SharedString, inline: &Inline, theme: &SpectrumTheme) -> AnyElement {
    let styled = StyledText::new(inline.text.clone()).with_highlights(highlights(inline, theme));
    if inline.links.is_empty() {
        return styled.into_any_element();
    }
    let ranges: Vec<Range<usize>> = inline.links.iter().map(|(r, _)| r.clone()).collect();
    let urls: Vec<String> = inline.links.iter().map(|(_, u)| u.clone()).collect();
    InteractiveText::new(id, styled)
        .on_click(ranges, move |ix, _, cx| {
            if let Some(url) = urls.get(ix)
                && (url.starts_with("https://") || url.starts_with("http://"))
            {
                cx.open_url(url);
            }
        })
        .into_any_element()
}

/// What `maths` is asked for to show an inline formula `tex` as a picture (a key no display formula has).
pub(crate) fn inline_key(tex: &str) -> String {
    format!("\0{tex}")
}

/// A paragraph whose inline formulas have pictures (the Markdown preview's): its words and pictures
/// flow as a line would. `None` when none has one, and the paragraph is text.
/// ponytail: a link in such a paragraph keeps its colour but isn't clicked; `InteractiveText` a word if missed
fn with_maths(
    id: &str,
    inline: &Inline,
    theme: &SpectrumTheme,
    maths: &dyn Fn(&str) -> MathsView,
) -> Option<AnyElement> {
    type Picture = (Range<usize>, std::sync::Arc<gpui_kit::Image>, (f32, f32));
    let pictures: Vec<Picture> = inline
        .looks
        .iter()
        .filter(|(_, look)| *look == Look::Maths)
        .filter_map(
            |(range, _)| match maths(&inline_key(&inline.text[range.clone()])) {
                MathsView::Image(image, size) => Some((range.clone(), image, size)),
                MathsView::Source => None,
            },
        )
        .collect();
    if pictures.is_empty() {
        return None;
    }
    let highlights = highlights(inline, theme);
    // a stretch of the text as its own words, each keeping its looks
    let words = |from: usize, to: usize, out: &mut Vec<AnyElement>| {
        let mut at = from;
        for word in inline.text[from..to].split_inclusive(' ') {
            let range = at..at + word.len();
            at = range.end;
            let looks: Vec<(Range<usize>, HighlightStyle)> = highlights
                .iter()
                .filter(|(r, _)| r.start < range.end && r.end > range.start)
                .map(|(r, style)| {
                    (
                        r.start.max(range.start) - range.start..r.end.min(range.end) - range.start,
                        *style,
                    )
                })
                .collect();
            out.push(
                StyledText::new(word.replace(' ', "\u{a0}"))
                    .with_highlights(looks)
                    .into_any_element(),
            );
        }
    };
    let mut pieces = Vec::new();
    let mut at = 0;
    for (range, image, (width, height)) in pictures {
        words(at, range.start, &mut pieces);
        pieces.push(
            gpui_kit::img(image)
                .w(px(width))
                .h(px(height))
                .into_any_element(),
        );
        at = range.end;
    }
    words(at, inline.text.len(), &mut pieces);
    Some(
        div()
            .id(SharedString::from(id.to_owned()))
            .flex()
            .flex_wrap()
            .items_center()
            .children(pieces)
            .into_any_element(),
    )
}

/// Every inline formula of `blocks`, as written.
pub(crate) fn inline_maths(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(inline) => out.extend(
                inline
                    .looks
                    .iter()
                    .filter(|(_, look)| *look == Look::Maths)
                    .map(|(range, _)| inline.text[range.clone()].to_owned()),
            ),
            Block::List { items, .. } => {
                for item in items {
                    out.extend(inline_maths(item));
                }
            }
            Block::Quote(inner) => out.extend(inline_maths(inner)),
            _ => {}
        }
    }
    out
}

/// The editor's grammar for a fence's language, if it has one.
fn fence_language(lang: &str) -> Option<Language> {
    match lang.trim().to_ascii_lowercase().as_str() {
        "latex" | "tex" => Some(Language::Latex),
        "typst" | "typ" => Some(Language::Typst),
        "markdown" | "md" => Some(Language::Markdown),
        "bibtex" | "bib" => Some(Language::Bibtex),
        _ => None,
    }
}

thread_local! {
    static PARSED: Memo<Rc<[Block]>> = RefCell::default();
    static CODE: Memo<Rc<[HighlightSpan]>> = RefCell::default();
}

/// [`parse`], kept between redraws.
pub(crate) fn parsed(text: &str) -> Rc<[Block]> {
    memo(&PARSED, text, || parse(text).into())
}

/// A code block's spans, kept between redraws: each needs a syntax tree of its own.
fn code_spans(lang: &str, text: &str) -> Rc<[HighlightSpan]> {
    let Some(language) = fence_language(lang) else {
        return Rc::default();
    };
    memo(&CODE, (lang, text), || {
        let buffer = Buffer::from_text(text);
        let mut syntax = Syntax::new(language, &buffer);
        syntax.parse(&buffer);
        syntax.highlight(&buffer, 0..buffer.len_lines()).into()
    })
}

fn code_highlights(
    lang: &str,
    text: &str,
    theme: &SpectrumTheme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let c = theme.editor();
    code_spans(lang, text)
        .iter()
        .map(|span| {
            use HighlightRole as R;
            let colour = match span.role {
                R::Comment | R::Strikethrough => c.comment,
                R::Command | R::Keyword | R::HeadingMarker | R::ListMarker | R::Escape => c.command,
                R::Environment | R::Field | R::Label => c.environment,
                R::Bracket => c.bracket,
                R::Math | R::MathDelimiter | R::Number | R::Constant | R::Placeholder => c.math,
                R::String | R::Code | R::Reference | R::Citation | R::Link => c.argument,
                _ => c.foreground,
            };
            (
                span.range.clone(),
                HighlightStyle {
                    color: Some(colour),
                    ..HighlightStyle::default()
                },
            )
        })
        .collect()
}

/// A quiet button that copies `text`, named `label` for its tooltip and for assistive tools.
pub(crate) fn copy_button(
    id: String,
    text: String,
    label: &'static str,
    theme: &SpectrumTheme,
) -> CopyButton {
    let hover = theme.bg_hover;
    let id = SharedString::from(id);
    CopyButton::new(
        id.clone(),
        text,
        12.,
        theme.text_tertiary,
        move |glyph, copy| {
            let name = id.to_string();
            div()
                .id(id)
                .debug_selector(move || name)
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(glyph)
                .icon_label(label)
                .on_click(move |e, window, cx| copy(e, window, cx))
                .into_any_element()
        },
    )
}

/// Draws blocks; `maths` says how each display formula looks now, and `copy` is the name of the button that
/// copies a code block, in an answer.
pub(crate) fn render(
    id: &str,
    blocks: &[Block],
    theme: &SpectrumTheme,
    maths: &dyn Fn(&str) -> MathsView,
    copy: Option<&'static str>,
) -> Vec<AnyElement> {
    blocks
        .iter()
        .enumerate()
        .map(|(ix, block)| render_block(&format!("{id}-{ix}"), block, theme, maths, copy))
        .collect()
}

fn code_block(
    id: &str,
    lang: &str,
    text: &str,
    theme: &SpectrumTheme,
    copy: Option<&'static str>,
) -> AnyElement {
    let code = div()
        .id(SharedString::from(id.to_owned()))
        .p(px(8.))
        .rounded(px(10.))
        .bg(theme.bg_code)
        .border_1()
        .border_color(theme.bg_code_border)
        .font_family(editor_font_family())
        .text_size(px(12.))
        .overflow_x_scroll()
        .child(
            StyledText::new(text.to_owned()).with_highlights(code_highlights(lang, text, theme)),
        );
    let Some(label) = copy else {
        return code.into_any_element();
    };
    div()
        .relative()
        // room for the button beside a line as long as the panel is wide
        .child(code.pr(px(32.)))
        .child(
            div()
                .absolute()
                .top(px(4.))
                .right(px(4.))
                .rounded(px(7.))
                .bg(theme.bg_code)
                .child(copy_button(
                    format!("{id}-copy"),
                    text.to_owned(),
                    label,
                    theme,
                )),
        )
        .into_any_element()
}

fn render_block(
    id: &str,
    block: &Block,
    theme: &SpectrumTheme,
    maths: &dyn Fn(&str) -> MathsView,
    copy: Option<&'static str>,
) -> AnyElement {
    match block {
        Block::Paragraph(inline) => match with_maths(id, inline, theme, maths) {
            Some(flow) => flow,
            None => div()
                .child(inline_element(id.to_owned().into(), inline, theme))
                .into_any_element(),
        },
        Block::Heading(level, inline) => div()
            .pt(px(4.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(match level {
                1 => 16.,
                2 => 15.,
                _ => 14.,
            }))
            .child(inline_element(id.to_owned().into(), inline, theme))
            .into_any_element(),
        Block::List { start, items } => div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(items.iter().enumerate().map(|(n, item)| {
                let marker = start.map_or_else(|| "•".to_owned(), |s| format!("{}.", s + n as u64));
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_none()
                            .text_color(theme.text_tertiary)
                            .child(marker),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .children(render(&format!("{id}-{n}"), item, theme, maths, copy)),
                    )
            }))
            .into_any_element(),
        Block::Code { lang, text } => code_block(id, lang, text, theme, copy),
        Block::Quote(blocks) => div()
            .pl(px(10.))
            .border_l_2()
            .border_color(theme.border_strong)
            .text_color(theme.text_secondary)
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(render(id, blocks, theme, maths, copy))
            .into_any_element(),
        Block::Table { head, rows } => {
            let row = |cells: &[Inline], n: usize, header: bool| {
                div()
                    .flex()
                    .when(header, |d| {
                        d.font_weight(FontWeight::SEMIBOLD)
                            .bg(theme.bg_subtle)
                            .rounded_t(px(9.))
                    })
                    .when(!header, |d| d.border_t_1().border_color(theme.border))
                    .children(cells.iter().enumerate().map(|(c, cell)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(6.))
                            .py(px(3.))
                            .child(inline_element(format!("{id}-{n}-{c}").into(), cell, theme))
                    }))
            };
            div()
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .overflow_hidden()
                .child(row(head, 0, true))
                .children(rows.iter().enumerate().map(|(n, r)| row(r, n + 1, false)))
                .into_any_element()
        }
        Block::Maths(tex) => match maths(tex) {
            MathsView::Image(image, (width, height)) => div()
                .flex()
                .justify_center()
                .py(px(2.))
                .child(gpui_kit::img(image).w(px(width)).h(px(height)).max_w_full())
                .into_any_element(),
            MathsView::Source => div()
                .p(px(8.))
                .rounded(px(10.))
                .bg(theme.bg_code)
                .font_family(editor_font_family())
                .text_size(px(12.))
                .text_color(theme.purple)
                .child(tex.clone())
                .into_any_element(),
        },
        Block::Rule => div().h(px(1.)).bg(theme.border).into_any_element(),
    }
}

/// The display formulas in blocks, in order.
pub(crate) fn display_maths(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Maths(tex) => out.push(tex.clone()),
            Block::List { items, .. } => {
                for item in items {
                    out.extend(display_maths(item));
                }
            }
            Block::Quote(inner) => out.extend(display_maths(inner)),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_formulas_are_found_in_paragraphs_lists_and_quotes() {
        let blocks = parse("Energy $E = mc^2$ and $x$.\n\n- a $y$\n\n> $z$\n\n$$ w $$\n");
        assert_eq!(inline_maths(&blocks), ["E = mc^2", "x", "y", "z"]);
        assert_ne!(inline_key("x"), "x");
        // no pictures yet: the paragraph stays plain text
        let theme = SpectrumTheme::new(
            spectrum_theme::ThemeMode::Light,
            spectrum_theme::ColourStyle::Spectrum,
            gpui_kit::WindowAppearance::Light,
        );
        let Block::Paragraph(inline) = &blocks[0] else {
            panic!("a paragraph")
        };
        assert!(with_maths("p", inline, &theme, &|_| MathsView::Source).is_none());
    }

    #[test]
    fn an_answer_becomes_blocks() {
        let blocks = parse(
            "## Fix\nUse **bold** and `\\cite`, see [docs](https://x.org).\n\n- one\n- two $x$\n\n```latex\n\\section{A}\n```\n\n\\[ \\frac{a}{b} \\]\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
        );
        assert!(matches!(&blocks[0], Block::Heading(2, i) if i.text == "Fix"));
        let Block::Paragraph(p) = &blocks[1] else {
            panic!("{blocks:?}")
        };
        assert_eq!(p.text, "Use bold and \\cite, see docs.");
        assert_eq!(p.links, vec![(24..28, "https://x.org".to_owned())]);
        assert!(p.looks.contains(&(4..8, Look::Bold)));
        let Block::List { start: None, items } = &blocks[2] else {
            panic!("{blocks:?}")
        };
        assert!(
            matches!(&items[1][0], Block::Paragraph(i) if i.looks == vec![(4..5, Look::Maths)])
        );
        assert_eq!(
            blocks[3],
            Block::Code {
                lang: "latex".into(),
                text: "\\section{A}".into()
            }
        );
        assert_eq!(blocks[4], Block::Maths("\\frac{a}{b}".into()));
        assert!(
            matches!(&blocks[5], Block::Table { head, rows } if head.len() == 2 && rows[0][1].text == "2")
        );
        assert_eq!(display_maths(&blocks), vec!["\\frac{a}{b}".to_owned()]);
    }

    /// panels-23
    #[test]
    fn a_rows_spacing_and_inline_code_are_no_maths_delimiters() {
        let blocks = parse("\\[ \\begin{matrix} a \\\\[6pt] b \\end{matrix} \\]\n");
        assert_eq!(
            blocks,
            [Block::Maths(
                "\\begin{matrix} a \\\\[6pt] b \\end{matrix}".into()
            )]
        );
        let blocks = parse("Write `\\(x\\)` or ``a ` \\[``, not \\(x\\) 中\\文 or \\` \\(y\\).\n");
        let Block::Paragraph(p) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(p.text, "Write \\(x\\) or a ` \\[, not x 中\\文 or ` y.");
        let maths = |(_, look): &&(Range<usize>, Look)| *look == Look::Maths;
        assert_eq!(p.looks.iter().filter(maths).count(), 2);
    }

    /// panels-19
    #[test]
    fn a_text_drawn_again_is_not_parsed_again() {
        let text = "Some *text*.\n\n```latex\n\\section{A}\n```\n";
        assert!(Rc::ptr_eq(&parsed(text), &parsed(text)));
        assert_eq!(&*parsed(text), parse(text).as_slice());
        let code = || code_spans("latex", "\\section{A}\nWords \\emph{x}.\n");
        assert_ne!(code().len(), 0);
        assert!(Rc::ptr_eq(&code(), &code()));
    }

    #[test]
    fn half_an_answer_still_parses() {
        let blocks = parse("Some text and a list:\n\n1. first\n2. sec");
        assert_eq!(blocks.len(), 2);
        assert!(matches!(&blocks[1], Block::List { start: Some(1), items } if items.len() == 2));
    }
}
