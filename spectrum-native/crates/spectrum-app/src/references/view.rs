//! How the Reference Helper looks (Blueprint 6B): the quick model and Insert `\cite` line, the Citation
//! Standard menu with the BibLaTeX (Biber) | BibTeX switch, the resolve box, and each draft card with its
//! entry-type pills, fields, locator, the entry as it will be written and Add & `\cite`.

use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, IntoElement, ParentElement, Render, Styled,
    Window, div, prelude::*, px,
};
use spectrum_references::{
    CitationStandard, CiteSyntax, ENTRY_TYPES, ItemResult, LocatorKind, Status, draft_problems,
    format_citation, format_entry,
};
use spectrum_theme::{SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::input::{Input, Textarea};
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{PillButton, Segmented, SpectrumIcon, card, icon, menu_button};

use super::card::label_of;
use super::{ReferenceHelper, ReferencesEvent};

/// The five types the card offers as pills; the rest are under More.
const PILL_TYPES: [&str; 5] = ["article", "inproceedings", "book", "online", "misc"];

fn label(text: impl Into<gpui_kit::SharedString>, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_tertiary)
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
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(12.))
        .child(Input::new(input).appearance(false))
}

/// The standard's name in the menu: APA 7 says it's the default.
pub(crate) fn standard_name(s: CitationStandard) -> String {
    if s == CitationStandard::default() {
        format!("{} (Default)", s.label())
    } else {
        s.label().to_owned()
    }
}

impl ReferenceHelper {
    fn header(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let calm = theme.toolbar(ToolbarSlot::Insert);
        let model = if self.model.is_empty() {
            "none set (Settings › Models)".to_owned()
        } else {
            self.model.clone()
        };
        let on = self.auto_cite;
        div()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(icon(SpectrumIcon::Cite, 14., calm.fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(theme.text_secondary)
                    .child(format!("Quick model: {model}")),
            )
            .child(
                div()
                    .id("auto-cite")
                    .text_size(px(11.))
                    .text_color(theme.text_secondary)
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme.text))
                    .child(format!(
                        "Auto-insert \\cite: {}",
                        if on { "On" } else { "Off" }
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_auto_cite(!on, cx))),
            )
            .child(
                div()
                    .id("references-close")
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .text_size(px(15.))
                    .text_color(theme.text_tertiary)
                    .hover(|s| s.bg(theme.bg_hover))
                    .cursor_pointer()
                    .child("×")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ReferencesEvent::Close))),
            )
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn standard_row(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let current = self.setup.standard.unwrap_or_default();
        let detected = self.setup.standard.is_some();
        let open = self.standard_open;
        let menu = div()
            .id("standard-menu")
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(8.))
            .h(px(24.))
            .rounded(px(8.))
            .border_1()
            .border_color(if open {
                theme.accent
            } else {
                theme.border_strong
            })
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text)
            .cursor_pointer()
            .hover(|s| s.bg(theme.bg_hover))
            .child(if detected || self.setup.style.is_empty() {
                standard_name(current)
            } else {
                format!("{} (own style)", self.setup.style)
            })
            .child(icon(SpectrumIcon::ChevronDown, 11., theme.text_tertiary))
            .on_click(cx.listener(|this, _, _, cx| {
                this.standard_open = !this.standard_open;
                cx.notify();
            }));
        let biblatex = self.biblatex;
        let rows = CitationStandard::ALL.iter().enumerate().map(|(ix, s)| {
            let s = *s;
            let on = detected && s == current;
            let writes = if biblatex {
                format!("style={}", s.biblatex_style())
            } else {
                s.bibtex_style()
                    .map_or_else(|| "needs BibLaTeX".to_owned(), |b| format!("natbib · {b}"))
            };
            div()
                .id(("standard", ix))
                .h(px(26.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(6.))
                .bg(if on {
                    theme.bg_selected
                } else {
                    theme.bg_panel
                })
                .cursor_pointer()
                .hover(|st| st.bg(theme.bg_hover))
                .child(
                    div()
                        .w(px(12.))
                        .when(on, |d| d.child(icon(SpectrumIcon::Check, 12., theme.text))),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(standard_name(s)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .font_family(editor_font_family())
                        .text_color(theme.text_tertiary)
                        .child(writes),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.standard_open = false;
                    this.switch(s, cx);
                }))
        });
        let list = open.then(|| {
            div()
                .p(px(4.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .flex()
                .flex_col()
                .gap(px(1.))
                .children(rows)
        });
        let format = Segmented::new("bib-format")
            .item("BibLaTeX (Biber)")
            .item("BibTeX")
            .selected(usize::from(!self.biblatex))
            .on_select(cx.listener(|this, ix: &usize, _, cx| this.set_biblatex(*ix == 0, cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(label("STANDARD:", theme))
                    .child(menu)
                    .child(format),
            )
            .children(list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(icon(SpectrumIcon::Check, 11., theme.green))
                    .child("Auto-rewrites \\usepackage & removes stale bib code"),
            )
            .into_any_element()
    }

    fn resolve_box(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(label("RESOLVE DOI, ARXIV ID, URL OR TEXT", theme))
            .child(
                div()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_panel)
                    .px(px(4.))
                    .text_size(px(12.))
                    .child(Textarea::new(&self.input).appearance(false)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        PillButton::primary("resolve", "Resolve to BibTeX")
                            .icon(if self.busy { SpectrumIcon::Spinner } else { SpectrumIcon::FileBib })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, window, cx| this.resolve(window, cx))),
                    )
                    .child(
                        PillButton::secondary("find-citations", "Find citations for selection")
                            .icon(SpectrumIcon::Research)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ReferencesEvent::FindCitations))),
                    )
                    .child(
                        PillButton::secondary("new-entry", "New entry")
                            .icon(SpectrumIcon::FilePlus)
                            .on_click(cx.listener(|this, _, window, cx| this.new_by_hand(window, cx))),
                    ),
            )
            .child(div().text_size(px(11.)).text_color(theme.text_tertiary).child(
                "Checks Crossref, arXiv and the other sources first; the quick references model splits pasted lists, and duplicates in the .bib are caught.",
            ))
            .when(!self.status.is_empty(), |d| {
                d.child(div().text_size(px(12.)).text_color(theme.text_secondary).child(self.status.clone()))
            })
            .into_any_element()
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
            .text_size(px(12.));
        match r.status {
            Status::Added | Status::Duplicate => {
                let key = r.key.clone();
                base.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon(SpectrumIcon::Check, 12., theme.green))
                        .child(div().flex_1().child(if r.status == Status::Added {
                            format!("Added {} to {}", r.key, self.bib_file)
                        } else {
                            format!("Already in {} as {}", self.bib_file, r.key)
                        }))
                        .child(
                            PillButton::secondary(("cite-known", ix), "Cite")
                                .icon(SpectrumIcon::Cite)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(ReferencesEvent::Cite {
                                        keys: vec![key.clone()],
                                        locator: None,
                                    });
                                })),
                        ),
                )
                .into_any_element()
            }
            Status::Choose => base
                .child(
                    div()
                        .text_color(theme.text_secondary)
                        .child(format!("Which “{}”?", r.input)),
                )
                .children(r.candidates.iter().enumerate().map(|(i, c)| {
                    let id = c.id.clone();
                    div()
                        .id(("candidate", ix * 100 + i))
                        .p(px(4.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.bg_hover))
                        .child(div().child(c.title.clone()))
                        .child(
                            div()
                                .text_size(px(11.))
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
                            this.choose(id.clone(), window, cx);
                        }))
                }))
                .into_any_element(),
            _ => base
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(icon(SpectrumIcon::Search, 12., theme.text_tertiary))
                        .child(
                            div()
                                .flex_1()
                                .text_color(theme.text_secondary)
                                .child(format!(
                                    "{}: {}",
                                    r.input,
                                    if r.message.is_empty() {
                                        "not found"
                                    } else {
                                        &r.message
                                    }
                                )),
                        ),
                )
                .into_any_element(),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn draft_card(&self, ix: usize, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let c = &self.cards[ix];
        let draft = c.draft(cx);
        let problems = draft_problems(&draft, &self.taken());
        let style = self.style();
        let calm = theme.toolbar(ToolbarSlot::Insert);
        let known = ENTRY_TYPES.iter().any(|(id, _, _)| *id == c.kind);
        let mut kinds: Vec<String> = PILL_TYPES.iter().map(|s| (*s).to_owned()).collect();
        if !kinds.contains(&c.kind) {
            kinds.insert(0, c.kind.clone());
        }
        let pills = kinds.into_iter().enumerate().map(|(k, kind)| {
            let on = kind == c.kind;
            let pick = kind.clone();
            div()
                .id(("kind", ix * 100 + k))
                .px(px(7.))
                .h(px(22.))
                .flex()
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(if on { calm.fg } else { theme.border })
                .bg(if on { calm.active } else { theme.bg_panel })
                .text_size(px(11.))
                .text_color(if on { calm.text } else { theme.text_secondary })
                .cursor_pointer()
                .child(format!("@{kind}"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(card) = this.cards.get_mut(ix) {
                        card.set_kind(&pick, window, cx);
                    }
                    cx.notify();
                }))
        });
        let this = cx.entity().downgrade();
        let more = menu_button(
            ("kind-more", ix),
            div()
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child("More ▾"),
            move |menu, _, _| {
                ENTRY_TYPES
                    .iter()
                    .filter(|(id, _, _)| !PILL_TYPES.contains(id))
                    .fold(menu, |menu, (id, name, _)| {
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
        let badge = if problems.any() {
            div()
                .text_size(px(11.))
                .text_color(theme.red)
                .child(problems.first().unwrap_or_default())
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.green)
                .child(icon(SpectrumIcon::Check, 11., theme.green))
                .child("New")
        };
        let source = match (c.result.source.as_str(), c.result.verified) {
            ("manual", _) => "New entry".to_owned(),
            (_, false) => "Not found online · kept as pasted".to_owned(),
            ("", _) => String::new(),
            (s, _) if s.starts_with("the ") => format!("From {s}"),
            (s, _) => format!("Found on {s}"),
        };
        let fields = c.fields.iter().map(|(name, input)| {
            let problem = problems
                .fields
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, p)| p.clone());
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(110.))
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(theme.text_secondary)
                                .child(label_of(name)),
                        )
                        .child(boxed(input, theme)),
                )
                .children(problem.map(|p| {
                    div()
                        .pl(px(118.))
                        .text_size(px(11.))
                        .text_color(theme.red)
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
        let locator_menu = menu_button(
            ("locator", ix),
            div()
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(format!("{} ▾", kind_now.map_or("None", LocatorKind::label))),
            move |menu, _, _| {
                let none = {
                    let this = this.clone();
                    PopupMenuItem::new("None").on_click(move |_, _, cx| {
                        let _ = this.update(cx, |h, cx| {
                            if let Some(card) = h.cards.get_mut(ix) {
                                card.locator_kind = None;
                            }
                            cx.notify();
                        });
                    })
                };
                LocatorKind::ALL.iter().fold(menu.item(none), |menu, k| {
                    let (k, this) = (*k, this.clone());
                    menu.item(PopupMenuItem::new(k.label()).on_click(move |_, _, cx| {
                        let _ = this.update(cx, |h, cx| {
                            if let Some(card) = h.cards.get_mut(ix) {
                                card.locator_kind = Some(k);
                            }
                            cx.notify();
                        });
                    }))
                })
            },
        );
        let entry = format_entry(&draft, style);
        let copy = entry.clone();
        let target = if self.bib_file.is_empty() {
            "refs.bib".to_owned()
        } else {
            self.bib_file.clone()
        };
        let add_cite = format!("Add to {target} & \\cite");
        let (primary, secondary): ((String, bool), (String, bool)) = if self.auto_cite {
            ((add_cite, true), ("Add to .bib only".into(), false))
        } else {
            ((format!("Add to {target}"), false), (add_cite, true))
        };
        card(theme)
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .children(pills)
                    .child(more)
                    .when(!known, |d| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.amber)
                                .child("(not a Biber type)"),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(110.))
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child("Cite key"),
                    )
                    .child(boxed(&c.key, theme))
                    .child(badge),
            )
            .when(!source.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_tertiary)
                        .child(source),
                )
            })
            .children(fields)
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
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child("Cite locator"),
                    )
                    .child(locator_menu)
                    .when(c.locator_kind.is_some(), |d| {
                        d.child(boxed(&c.locator, theme).max_w(px(90.)))
                    })
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family(editor_font_family())
                            .text_color(theme.text_tertiary)
                            .child(citation),
                    ),
            )
            .child(
                div()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(theme.bg_code)
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.bg_code_border)
                    .font_family(editor_font_family())
                    .text_size(px(11.))
                    .text_color(theme.text)
                    .child(entry),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(format!(
                                "Target: {target} · {} mode",
                                if style.biblatex { "Biber" } else { "BibTeX" }
                            )),
                    )
                    .child(
                        PillButton::secondary(("copy", ix), "Copy").on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        }),
                    )
                    .child(
                        PillButton::secondary(("add-other", ix), secondary.0)
                            .disabled(self.busy || problems.any())
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.add(ix, secondary.1, cx)),
                            ),
                    )
                    .child(
                        PillButton::primary(("add", ix), primary.0)
                            .icon(SpectrumIcon::Check)
                            .disabled(self.busy || problems.any())
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.add(ix, primary.1, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for ReferenceHelper {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let others: Vec<AnyElement> = self
            .others
            .clone()
            .iter()
            .enumerate()
            .map(|(ix, r)| self.other_line(ix, r, &theme, cx))
            .collect();
        let cards: Vec<AnyElement> = (0..self.cards.len())
            .map(|ix| self.draft_card(ix, &theme, cx))
            .collect();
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
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(self.standard_row(&theme, cx))
                    .child(self.resolve_box(&theme, cx))
                    .children(others)
                    .children(cards),
            )
    }
}
