//! The accounts Settings talks to: GitHub (spectrum-git) and Zotero (spectrum-references). Their calls run
//! on the Tokio runtime. The agents' MCP servers are `mcp.rs`.

use super::SettingsView;
use super::catalogue::Field;
use super::system::SettingsSync;
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use spectrum_core::keystore::{KeyStore, SystemSecretStore};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_git::github::{
    DevicePoll, GITHUB_API, GITHUB_WEB, GitHubAuth, start_device_sign_in, wait_for_device,
};
use spectrum_i18n::settings::Key as S;
use spectrum_references::{Endpoints, Http, Zotero};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::Input;
use spectrum_ui::{PillButton, Tone, field_box, setting_row, status_chip, toggle, tr, tr_fill};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) fn keys(paths: &AppPaths) -> KeyStore<SystemSecretStore> {
    KeyStore::new(SystemSecretStore::new(paths))
}

fn zotero(paths: &AppPaths) -> Zotero {
    Zotero::new(Http::new(Endpoints::default()), &paths.data_dir)
}

impl SettingsView {
    pub(super) fn load_github(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let local_paths = paths.clone();
            let status = cx
                .background_spawn(async move {
                    GitHubAuth::new(&local_paths, &keys(&local_paths)).status()
                })
                .await;
            let signed_in = status.signed_in;
            let _ = this.update(cx, |this, cx| {
                this.state.github = Some(status);
                cx.notify();
            });
            if signed_in {
                let verified = spawn_tokio(async move {
                    let k = keys(&paths);
                    GitHubAuth::new(&paths, &k)
                        .verify(GITHUB_API, GITHUB_WEB)
                        .await
                })
                .await;
                if let Ok(verified) = verified {
                    let _ = this.update(cx, |this, cx| {
                        this.state.github = Some(verified);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    /// Shows `status` as the GitHub account without asking the keystore (snapshots).
    pub fn set_github_status(
        &mut self,
        status: spectrum_git::github::AuthStatus,
        cx: &mut Context<Self>,
    ) {
        self.state.github = Some(status);
        cx.notify();
    }

    fn github_token(&mut self, token: String, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let signed = spawn_tokio(async move {
                let keys = keys(&paths);
                GitHubAuth::new(&paths, &keys)
                    .sign_in_with_token(&token, GITHUB_API, GITHUB_WEB)
                    .await
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match signed {
                    Ok(Ok(status)) => {
                        this.state.github = Some(status);
                        // this computer's settings and personas join the settings repository now,
                        // before another computer's first share wins over them
                        this.sync_settings_now(window, cx);
                    }
                    Ok(Err(err)) => Self::say(window, cx, &err.notice(), Tone::Error),
                    Err(err) => tracing::error!(%err, "the sign-in didn't run"),
                }
                this.forget_fields("github-");
                this.stop_device_sign_in();
                cx.notify();
            });
        })
        .detach();
    }

    /// Ends the device sign-in: its code goes, and its polling stops.
    fn stop_device_sign_in(&mut self) {
        if let Some(cancel) = self.state.device_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.state.device = None;
    }

    /// GitHub's device sign-in: shows the code, waits until it is entered, then keeps the token.
    fn github_device(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.device_cancel.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.state.device_cancel = Some(cancel.clone());
        // cancelled, or signed in with a token, meanwhile: another sign-in may be on its way by now
        let stopped = {
            let cancel = cancel.clone();
            move || cancel.load(Ordering::Relaxed)
        };
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let started = spawn_tokio(start_device_sign_in(GITHUB_WEB)).await;
            let mut code = match started {
                Ok(Ok(code)) => code,
                failed => {
                    let _ = this.update_in(cx, |this, window, cx| {
                        if stopped() {
                            return;
                        }
                        this.state.device_cancel = None;
                        cx.notify();
                        if let Ok(Err(err)) = failed {
                            Self::say(window, cx, &err.notice(), Tone::Error);
                        }
                    });
                    return;
                }
            };
            let shown = (code.user_code.clone(), code.verification_uri.clone());
            let _ = this.update(cx, |this, cx| {
                if stopped() {
                    return;
                }
                cx.open_url(&shown.1);
                this.state.device = Some(shown);
                cx.notify();
            });
            let polled =
                spawn_tokio(async move { wait_for_device(GITHUB_WEB, &mut code, &cancel).await })
                    .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if stopped() {
                    return;
                }
                this.state.device = None;
                // the sign-in goes on until its token is in: `github_token` ends it
                if !matches!(polled, Ok(Ok(DevicePoll::Token(_)))) {
                    this.state.device_cancel = None;
                }
                cx.notify();
                match polled {
                    Ok(Ok(DevicePoll::Token(token))) => this.github_token(token, window, cx),
                    Ok(Ok(DevicePoll::Expired)) => {
                        let notice =
                            UserNotice::new(tr(cx, S::CodeExpired), tr(cx, S::CodeExpiredDetail));
                        Self::say(window, cx, &notice, Tone::Error);
                    }
                    Ok(Ok(DevicePoll::Denied)) => {
                        let notice =
                            UserNotice::new(tr(cx, S::GitHubSaidNo), tr(cx, S::GitHubSaidNoDetail));
                        Self::say(window, cx, &notice, Tone::Error);
                    }
                    Ok(Ok(DevicePoll::Failed(why))) => {
                        let notice = UserNotice::new(tr(cx, S::CantSignIn), why);
                        Self::say(window, cx, &notice, Tone::Error);
                    }
                    Ok(Err(err)) => Self::say(window, cx, &err.notice(), Tone::Error),
                    _ => {}
                }
            });
        })
        .detach();
    }

    fn github_change(&mut self, sign_out: bool, repo: Option<bool>, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let (status, failed) = cx
                .background_spawn(async move {
                    let keys = keys(&paths);
                    let auth = GitHubAuth::new(&paths, &keys);
                    let done = if sign_out {
                        auth.sign_out()
                    } else {
                        repo.map_or(Ok(()), |on| auth.set_settings_repo(on))
                    };
                    let failed = done
                        .err()
                        .inspect(|err| tracing::warn!(%err, "can't change the GitHub account"));
                    (auth.status(), failed.map(|err| err.notice()))
                })
                .await;
            if let Some(notice) = failed {
                cx.update(|cx| crate::saving::say(&notice, cx));
            }
            let _ = this.update(cx, |this, cx| {
                this.state.github = Some(status);
                cx.notify();
            });
        })
        .detach();
    }

    /// Sync settings now: the settings repository brought up to date both ways, then what it says.
    pub(super) fn sync_settings_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.settings_sync == SettingsSync::Running {
            return;
        }
        self.state.settings_sync = SettingsSync::Running;
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(crate::github::follow::follow(paths, false)).await;
            let _ = this.update(cx, |this, cx| {
                this.state.settings_sync = SettingsSync::Said(match done {
                    Ok(Ok(followed)) => {
                        if let Some(settings) = followed.settings {
                            this.settings = settings;
                            this.refresh_fields();
                            cx.emit(super::SettingsEvent::Changed(Box::new(
                                this.settings.clone(),
                            )));
                        }
                        match followed.shared {
                            _ if followed.skill_failure.is_some() => tr_fill(
                                cx,
                                S::CantSync,
                                &[("error", &followed.skill_failure.unwrap_or_default())],
                            ),
                            Some(true) => tr(cx, S::SyncedUpToDate).to_owned(),
                            Some(false) => tr(cx, S::SyncNotShared).to_owned(),
                            None => String::new(),
                        }
                    }
                    Ok(Err(err)) => tr_fill(cx, S::CantSync, &[("error", &err)]),
                    Err(err) => tr_fill(cx, S::CantSync, &[("error", &err)]),
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn load_computer(&mut self, cx: &mut Context<Self>) {
        let data_dir = self.paths.data_dir.clone();
        cx.spawn(async move |this, cx| {
            let name = cx
                .background_spawn(
                    async move { spectrum_git::read_computer(&data_dir).map(|m| m.name) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.computer = name.ok();
                this.inputs.remove("computer-name");
                cx.notify();
            });
        })
        .detach();
    }

    /// This computer's name, as commits and the settings repository say it; cleared, the system's name.
    pub(super) fn computer_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(name) = self.state.computer.clone() else {
            return setting_row(theme, field.label, field.help, found, div()).into_any_element();
        };
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, _: &mut Window, cx: &mut Context<Self>| {
                if v.state.computer.as_deref() == Some(text.trim()) {
                    return;
                }
                let data_dir = v.paths.data_dir.clone();
                cx.spawn(async move |this, cx| {
                    let named = cx
                        .background_spawn(async move {
                            spectrum_git::set_machine_name(&data_dir, &text).map(|m| m.name)
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        match named {
                            Ok(name) => this.state.computer = Some(name),
                            Err(err) => {
                                tracing::warn!(%err, "can't keep this computer's name");
                                let notice = err.notice();
                                cx.defer(move |cx| crate::saving::say(&notice, cx));
                            }
                        }
                        // cleared, the field shows the system's name again
                        this.inputs.remove("computer-name");
                        cx.notify();
                    });
                })
                .detach();
            },
        );
        let input = self.input(
            "computer-name",
            &name,
            tr(cx, S::ThisComputer),
            false,
            commit,
            window,
            cx,
        );
        setting_row(
            theme,
            field.label,
            tr(cx, S::ComputerNameHelp),
            found,
            field_box(theme, 220.).child(Input::new(&input).appearance(false)),
        )
        .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // signed in or out, the settings repository and the token
    pub(super) fn github_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(status) = self.state.github.clone() else {
            return setting_row(theme, field.label, tr(cx, S::Looking), found, div())
                .into_any_element();
        };
        if status.signed_in {
            let name = if status.name.is_empty() {
                status.login.clone()
            } else {
                format!("{} ({})", status.name, status.login)
            };
            return div()
                .child(setting_row(
                    theme,
                    field.label,
                    tr_fill(cx, S::SignedInAs, &[("name", &name)]),
                    found,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(status_chip(theme, true, tr(cx, S::Connected)))
                        .child(
                            PillButton::secondary("github-out", tr(cx, S::SignOut)).on_click(
                                cx.listener(|this, _, _, cx| this.github_change(true, None, cx)),
                            ),
                        ),
                ))
                .child(setting_row(
                    theme,
                    tr(cx, S::KeepSettingsRepo),
                    tr(cx, S::KeepSettingsRepoHelp),
                    false,
                    toggle(
                        "github-repo",
                        status.settings_repo,
                        tr(cx, S::KeepSettingsRepo),
                        {
                            let this = cx.entity().downgrade();
                            move |on, _, cx: &mut App| {
                                let on = *on;
                                let _ =
                                    this.update(cx, |v, cx| v.github_change(false, Some(on), cx));
                            }
                        },
                    ),
                ))
                .when(status.settings_repo, |d| {
                    let syncing = self.state.settings_sync == SettingsSync::Running;
                    let note = match &self.state.settings_sync {
                        SettingsSync::Running => tr(cx, S::Syncing).to_owned(),
                        SettingsSync::Said(said) => said.clone(),
                        SettingsSync::Idle => tr(cx, S::AlsoSyncs).into(),
                    };
                    d.child(setting_row(
                        theme,
                        tr(cx, S::SyncSettingsNow),
                        note,
                        false,
                        PillButton::secondary("github-sync-settings", tr(cx, S::SyncNow))
                            .disabled(syncing)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sync_settings_now(window, cx);
                            })),
                    ))
                })
                .into_any_element();
        }
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, window: &mut Window, cx: &mut Context<Self>| {
                if !text.trim().is_empty() {
                    v.github_token(text, window, cx);
                }
            },
        );
        let token = self.input(
            "github-token",
            "",
            tr(cx, S::PasteToken),
            true,
            commit,
            window,
            cx,
        );
        let device = self.state.device.clone();
        let mut out = div().child(setting_row(
            theme,
            tr(cx, S::SignInGitHub),
            tr(cx, S::SignInGitHubHelp),
            found,
            match &device {
                Some(_) => PillButton::secondary("github-cancel", tr(cx, S::Cancel))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.stop_device_sign_in();
                        cx.notify();
                    }))
                    .into_any_element(),
                None => PillButton::primary("github-in", tr(cx, S::SignIn))
                    .disabled(!status.device_sign_in || self.state.device_cancel.is_some())
                    .on_click(cx.listener(|this, _, window, cx| this.github_device(window, cx)))
                    .into_any_element(),
            },
        ));
        if let Some((code, uri)) = device {
            out = out.child(setting_row(
                theme,
                tr_fill(cx, S::EnterCode, &[("code", &code)]),
                tr_fill(cx, S::EnterCodeAt, &[("uri", &uri)]),
                true,
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .child(code.clone()),
            ));
        }
        out.child(setting_row(
            theme,
            tr(cx, S::Token),
            tr(cx, S::TokenHelp),
            false,
            field_box(theme, 220.).child(Input::new(&token).appearance(false)),
        ))
        .into_any_element()
    }

    pub(super) fn load_zotero(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let status = spawn_tokio(async move { zotero(&paths).status().await })
                .await
                .ok();
            let _ = this.update(cx, |this, cx| {
                this.state.zotero = status;
                cx.notify();
            });
        })
        .detach();
    }

    fn zotero_authorise(&mut self, forget: bool, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(async move {
                let z = zotero(&paths);
                if forget {
                    z.forget_key().await.map(|()| None)
                } else {
                    z.authorise().await.map(Some)
                }
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(Err(err)) = done {
                    Self::say(window, cx, &err.notice(), Tone::Error);
                }
                this.load_zotero(cx);
            });
        })
        .detach();
    }

    pub(super) fn zotero_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(z) = self.state.zotero.clone() else {
            return setting_row(theme, field.label, tr(cx, S::LookingZotero), found, div())
                .into_any_element();
        };
        let help = z.message.clone().unwrap_or_else(|| {
            let bbt = z.better_bibtex.as_ref().map_or_else(
                || tr(cx, S::WithoutBbt).to_owned(),
                |v| format!("Better BibTeX {v}"),
            );
            format!("Zotero {} · {bbt}", z.version)
        });
        let action = if z.authorised {
            PillButton::secondary("zotero-forget", tr(cx, S::ForgetAccess)).on_click(
                cx.listener(|this, _, window, cx| this.zotero_authorise(true, window, cx)),
            )
        } else {
            PillButton::primary("zotero-allow", tr(cx, S::AllowZotero))
                .disabled(!z.running)
                .on_click(
                    cx.listener(|this, _, window, cx| this.zotero_authorise(false, window, cx)),
                )
        };
        div()
            .child(setting_row(
                theme,
                field.label,
                help,
                found,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(status_chip(
                        theme,
                        z.running,
                        tr(cx, if z.running { S::Running } else { S::NotOpen }),
                    ))
                    .child(
                        PillButton::secondary("zotero-check", tr(cx, S::CheckAgain))
                            .on_click(cx.listener(|this, _, _, cx| this.load_zotero(cx))),
                    )
                    .child(action),
            ))
            .into_any_element()
    }
}
