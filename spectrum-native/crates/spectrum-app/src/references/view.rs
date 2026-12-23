//! How the Reference Helper looks (Blueprint 6B): the Assistant | References Helper tags with the quick model
//! and Auto-insert `\cite` beside them; the STANDARD band (the nine standards as tags, the current one tinted
//! with its ▾, "✓ Auto-rewrites…"); then the resolve column (the box, Resolve to BibTeX, Find citations for
//! selection, the note, ON STANDARD CHANGE's −/+ lines) beside the draft cards (@type ▾ and key, BibLaTeX
//! (Biber) | BibTeX and ✓ New, the entry as written, Type: … with Copy and Add to refs.bib & `\cite`).
//! Two columns when there's room, one under the other when not.

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::*, px,
};
use spectrum_core::notice_text;
use spectrum_core::notices::references::Key as K;
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_references::{
    CitationStandard, CiteSyntax, ENTRY_TYPES, ItemResult, LocatorKind, Status, draft_problems,
    format_citation, format_entry,
};
use spectrum_theme::{SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::IconLabel as _;
use spectrum_ui::input::{Input, Textarea};
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    CopyButton, PillButton, SpectrumIcon, card, icon, locale, menu_button, tr, tr_fill,
};

use super::card::label_of;
use super::{ReferenceHelper, ReferencesEvent};
use crate::tags::{self, Look, hue, tag};

/// The types the footer offers in one click; the rest are under the type's ▾.
const QUICK_TYPES: [&str; 5] = ["article", "inproceedings", "book", "online", "misc"];

fn label(text: impl Into<gpui_kit::SharedString>, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_secondary)
        .child(text.into())
}

fn boxed(
    input: &gpui_kit::Entity<spectrum_ui::input::InputState>,
    theme: &SpectrumTheme,
) -> gpui_kit::Div {
    div()
        .flex_1()
        .min_w_0()
        .h(px(26.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(12.))
        .child(Input::new(input).appearance(false))
}

/// A code word inside a sentence (the plan's `<code>`).
fn code(text: &str, theme: &SpectrumTheme) -> impl IntoElement + use<> {
    div()
        .px(px(4.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .font_family(editor_font_family())
        .child(text.to_owned())
}

/// A template's text and its `{placeholders}` (filled from `codes`) as `prose` parts, the fills code words.
fn template_parts<'a>(template: &'a str, codes: &[(&str, &'a str)]) -> Vec<(&'a str, bool)> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|c| open + c) else {
            break;
        };
        let name = &rest[open + 1..close];
        let Some((_, code)) = codes.iter().find(|(n, _)| *n == name) else {
            break;
        };
        parts.push((&rest[..open], false));
        parts.push((*code, true));
        rest = &rest[close + 1..];
    }
    parts.push((rest, false));
    parts
}

/// A sentence that wraps word by word, its code words boxed.
fn prose(parts: &[(&str, bool)], theme: &SpectrumTheme) -> gpui_kit::Div {
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(3.))
        .text_size(px(10.5))
        .text_color(theme.text_tertiary);
    for (text, is_code) in parts {
        if *is_code {
            row = row.child(code(text, theme));
        } else {
            // Chinese wraps between the phrases the translation spaces apart
            for word in text.split_whitespace() {
                row = row.child(word.to_owned());
            }
        }
    }
    row
}

/// The standard's name: APA 7 says it's the default.
/// The inputs the References tab can be tried with (2.8's `SAMPLES`); `None` starts a blank `@manual` entry.
const SAMPLES: [(R, Option<&str>); 4] = [
    (R::RefSampleIsbn, Some("ISBN 978-0-262-04630-5")),
    (
        R::RefSampleApa,
        Some("Goodfellow, I., Bengio, Y., & Courville, A. (2016). Deep learning. MIT Press."),
    ),
    (R::RefSampleManual, None),
    (
        R::RefSampleBibtex,
        Some(
            "@inbook{Knuth1997,\n  author    = {Knuth, Donald E.},\n  title     = {Fundamental Algorithms},\n  booktitle = {The Art of Computer Programming},\n  chapter   = {2},\n  publisher = {Addison-Wesley},\n  year      = {1997}\n}",
        ),
    ),
];

pub(crate) fn standard_name(s: CitationStandard, locale: Locale) -> String {
    if s == CitationStandard::default() {
        R::RefDefaultStandard.fill(locale, &[("standard", &s.label())])
    } else {
        s.label().to_owned()
    }
}

/// An entry type's name, by its `@id` (an unknown one by the library's words).
fn type_name(id: &str, name: &'static str, cx: &gpui_kit::App) -> &'static str {
    let key = match id {
        "article" => R::RefTypeArticle,
        "inproceedings" => R::RefTypeInproceedings,
        "book" => R::RefTypeBook,
        "inbook" => R::RefTypeInbook,
        "incollection" => R::RefTypeIncollection,
        "manual" => R::RefTypeManual,
        "software" => R::RefTypeSoftware,
        "online" => R::RefTypeOnline,
        "report" => R::RefTypeReport,
        "thesis" => R::RefTypeThesis,
        "misc" => R::RefTypeMisc,
        _ => return name,
    };
    tr(cx, key)
}

/// A cite locator's name (`None` for none).
fn locator_name(kind: Option<LocatorKind>, cx: &gpui_kit::App) -> &'static str {
    tr(
        cx,
        match kind {
            None => R::RefLocatorNone,
            Some(LocatorKind::Page) => R::RefLocatorPage,
            Some(LocatorKind::Pages) => R::RefLocatorPages,
            Some(LocatorKind::Chapter) => R::RefLocatorChapter,
            Some(LocatorKind::Section) => R::RefLocatorSection,
        },
    )
}

impl ReferenceHelper {
    /// The Assistant | References Helper tags; the quick model and Auto-insert `\cite` on the right.
    fn header(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ochre = hue(theme, ToolbarSlot::Table);
        let model = if self.model.is_empty() {
            tr(cx, R::RefNoModel).to_owned()
        } else {
            self.model.clone()
        };
        let on = self.auto_cite;
        div()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.))
            .bg(theme.bg_subtle)
            .rounded_t(px(spectrum_ui::PANEL_CORNER))
            .border_b_1()
            .border_color(theme.border)
            .child(
                tag("tab-assistant", "", Look::Plain, theme)
                    .child(icon(SpectrumIcon::Assistant, 11., theme.text_secondary))
                    .child(tr(cx, R::RefTabAssistant))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ReferencesEvent::ShowAssistant))),
            )
            .child(
                tag("tab-references", "", Look::Tint(ochre), theme)
                    .child(icon(SpectrumIcon::Cite, 11., ochre.text))
                    .child(tr(cx, R::RefTabHelper)),
            )
            .child(
                // the words wrap by themselves, so the close button never has a line of its own
                div()
                    .ml_auto()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(3.))
                            .text_size(px(10.5))
                            .text_color(theme.text_secondary)
                            .child(tr(cx, R::RefQuickModel))
                            .child(code(&model, theme))
                            .child("•")
                            .child(
                                div()
                                    .id("auto-cite")
                                    .flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(theme.text))
                                    .child(tr(cx, R::RefAutoInsert))
                                    .child(code("\\cite", theme))
                                    .child(tr(cx, if on { R::RefOn } else { R::RefOff }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_auto_cite(!on, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("references-close")
                            .flex_none()
                            .size(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .text_size(px(14.))
                            .text_color(theme.text_tertiary)
                            .hover(|s| s.bg(theme.bg_hover))
                            .cursor_pointer()
                            .child("×")
                            .icon_label(tr(cx, R::RefClose))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ReferencesEvent::Close))),
                    ),
            )
    }

    /// The STANDARD band: every standard a tag, the document's tinted with ▾ (which opens what each writes).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn standard_band(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ochre = hue(theme, ToolbarSlot::Table);
        let green = hue(theme, ToolbarSlot::Diagram);
        let current = self.setup.standard.unwrap_or_default();
        let open = self.standard_open;
        let lang = locale(cx);
        let tags = CitationStandard::ALL.iter().enumerate().map(|(ix, s)| {
            let s = *s;
            if s == current {
                tag(
                    ("standard", ix),
                    format!(
                        "{} {}",
                        standard_name(s, lang),
                        if open { "▴" } else { "▾" }
                    ),
                    Look::Tint(ochre),
                    theme,
                )
                .font_weight(FontWeight::BOLD)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.standard_open = !this.standard_open;
                    cx.notify();
                }))
            } else {
                tag(("standard", ix), s.label(), Look::Plain, theme)
                    .on_click(cx.listener(move |this, _, _, cx| this.switch(s, cx)))
            }
        });
        let own_style =
            (self.setup.standard.is_none() && !self.setup.style.is_empty()).then(|| {
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(tr_fill(cx, R::RefNowStyle, &[("style", &self.setup.style)]))
            });
        let biblatex = self.biblatex;
        let needs_biblatex = tr(cx, R::RefNeedsBiblatex);
        let rows = open.then(|| {
            CitationStandard::ALL
                .iter()
                .enumerate()
                .map(move |(ix, s)| {
                    let writes = if biblatex {
                        format!("style={}", s.biblatex_style())
                    } else {
                        s.bibtex_style()
                            .map_or_else(|| needs_biblatex.to_owned(), |b| format!("natbib · {b}"))
                    };
                    div()
                        .id(("writes", ix))
                        .flex()
                        .flex_wrap()
                        .gap_x(px(8.))
                        .child(
                            div()
                                .w(px(110.))
                                .text_color(theme.text)
                                .child(standard_name(*s, lang)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .font_family(editor_font_family())
                                .text_color(theme.text_tertiary)
                                .child(writes),
                        )
                })
        });
        div()
            .flex_none()
            .px(px(14.))
            .py(px(7.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .bg(theme.bg_subtle)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_secondary)
                            .child(tr(cx, R::RefStandardLabel)),
                    )
                    .children(tags)
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(3.))
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(green.text)
                            .children(
                                template_parts(
                                    tr(cx, R::RefAutoRewrites),
                                    &[("code", "\\usepackage")],
                                )
                                .into_iter()
                                .filter(|(text, _)| !text.trim().is_empty())
                                .map(|(text, is_code)| {
                                    if is_code {
                                        code(text, theme).into_any_element()
                                    } else {
                                        div().child(text.trim().to_owned()).into_any_element()
                                    }
                                }),
                            ),
                    ),
            )
            .children(own_style)
            .when_some(rows, |d, rows| {
                d.child(
                    div()
                        .p(px(8.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.bg_panel)
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .text_size(px(10.5))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.))
                                .child(label(tr(cx, R::RefWritesWith), theme))
                                .child(
                                    tag(
                                        "fmt-biblatex",
                                        "BibLaTeX (Biber)",
                                        if biblatex {
                                            Look::Tint(ochre)
                                        } else {
                                            Look::Plain
                                        },
                                        theme,
                                    )
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.set_biblatex(true, cx)),
                                    ),
                                )
                                .child(
                                    tag(
                                        "fmt-bibtex",
                                        "BibTeX",
                                        if biblatex {
                                            Look::Plain
                                        } else {
                                            Look::Tint(ochre)
                                        },
                                        theme,
                                    )
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.set_biblatex(false, cx)),
                                    ),
                                ),
                        )
                        .children(rows),
                )
            })
            .into_any_element()
    }

    /// The left column: the box, the two buttons, the note, and ON STANDARD CHANGE.
    #[allow(clippy::too_many_lines)]
    fn resolve_column(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let red = hue(theme, ToolbarSlot::Insert);
        let green = hue(theme, ToolbarSlot::Diagram);
        let others: Vec<AnyElement> = self
            .others
            .clone()
            .iter()
            .enumerate()
            .map(|(ix, r)| self.other_line(ix, r, theme, cx))
            .collect();
        let change = self.change.as_ref().map(|c| {
            let from = c.from.map_or_else(
                || tr(cx, R::RefOwnStyle).to_owned(),
                |s| s.label().to_uppercase(),
            );
            let to = c.to.label().to_uppercase();
            let heading = tr_fill(
                cx,
                if c.preview {
                    R::RefOnStandardChange
                } else {
                    R::RefLastStandardChange
                },
                &[("from", &from), ("to", &to)],
            );
            div()
                .px(px(9.))
                .py(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg_subtle)
                .flex()
                .flex_col()
                .gap(px(1.))
                .text_size(px(10.))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(9.5))
                        .text_color(theme.text_tertiary)
                        .child(heading),
                )
                .children(c.removed.iter().map(|l| {
                    div()
                        .font_family(editor_font_family())
                        .text_color(red.text)
                        .child(format!("− {l}"))
                }))
                .children(c.added.iter().map(|l| {
                    div()
                        .font_family(editor_font_family())
                        .text_color(green.text)
                        .child(format!("+ {l}"))
                }))
                .when(c.removed.is_empty() && c.added.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(theme.text_tertiary)
                            .child(tr(cx, R::RefNothingToChange)),
                    )
                })
        });
        div()
            .flex_1()
            .min_w(px(220.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(label(tr(cx, R::RefResolveHeading), theme))
            .child(
                div()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_subtle)
                    .px(px(4.))
                    .font_family(editor_font_family())
                    .text_size(px(11.))
                    .child(Textarea::new(&self.input).appearance(false)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        PillButton::primary(
                            "resolve",
                            tr(
                                cx,
                                if self.busy {
                                    R::RefResolving
                                } else {
                                    R::RefResolve
                                },
                            ),
                        )
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| this.resolve(window, cx))),
                    )
                    .child(
                        tag(
                            "find-citations",
                            tr(cx, R::ResearchFindCitations),
                            Look::Plain,
                            theme,
                        )
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(ReferencesEvent::FindCitations)),
                        ),
                    )
                    .child(
                        tag("new-entry", tr(cx, R::RefNewEntry), Look::Plain, theme).on_click(
                            cx.listener(|this, _, window, cx| this.new_by_hand(window, cx)),
                        ),
                    ),
            )
            .when(self.cards.is_empty() && self.others.is_empty(), |d| {
                d.child(self.try_input(theme, cx))
            })
            .child(prose(
                &template_parts(
                    tr(cx, R::RefChecksNote),
                    &[
                        ("model", "references"),
                        (
                            "bib",
                            if self.bib_file.is_empty() {
                                tr(cx, R::RefDefaultBib)
                            } else {
                                &self.bib_file
                            },
                        ),
                    ],
                ),
                theme,
            ))
            .when(!self.status.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(self.status.clone()),
                )
            })
            .children(change)
            .children(others)
            .into_any_element()
    }

    /// Try input (A3): samples that fill the box, and a blank `@manual` entry.
    fn try_input(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let typed = self.input.read(cx).value().to_string();
        let mut row = div().flex().flex_wrap().items_center().gap(px(6.)).child(
            div()
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child(tr(cx, R::RefTryInput)),
        );
        for (ix, (label, sample)) in SAMPLES.iter().enumerate() {
            let on = sample.is_some_and(|s| s == typed);
            row = row.child(
                tag(
                    ("try-input", ix),
                    tr(cx, *label),
                    if on {
                        Look::Tint(hue(theme, ToolbarSlot::Table))
                    } else {
                        Look::Plain
                    },
                    theme,
                )
                .on_click(cx.listener(move |this, _, window, cx| match sample {
                    Some(text) => {
                        this.input
                            .update(cx, |i, cx| i.set_value((*text).to_owned(), window, cx));
                        cx.notify();
                    }
                    None => this.new_of_kind("manual", window, cx),
                })),
            );
        }
        row
    }

    fn other_line(
        &self,
        ix: usize,
        r: &ItemResult,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let base = card(theme)
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .text_size(px(11.5));
        match r.status {
            Status::Added | Status::Duplicate => {
                let key = r.key.clone();
                base.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .child(icon(SpectrumIcon::Check, 12., theme.green))
                        .child(div().flex_1().min_w_0().child(tr_fill(
                            cx,
                            if r.status == Status::Added {
                                R::RefAddedLine
                            } else {
                                R::RefAlreadyIn
                            },
                            &[("key", &r.key), ("file", &self.bib_file)],
                        )))
                        .child(
                            tag(
                                ("cite-known", ix),
                                tr(cx, R::ResearchCiteNew),
                                Look::Tint(hue(theme, ToolbarSlot::Jyutping)),
                                theme,
                            )
                            .on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.emit(ReferencesEvent::Cite {
                                        keys: vec![key.clone()],
                                        locator: None,
                                    });
                                },
                            )),
                        ),
                )
                .into_any_element()
            }
            Status::Choose => base
                .child(div().text_color(theme.text_secondary).child(tr_fill(
                    cx,
                    R::RefWhich,
                    &[("input", &r.input)],
                )))
                .children(r.candidates.iter().enumerate().map(|(i, c)| {
                    let (input, id) = (r.input.clone(), c.id.clone());
                    div()
                        .id(("candidate", ix * 100 + i))
                        .p(px(4.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.bg_hover))
                        .child(div().child(c.title.clone()))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.text_tertiary)
                                .child(
                                    [
                                        c.authors.first().cloned().unwrap_or_default(),
                                        c.year.clone(),
                                        c.venue.clone(),
                                    ]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" • "),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.choose(input.clone(), id.clone(), window, cx);
                        }))
                }))
                .into_any_element(),
            _ => base
                .child(div().text_color(theme.text_secondary).child(tr_fill(
                    cx,
                    R::RefNotFoundLine,
                    &[
                        ("input", &r.input),
                        (
                            "reason",
                            &if r.message.is_empty() {
                                tr(cx, R::RefNotFound)
                            } else {
                                &r.message
                            },
                        ),
                    ],
                )))
                .into_any_element(),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn draft_card(&self, ix: usize, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let c = &self.cards[ix];
        let draft = c.draft(cx);
        let problems = draft_problems(&draft, &self.taken());
        let style = self.style();
        let ochre = hue(theme, ToolbarSlot::Table);
        let green = hue(theme, ToolbarSlot::Diagram);
        let this = cx.entity().downgrade();
        let names: Vec<&'static str> = ENTRY_TYPES
            .iter()
            .map(|(id, name, _)| type_name(id, name, cx))
            .collect();
        let type_menu = menu_button(
            ("kind-menu", ix),
            div()
                .px(px(7.))
                .py(px(3.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .font_family(editor_font_family())
                .font_weight(FontWeight::BOLD)
                .text_size(px(11.))
                .text_color(theme.text)
                .child(format!("@{} ▾", c.kind)),
            move |menu, _, _| {
                ENTRY_TYPES
                    .iter()
                    .zip(&names)
                    .fold(menu, |menu, ((id, _, _), name)| {
                        let (id, this) = (*id, this.clone());
                        menu.item(PopupMenuItem::new(format!("@{id} · {name}")).on_click(
                            move |_, window, cx| {
                                let _ = this.update(cx, |h, cx| {
                                    if let Some(card) = h.cards.get_mut(ix) {
                                        card.set_kind(id, window, cx);
                                    }
                                    cx.notify();
                                });
                            },
                        ))
                    })
            },
        );
        let edition_menu = (!c.editions.is_empty()).then(|| {
            let (editions, this) = (c.editions.clone(), cx.entity().downgrade());
            menu_button(
                ("edition-menu", ix),
                div()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_panel)
                    .text_size(px(11.))
                    .text_color(theme.text_secondary)
                    .child(tr_fill(cx, R::RefEditions, &[("count", &c.editions.len())])),
                move |menu, _, _| {
                    editions.iter().fold(menu, |menu, e| {
                        let (e2, this) = (e.clone(), this.clone());
                        menu.item(
                            PopupMenuItem::new(spectrum_references::edition_label(e)).on_click(
                                move |_, window, cx| {
                                    let _ = this.update(cx, |h, cx| {
                                        if let Some(card) = h.cards.get_mut(ix) {
                                            card.use_edition(&e2, window, cx);
                                        }
                                        cx.notify();
                                    });
                                },
                            ),
                        )
                    })
                },
            )
        });
        let status = if problems.any() {
            tags::badge(
                problems.first().unwrap_or_default(),
                hue(theme, ToolbarSlot::Insert),
            )
            .into_any_element()
        } else {
            tags::badge(tr(cx, R::RefNewBadge), green).into_any_element()
        };
        let biblatex = style.biblatex;
        let header = div()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.))
            .bg(theme.bg_subtle)
            .rounded_t(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .child(type_menu)
            .children(edition_menu)
            .child(
                div()
                    .w(px(130.))
                    .flex()
                    .font_family(editor_font_family())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(boxed(&c.key, theme)),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        tag(
                            ("card-biblatex", ix),
                            "BibLaTeX (Biber)",
                            if biblatex {
                                Look::Tint(ochre)
                            } else {
                                Look::Plain
                            },
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.set_biblatex(true, cx))),
                    )
                    .child(
                        tag(
                            ("card-bibtex", ix),
                            "BibTeX",
                            if biblatex {
                                Look::Plain
                            } else {
                                Look::Tint(ochre)
                            },
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.set_biblatex(false, cx))),
                    )
                    .child(status),
            );
        let source = match (c.result.source.as_str(), c.result.verified) {
            ("manual", _) => tr(cx, R::RefSourceManual).to_owned(),
            (_, false) => tr(cx, R::RefNotFoundOnline).to_owned(),
            ("", _) => String::new(),
            ("the web page", _) => notice_text(K::SourceWebPage).to_owned(),
            ("the BibTeX you pasted", _) => notice_text(K::SourceBibtex).to_owned(),
            ("the RIS you pasted", _) => notice_text(K::SourceRis).to_owned(),
            (s, _) if s.starts_with("the ") => tr_fill(cx, R::RefFrom, &[("source", &s)]),
            (s, _) => tr_fill(cx, R::RefFoundOn, &[("source", &s)]),
        };
        let entry = format_entry(&draft, style);
        let copy = entry.clone();
        let body = div()
            .px(px(10.))
            .py(px(8.))
            .bg(theme.bg_code)
            .overflow_hidden()
            .font_family(editor_font_family())
            .text_size(px(10.5))
            .text_color(theme.text_secondary)
            .children(
                entry
                    .lines()
                    .map(|l| div().child(l.to_owned()))
                    .collect::<Vec<_>>(),
            );
        let editing = c.editing || problems.any();
        let lang = locale(cx);
        let fields = editing.then(|| {
            let rows = c.fields.iter().map(|(name, input)| {
                let problem = problems
                    .fields
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, p)| p.clone());
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(110.))
                            .flex_none()
                            .text_size(px(10.5))
                            .text_color(theme.text_secondary)
                            .child(label_of(name, lang)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(120.))
                            .flex()
                            .child(boxed(input, theme)),
                    )
                    .children(problem.map(|p| {
                        div()
                            .w_full()
                            .text_size(px(10.5))
                            .text_color(theme.red_text())
                            .child(p)
                    }))
            });
            let locator = c.locator(cx);
            let citation = format_citation(
                CiteSyntax::Latex,
                "\\cite",
                std::slice::from_ref(&draft.key),
                locator.as_ref(),
            );
            let this = cx.entity().downgrade();
            let kind_now = c.locator_kind;
            let locator_names: Vec<&'static str> = LocatorKind::ALL
                .iter()
                .map(|k| locator_name(Some(*k), cx))
                .collect();
            let none = locator_name(None, cx);
            let locator_menu = menu_button(
                ("locator", ix),
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary)
                    .child(format!("{} ▾", locator_name(kind_now, cx))),
                move |menu, _, _| {
                    let set =
                        |k: Option<LocatorKind>, this: gpui_kit::WeakEntity<ReferenceHelper>| {
                            move |_: &gpui_kit::ClickEvent,
                                  _: &mut Window,
                                  cx: &mut gpui_kit::App| {
                                let _ = this.update(cx, |h, cx| {
                                    if let Some(card) = h.cards.get_mut(ix) {
                                        card.locator_kind = k;
                                    }
                                    cx.notify();
                                });
                            }
                        };
                    LocatorKind::ALL.iter().zip(&locator_names).fold(
                        menu.item(PopupMenuItem::new(none).on_click(set(None, this.clone()))),
                        |menu, (k, name)| {
                            menu.item(
                                PopupMenuItem::new(*name).on_click(set(Some(*k), this.clone())),
                            )
                        },
                    )
                },
            );
            div()
                .px(px(10.))
                .py(px(8.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .border_t_1()
                .border_color(theme.border)
                .when(!source.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_tertiary)
                            .child(source.clone()),
                    )
                })
                .children(rows)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(110.))
                                .flex_none()
                                .text_size(px(10.5))
                                .text_color(theme.text_secondary)
                                .child(tr(cx, R::RefCiteLocator)),
                        )
                        .child(locator_menu)
                        .when(c.locator_kind.is_some(), |d| {
                            d.child(div().w(px(90.)).flex().child(boxed(&c.locator, theme)))
                        })
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_family(editor_font_family())
                                .text_color(theme.text_tertiary)
                                .child(citation),
                        ),
                )
        });
        let target = if self.bib_file.is_empty() {
            "refs.bib".to_owned()
        } else {
            self.bib_file.clone()
        };
        let primary = tr_fill(
            cx,
            if self.auto_cite {
                R::RefAddToCite
            } else {
                R::RefAddTo
            },
            &[("file", &target)],
        );
        let cite = self.auto_cite;
        let quick: Vec<AnyElement> = QUICK_TYPES
            .iter()
            .enumerate()
            .map(|(k, kind)| {
                let kind = *kind;
                div()
                    .id(("quick-type", ix * 10 + k))
                    .cursor_pointer()
                    .text_color(if kind == c.kind {
                        theme.text
                    } else {
                        theme.text_tertiary
                    })
                    .when(kind == c.kind, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .hover(|s| s.text_color(theme.text))
                    .child(format!("@{kind}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(card) = this.cards.get_mut(ix) {
                            card.set_kind(kind, window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let dot = || div().text_color(theme.text_tertiary).child("·");
        let mut types = div()
            .flex()
            .flex_wrap()
            .gap_x(px(3.))
            .text_size(px(10.))
            .child(
                div()
                    .text_color(theme.text_tertiary)
                    .child(tr(cx, R::RefType)),
            );
        for q in quick {
            // each with its dot after it, so no line starts with one
            types = types.child(div().flex_none().flex().gap_x(px(3.)).child(q).child(dot()));
        }
        types = types.child(
            div()
                .id(("edit-fields", ix))
                .cursor_pointer()
                .text_color(theme.text_secondary)
                .hover(|s| s.text_color(theme.text))
                .child(tr(
                    cx,
                    if editing {
                        R::RefFieldsOpen
                    } else {
                        R::RefEditFields
                    },
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(card) = this.cards.get_mut(ix) {
                        card.editing = !card.editing;
                    }
                    cx.notify();
                })),
        );
        let footer = div()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .bg(theme.bg_panel)
            .rounded_b(px(9.))
            .border_t_1()
            .border_color(theme.border)
            .child(div().flex_1().min_w(px(0.)).child(types))
            .child(CopyButton::new(
                ("copy", ix),
                copy,
                11.,
                theme.text_secondary,
                {
                    let button = tag(("copy", ix), "", Look::Plain, theme);
                    let label = tr(cx, R::RefCopy);
                    move |glyph, copy| {
                        button
                            .child(glyph)
                            .child(label)
                            .on_click(move |e, window, cx| copy(e, window, cx))
                            .into_any_element()
                    }
                },
            ))
            .child(
                PillButton::primary(("add", ix), primary)
                    .disabled(self.busy || problems.any())
                    .on_click(cx.listener(move |this, _, _, cx| this.add(ix, cite, cx))),
            );
        div()
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .child(body)
            .children(fields)
            .child(footer)
            .into_any_element()
    }
}

impl Render for ReferenceHelper {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let cards: Vec<AnyElement> = (0..self.cards.len())
            .map(|ix| self.draft_card(ix, &theme, cx))
            .collect();
        let empty = cards.is_empty();
        spectrum_ui::panel(&theme)
            .id("reference-helper")
            .track_focus(&self.focus_handle)
            .key_context("References")
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.header(&theme, cx))
            .child(
                div()
                    .id("references-scroll")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.standard_band(&theme, cx))
                    .child(
                        div()
                            .px(px(14.))
                            .py(px(12.))
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(12.))
                            .child(self.resolve_column(&theme, cx))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(220.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.))
                                    .children(cards)
                                    .when(empty, |d| {
                                        d.child(
                                            div()
                                                .p(px(12.))
                                                .rounded(px(10.))
                                                .border_1()
                                                .border_dashed()
                                                .border_color(theme.border)
                                                .text_size(px(11.))
                                                .text_color(theme.text_tertiary)
                                                .child(tr(cx, R::RefEmpty)),
                                        )
                                    }),
                            ),
                    ),
            )
    }
}
