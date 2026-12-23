//! How Research looks: Blueprint 6's calm sidebar card in the Research tab's teal pastel. Search | Claims
//! Ledger | Zotero on top; the sources row, the question and its filters; a session's results as cards with
//! their badges, or the workflows and the saved sessions; the ledger's rows with their rating badges.

use std::time::SystemTime;

use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, FontWeight, Hsla, IntoElement, KeyDownEvent,
    ParentElement, Render, Styled, Window, div, prelude::*, px,
};
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_references::research::{ResearchResult, deep_research, related_work, verify_claims};
use spectrum_references::{ClaimRow, Rating, ledger_markdown, ordered_claims};
use spectrum_theme::{SidebarTab, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    IconButton, PillButton, SpectrumIcon, card, fit_hint, icon, icon_menu_button, locale, tr,
    tr_fill,
};

use super::sources::chip;
use super::{ResearchEvent, ResearchPanel, Show, Tab, counted};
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
pub(super) fn meta_line(r: &ResearchResult, locale: Locale) -> String {
    let authors = match r.authors.len() {
        0 => String::new(),
        1 | 2 => r.authors.join(", "),
        _ => R::ResearchEtAl.fill(locale, &[("author", &r.authors[0])]),
    };
    [
        authors,
        r.year.clone(),
        r.venue.clone(),
        if r.doi.is_empty() {
            String::new()
        } else {
            R::ResearchDoiVerified.text(locale).into()
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" • ")
}

/// A rating's badge in the plan's colours (Supported green, Needs cite ochre, Unsupported red).
fn rating_badge(rating: Rating, theme: &SpectrumTheme, cx: &App) -> AnyElement {
    let (label, slot) = match rating {
        Rating::Supported => (R::ResearchRatingSupported, Some(ToolbarSlot::Diagram)),
        Rating::Partly => (R::ResearchRatingPartly, Some(ToolbarSlot::Figure)),
        Rating::Unsupported => (R::ResearchRatingUnsupported, Some(ToolbarSlot::Insert)),
        Rating::NeedsSource => (R::ResearchRatingNeedsCite, Some(ToolbarSlot::Table)),
        Rating::NotCheckable => (R::ResearchRatingNotCheckable, None),
    };
    let label = tr(cx, label);
    match slot {
        Some(slot) => tags::badge(label, hue(theme, slot)).into_any_element(),
        None => badge(label, theme.text_secondary, theme.bg_subtle).into_any_element(),
    }
}

/// The ledger's counts, worst last, each rating that has claims (`3 supported · 1 unsupported`).
fn ledger_counts(claims: &[ClaimRow], cx: &App) -> Vec<String> {
    Rating::ORDER
        .iter()
        .map(|r| (claims.iter().filter(|c| c.rating == *r).count(), *r))
        .filter(|(n, _)| *n > 0)
        .map(|(n, r)| {
            let key = match r {
                Rating::Supported => R::ResearchCountSupported,
                Rating::Partly => R::ResearchCountPartly,
                Rating::Unsupported => R::ResearchCountUnsupported,
                Rating::NeedsSource => R::ResearchCountNeedsSource,
                Rating::NotCheckable => R::ResearchCountNotCheckable,
            };
            tr_fill(cx, key, &[("count", &n)])
        })
        .collect()
}

/// Where a claim was checked: the abstract, or the full text and its page.
fn read_line(read: &spectrum_references::ReadIn, cx: &App) -> String {
    if read.kind == "abstract" {
        tr(cx, R::ResearchReadAbstract).to_owned()
    } else {
        match read.page {
            Some(page) => tr_fill(cx, R::ResearchReadFullPage, &[("page", &page)]),
            None => tr(cx, R::ResearchReadFull).to_owned(),
        }
    }
}

/// A source's name (the web search's in the UI's language; the rest are names).
pub(super) fn source_label(id: &str, cx: &App) -> &'static str {
    if id == "web" {
        return tr(cx, R::SourceWeb);
    }
    spectrum_references::research::sources::source(id).map_or("", |s| s.label())
}

/// Where a result opens: its free copy, its page, or its DOI.
fn link_of(r: &ResearchResult) -> Option<String> {
    [&r.open_access, &r.url]
        .into_iter()
        .find(|l| !l.is_empty())
        .cloned()
        .or_else(|| (!r.doi.is_empty()).then(|| format!("https://doi.org/{}", r.doi)))
}

impl ResearchPanel {
    /// The open session's results, as the tab lists them.
    fn listed(&self) -> impl Iterator<Item = &ResearchResult> {
        let results = self.session.iter().flat_map(|s| s.results.iter());
        results.filter(|r| self.show.shows(&r.decision))
    }

    /// ↑ ↓ Home and End go through the rows and Enter opens one. On a result, K keeps it, D drops it and C cites it.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.on_key(event, &self.focus_handle, window, cx)
            || event.keystroke.modifiers.modified()
            || self.tab != Tab::Search
        {
            return;
        }
        let at = self.rows.at(window);
        let Some((id, link)) = at
            .and_then(|ix| self.listed().nth(ix))
            .map(|r| (r.id.clone(), link_of(r)))
        else {
            return;
        };
        match event.keystroke.key.as_str() {
            "enter" => link.into_iter().for_each(|link| cx.open_url(&link)),
            "k" => self.decide(&id, "keep", cx),
            "d" => self.decide(&id, "drop", cx),
            "c" if !self.is_busy() => self.cite(&id, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn search_form(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy.as_deref() == Some("search");
        let has_session = self.session.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                field(&self.question, theme)
                    .on_prepaint(fit_hint(
                        &self.question,
                        tr(cx, R::ResearchQuestionPlaceholder),
                    ))
                    .debug_selector(|| "research-question".into()),
            )
            .child(
                div()
                    .debug_selector(|| "research-sources".into())
                    .child(self.sources_row(theme, cx)),
            )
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
                        chip(
                            "preprints",
                            tr(cx, R::ResearchPreprints),
                            self.preprints,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.preprints = !this.preprints;
                            cx.notify();
                        })),
                    )
                    .child(
                        chip("triage", tr(cx, R::ResearchSortWithAi), self.triage, theme).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.triage = !this.triage;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        PillButton::primary(
                            "research-search",
                            tr(
                                cx,
                                if has_session {
                                    R::ResearchSearchAgain
                                } else {
                                    R::ResearchSearch
                                },
                            ),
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
                        PillButton::secondary("research-deep", tr(cx, R::ResearchDeepResearch))
                            .icon(SpectrumIcon::Agent)
                            .disabled(self.is_busy())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let q = this.question.read(cx).value().trim().to_owned();
                                if q.is_empty() {
                                    this.status = tr(cx, R::ResearchTypeQuestion).into();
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
        let link = link_of(r);
        let mut badges: Vec<AnyElement> = r
            .sources
            .iter()
            .map(|s| {
                let label = match source_label(s, cx) {
                    "" => s.clone(),
                    l => l.to_owned(),
                };
                badge(label, theme.text_secondary, theme.bg_subtle).into_any_element()
            })
            .collect();
        if let Some(n) = r.citations {
            badges.push(
                badge(
                    tr_fill(cx, R::ResearchCitedCount, &[("count", &n)]),
                    theme.text_secondary,
                    theme.bg_subtle,
                )
                .into_any_element(),
            );
        }
        if !r.open_access.is_empty() {
            badges.push(
                badge(
                    tr(cx, R::ResearchOpenAccess),
                    theme.green_text(),
                    theme.green_soft,
                )
                .into_any_element(),
            );
        }
        if r.preprint == Some(true) {
            badges.push(
                badge(
                    tr(cx, R::ResearchPreprint),
                    theme.amber_text(),
                    theme.amber_soft,
                )
                .into_any_element(),
            );
        }
        if !r.in_bib.is_empty() {
            badges.push(
                badge(
                    tr_fill(cx, R::ResearchInBib, &[("key", &r.in_bib)]),
                    calm.text,
                    calm.active,
                )
                .into_any_element(),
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
        let cite_label = tr(
            cx,
            match (citing, r.in_bib.is_empty()) {
                (true, _) => R::ResearchCiting,
                (false, true) => R::ResearchCiteNew,
                (false, false) => R::ResearchCite,
            },
        );
        let card = div()
            .id(("result", ix))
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
                    // where a long word has no room beside it, + Cite goes below the title
                    .flex_wrap()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .id(("result-title", ix))
                            .flex_1()
                            .min_w(px(110.))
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
                    .child(meta_line(r, locale(cx))),
            )
            .when(!badges.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(3.)).children(badges))
            })
            .when(!r.why.is_empty(), |d| {
                let why = match r.suggest.as_str() {
                    "keep" => tr_fill(cx, R::ResearchSuggestKeep, &[("why", &r.why)]),
                    "drop" => tr_fill(cx, R::ResearchSuggestDrop, &[("why", &r.why)]),
                    _ => r.why.clone(),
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
                        .child(format!("{why}{theme_note}")),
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
                        chip(
                            ("keep", ix),
                            tr(cx, R::ResearchKeep),
                            r.decision == "keep",
                            theme,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.decide(&keep_id, "keep", cx)),
                        ),
                    )
                    .child(
                        chip(
                            ("drop", ix),
                            tr(cx, R::ResearchDrop),
                            r.decision == "drop",
                            theme,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.decide(&drop_id, "drop", cx)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        tag(
                            ("note", ix),
                            tr(
                                cx,
                                if doing("note") {
                                    R::ResearchOpening
                                } else {
                                    R::ResearchOpenNote
                                },
                            ),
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
                            tr(
                                cx,
                                if doing("pdf") {
                                    R::ResearchGettingPdf
                                } else {
                                    R::ResearchGetPdf
                                },
                            ),
                            Look::Plain,
                            theme,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.keep_file(&pdf_id, true, cx)),
                        ),
                    ),
            );
        self.rows.row(card, theme, cx).into_any_element()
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
                    .child(rating_badge(c.rating, theme, cx))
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
                    .child(tr(cx, R::ResearchLedgerVerify))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let t = verify_claims(this.session.as_ref());
                        this.task(t, cx);
                    })),
            )
            .children(rows)
            .when(empty, |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_tertiary)
                        .child(tr(cx, R::ResearchLedgerEmpty)),
                )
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
                    let label = match source_label(id, cx) {
                        "" => id.as_str(),
                        l => l,
                    };
                    match &r.error {
                        Some(_) => tr_fill(cx, R::ResearchSourceFailed, &[("source", &label)]),
                        None => format!("{label} {}", r.count),
                    }
                })
                .collect::<Vec<_>>()
                .join(" · ")
        });
        let this = cx.entity().downgrade();
        let (sid, question) = (s.id.clone(), s.question.clone());
        let words = [
            R::ResearchDeepResearch,
            R::ResearchDraftRelatedWork,
            R::ResearchVerifyClaims,
            R::ResearchDeleteSessionMenu,
        ]
        .map(|k| tr(cx, k));
        let session_menu = icon_menu_button(
            "session-menu",
            tr(cx, R::ResearchSessionActions),
            icon(SpectrumIcon::ChevronDown, 12., theme.text_tertiary),
            move |menu, _, _| {
                let (deep, related, verify, delete) =
                    (this.clone(), this.clone(), this.clone(), this.clone());
                let (q, sid2) = (question.clone(), sid.clone());
                menu.item(PopupMenuItem::new(words[0]).on_click(move |_, _, cx| {
                    let (q, sid) = (q.clone(), sid2.clone());
                    let _ = deep.update(cx, |p, cx| p.task(deep_research(&q, Some(&sid)), cx));
                }))
                .item(PopupMenuItem::new(words[1]).on_click(move |_, _, cx| {
                    let _ = related.update(cx, |p, cx| {
                        let t = related_work(p.session.as_ref());
                        p.task(t, cx);
                    });
                }))
                .item(PopupMenuItem::new(words[2]).on_click(move |_, _, cx| {
                    let _ = verify.update(cx, |p, cx| {
                        let t = verify_claims(p.session.as_ref());
                        p.task(t, cx);
                    });
                }))
                .separator()
                .item(PopupMenuItem::new(words[3]).on_click({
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
                    tr_fill(cx, show.label(), &[("count", &count(show))]),
                    self.show == show,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.show = show;
                    cx.notify();
                }))
            }));
        let results: Vec<AnyElement> = self
            .listed()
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
                            .child(tr(cx, R::ResearchAllSessions))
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
                    .child({
                        let when = time_ago(&s.updated_at, SystemTime::now()).to_lowercase();
                        let runs = if s.runs.len() == 1 {
                            tr_fill(cx, R::ResearchRunsOne, &[("when", &when)])
                        } else {
                            tr_fill(
                                cx,
                                R::ResearchRunsMany,
                                &[("count", &s.runs.len()), ("when", &when)],
                            )
                        };
                        match last {
                            Some(sources) => tr_fill(
                                cx,
                                R::ResearchRunsWithSources,
                                &[("runs", &runs), ("sources", &sources)],
                            ),
                            None => runs,
                        }
                    }),
            )
            .child(tabs)
            .when(to_add > 0, |d| {
                d.child(
                    PillButton::secondary(
                        "add-kept",
                        counted(cx, to_add, R::ResearchAddKeptOne, R::ResearchAddKeptMany),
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
                        .child(tr(
                            cx,
                            if s.results.is_empty() {
                                R::ResearchNothingFound
                            } else {
                                R::ResearchNoResultsHere
                            },
                        )),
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
            let row = div()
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
                }));
            self.rows.row(row, theme, cx)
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
                            .child(tr_fill(
                                cx,
                                R::ResearchSearchedFor,
                                &[("queries", &found.queries.join(" · "))],
                            )),
                    )
                })
                .children(rows)
                .when(!found.papers.is_empty(), |d| {
                    d.child(
                        PillButton::primary("add-suggestions", tr(cx, R::ResearchAddAndCite))
                            .icon(SpectrumIcon::Cite)
                            .disabled(self.is_busy())
                            .on_click(cx.listener(|this, _, _, cx| this.add_suggestions(cx))),
                    )
                })
                .into_any_element(),
        )
    }

    fn home_view(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        // drawn above the sessions, so their rows come first for the keys
        let suggestions = self.suggestions_view(theme, cx);
        let sessions = self
            .sessions
            .iter()
            .enumerate()
            .map(|(ix, s)| {
                let (open_id, del_id) = (s.id.clone(), s.id.clone());
                let hover = theme.bg_hover;
                let row = div()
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
                                tr_fill(cx, R::ResearchKeptCount, &[("count", &s.kept)])
                            } else {
                                time_ago(&s.updated_at, SystemTime::now())
                            }),
                    )
                    .child(
                        IconButton::plain(("session-delete", ix), SpectrumIcon::Trash, theme)
                            .compact()
                            .tooltip(tr(cx, R::ResearchDeleteSession))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.delete_session(del_id.clone(), window, cx);
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_session(Some(open_id.clone()), cx);
                    }));
                self.rows.row(row, theme, cx).into_any_element()
            })
            .collect::<Vec<_>>();
        let suggesting = self.busy.as_deref() == Some("suggest");
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(heading(tr(cx, R::ResearchWorkflows), theme))
            .child(
                Self::workflow_row(
                    "wf-cite",
                    SpectrumIcon::Cite,
                    tr(cx, R::ResearchFindCitations),
                    theme,
                )
                .when(suggesting, |d| d.opacity(0.6))
                .on_click(cx.listener(|this, _, window, cx| this.find_citations(window, cx))),
            )
            .children(suggestions)
            .child(
                Self::workflow_row(
                    "wf-related",
                    SpectrumIcon::FileText,
                    tr(cx, R::ResearchDraftRelatedWork),
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    let t = related_work(None);
                    this.task(t, cx);
                })),
            )
            .child(
                Self::workflow_row(
                    "wf-verify",
                    SpectrumIcon::Review,
                    tr(cx, R::ResearchVerifyClaims),
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    let t = verify_claims(None);
                    this.task(t, cx);
                })),
            )
            .child(self.ledger_card(theme, cx))
            .child(heading(tr(cx, R::ResearchSessions), theme))
            .children(sessions)
            .when(self.sessions.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child(tr(cx, R::ResearchSessionsEmpty)),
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
                            .child(rating_badge(c.rating, theme, cx))
                            .children(
                                c.keys.iter().map(|k| {
                                    badge(k.clone(), theme.text_secondary, theme.bg_subtle)
                                }),
                            ),
                    )
                    .child(div().text_size(px(12.)).child(tr_fill(
                        cx,
                        R::ResearchQuoted,
                        &[("text", &c.text)],
                    )))
                    .when_some(c.quote.clone(), |d, q| {
                        d.child(
                            div()
                                .pl(px(8.))
                                .border_l_2()
                                .border_color(theme.border_strong)
                                .text_size(px(11.))
                                .text_color(theme.text_secondary)
                                .child(tr_fill(cx, R::ResearchQuoted, &[("text", &q)])),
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
                                        .child(read_line(&read, cx))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            if is_link {
                                                cx.open_url(&place);
                                            } else {
                                                cx.emit(ResearchEvent::Open(place.clone().into()));
                                            }
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .ml_auto()
                                    .flex_none()
                                    .flex()
                                    .gap(px(8.))
                                    .child(
                                        IconButton::plain(
                                            ("claim-todo", ix),
                                            SpectrumIcon::Todo,
                                            theme,
                                        )
                                        .compact()
                                        .tooltip(tr(cx, R::ResearchAddTodo))
                                        .on_click(
                                            cx.listener(move |_, _, _, cx| {
                                                cx.emit(ResearchEvent::AddTodo {
                                                    text: todo.clone(),
                                                    file: todo_file.clone(),
                                                    line,
                                                });
                                            }),
                                        ),
                                    )
                                    .child(
                                        IconButton::plain(
                                            ("claim-delete", ix),
                                            SpectrumIcon::Trash,
                                            theme,
                                        )
                                        .compact()
                                        .tooltip(tr(cx, R::ResearchDelete))
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.delete_claim(&id, cx);
                                            }),
                                        ),
                                    ),
                            ),
                    )
            });
        let counts = ledger_counts(&self.claims, cx).join(" · ");
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(heading(tr(cx, R::ResearchClaimsLedgerHeading), theme))
                    .child(div().flex_1())
                    .child(
                        IconButton::plain("claims-refresh", SpectrumIcon::Refresh, theme)
                            .tooltip(tr(cx, R::ResearchRefresh))
                            .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
                    ),
            )
            .child(
                PillButton::primary("claims-verify", tr(cx, R::ResearchVerifyClaims))
                    .icon(SpectrumIcon::Review)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let t = verify_claims(this.session.as_ref());
                        this.task(t, cx);
                    })),
            )
            .when(self.claims.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child(tr(cx, R::ResearchClaimsEmpty)),
                )
            })
            .when(!self.claims.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(counts),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.))
                        .child(
                            chip("worst", tr(cx, R::ResearchProblemsFirst), self.worst, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.worst = !this.worst;
                                    cx.notify();
                                })),
                        )
                        .child(
                            chip("copy-table", tr(cx, R::ResearchCopyAsTable), false, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        ledger_markdown(&this.claims),
                                    ));
                                    this.status = tr(cx, R::ResearchCopiedTable).into();
                                    cx.notify();
                                })),
                        ),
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
        self.rows.begin(window);
        let calm = theme.sidebar_tab(SidebarTab::Research);
        let tabs = [
            (Tab::Search, SpectrumIcon::Search, tr(cx, R::ResearchSearch)),
            (
                Tab::Claims,
                SpectrumIcon::Review,
                tr(cx, R::ResearchClaimsLedger),
            ),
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
            .child(tr_fill(
                cx,
                R::ResearchPinned,
                &[("pinned", &self.pinned.len()), ("shown", &shown)],
            ))
            .child(icon(SpectrumIcon::Settings, 10., theme.text_tertiary))
            .child(tr(cx, R::ResearchPinInSettings))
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
        self.rows.end(&self.focus_handle, window, cx);
        div()
            .id("research-panel")
            .track_focus(&self.focus_handle)
            .key_context("Research")
            .on_key_down(cx.listener(Self::on_key))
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
                    .rounded_t(px(11.))
                    .border_b_1()
                    .border_color(theme.border)
                    .children(tabs)
                    .child(pinned),
            )
            .child(
                div()
                    .id("research-scroll")
                    .track_scroll(&self.rows.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(theme.bg_panel)
                    .p(px(10.))
                    .child(body),
            )
    }
}
