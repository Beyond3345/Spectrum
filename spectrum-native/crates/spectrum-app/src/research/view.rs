//! How Research looks: Blueprint 6's calm sidebar card in the Research tab's teal pastel. Search | Claims
//! Ledger | Zotero on top; the sources row, the question and its filters; a session's results as cards with
//! their badges, or the workflows and the saved sessions; the ledger's rows with their rating badges.

use std::time::SystemTime;

use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, Hsla, IntoElement, ParentElement, Render,
    Styled, Window, div, prelude::*, px,
};
use spectrum_references::research::{ResearchResult, deep_research, related_work, verify_claims};
use spectrum_references::{Rating, ledger_counts, ledger_markdown, ordered_claims};
use spectrum_theme::{SidebarTab, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{IconButton, PillButton, SpectrumIcon, card, icon, icon_menu_button};

use super::sources::chip;
use super::{ResearchEvent, ResearchPanel, Show, Tab, plural};
use crate::home::time_ago;
use crate::tags::{self, Look, hue, tag};

fn field(
    input: &gpui_kit::Entity<spectrum_ui::input::InputState>,
    theme: &SpectrumTheme,
) -> gpui_kit::Div {
    div()
        .h(px(30.))
        .rounded(px(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(12.))
        .child(Input::new(input).appearance(false))
}

fn heading(text: &'static str, theme: &SpectrumTheme) -> impl IntoElement + use<> {
    div()
        .pt(px(6.))
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_tertiary)
        .child(text)
}

/// A small badge: colour and words together.
fn badge(text: impl Into<gpui_kit::SharedString>, colour: Hsla, soft: Hsla) -> gpui_kit::Div {
    div()
        .flex_none()
        .px(px(6.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(soft)
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colour)
        .child(text.into())
}

/// "R. C. Jaeger, T. N. Blalock • 2023 • DOI verified" (2.8's `metaLine`, with the DOI said plainly).
pub(super) fn meta_line(r: &ResearchResult) -> String {
    let authors = match r.authors.len() {
        0 => String::new(),
        1 | 2 => r.authors.join(", "),
        _ => format!("{} et al.", r.authors[0]),
    };
    [
        authors,
        r.year.clone(),
        r.venue.clone(),
        if r.doi.is_empty() {
            String::new()
        } else {
            "DOI verified".into()
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" • ")
}

/// A rating's badge in the plan's colours (Supported green, Needs cite ochre, Unsupported red).
fn rating_badge(rating: Rating, theme: &SpectrumTheme) -> AnyElement {
    let (label, slot) = match rating {
        Rating::Supported => ("Supported", Some(ToolbarSlot::Diagram)),
        Rating::Partly => ("Partly", Some(ToolbarSlot::Figure)),
        Rating::Unsupported => ("Unsupported", Some(ToolbarSlot::Insert)),
        Rating::NeedsSource => ("Needs cite", Some(ToolbarSlot::Table)),
        Rating::NotCheckable => ("Not checkable", None),
    };
    match slot {
        Some(slot) => tags::badge(label, hue(theme, slot)).into_any_element(),
        None => badge(label, theme.text_secondary, theme.bg_subtle).into_any_element(),
    }
}

impl ResearchPanel {
    fn search_form(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy.as_deref() == Some("search");
        let has_session = self.session.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.sources_row(theme, cx))
            .child(field(&self.question, theme))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .child(field(&self.year_from, theme).w(px(52.)))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_tertiary)
                            .child("–"),
                    )
                    .child(field(&self.year_to, theme).w(px(52.)))
                    .child(
                        chip("preprints", "Preprints", self.preprints, theme).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.preprints = !this.preprints;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(chip("triage", "Sort with AI", self.triage, theme).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.triage = !this.triage;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        PillButton::primary(
                            "research-search",
                            if has_session {
                                "Search again"
                            } else {
                                "Search"
                            },
                        )
                        .icon(if busy {
                            SpectrumIcon::Spinner
                        } else {
                            SpectrumIcon::Search
                        })
                        .disabled(self.is_busy())
                        .on_click(cx.listener(|this, _, _, cx| this.search(cx))),
                    )
                    .child(
                        PillButton::secondary("research-deep", "Deep research")
                            .icon(SpectrumIcon::Agent)
                            .disabled(self.is_busy())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let q = this.question.read(cx).value().trim().to_owned();
                                if q.is_empty() {
                                    this.status = "Type a question first.".into();
                                    cx.notify();
                                    return;
                                }
                                let session = this.session.as_ref().map(|s| s.id.clone());
                                this.task(deep_research(&q, session.as_deref()), cx);
                            })),
                    ),
            )
            .when(!self.status.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_secondary)
                        .child(self.status.clone()),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)]
    fn result_card(
        &self,
        r: &ResearchResult,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let calm = theme.sidebar_tab(SidebarTab::Research);
        let id = r.id.clone();
        let link = [&r.open_access, &r.url]
            .into_iter()
            .find(|l| !l.is_empty())
            .cloned()
            .or_else(|| (!r.doi.is_empty()).then(|| format!("https://doi.org/{}", r.doi)));
        let mut badges: Vec<AnyElement> = r
            .sources
            .iter()
            .map(|s| {
                let label = spectrum_references::research::sources::source(s)
                    .map_or(s.as_str(), |s| s.label());
                badge(label.to_owned(), theme.text_secondary, theme.bg_subtle).into_any_element()
            })
            .collect();
        if let Some(n) = r.citations {
            badges.push(
                badge(format!("{n} cited"), theme.text_secondary, theme.bg_subtle)
                    .into_any_element(),
            );
        }
        if !r.open_access.is_empty() {
            badges.push(badge("Open access", theme.green, theme.green_soft).into_any_element());
        }
        if r.preprint == Some(true) {
            badges.push(badge("Preprint", theme.amber, theme.amber_soft).into_any_element());
        }
        if !r.in_bib.is_empty() {
            badges.push(
                badge(format!("In .bib · {}", r.in_bib), calm.text, calm.active).into_any_element(),
            );
        }
        let ix = self
            .session
            .as_ref()
            .and_then(|s| s.results.iter().position(|x| x.id == r.id))
            .unwrap_or(0);
        let citing = self.busy.as_deref() == Some(&format!("{}:cite", r.id));
        let (keep_id, drop_id, note_id, pdf_id) = (id.clone(), id.clone(), id.clone(), id.clone());
        let cite_id = id;
        let doing = |what: &str| self.busy.as_deref() == Some(&format!("{}:{what}", r.id));
        let reason = self.reasons.get(&r.id).map(|(_, input, _)| input.clone());
        let cite_label = match (citing, r.in_bib.is_empty()) {
            (true, _) => "Citing…",
            (false, true) => "+ Cite",
            (false, false) => "Cite",
        };
        div()
            .p(px(9.))
            .px(px(10.))
            .rounded(px(9.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .flex()
            .flex_col()
            .gap(px(4.))
            .when(r.decision == "drop", |d| d.opacity(0.6))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .id(("result-title", ix))
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text)
                            .when_some(link, |d, link| {
                                d.cursor_pointer()
                                    .hover(gpui_kit::Styled::underline)
                                    .on_click(move |_, _, cx| cx.open_url(&link))
                            })
                            .child(r.title.clone()),
                    )
                    .child(
                        tag(("cite", ix), cite_label, Look::Tint(calm), theme).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if !this.is_busy() {
                                    this.cite(&cite_id, cx);
                                }
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary)
                    .child(meta_line(r)),
            )
            .when(!badges.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(3.)).children(badges))
            })
            .when(!r.why.is_empty(), |d| {
                let lead = match r.suggest.as_str() {
                    "keep" => "Keep? ",
                    "drop" => "Drop? ",
                    _ => "",
                };
                let theme_note = if r.theme.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", r.theme)
                };
                d.child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary)
                        .child(format!("{lead}{}{theme_note}", r.why)),
                )
            })
            .when_some(reason, |d, input| d.child(field(&input, theme)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        chip(("keep", ix), "Keep", r.decision == "keep", theme).on_click(
                            cx.listener(move |this, _, _, cx| this.decide(&keep_id, "keep", cx)),
                        ),
                    )
                    .child(
                        chip(("drop", ix), "Drop", r.decision == "drop", theme).on_click(
                            cx.listener(move |this, _, _, cx| this.decide(&drop_id, "drop", cx)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        tag(
                            ("note", ix),
                            if doing("note") {
                                "Opening…"
                            } else {
                                "Open note"
                            },
                            Look::Plain,
                            theme,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.keep_file(&note_id, false, cx)),
                        ),
                    )
                    .child(
                        tag(
                            ("pdf", ix),
                            if doing("pdf") {
                                "Getting PDF…"
                            } else {
                                "Get PDF"
                            },
                            Look::Plain,
                            theme,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.keep_file(&pdf_id, true, cx)),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// Blueprint 6's ledger card: CLAIMS LEDGER (VERIFY CLAIMS), the claims quoted with their badges.
    pub(super) fn ledger_card(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = ordered_claims(&self.claims, true)
            .into_iter()
            .take(4)
            .enumerate()
            .map(|(ix, c)| {
                div()
                    .id(("ledger-row", ix))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(3.))
                    .when(ix > 0, |d| d.border_t_1().border_color(theme.border))
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(theme.text)
                            .child(format!("\"{}\"", c.text)),
                    )
                    .child(rating_badge(c.rating, theme))
                    .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Claims, cx)))
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .p(px(8.))
            .px(px(10.))
            .rounded(px(9.))
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .child(
                div()
                    .id("ledger-verify")
                    .mb(px(5.))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_secondary)
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme.text))
                    .child("CLAIMS LEDGER (VERIFY CLAIMS)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let t = verify_claims(this.session.as_ref());
                        this.task(t, cx);
                    })),
            )
            .children(rows)
            .when(empty, |d| {
                d.child(div().text_size(px(11.)).text_color(theme.text_tertiary).child(
                    "No claims checked yet. Verify claims checks the open file against its sources.",
                ))
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)]
    fn session_view(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = &self.session else {
            return div().into_any_element();
        };
        let s = session;
        let count = |show: Show| s.results.iter().filter(|r| show.shows(&r.decision)).count();
        let to_add = s
            .results
            .iter()
            .filter(|r| r.decision == "keep" && r.in_bib.is_empty())
            .count();
        let last = s.runs.last().map(|run| {
            run.per_source
                .iter()
                .map(|(id, r)| {
                    let label = spectrum_references::research::sources::source(id)
                        .map_or(id.as_str(), |s| s.label());
                    match &r.error {
                        Some(_) => format!("{label} failed"),
                        None => format!("{label} {}", r.count),
                    }
                })
                .collect::<Vec<_>>()
                .join(" · ")
        });
        let this = cx.entity().downgrade();
        let (sid, question) = (s.id.clone(), s.question.clone());
        let session_menu = icon_menu_button(
            "session-menu",
            "Session actions",
            icon(SpectrumIcon::ChevronDown, 12., theme.text_tertiary),
            move |menu, _, _| {
                let (deep, related, verify, delete) =
                    (this.clone(), this.clone(), this.clone(), this.clone());
                let (q, sid2) = (question.clone(), sid.clone());
                menu.item(
                    PopupMenuItem::new("Deep research").on_click(move |_, _, cx| {
                        let (q, sid) = (q.clone(), sid2.clone());
                        let _ = deep.update(cx, |p, cx| p.task(deep_research(&q, Some(&sid)), cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Draft related work").on_click(move |_, _, cx| {
                        let _ = related.update(cx, |p, cx| {
                            let t = related_work(p.session.as_ref());
                            p.task(t, cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new("Verify claims").on_click(move |_, _, cx| {
                        let _ = verify.update(cx, |p, cx| {
                            let t = verify_claims(p.session.as_ref());
                            p.task(t, cx);
                        });
                    }),
                )
                .separator()
                .item(PopupMenuItem::new("Delete session…").on_click({
                    let sid = sid.clone();
                    move |_, window, cx| {
                        let _ =
                            delete.update(cx, |p, cx| p.delete_session(sid.clone(), window, cx));
                    }
                }))
            },
        );
        // chips that wrap: the sidebar is too narrow for four segments
        let tabs = div()
            .flex()
            .flex_wrap()
            .gap(px(4.))
            .children(Show::ALL.iter().enumerate().map(|(ix, show)| {
                let show = *show;
                chip(
                    ("show", ix),
                    format!("{} {}", show.label(), count(show)),
                    self.show == show,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.show = show;
                    cx.notify();
                }))
            }));
        let results: Vec<AnyElement> = s
            .results
            .iter()
            .filter(|r| self.show.shows(&r.decision))
            .map(|r| self.result_card(r, theme, cx))
            .collect();
        let empty = results.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .id("all-sessions")
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .cursor_pointer()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child("‹ All sessions")
                            .on_click(cx.listener(|this, _, _, cx| this.open_session(None, cx))),
                    )
                    .child(div().flex_1())
                    .child(session_menu),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.question.clone()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(format!(
                        "{}, last {}{}",
                        plural(s.runs.len(), "search", "searches"),
                        time_ago(&s.updated_at, SystemTime::now()).to_lowercase(),
                        last.map(|l| format!(". {l}")).unwrap_or_default()
                    )),
            )
            .child(tabs)
            .when(to_add > 0, |d| {
                d.child(
                    PillButton::secondary(
                        "add-kept",
                        format!(
                            "Add {} to .bib",
                            plural(to_add, "kept paper", "kept papers")
                        ),
                    )
                    .icon(SpectrumIcon::FileBib)
                    .disabled(self.is_busy())
                    .on_click(cx.listener(|this, _, _, cx| this.add(None, false, cx))),
                )
            })
            .children(results)
            .when(empty, |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child(if s.results.is_empty() {
                            "Nothing found. Try other words, or more sources."
                        } else {
                            "No results here."
                        }),
                )
            })
            .into_any_element()
    }

    fn workflow_row(
        id: &'static str,
        glyph: SpectrumIcon,
        label: &'static str,
        theme: &SpectrumTheme,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let calm = theme.sidebar_tab(SidebarTab::Research);
        div()
            .id(id)
            .min_h(px(32.))
            .py(px(6.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .text_size(px(12.))
            .text_color(theme.text)
            .cursor_pointer()
            .hover(move |s| s.bg(calm.hover))
            .child(icon(glyph, 14., calm.fg))
            .child(div().flex_1().min_w_0().child(label))
            .child(icon(SpectrumIcon::ChevronRight, 11., theme.text_tertiary))
    }

    fn suggestions_view(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (found, picked) = self.suggestions.as_ref()?;
        let rows = found.papers.iter().enumerate().map(|(i, p)| {
            let on = picked.contains(&i);
            div()
                .id(("suggestion", i))
                .flex()
                .gap(px(6.))
                .p(px(6.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(theme.bg_hover))
                .child(
                    div()
                        .flex_none()
                        .mt(px(2.))
                        .size(px(14.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(theme.border_strong)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| d.child(icon(SpectrumIcon::Check, 10., theme.text))),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(12.)).child(p.title.clone()))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_tertiary)
                                .child(
                                    [
                                        p.authors.first().cloned().unwrap_or_default(),
                                        p.year.clone(),
                                    ]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" • "),
                                ),
                        )
                        .when(!p.reason.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_secondary)
                                    .child(p.reason.clone()),
                            )
                        }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some((_, picked)) = &mut this.suggestions
                        && !picked.remove(&i)
                    {
                        picked.insert(i);
                    }
                    cx.notify();
                }))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .when(!found.queries.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(format!("Searched for: {}", found.queries.join(" · "))),
                    )
                })
                .children(rows)
                .when(!found.papers.is_empty(), |d| {
                    d.child(
                        PillButton::primary("add-suggestions", "Add to .bib and cite")
                            .icon(SpectrumIcon::Cite)
                            .disabled(self.is_busy())
                            .on_click(cx.listener(|this, _, _, cx| this.add_suggestions(cx))),
                    )
                })
                .into_any_element(),
        )
    }

    fn home_view(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let sessions = self
            .sessions
            .iter()
            .enumerate()
            .map(|(ix, s)| {
                let (open_id, del_id) = (s.id.clone(), s.id.clone());
                let hover = theme.bg_hover;
                div()
                    .id(("session", ix))
                    .h(px(28.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(move |st| st.bg(hover))
                    .child(icon(SpectrumIcon::Research, 13., theme.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .child(s.question.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(if s.kept > 0 {
                                format!("{} kept", s.kept)
                            } else {
                                time_ago(&s.updated_at, SystemTime::now())
                            }),
                    )
                    .child(
                        IconButton::plain(("session-delete", ix), SpectrumIcon::Trash, theme)
                            .size(18.)
                            .tooltip("Delete session")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.delete_session(del_id.clone(), window, cx);
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_session(Some(open_id.clone()), cx);
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        let suggesting = self.busy.as_deref() == Some("suggest");
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(heading("WORKFLOWS", theme))
            .child(
                Self::workflow_row("wf-cite", SpectrumIcon::Cite, "Find citations for selection", theme)
                    .when(suggesting, |d| d.opacity(0.6))
                    .on_click(cx.listener(|this, _, window, cx| this.find_citations(window, cx))),
            )
            .children(self.suggestions_view(theme, cx))
            .child(
                Self::workflow_row("wf-related", SpectrumIcon::FileText, "Draft related work", theme).on_click(
                    cx.listener(|this, _, _, cx| {
                        let t = related_work(None);
                        this.task(t, cx);
                    }),
                ),
            )
            .child(
                Self::workflow_row("wf-verify", SpectrumIcon::Review, "Verify claims", theme).on_click(cx.listener(
                    |this, _, _, cx| {
                        let t = verify_claims(None);
                        this.task(t, cx);
                    },
                )),
            )
            .child(self.ledger_card(theme, cx))
            .child(heading("SESSIONS", theme))
            .children(sessions)
            .when(self.sessions.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child("Each question you search is kept here as a session, with its results and your decisions."),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)]
    fn claims_tab(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let rows = ordered_claims(&self.claims, self.worst)
            .into_iter()
            .enumerate()
            .map(|(ix, c)| {
                let (file, line, id) = (c.file.clone(), c.line, c.id.clone());
                let (todo, todo_file) = (spectrum_references::claim_todo(&c), c.file.clone());
                let read = c.read.clone();
                card(theme)
                    .p(px(9.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(3.))
                            .child(rating_badge(c.rating, theme))
                            .children(
                                c.keys.iter().map(|k| {
                                    badge(k.clone(), theme.text_secondary, theme.bg_subtle)
                                }),
                            ),
                    )
                    .child(div().text_size(px(12.)).child(format!("“{}”", c.text)))
                    .when_some(c.quote.clone(), |d, q| {
                        d.child(
                            div()
                                .pl(px(8.))
                                .border_l_2()
                                .border_color(theme.border_strong)
                                .text_size(px(11.))
                                .text_color(theme.text_secondary)
                                .child(format!("“{q}”")),
                        )
                    })
                    .when_some(c.note.clone(), |d, n| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_tertiary)
                                .child(n),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id(("claim-at", ix))
                                    .text_size(px(11.))
                                    .text_color(theme.accent)
                                    .cursor_pointer()
                                    .child(format!("{file}:{line}"))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(ResearchEvent::Jump {
                                            file: file.clone(),
                                            line,
                                        });
                                    })),
                            )
                            .when_some(read, |d, read| {
                                let place = read.place.clone();
                                let is_link = read.is_link();
                                d.child(
                                    div()
                                        .id(("claim-read", ix))
                                        .text_size(px(11.))
                                        .text_color(theme.text_tertiary)
                                        .cursor_pointer()
                                        .child(read.line())
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            if is_link {
                                                cx.open_url(&place);
                                            } else {
                                                cx.emit(ResearchEvent::Open(place.clone().into()));
                                            }
                                        })),
                                )
                            })
                            .child(div().flex_1())
                            .child(
                                IconButton::plain(("claim-todo", ix), SpectrumIcon::Todo, theme)
                                    .size(18.)
                                    .tooltip("Add to-do")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(ResearchEvent::AddTodo {
                                            text: todo.clone(),
                                            file: todo_file.clone(),
                                            line,
                                        });
                                    })),
                            )
                            .child(
                                IconButton::plain(("claim-delete", ix), SpectrumIcon::Trash, theme)
                                    .size(18.)
                                    .tooltip("Delete")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.delete_claim(&id, cx);
                                    })),
                            ),
                    )
            });
        let counts = ledger_counts(&self.claims).join(" · ");
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(heading("CLAIMS LEDGER", theme))
                    .child(div().flex_1())
                    .child(
                        IconButton::plain("claims-refresh", SpectrumIcon::Refresh, theme)
                            .tooltip("Refresh")
                            .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
                    ),
            )
            .child(
                PillButton::primary("claims-verify", "Verify claims")
                    .icon(SpectrumIcon::Review)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let t = verify_claims(this.session.as_ref());
                        this.task(t, cx);
                    })),
            )
            .when(self.claims.is_empty(), |d| {
                d.child(div().text_size(px(12.)).text_color(theme.text_tertiary).child(
                    "Verify claims checks each claim in the open file against the source it cites, and records what it found here.",
                ))
            })
            .when(!self.claims.is_empty(), |d| {
                d.child(div().text_size(px(11.)).text_color(theme.text_secondary).child(counts))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .child(chip("worst", "Problems first", self.worst, theme).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.worst = !this.worst;
                                    cx.notify();
                                },
                            )))
                            .child(chip("copy-table", "Copy as table", false, theme).on_click(cx.listener(
                                |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(ledger_markdown(&this.claims)));
                                    this.status = "Copied the claims as a table.".into();
                                    cx.notify();
                                },
                            ))),
                    )
                    .children(rows)
            })
            .into_any_element()
    }
}

impl Render for ResearchPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_reasons(window, cx);
        let theme = cx.global::<SpectrumTheme>().clone();
        let tab = self.tab;
        let calm = theme.sidebar_tab(SidebarTab::Research);
        let tabs = [
            (Tab::Search, SpectrumIcon::Search, "Search"),
            (Tab::Claims, SpectrumIcon::Review, "Claims Ledger"),
            (Tab::Zotero, SpectrumIcon::Zotero, "Zotero"),
        ]
        .into_iter()
        .enumerate()
        .map(|(ix, (t, glyph, label))| {
            let on = t == tab;
            let look = if on { Look::Tint(calm) } else { Look::Plain };
            let colour = if on { calm.text } else { theme.text_secondary };
            let mut pill = tag(("research-tab", ix), "", look, &theme);
            pill = pill.child(icon(glyph, 11., colour)).child(label);
            pill.on_click(cx.listener(move |this, _, _, cx| this.set_tab(t, cx)))
                .into_any_element()
        })
        .collect::<Vec<_>>();
        let shown = spectrum_references::research::sources::all_sources()
            .iter()
            .filter(|s| !matches!(s.id(), "web" | "zotero" | "bib"))
            .count();
        let pinned = div()
            .id("pin-in-settings")
            .ml_auto()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(3.))
            .text_size(px(10.5))
            .text_color(theme.text_tertiary)
            .cursor_pointer()
            .child(format!("Pinned: {} of {shown} •", self.pinned.len()))
            .child(icon(SpectrumIcon::Settings, 10., theme.text_tertiary))
            .child("Pin in Settings")
            .on_click(|_, window, cx| super::pin_in_settings(window, cx));
        let body = match tab {
            Tab::Search => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(self.search_form(&theme, cx))
                .child(if self.session.is_some() {
                    self.session_view(&theme, cx)
                } else {
                    self.home_view(&theme, cx)
                })
                .into_any_element(),
            Tab::Claims => self.claims_tab(&theme, cx),
            Tab::Zotero => self.zotero_tab(&theme, cx),
        };
        div()
            .id("research-panel")
            .track_focus(&self.focus_handle)
            .key_context("Research")
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border)
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .px(px(8.))
                    .py(px(6.))
                    .bg(theme.bg_subtle)
                    .border_b_1()
                    .border_color(theme.border)
                    .children(tabs)
                    .child(pinned),
            )
            .child(
                div()
                    .id("research-scroll")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(theme.bg_panel)
                    .p(px(10.))
                    .child(body),
            )
    }
}
