//! Research's Zotero tab (2.8's `ZoteroCite.tsx` and Settings › Zotero): whether Zotero runs and what it
//! allows, Allow Spectrum in Zotero… (Cancel while Zotero asks), Disconnect, Cite from Zotero (Better
//! BibTeX's picker), a library search to cite from, and the project's collection kept in step.

use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use spectrum_core::UserNotice;
use spectrum_i18n::research::Key as R;
use spectrum_references::{RefError, SyncOptions, SyncOutcome};
use spectrum_theme::{SidebarTab, SpectrumTheme};
use spectrum_ui::{PillButton, SpectrumIcon, Tone, card, icon, show_notice, tr, tr_fill};

use super::{ResearchEvent, ResearchPanel};
use crate::runtime::spawn_tokio;

/// What a sync's outcome says in the tab.
pub(crate) fn sync_line(outcome: &SyncOutcome, cx: &App) -> String {
    match outcome {
        SyncOutcome::Off => tr(cx, R::ZoteroSyncOff).into(),
        SyncOutcome::Unreachable(m)
        | SyncOutcome::ReadOnly(m)
        | SyncOutcome::Waiting(m)
        | SyncOutcome::Error(m) => m.clone(),
        SyncOutcome::Empty => tr(cx, R::ZoteroSyncEmpty).into(),
        SyncOutcome::Synced {
            collection,
            counts,
            message,
            ..
        } => message.clone().unwrap_or_else(|| {
            tr_fill(
                cx,
                R::ZoteroSynced,
                &[
                    ("collection", collection),
                    ("added", &counts.added),
                    ("created", &counts.created),
                ],
            )
        }),
    }
}

impl ResearchPanel {
    pub(super) fn zotero_refresh(&mut self, cx: &mut Context<Self>) {
        let zotero = self.zotero.clone();
        cx.spawn(async move |this, cx| {
            let status = spawn_tokio(async move { zotero.status().await }).await.ok();
            let _ = this.update(cx, |this, cx| {
                this.zotero_status = status;
                cx.notify();
            });
        })
        .detach();
    }

    fn zotero_allow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = Some("zotero".into());
        self.zotero_note = tr(cx, R::ZoteroWaiting).into();
        cx.notify();
        let zotero = self.zotero.clone();
        cx.spawn_in(window, async move |this, cx| {
            let out = spawn_tokio(async move { zotero.authorise().await })
                .await
                .map_err(|e| e.to_string());
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                this.zotero_note.clear();
                match out.and_then(|r| match r {
                    Err(RefError::Cancelled) => Ok(None),
                    r => r.map(Some).map_err(|e| e.to_string()),
                }) {
                    Ok(None) => {}
                    Ok(Some(status)) => {
                        this.zotero_status = Some(status);
                        this.zotero_sync(Vec::new(), cx);
                    }
                    Err(e) => {
                        let notice = UserNotice::new(tr(cx, R::ZoteroDenied), e);
                        show_notice(window, cx, &notice, Tone::Error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn zotero_disconnect(&mut self, cx: &mut Context<Self>) {
        let zotero = self.zotero.clone();
        cx.spawn(async move |this, cx| {
            // the permission is still in the keychain
            if let Ok(Err(err)) = spawn_tokio(async move { zotero.forget_key().await }).await {
                tracing::warn!(%err, "Zotero's key wasn't forgotten");
                cx.update(|cx| crate::saving::say(&err.notice(), cx));
            }
            let _ = this.update(cx, super::ResearchPanel::zotero_refresh);
        })
        .detach();
    }

    /// Better BibTeX's picker: what's picked goes into the `.bib` and is cited.
    pub(crate) fn zotero_pick(&mut self, cx: &mut Context<Self>) {
        self.busy = Some("zotero".into());
        self.zotero_note = tr(cx, R::ZoteroPicking).into();
        cx.notify();
        let (zotero, root) = (self.zotero.clone(), self.root.clone());
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                let main = spectrum_core::project::read_meta(&root)
                    .ok()
                    .flatten()
                    .and_then(|m| m.main_file)
                    .and_then(|m| std::fs::read_to_string(root.join(m)).ok())
                    .unwrap_or_default();
                let command = spectrum_references::citation_command(&main).trim_start_matches('\\');
                zotero.pick_citation(&root, command, "").await
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                this.zotero_note.clear();
                match out {
                    Ok(Some((_, resolved))) => {
                        let added = resolved.added();
                        let keys: Vec<String> = resolved
                            .results
                            .iter()
                            .filter(|r| !r.key.is_empty())
                            .map(|r| r.key.clone())
                            .collect();
                        if !added.is_empty() {
                            cx.emit(ResearchEvent::BibWritten { added });
                        }
                        if !keys.is_empty() {
                            cx.emit(ResearchEvent::Cite(keys));
                        }
                    }
                    Ok(None) => {}
                    Err(e) => this.zotero_note = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn search_library(&mut self, cx: &mut Context<Self>) {
        let q = self.zotero_query.read(cx).value().trim().to_owned();
        if q.is_empty() {
            return;
        }
        let zotero = self.zotero.clone();
        self.zotero_note = tr(cx, R::ZoteroSearching).into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move { zotero.search_library(&q, 25, true).await })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match out {
                    Ok(items) => {
                        this.zotero_note = if items.is_empty() {
                            tr(cx, R::ZoteroNoMatch).into()
                        } else {
                            String::new()
                        };
                        this.library = items;
                    }
                    Err(e) => this.zotero_note = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn zotero_cite(&mut self, item_key: String, cx: &mut Context<Self>) {
        let (zotero, root) = (self.zotero.clone(), self.root.clone());
        cx.spawn(async move |this, cx| {
            let out =
                spawn_tokio(async move { zotero.import_refs(&root, &[item_key], &[], "").await })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match out {
                    Ok(resolved) => {
                        let added = resolved.added();
                        let keys: Vec<String> = resolved
                            .results
                            .iter()
                            .filter(|r| !r.key.is_empty())
                            .map(|r| r.key.clone())
                            .collect();
                        if !added.is_empty() {
                            cx.emit(ResearchEvent::BibWritten { added });
                        }
                        if keys.is_empty() {
                            this.zotero_note = resolved
                                .results
                                .first()
                                .map(|r| r.message.clone())
                                .unwrap_or_default();
                        } else {
                            cx.emit(ResearchEvent::Cite(keys));
                        }
                    }
                    Err(e) => this.zotero_note = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Keeps the project's Zotero collection in step (after adds, `.bib` saves and on opening the tab).
    pub fn zotero_sync(&mut self, added: Vec<String>, cx: &mut Context<Self>) {
        let (zotero, root) = (self.zotero.clone(), self.root.clone());
        let pulling = crate::github::hub(cx).read(cx).pulling(&root);
        cx.spawn(async move |this, cx| {
            let options = SyncOptions {
                added,
                pulling,
                ..SyncOptions::default()
            };
            let out =
                spawn_tokio(async move { zotero.sync_collection(&root, &options).await }).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(outcome) = out
                    && outcome != SyncOutcome::Off
                {
                    this.zotero_note = sync_line(&outcome, cx);
                    cx.emit(ResearchEvent::ZoteroSynced(outcome));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn zotero_tab(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let calm = theme.sidebar_tab(SidebarTab::Research);
        let busy = self.busy.as_deref() == Some("zotero");
        let status = self.zotero_status.clone().unwrap_or_default();
        let line = |text: String, colour| div().text_size(px(12.)).text_color(colour).child(text);
        let mut facts = Vec::new();
        if status.running {
            let api = match status.local_api.as_str() {
                "on" => tr(cx, R::ZoteroApiOn),
                "off" => tr(cx, R::ZoteroApiOff),
                "missing" => tr(cx, R::ZoteroApiMissing),
                other => other,
            };
            facts.push(tr_fill(
                cx,
                R::ZoteroVersion,
                &[("version", &status.version), ("api", &api)],
            ));
            facts.push(match &status.better_bibtex {
                Some(v) => format!("Better BibTeX {v}"),
                None => tr(cx, R::ZoteroNoBetterBibtex).into(),
            });
            facts.push(
                tr(
                    cx,
                    if status.authorised {
                        R::ZoteroAllowed
                    } else {
                        R::ZoteroNotAllowed
                    },
                )
                .into(),
            );
        }
        let header = card(theme)
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon(SpectrumIcon::Zotero, 14., calm.fg))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(
                                cx,
                                if self.zotero_status.is_none() {
                                    R::ZoteroLooking
                                } else if status.running {
                                    R::ZoteroOpen
                                } else {
                                    R::ZoteroNotOpen
                                },
                            )),
                    )
                    .child(
                        spectrum_ui::IconButton::plain(
                            "zotero-refresh",
                            SpectrumIcon::Refresh,
                            theme,
                        )
                        .tooltip(tr(cx, R::ZoteroCheckAgain))
                        .on_click(cx.listener(|this, _, _, cx| this.zotero_refresh(cx))),
                    ),
            )
            .children(facts.into_iter().map(|f| line(f, theme.text_secondary)))
            .children(status.message.clone().map(|m| line(m, theme.text_tertiary)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .when(busy, |d| {
                        d.child(
                            PillButton::secondary("zotero-cancel", tr(cx, R::SourceCancel))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.zotero.cancel_prompt();
                                    this.busy = None;
                                    this.zotero_note.clear();
                                    cx.notify();
                                })),
                        )
                    })
                    .when(
                        !busy && status.running && !status.authorised && status.writes,
                        |d| {
                            d.child(
                                PillButton::primary("zotero-allow", tr(cx, R::ZoteroAllow))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.zotero_allow(window, cx);
                                    })),
                            )
                        },
                    )
                    .when(!busy && status.cayw, |d| {
                        d.child(
                            PillButton::secondary("zotero-pick", tr(cx, R::ZoteroCiteFrom))
                                .icon(SpectrumIcon::Cite)
                                .on_click(cx.listener(|this, _, _, cx| this.zotero_pick(cx))),
                        )
                    })
                    .when(!busy && status.authorised, |d| {
                        d.child(
                            PillButton::secondary("zotero-sync", tr(cx, R::ZoteroSync)).on_click(
                                cx.listener(|this, _, _, cx| this.zotero_sync(Vec::new(), cx)),
                            ),
                        )
                        .child(
                            PillButton::danger("zotero-disconnect", tr(cx, R::ZoteroDisconnect))
                                .on_click(cx.listener(|this, _, _, cx| this.zotero_disconnect(cx))),
                        )
                    }),
            );
        let results = self.library.iter().enumerate().map(|(ix, item)| {
            let key = item.item_key.clone();
            let meta = [
                item.authors.first().cloned().unwrap_or_default(),
                item.year.clone(),
                item.venue.clone(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            card(theme)
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(item.title.clone()),
                )
                .child(line(meta, theme.text_tertiary))
                .child(
                    div().flex().child(div().flex_1()).child(
                        PillButton::secondary(("zotero-cite", ix), tr(cx, R::ResearchCite))
                            .icon(SpectrumIcon::Cite)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.zotero_cite(key.clone(), cx);
                            })),
                    ),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(header)
            .child(
                div()
                    .h(px(30.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_panel)
                    .text_size(px(12.))
                    .child(spectrum_ui::input::Input::new(&self.zotero_query).appearance(false)),
            )
            .when(!self.zotero_note.is_empty(), |d| {
                d.child(line(self.zotero_note.clone(), theme.text_secondary))
            })
            .children(results)
            .into_any_element()
    }
}
