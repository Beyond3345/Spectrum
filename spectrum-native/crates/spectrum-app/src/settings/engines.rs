//! Engines › Typst and Markdown: the default Typst version, older versions to download or remove,
//! Tinymist, and Pandoc, through spectrum-compile's downloads (3e).

use super::SettingsView;
use super::catalogue::Field;
use crate::runtime::spawn_tokio;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, px};
use spectrum_compile::{CancelToken, DownloadEvent, Downloader, EngineDownload, EngineManifest};
use spectrum_core::UserNotice;
use spectrum_i18n::settings::Key as S;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, Tone, choice_menu, setting_row, status_chip, tr, tr_fill};

fn size(bytes: Option<u64>) -> String {
    #[allow(clippy::cast_precision_loss)]
    bytes.map_or_else(String::new, |b| {
        format!(" · {:.0} MB", b as f64 / 1_048_576.0)
    })
}

enum Job {
    Install(EngineDownload),
    Remove(EngineDownload),
}

impl SettingsView {
    #[allow(clippy::unused_self)] // beside the other panes' loads
    pub(super) fn load_engines(&mut self, cx: &mut Context<Self>) {
        let tools = crate::workspace::toolchain(cx);
        cx.spawn(async move |this, cx| {
            let list = match tools.await {
                Some(tools) => spawn_tokio(async move {
                    let manifest = match tools.manifest.clone() {
                        Some(m) => (*m).clone(),
                        None => EngineManifest::bundled().ok()?,
                    };
                    Some(
                        Downloader::new(tools.engines.clone(), manifest)
                            .list()
                            .await,
                    )
                })
                .await
                .ok()
                .flatten(),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                this.state.engines = list;
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads or removes an engine, showing progress, then finds the engines again.
    fn engine_job(&mut self, job: Job, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        if self.state.downloading.is_some() {
            return;
        }
        let installing = matches!(job, Job::Install(_));
        let engine = match &job {
            Job::Install(e) | Job::Remove(e) => e.clone(),
        };
        let removed = match &job {
            Job::Remove(EngineDownload::Typst(v)) => Some(v.clone()),
            _ => None,
        };
        let name = match &engine {
            EngineDownload::Typst(v) => format!("Typst {v}"),
            other => other.name().to_owned(),
        };
        self.state.downloading = Some((name.clone(), 0, None));
        let cancel = CancelToken::new();
        self.state.download_cancel = installing.then(|| cancel.clone());
        cx.notify();
        let tools = crate::workspace::toolchain(cx);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<DownloadEvent>();
        // progress, as the download reports it
        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.recv().await {
                let gone = this
                    .update(cx, |this, cx| {
                        if let Some(d) = &mut this.state.downloading {
                            d.1 = event.received;
                            d.2 = event.total;
                        }
                        cx.notify();
                    })
                    .is_err();
                if gone {
                    break;
                }
            }
        })
        .detach();
        // what runs the engine stops first: Windows can't replace or delete a running program
        let mut stopping = Vec::new();
        match &engine {
            EngineDownload::Typst(_) => spectrum_compile::stop_typst_watch(None),
            EngineDownload::Tinymist => crate::quit::each_workspace(cx, |w, _, _| {
                stopping.extend(w.take_server(spectrum_lsp::ServerKind::Tinymist));
            }),
            _ => {}
        }
        let restart = matches!(engine, EngineDownload::Tinymist);
        let unreadable = tr(cx, S::EnginesUnreadable);
        let asked_to_stop = cancel.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = match tools.await {
                Some(tools) => spawn_tokio(async move {
                    for server in stopping {
                        if let Ok(server) = std::sync::Arc::try_unwrap(server) {
                            server.shutdown().await;
                        }
                    }
                    let manifest = match tools.manifest.clone() {
                        Some(m) => (*m).clone(),
                        None => EngineManifest::bundled().map_err(|e| e.to_string())?,
                    };
                    let downloader = Downloader::new(tools.engines.clone(), manifest);
                    match job {
                        Job::Install(e) => {
                            downloader.install(&e, Some(tx), &cancel).await.map(|_| ())
                        }
                        Job::Remove(e) => downloader.remove(&e).await,
                    }
                    .map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r),
                None => Err(unreadable.to_owned()),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.downloading = None;
                this.state.download_cancel = None;
                let (title, tone) = match (&result, installing) {
                    (Ok(()), true) => (
                        tr_fill(cx, S::Downloaded, &[("name", &name)]),
                        Tone::Success,
                    ),
                    (Ok(()), false) => (tr_fill(cx, S::Removed, &[("name", &name)]), Tone::Success),
                    (Err(_), true) => (
                        tr_fill(cx, S::DownloadFailed, &[("name", &name)]),
                        Tone::Error,
                    ),
                    (Err(_), false) => (
                        tr_fill(cx, S::RemoveFailed, &[("name", &name)]),
                        Tone::Error,
                    ),
                };
                if result.is_ok()
                    && let Some(version) = &removed
                {
                    this.typst_removed(version, cx);
                }
                // a download the user stopped needs no word about it
                if result.is_ok() || !asked_to_stop.is_cancelled() {
                    let detail = result.err().unwrap_or_default();
                    Self::say(window, cx, &UserNotice::new(title, detail), tone);
                }
                crate::workspace::forget_toolchain(cx);
                this.load_engines(cx);
                cx.emit(super::SettingsEvent::EnginesChanged);
                if restart {
                    crate::quit::each_workspace(cx, crate::workspace::WorkspaceView::start_servers);
                }
            });
        })
        .detach();
    }

    /// The default Typst was removed: the built-in one takes its place.
    pub(super) fn typst_removed(&mut self, version: &str, cx: &mut Context<Self>) {
        if self.settings.compile_defaults.typst_version == version {
            self.change(|s| s.compile_defaults.typst_version.clear(), cx);
        }
    }

    /// How far the download has got, and its Cancel.
    fn busy_chip(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (name, got, total) = self.state.downloading.as_ref()?;
        #[allow(clippy::cast_precision_loss)]
        let text = match total {
            Some(t) if *t > 0 => format!("{name}: {:.0}%", *got as f64 * 100.0 / *t as f64),
            _ => format!("{name}…"),
        };
        let cancel = self.state.download_cancel.as_ref().map(|_| {
            PillButton::secondary("engine-cancel", tr(cx, S::Cancel)).on_click(cx.listener(
                |this, _, _, cx| {
                    if let Some(cancel) = this.state.download_cancel.take() {
                        cancel.cancel();
                    }
                    cx.notify();
                },
            ))
        });
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(status_chip(theme, false, text))
                .children(cancel)
                .into_any_element(),
        )
    }

    #[allow(clippy::too_many_lines)] // the version, the downloads and Tinymist, as drawn
    pub(super) fn typst_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(list) = self.state.engines.clone() else {
            return setting_row(
                theme,
                field.label,
                tr(cx, S::LookingForEngines),
                found,
                div(),
            )
            .into_any_element();
        };
        let built_in = list.typst.built_in.clone();
        let mut versions: Vec<(String, String)> = vec![(
            String::new(),
            built_in.as_ref().map_or_else(
                || tr(cx, S::BuiltIn).to_owned(),
                |v| tr_fill(cx, S::BuiltInVersion, &[("version", v)]),
            ),
        )];
        versions.extend(list.typst.installed.iter().map(|v| (v.clone(), v.clone())));
        let current = self.settings.compile_defaults.typst_version.clone();
        let selected = versions.iter().position(|(v, _)| *v == current);
        let values: Vec<String> = versions.iter().map(|(v, _)| v.clone()).collect();
        let this = cx.entity().downgrade();
        let mut out = div().child(setting_row(
            theme,
            field.label,
            field.help,
            found,
            choice_menu(
                "typst-version",
                theme,
                versions.into_iter().map(|(_, l)| l.into()).collect(),
                selected,
                move |ix, _, cx| {
                    if let Some(v) = values.get(ix).cloned() {
                        let _ = this.update(cx, |s, cx| {
                            s.change(move |x| x.compile_defaults.typst_version.clone_from(&v), cx);
                        });
                    }
                },
            ),
        ));
        let busy = self.state.downloading.is_some();
        for available in &list.typst.available {
            let version = available.version.clone();
            let installed = list.typst.installed.contains(&version);
            let id = SharedString::from(format!("typst-{version}"));
            let button = if installed {
                PillButton::secondary(id, tr(cx, S::Remove))
                    .disabled(busy)
                    .on_click(cx.listener({
                        let version = version.clone();
                        move |_, _, window, cx| {
                            let (view, version) = (cx.entity().downgrade(), version.clone());
                            let (title, detail, ok) = (
                                tr_fill(cx, S::RemoveTypst, &[("version", &version)]),
                                tr(cx, S::RemoveTypstDetail).to_owned(),
                                tr(cx, S::Remove).to_owned(),
                            );
                            spectrum_ui::confirm(
                                window,
                                cx,
                                title,
                                detail,
                                ok,
                                move |window, cx| {
                                    let job = Job::Remove(EngineDownload::Typst(version.clone()));
                                    let _ = view
                                        .update(cx, |this, cx| this.engine_job(job, window, cx));
                                },
                            );
                        }
                    }))
            } else {
                PillButton::secondary(id, tr(cx, S::Download))
                    .disabled(busy)
                    .on_click(cx.listener({
                        let version = version.clone();
                        move |this, _, window, cx| {
                            this.engine_job(
                                Job::Install(EngineDownload::Typst(version.clone())),
                                window,
                                cx,
                            );
                        }
                    }))
            };
            out = out.child(setting_row(
                theme,
                format!("Typst {version}"),
                tr_fill(
                    cx,
                    S::Released,
                    &[
                        ("date", &available.released),
                        ("size", &size(available.size)),
                    ],
                ),
                false,
                button,
            ));
        }
        let tinymist = &list.tinymist;
        let tinymist_button = if tinymist.installed.is_some() {
            PillButton::secondary("tinymist", tr(cx, S::Remove))
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.engine_job(Job::Remove(EngineDownload::Tinymist), window, cx);
                }))
        } else {
            PillButton::secondary("tinymist", tr(cx, S::Download))
                .disabled(busy || tinymist.size.is_none())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.engine_job(Job::Install(EngineDownload::Tinymist), window, cx);
                }))
        };
        out = out.child(setting_row(
            theme,
            "Tinymist",
            tinymist.installed.as_ref().map_or_else(
                || {
                    tr_fill(
                        cx,
                        S::TinymistHelp,
                        &[
                            ("download", &tinymist.downloadable),
                            ("size", &size(tinymist.size)),
                        ],
                    )
                },
                |v| tr_fill(cx, S::VersionDownloaded, &[("version", v)]),
            ),
            false,
            div()
                .flex()
                .gap(px(6.))
                .children(self.busy_chip(theme, cx))
                .child(tinymist_button),
        ));
        out.into_any_element()
    }

    /// Biber for the built-in Tectonic (2.8's "Biber for Tectonic"): its biblatex needs this
    /// version, so another Biber won't do; TeX Live and MiKTeX use their own.
    pub(super) fn biber_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(list) = self.state.engines.clone() else {
            return setting_row(
                theme,
                field.label,
                tr(cx, S::LookingForEngines),
                found,
                div(),
            )
            .into_any_element();
        };
        let b = &list.biber;
        let busy = self.state.downloading.is_some();
        let (help, button) = match &b.installed {
            Some(v) => (
                tr_fill(cx, S::BiberInstalled, &[("version", v)]),
                PillButton::secondary("biber-remove", tr(cx, S::Remove))
                    .disabled(busy)
                    .on_click(cx.listener(|_, _, window, cx| {
                        let view = cx.entity().downgrade();
                        let (title, detail, ok) = (
                            tr(cx, S::RemoveBiber).to_owned(),
                            tr(cx, S::RemoveBiberDetail).to_owned(),
                            tr(cx, S::Remove).to_owned(),
                        );
                        spectrum_ui::confirm(window, cx, title, detail, ok, move |window, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.engine_job(Job::Remove(EngineDownload::Biber), window, cx);
                            });
                        });
                    })),
            ),
            None => (
                tr_fill(
                    cx,
                    S::BiberMissing,
                    &[("download", &b.downloadable), ("size", &size(b.size))],
                ),
                PillButton::secondary("biber-download", tr(cx, S::Download))
                    .disabled(busy || b.size.is_none())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.engine_job(Job::Install(EngineDownload::Biber), window, cx);
                    })),
            ),
        };
        setting_row(
            theme,
            field.label,
            help,
            found,
            div()
                .flex()
                .gap(px(6.))
                .children(self.busy_chip(theme, cx))
                .child(button),
        )
        .into_any_element()
    }

    pub(super) fn pandoc_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(list) = self.state.engines.clone() else {
            return setting_row(
                theme,
                field.label,
                tr(cx, S::LookingForEngines),
                found,
                div(),
            )
            .into_any_element();
        };
        let p = &list.pandoc;
        let busy = self.state.downloading.is_some();
        let (help, control) = match &p.found {
            Some(found_at) => {
                let version = found_at
                    .version
                    .clone()
                    .unwrap_or_else(|| tr(cx, S::PandocFound).into());
                let button = found_at.from_download.then(|| {
                    PillButton::secondary("pandoc-remove", tr(cx, S::Remove))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.engine_job(Job::Remove(EngineDownload::Pandoc), window, cx);
                        }))
                });
                (
                    format!("Pandoc {version} · {}", found_at.path.display()),
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(status_chip(theme, true, tr(cx, S::Ready)))
                        .children(button)
                        .into_any_element(),
                )
            }
            None => (
                tr_fill(
                    cx,
                    S::PandocMissing,
                    &[
                        ("latex", &p.minimum_latex),
                        ("typst", &p.minimum_typst),
                        ("download", &p.downloadable),
                        ("size", &size(p.size)),
                    ],
                ),
                PillButton::secondary("pandoc-download", tr(cx, S::Download))
                    .disabled(busy || p.size.is_none())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.engine_job(Job::Install(EngineDownload::Pandoc), window, cx);
                    }))
                    .into_any_element(),
            ),
        };
        setting_row(
            theme,
            field.label,
            help,
            found,
            div()
                .flex()
                .gap(px(6.))
                .children(self.busy_chip(theme, cx))
                .child(control),
        )
        .into_any_element()
    }
}
