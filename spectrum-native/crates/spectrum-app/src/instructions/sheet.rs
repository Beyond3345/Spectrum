//! The Project instructions sheet (session 6g): what agents and the Assistant are told in this project besides
//! the request. `AGENTS.md` (in use, or Use it), the lines remembered for the project (add, edit, delete; 30 at
//! most; this computer only) and the other agents' instruction files a local agent's Isolated copy leaves out
//! until they're allowed as they are. Drawn as a Blueprint 3 sheet with flat labelled rows.

use super::ProjectLink;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window, div,
    prelude::*, px,
};
use spectrum_ai::StoreError;
use spectrum_ai::instructions::{
    Choice, FileState, INSTRUCTIONS_FILE, InstructionFile, InstructionsStatus,
};
use spectrum_ai::memory::{MAX_MEMORY_CHARS, MAX_MEMORY_LINES, MemoryLine};
use spectrum_core::AppPaths;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{
    PillButton, SpectrumIcon, Tone, field_box, icon, setting_heading, setting_row, sheet,
    show_notice, status_chip,
};

pub enum InstructionsEvent {
    Close,
    /// Open this project file in the editor.
    Open(String),
    /// What the assistant is told changed: read it again.
    Changed,
}

/// The agents a file is read by, by name.
pub fn agent_name(id: &str) -> &str {
    match id {
        "spectrum" => "the Spectrum agent",
        "claude" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini CLI",
        "antigravity" => "Antigravity",
        "copilot" => "Copilot",
        "cursor" => "Cursor",
        "kimi" => "Kimi",
        "hermes" => "Hermes",
        "qoder" => "Qoder",
        "pi" => "Pi",
        "deepseek" => "DeepSeek",
        "zcode" => "Z Code",
        "opencode" => "OpenCode",
        other => other,
    }
}

/// Names joined in plain English, no Oxford comma: "A, B and C".
fn joined(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[derive(Default)]
struct Read {
    status: InstructionsStatus,
    lines: Vec<MemoryLine>,
    files: Vec<InstructionFile>,
}

pub struct InstructionsSheet {
    link: ProjectLink,
    paths: AppPaths,
    read: Option<Read>,
    /// The line being edited, and the box for a new one.
    editing: Option<(String, Entity<InputState>)>,
    adding: Entity<InputState>,
    focus_handle: FocusHandle,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<InstructionsEvent> for InstructionsSheet {}

impl Focusable for InstructionsSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl InstructionsSheet {
    pub fn new(
        link: ProjectLink,
        paths: AppPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let adding = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("A line for the assistant and the agent to remember")
        });
        let subscriptions = vec![cx.subscribe_in(
            &adding,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_line(window, cx);
                }
            },
        )];
        let mut this = Self {
            link,
            paths,
            read: None,
            editing: None,
            adding,
            focus_handle: cx.focus_handle(),
            subscriptions,
        };
        this.reload(cx);
        this
    }

    /// Reads the file's state, the lines and the instruction files again, off the UI thread.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (link, paths) = (self.link.clone(), self.paths.clone());
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async move {
                    let rules = link.instructions();
                    Read {
                        status: rules.status(),
                        lines: link.memory(&paths).lines(),
                        files: rules
                            .files()
                            .into_iter()
                            .filter(|f| f.path != INSTRUCTIONS_FILE)
                            .collect(),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.read = Some(read);
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs a change off the UI thread; on success what is shown is read again and the assistant told.
    fn run(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&ProjectLink, &AppPaths) -> Result<(), StoreError> + Send + 'static,
    ) {
        let (link, paths) = (self.link.clone(), self.paths.clone());
        cx.spawn_in(window, async move |this, cx| {
            let done = cx.background_spawn(async move { f(&link, &paths) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(err) = done {
                    show_notice(window, cx, &err.notice(), Tone::Error);
                }
                this.reload(cx);
                cx.emit(InstructionsEvent::Changed);
            });
        })
        .detach();
    }

    fn add_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.adding.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.adding.update(cx, |i, cx| i.set_value("", window, cx));
        self.run(window, cx, move |link, paths| {
            link.memory(paths).add(&text).map(|_| ())
        });
    }

    fn edit_line(&mut self, line: &MemoryLine, window: &mut Window, cx: &mut Context<Self>) {
        let text = line.text.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        let id = line.id.clone();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let (id, text) = (id.clone(), input.read(cx).value().to_string());
                    this.editing = None;
                    this.run(window, cx, move |link, paths| {
                        link.memory(paths).edit(&id, &text).map(|_| ())
                    });
                }
            },
        );
        self.subscriptions.push(sub);
        input.update(cx, |i, cx| i.focus(window, cx));
        self.editing = Some((line.id.clone(), input));
        cx.notify();
    }

    fn choose(
        &mut self,
        choice: Choice,
        files: Vec<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run(window, cx, move |link, _| {
            link.instructions().choose(choice, &files)
        });
    }

    fn agents_md(
        status: &InstructionsStatus,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (chip, help) = match (status.exists, status.approved) {
            (false, _) => (
                status_chip(theme, false, "None yet"),
                "A short file at the top of the project for your standing instructions to agents: spelling, style, what never to touch.",
            ),
            (true, true) => (
                status_chip(theme, true, "In use"),
                "Given to the assistant and the Spectrum agent with every request; most local agents read it themselves.",
            ),
            (true, false) => (
                status_chip(theme, false, "Not in use"),
                "It came with the project or changed outside Spectrum, so it isn’t given to the assistant until you’ve read it and chosen Use it.",
            ),
        };
        let hash = status.hash.clone();
        let mut buttons = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap(px(6.))
            .child(chip);
        if status.exists {
            buttons = buttons.child(
                PillButton::secondary("instructions-open", "Open")
                    .icon(SpectrumIcon::FileText)
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.emit(InstructionsEvent::Open(INSTRUCTIONS_FILE.into()));
                    })),
            );
        }
        if status.exists && !status.approved {
            buttons = buttons.child(PillButton::primary("instructions-use", "Use it").on_click(
                cx.listener(move |this, _, window, cx| {
                    let hash = hash.clone();
                    this.run(window, cx, move |link, _| {
                        link.instructions().approve(&hash)
                    });
                }),
            ));
        }
        let mut row = setting_row(theme, INSTRUCTIONS_FILE, help, false, buttons);
        if status.truncated {
            row = row.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.amber)
                    .child(format!(
                        "Only its first {} characters are given.",
                        spectrum_ai::instructions::MAX_INSTRUCTIONS
                    )),
            );
        }
        row.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the lines, each with its buttons, and the box for a new one
    fn memory(
        &self,
        lines: &[MemoryLine],
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut out = div().flex().flex_col().child(setting_heading(
            theme,
            format!(
                "REMEMBERED FOR THIS PROJECT · {} OF {MAX_MEMORY_LINES}",
                lines.len()
            ),
        ));
        out = out.child(
            div()
                .px(px(8.))
                .pb(px(4.))
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child(format!(
                    "Kept on this computer only, one line of up to {MAX_MEMORY_CHARS} characters each. A line the agent suggests is kept only when you add it."
                )),
        );
        for (ix, line) in lines.iter().enumerate() {
            let editing = self
                .editing
                .as_ref()
                .filter(|(id, _)| *id == line.id)
                .map(|(_, i)| i.clone());
            let row = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .text_size(px(12.));
            let row = if let Some(input) = editing {
                let id = line.id.clone();
                row.child(
                    div().flex_1().min_w_0().child(
                        field_box(theme, 0.)
                            .w_full()
                            .child(Input::new(&input).appearance(false)),
                    ),
                )
                .child(
                    PillButton::primary(SharedString::from(format!("memory-save-{ix}")), "Save")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let Some((_, input)) = this.editing.take() else {
                                return;
                            };
                            let (id, text) = (id.clone(), input.read(cx).value().to_string());
                            this.run(window, cx, move |link, paths| {
                                link.memory(paths).edit(&id, &text).map(|_| ())
                            });
                        })),
                )
            } else {
                let (edit, delete) = (line.clone(), line.id.clone());
                row.child(icon(SpectrumIcon::Check, 12., theme.text_tertiary))
                    .child(div().flex_1().min_w_0().child(line.text.clone()))
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("memory-edit-{ix}")),
                            "Edit",
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.edit_line(&edit, window, cx);
                            },
                        )),
                    )
                    .child(
                        PillButton::danger(
                            SharedString::from(format!("memory-delete-{ix}")),
                            "Delete",
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                let id = delete.clone();
                                this.run(window, cx, move |link, paths| {
                                    link.memory(paths).delete(&id).map(|_| ())
                                });
                            },
                        )),
                    )
            };
            out = out.child(row);
        }
        let full = lines.len() >= MAX_MEMORY_LINES;
        out.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .pt(px(8.))
                .child(
                    div().flex_1().min_w_0().child(
                        field_box(theme, 0.)
                            .w_full()
                            .child(Input::new(&self.adding).appearance(false)),
                    ),
                )
                .child(
                    PillButton::secondary("memory-add", "Add")
                        .disabled(full)
                        .on_click(cx.listener(|this, _, window, cx| this.add_line(window, cx))),
                ),
        )
        .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the note, Allow all, and each file with its buttons
    fn files(
        files: &[InstructionFile],
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut out = div()
            .flex()
            .flex_col()
            .child(setting_heading(theme, "OTHER AGENTS’ INSTRUCTION FILES"));
        let waiting: Vec<(String, String)> = files
            .iter()
            .filter(|f| f.state != FileState::Allowed)
            .map(|f| (f.path.clone(), f.hash.clone()))
            .collect();
        let asking = files.iter().filter(|f| f.state == FileState::Ask).count();
        let note = if files.is_empty() {
            "This project has none (CLAUDE.md, GEMINI.md, Copilot’s and Cursor’s rules, .agents, .pi, .qoder and the like).".to_owned()
        } else {
            format!(
                "Local agents read these files as instructions. They came with the project or changed outside Spectrum, so an Isolated session leaves them out of the agent’s copy until you allow them as they are; a change asks again.{}",
                if asking > 0 {
                    format!(" {asking} waiting for your choice.")
                } else {
                    String::new()
                }
            )
        };
        let (allow_all, leave_all) = (waiting.clone(), waiting.clone());
        out = out.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .pb(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.))
                        .text_size(px(11.))
                        .text_color(theme.text_tertiary)
                        .child(note),
                )
                .when(!waiting.is_empty(), |d| {
                    d.child(
                        PillButton::secondary("instruction-files-leave-all", "Leave all out")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose(Choice::Leave, leave_all.clone(), window, cx);
                            })),
                    )
                    .child(
                        PillButton::primary("instruction-files-allow-all", "Allow all").on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.choose(Choice::Allow, allow_all.clone(), window, cx);
                            }),
                        ),
                    )
                }),
        );
        for (ix, file) in files.iter().enumerate() {
            let readers: Vec<&str> = file.read_by.iter().map(|id| agent_name(id)).collect();
            let (ok, state) = match file.state {
                FileState::Allowed => (true, "Allowed"),
                FileState::Left => (false, "Left out"),
                FileState::Ask => (false, "New"),
            };
            let one = vec![(file.path.clone(), file.hash.clone())];
            let other = one.clone();
            let open = file.path.clone();
            out = out.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .id(SharedString::from(format!("instruction-file-{ix}")))
                            .flex_1()
                            .min_w(px(180.))
                            .flex()
                            .flex_col()
                            .cursor_pointer()
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(InstructionsEvent::Open(open.clone()));
                            }))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_family(spectrum_theme::editor_font_family())
                                    .truncate()
                                    .child(file.path.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_tertiary)
                                    .child(format!("Read by {}", joined(&readers))),
                            ),
                    )
                    .child(status_chip(theme, ok, state))
                    .when(file.state != FileState::Allowed, |d| {
                        d.child(
                            PillButton::secondary(
                                SharedString::from(format!("instruction-allow-{ix}")),
                                "Allow",
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.choose(Choice::Allow, one.clone(), window, cx);
                                },
                            )),
                        )
                    })
                    .when(file.state == FileState::Ask, |d| {
                        d.child(
                            PillButton::secondary(
                                SharedString::from(format!("instruction-leave-{ix}")),
                                "Leave out",
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.choose(Choice::Leave, other.clone(), window, cx);
                                },
                            )),
                        )
                    }),
            );
        }
        out.into_any_element()
    }
}

impl Render for InstructionsSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let body = match self.read.take() {
            None => div()
                .px(px(20.))
                .pb(px(16.))
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child("Reading…")
                .into_any_element(),
            Some(read) => {
                let body = div()
                    .id("instructions-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(12.))
                    .flex()
                    .flex_col()
                    .child(Self::agents_md(&read.status, &theme, cx))
                    .child(self.memory(&read.lines, &theme, cx))
                    .child(Self::files(&read.files, &theme, cx))
                    .into_any_element();
                self.read = Some(read);
                body
            }
        };
        let this = cx.entity().downgrade();
        div()
            .track_focus(&self.focus_handle)
            .absolute()
            .inset_0()
            .child(sheet(
                "instructions-sheet",
                &theme,
                620.,
                "Project instructions",
                move |_, cx| {
                    let _ = this.update(cx, |_, cx| cx.emit(InstructionsEvent::Close));
                },
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body)
                    .child(spectrum_ui::sheet_actions([PillButton::primary(
                        "instructions-done",
                        "Done",
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(InstructionsEvent::Close)))
                    .into_any_element()])),
            ))
    }
}
