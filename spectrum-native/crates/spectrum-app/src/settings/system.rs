//! System & Network (proxy, tools check, folders, About and Licences) and Checkpoints' clearing out;
//! and the state every pane keeps besides the settings.

use super::SettingsView;
use super::catalogue::Field;
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Entity, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, Subscription, Window, div, prelude::*, px,
};
use spectrum_compile::{CheckStatus, EngineList, SystemChecker, SystemReport};
use spectrum_core::{UserNotice, net};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    PillButton, SpectrumIcon, Tone, field_box, icon, menu_button, setting_row, sheet, status_chip,
};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::rc::Rc;

/// Sync settings now: running, or what it last said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum SettingsSync {
    #[default]
    Idle,
    Running,
    Said(String),
}

/// What the panes looked up or are in the middle of.
#[derive(Default)]
pub(crate) struct PaneState {
    /// Spelling & grammar's languages and LanguageTool (session 5d).
    pub languages: super::languages::LanguagesState,
    /// The proxy typed in Settings and the one in use.
    pub proxy: Option<(String, Option<net::Proxy>)>,
    pub tools: Option<SystemReport>,
    pub checking: bool,
    pub engines: Option<EngineList>,
    /// The engine downloading or being removed, and how far a download has got.
    pub downloading: Option<(String, u64, Option<u64>)>,
    pub dictionary: Option<Vec<String>>,
    pub github: Option<spectrum_git::github::AuthStatus>,
    /// This computer's name (`computer.json`).
    pub computer: Option<String>,
    pub settings_sync: SettingsSync,
    /// A device sign-in's code and the page to enter it on.
    pub device: Option<(String, String)>,
    pub device_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub zotero: Option<spectrum_references::ZoteroStatus>,
    pub mcp: Option<Vec<spectrum_ai::mcp::McpServer>>,
    /// Check's answer for each MCP server, by name.
    pub mcp_checks: std::collections::HashMap<String, super::mcp_check::CheckState>,
    /// The shortcut waiting for its keys, what was wrong with the last ones, and the key listener.
    pub recording: Option<&'static str>,
    pub record_problem: Option<(String, String)>,
    pub recorder: Option<Subscription>,
    /// The snippet or persona open for editing (`usize::MAX` for a new one).
    pub snippet: Option<usize>,
    pub persona: Option<usize>,
    /// The open snippet's kinds of file and the open persona's colour, as being edited.
    pub draft_kinds: Vec<spectrum_editor::Language>,
    pub draft_colour: String,
    /// The provider being connected (a preset id or `custom`).
    pub connecting: Option<String>,
    /// Test connection's answer by connection (`None` while it runs), for this launch only (S-PV2).
    pub tests: std::collections::HashMap<String, Option<spectrum_ai::ConnectionTest>>,
    /// A live provider's (Ollama's) models as its server listed them, or why it couldn't (S-PV3).
    pub live: std::collections::HashMap<String, Result<Vec<spectrum_ai::Model>, String>>,
    /// The Models pane's filter over the menus' models (session 11g-3).
    pub models_filter: Option<Entity<InputState>>,
    /// Editor colours: the dark theme's, else the light one's.
    pub dark_colours: bool,
    pub licences: bool,
    pub skills: super::skills::SkillsState,
    /// Opening files: which app opens each kind, as the system said (session 10a).
    pub opening: super::opening::OpeningState,
    /// Settings › Agents' cards (session 6f).
    pub agents: super::agents::AgentsState,
}

const NOTICES: &str = include_str!("../../../../../THIRD_PARTY_NOTICES.md");

fn mono(theme: &SpectrumTheme, text: impl Into<SharedString>) -> gpui_kit::Div {
    div()
        .text_size(px(11.))
        .font_family(spectrum_theme::editor_font_family())
        .text_color(theme.text_secondary)
        .child(text.into())
}

impl SettingsView {
    pub(super) fn load_proxy(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let typed = cx
                .background_spawn(async move { net::typed_proxy(&paths).unwrap_or_default() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.proxy = Some((typed, net::current_proxy()));
                cx.notify();
            });
        })
        .detach();
    }

    /// Saves the typed proxy ('' for none), then looks for the proxy to use again.
    fn save_proxy(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let saved = cx
                .background_spawn(async move {
                    net::save_typed_proxy(&paths, &typed)?;
                    net::use_proxy(net::discover(&paths));
                    Ok::<_, spectrum_core::CoreError>(())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(err) = saved {
                    Self::say(window, cx, &err.notice(), Tone::Error);
                }
                this.inputs.remove("proxy");
                this.load_proxy(cx);
            });
        })
        .detach();
    }

    pub(super) fn proxy_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (typed, current) = self.state.proxy.clone().unwrap_or_default();
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, window: &mut Window, cx: &mut Context<Self>| {
                let same = v
                    .state
                    .proxy
                    .as_ref()
                    .is_some_and(|(t, _)| *t == text.trim());
                if !same {
                    v.save_proxy(text, window, cx);
                }
            },
        );
        let input = self.input(
            "proxy",
            &typed,
            "http://proxy:8080",
            false,
            commit,
            window,
            cx,
        );
        let using = current.map_or_else(
            || "No proxy: Spectrum connects as the system does".to_owned(),
            |p| format!("{} · {}", p.server.text(), p.source.label()),
        );
        div()
            .child(setting_row(
                theme,
                "Proxy",
                format!("{}. In use: {using}", field.help),
                found,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(field_box(theme, 200.).child(Input::new(&input).appearance(false)))
                    .when(!typed.is_empty(), |d| {
                        d.child(PillButton::secondary("proxy-clear", "Clear").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.save_proxy(String::new(), window, cx);
                            }),
                        ))
                    }),
            ))
            .into_any_element()
    }

    /// Runs the tools check (`again` asks every program afresh) on the Tokio runtime.
    pub(super) fn check_tools(&mut self, again: bool, cx: &mut Context<Self>) {
        if self.state.checking {
            return;
        }
        self.state.checking = true;
        let tools = crate::workspace::toolchain(cx);
        cx.spawn(async move |this, cx| {
            let report = match tools.await {
                Some(tools) => spawn_tokio(async move {
                    let manifest = match tools.manifest.clone() {
                        Some(m) => (*m).clone(),
                        None => spectrum_compile::EngineManifest::bundled().ok()?,
                    };
                    Some(
                        SystemChecker::new()
                            .check(&tools.engines, &manifest, again)
                            .await,
                    )
                })
                .await
                .ok()
                .flatten(),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                this.state.checking = false;
                this.state.tools = report;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn tools_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut list = div().flex().flex_col().gap(px(2.)).px(px(8.)).pb(px(8.));
        if let Some(report) = &self.state.tools {
            for check in report
                .tools
                .iter()
                .chain([&report.tectonic_biber, &report.python])
            {
                let ok = check.status == CheckStatus::Ok;
                let state = match check.status {
                    CheckStatus::Ok => check.version.clone().unwrap_or_else(|| "Found".into()),
                    CheckStatus::Missing => "Not found".into(),
                    CheckStatus::Broken => "Doesn’t run".into(),
                };
                let note = check
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .or_else(|| check.hint.clone())
                    .or_else(|| check.detail.clone())
                    .unwrap_or_default();
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .py(px(3.))
                        .child(
                            div()
                                .w(px(120.))
                                .flex_none()
                                .text_size(px(12.))
                                .child(check.name.clone()),
                        )
                        .child(status_chip(theme, ok, state))
                        .child(div().flex_1().min_w_0().child(mono(theme, note))),
                );
            }
        }
        let help = match (&self.state.tools, self.state.checking) {
            (_, true) => "Checking…".to_owned(),
            (Some(report), _) => report.tex_name.clone().map_or_else(
                || "No TeX installation found; Tectonic compiles LaTeX".into(),
                |t| format!("Compiles use {t}"),
            ),
            (None, _) => field.help.to_owned(),
        };
        div()
            .child(setting_row(
                theme,
                field.label,
                help,
                found,
                PillButton::secondary("tools-again", "Check again")
                    .disabled(self.state.checking)
                    .on_click(cx.listener(|this, _, _, cx| this.check_tools(true, cx))),
            ))
            .child(list)
            .into_any_element()
    }

    /// Keeps a default folder for new projects, refusing one inside a sync app's folder (2.8's rule).
    fn set_projects_dir(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        let typed = typed.trim().to_owned();
        if typed == self.settings.projects_dir {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let folder = PathBuf::from(&typed);
            let synced = cx
                .background_spawn(async move {
                    let home = std::env::home_dir()?;
                    let roots = spectrum_core::paths::detect_sync_roots(&home);
                    spectrum_core::paths::place_of(&folder, &home, &roots).map(|p| p.provider.label())
                })
                .await
                .filter(|_| !typed.is_empty());
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(app) = synced {
                    let notice = UserNotice::new(
                        format!("That folder is in {app}"),
                        "Sync apps can break a project while it compiles. Choose a folder outside it; a project can still be backed up to GitHub.",
                    );
                    Self::say(window, cx, &notice, Tone::Error);
                } else {
                    this.change(move |s| s.projects_dir.clone_from(&typed), cx);
                }
                this.inputs.remove("projects-dir");
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn projects_folder_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, window: &mut Window, cx: &mut Context<Self>| {
                v.set_projects_dir(&text, window, cx);
            },
        );
        let current = self.settings.projects_dir.clone();
        let input = self.input(
            "projects-dir",
            &current,
            "Documents/Spectrum",
            false,
            commit,
            window,
            cx,
        );
        setting_row(
            theme,
            field.label,
            field.help,
            found,
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(field_box(theme, 200.).child(Input::new(&input).appearance(false)))
                .child(
                    PillButton::secondary("projects-dir-choose", "Choose…").on_click(cx.listener(
                        |_, _, window, cx| {
                            let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
                                files: false,
                                directories: true,
                                multiple: false,
                                prompt: Some("Choose".into()),
                            });
                            cx.spawn_in(window, async move |this, cx| {
                                let Ok(Ok(Some(folders))) = picked.await else {
                                    return;
                                };
                                let Some(folder) = folders.into_iter().next() else {
                                    return;
                                };
                                let _ = this.update_in(cx, |this, window, cx| {
                                    this.set_projects_dir(
                                        &folder.display().to_string(),
                                        window,
                                        cx,
                                    );
                                });
                            })
                            .detach();
                        },
                    )),
                ),
        )
        .into_any_element()
    }

    pub(super) fn folders_section(
        &mut self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = &self.paths;
        let rows: [(&str, &str, PathBuf); 3] = [
            (
                "App data",
                "Settings, downloaded engines, templates",
                p.data_dir.clone(),
            ),
            (
                "Projects folder",
                "Where new projects go unless Projects says otherwise",
                p.projects_dir.clone(),
            ),
            (
                "Logs",
                "What Spectrum noted while it ran",
                p.log_dir.clone(),
            ),
        ];
        div()
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(ix, (label, help, path))| {
                        let shown = path.display().to_string();
                        setting_row(
                            theme,
                            label,
                            format!("{help}: {shown}"),
                            false,
                            div().flex().items_center().gap(px(6.)).child(
                                PillButton::secondary(
                                    SharedString::from(format!("folder-{ix}")),
                                    "Show",
                                )
                                .on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&path))),
                            ),
                        )
                    }),
            )
            .into_any_element()
    }

    /// Version, the operating system, the folders and the tools check, for a bug report.
    pub(crate) fn diagnostics(&self) -> String {
        let mut out = format!(
            "Spectrum {}\n{} {}\nApp data: {}\nLogs: {}\nProjects: {}\n",
            crate::VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH,
            self.paths.data_dir.display(),
            self.paths.log_dir.display(),
            self.paths.projects_dir.display(),
        );
        if let Some(report) = &self.state.tools {
            for c in report
                .tools
                .iter()
                .chain([&report.tectonic_biber, &report.python])
            {
                let _ = writeln!(
                    out,
                    "{}: {:?} {}",
                    c.name,
                    c.status,
                    c.version.clone().unwrap_or_default()
                );
            }
        }
        out
    }

    #[allow(clippy::unused_self)] // a section like the others
    pub(super) fn about_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .child(setting_row(
                theme,
                field.label,
                format!("Spectrum {} · MIT licence · © Beyond3345", crate::VERSION),
                found,
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        PillButton::secondary("about-licences", "Licences").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.licences = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        PillButton::secondary("about-copy", "Copy diagnostics").on_click(
                            cx.listener(|this, _, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.diagnostics(),
                                ));
                                Self::say(
                                    window,
                                    cx,
                                    &UserNotice::new("Copied the diagnostics", ""),
                                    Tone::Success,
                                );
                            }),
                        ),
                    ),
            ))
            .child(setting_row(
                theme,
                "Check for updates",
                "Asks GitHub’s release page now and says what it found",
                false,
                PillButton::secondary("about-updates", "Check now").on_click(|_, window, cx| {
                    crate::update::check_now(window, cx);
                }),
            ))
            .child(setting_row(
                theme,
                "Show the setup page again",
                "Engines, models and agents, as on a first start",
                false,
                PillButton::secondary("about-setup", "Show").on_click(
                    cx.listener(|_, _, _, cx| cx.emit(super::SettingsEvent::ShowSetupPage)),
                ),
            ))
            .into_any_element()
    }

    #[allow(clippy::unused_self)]
    pub(super) fn licences_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let blocks = crate::assistant::markdown::parse(NOTICES);
        let body = crate::assistant::markdown::render("licences", &blocks, theme, &|_| {
            crate::assistant::markdown::MathsView::Source
        });
        let this = cx.entity().downgrade();
        sheet(
            "licences",
            theme,
            640.,
            "Licences",
            move |_, cx| {
                let _ = this.update(cx, |v, cx| {
                    v.state.licences = false;
                    cx.notify();
                });
            },
            div()
                .id("licences-body")
                .max_h(px(460.))
                .overflow_y_scroll()
                .px(px(20.))
                .py(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .text_size(px(12.))
                .children(body),
        )
        .into_any_element()
    }

    /// Deletes automatic checkpoints older than `days` in every project on this computer (2.8's).
    fn clear_checkpoints(
        &mut self,
        days: u32,
        age: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = self.paths.registry_file();
        let this = cx.entity().downgrade();
        spectrum_ui::confirm(
            window,
            cx,
            format!("Delete automatic checkpoints older than {age}?"),
            "The checkpoints saved after compiling go. Ones you saved and the “Before …” ones stay, and your files are not changed.".into(),
            "Delete".into(),
            move |window, cx| {
                let file = file.clone();
                let _ = this.update(cx, |_, cx| {
                    cx.spawn_in(window, async move |_, cx| {
                        let (removed, failed) = cx
                            .background_spawn(async move {
                                let projects = spectrum_core::project::load_registry(&file)
                                    .map(|r| r.projects)
                                    .unwrap_or_default();
                                let mut removed = 0;
                                let mut failed = None;
                                for p in projects.iter().filter(|p| p.path.is_dir()) {
                                    match spectrum_git::history::delete_automatic(&p.path, days) {
                                        Ok(n) => removed += n,
                                        Err(err) => failed = Some(err.to_string()),
                                    }
                                }
                                (removed, failed)
                            })
                            .await;
                        let _ = cx.update(|window, cx| {
                            let (notice, tone) = match failed {
                                Some(err) => (UserNotice::new("Couldn’t delete some checkpoints", err), Tone::Error),
                                None if removed > 0 => (
                                    UserNotice::new(
                                        format!("Deleted {removed} automatic {}", if removed == 1 { "checkpoint" } else { "checkpoints" }),
                                        "",
                                    ),
                                    Tone::Success,
                                ),
                                None => (UserNotice::new(format!("No automatic checkpoints are older than {age}."), ""), Tone::Info),
                            };
                            Self::say(window, cx, &notice, tone);
                        });
                    })
                    .detach();
                });
            },
        );
    }

    #[allow(clippy::unused_self)]
    pub(super) fn checkpoints_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let this = cx.entity().downgrade();
        let ages: [(u32, &'static str); 4] = [
            (7, "a week"),
            (30, "a month"),
            (90, "three months"),
            (365, "a year"),
        ];
        setting_row(
            theme,
            field.label,
            "In every project on this computer. Tools › Versions does the same for one project.",
            found,
            menu_button(
                "checkpoints-clear",
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child("Delete automatic checkpoints older than…")
                    .child(icon(SpectrumIcon::ChevronDown, 11., theme.text_tertiary)),
                move |menu, _, _| {
                    ages.iter().fold(menu, |menu, (days, age)| {
                        let (days, age, this) = (*days, *age, this.clone());
                        menu.item(PopupMenuItem::new(format!("Older than {age}")).on_click(
                            move |_, window, cx| {
                                let _ = this
                                    .update(cx, |v, cx| v.clear_checkpoints(days, age, window, cx));
                            },
                        ))
                    })
                },
            ),
        )
        .into_any_element()
    }
}
