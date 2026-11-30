//! Engines › Typst and Markdown: the default Typst version, older versions to download or remove,
//! Tinymist, and Pandoc, through spectrum-compile's downloads (3e).

use super::SettingsView;
use super::catalogue::Field;
use crate::runtime::spawn_tokio;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, px};
use spectrum_compile::{CancelToken, DownloadEvent, Downloader, EngineDownload, EngineManifest};
use spectrum_core::UserNotice;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, Tone, choice_menu, setting_row, status_chip};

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
        let engine = match &job {
            Job::Install(e) | Job::Remove(e) => e.clone(),
        };
        let name = match &engine {
            EngineDownload::Typst(v) => format!("Typst {v}"),
            other => other.name().to_owned(),
        };
        self.state.downloading = Some((name.clone(), 0, None));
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
        let installing = matches!(job, Job::Install(_));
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
                        Job::Install(e) => downloader
                            .install(&e, Some(tx), &CancelToken::new())
                            .await
                            .map(|_| ()),
                        Job::Remove(e) => downloader.remove(&e).await,
                    }
                    .map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r),
                None => Err("Spectrum couldn’t read its list of engines.".to_owned()),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.downloading = None;
                let (title, tone) = match (&result, installing) {
                    (Ok(()), true) => (format!("Downloaded {name}"), Tone::Success),
                    (Ok(()), false) => (format!("Removed {name}"), Tone::Success),
                    (Err(_), true) => (format!("Couldn’t download {name}"), Tone::Error),
                    (Err(_), false) => (format!("Couldn’t remove {name}"), Tone::Error),
                };
                let detail = result.err().unwrap_or_default();
                Self::say(window, cx, &UserNotice::new(title, detail), tone);
                crate::workspace::forget_toolchain(cx);
                this.load_engines(cx);
                if restart {
                    crate::quit::each_workspace(cx, crate::workspace::WorkspaceView::start_servers);
                }
            });
        })
        .detach();
    }

    fn busy_chip(&self, theme: &SpectrumTheme) -> Option<AnyElement> {
        self.state.downloading.as_ref().map(|(name, got, total)| {
            #[allow(clippy::cast_precision_loss)]
            let text = match total {
                Some(t) if *t > 0 => format!("{name}: {:.0}%", *got as f64 * 100.0 / *t as f64),
                _ => format!("{name}…"),
            };
            status_chip(theme, false, text)
        })
    }

    pub(super) fn typst_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(list) = self.state.engines.clone() else {
            return setting_row(theme, field.label, "Looking for the engines…", found, div())
                .into_any_element();
        };
        let built_in = list.typst.built_in.clone();
        let mut versions: Vec<(String, String)> = vec![(
            String::new(),
            built_in
                .as_ref()
                .map_or_else(|| "Built in".to_owned(), |v| format!("Built in ({v})")),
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
                PillButton::secondary(id, "Remove")
                    .disabled(busy)
                    .on_click(cx.listener({
                        let version = version.clone();
                        move |this, _, window, cx| {
                            this.engine_job(
                                Job::Remove(EngineDownload::Typst(version.clone())),
                                window,
                                cx,
                            );
                        }
                    }))
            } else {
                PillButton::secondary(id, "Download")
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
                format!("Released {}{}", available.released, size(available.size)),
                false,
                button,
            ));
        }
        let tinymist = &list.tinymist;
        let tinymist_button = if tinymist.installed.is_some() {
            PillButton::secondary("tinymist", "Remove")
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.engine_job(Job::Remove(EngineDownload::Tinymist), window, cx);
                }))
        } else {
            PillButton::secondary("tinymist", "Download")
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
                    format!(
                        "Typst completion and checks · {}{}",
                        tinymist.downloadable,
                        size(tinymist.size)
                    )
                },
                |v| format!("Version {v} downloaded"),
            ),
            false,
            div()
                .flex()
                .gap(px(6.))
                .children(self.busy_chip(theme))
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
            return setting_row(theme, field.label, "Looking for the engines…", found, div())
                .into_any_element();
        };
        let b = &list.biber;
        let busy = self.state.downloading.is_some();
        let (help, button) = match &b.installed {
            Some(v) => (
                format!(
                    "Biber {v}, downloaded by Spectrum. The built-in Tectonic runs it for biblatex with Biber; TeX Live and MiKTeX use their own."
                ),
                PillButton::secondary("biber-remove", "Remove")
                    .disabled(busy)
                    .on_click(cx.listener(|_, _, window, cx| {
                        let view = cx.entity().downgrade();
                        spectrum_ui::confirm(
                            window,
                            cx,
                            "Remove Biber?".to_owned(),
                            "Documents that use biblatex with Biber won’t compile with the built-in Tectonic until it’s downloaded again.".to_owned(),
                            "Remove".to_owned(),
                            move |window, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    this.engine_job(Job::Remove(EngineDownload::Biber), window, cx);
                                });
                            },
                        );
                    })),
            ),
            None => (
                format!(
                    "The built-in Tectonic runs it for biblatex with Biber; its biblatex needs this version · {}{}",
                    b.downloadable,
                    size(b.size)
                ),
                PillButton::secondary("biber-download", "Download")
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
                .children(self.busy_chip(theme))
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
            return setting_row(theme, field.label, "Looking for the engines…", found, div())
                .into_any_element();
        };
        let p = &list.pandoc;
        let busy = self.state.downloading.is_some();
        let (help, control) = match &p.found {
            Some(found_at) => {
                let version = found_at.version.clone().unwrap_or_else(|| "found".into());
                let button = found_at.from_download.then(|| {
                    PillButton::secondary("pandoc-remove", "Remove")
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
                        .child(status_chip(theme, true, "Ready"))
                        .children(button)
                        .into_any_element(),
                )
            }
            None => (
                format!(
                    "Needed for Markdown’s PDF ({} for LaTeX, {} for Typst) · {}{}",
                    p.minimum_latex,
                    p.minimum_typst,
                    p.downloadable,
                    size(p.size)
                ),
                PillButton::secondary("pandoc-download", "Download")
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
                .children(self.busy_chip(theme))
                .child(control),
        )
        .into_any_element()
    }
}
