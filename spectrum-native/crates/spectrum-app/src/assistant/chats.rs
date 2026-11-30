//! The Assistant's chats kept with the project (A7, A15; 2.8's `ChatsList` and `chats.js`): each chat in
//! `.spectrum/chats/<id>.json` as 2.8 wrote it (not `agent`), saved after every answer, with its own model and
//! effort (A9); History lists them newest first, to open again or delete.

use std::path::PathBuf;

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use spectrum_ai::{Effort, EffortLevel};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::menu::{MenuButton, MenuItem};
use spectrum_ui::{SpectrumIcon, icon};

use super::{AssistantPanel, Entry};
use crate::agent::thread::{self, ChatMessage, Summary, Thread};
use crate::agent::{effort_of, effort_word};

/// The chat open in the Assistant, the project's other chats, and the model menu's list.
#[derive(Default)]
pub(crate) struct Chats {
    pub root: Option<PathBuf>,
    pub thread: Thread,
    /// The thread's `updatedAt` when it was read or last saved here.
    base: Option<String>,
    pub list: Vec<Summary>,
    pub models: Vec<(String, String)>,
    pub settings_model: String,
    pub settings_effort: Effort,
}

impl Chats {
    pub fn reset_base(&mut self) {
        self.base = None;
    }
}

impl AssistantPanel {
    /// The project whose chats these are: its list is read, and the model menu.
    pub fn set_root(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        self.chats.root = Some(root);
        self.read_models(cx);
        self.list_chats(cx);
    }

    /// The model menu's list and Settings' model and effort, read again.
    pub(crate) fn read_models(&mut self, cx: &mut Context<Self>) {
        let Some(settings) = cx
            .try_global::<crate::shell::Paths>()
            .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok())
        else {
            return;
        };
        self.chats.models = spectrum_ai::model_choices(&settings);
        self.chats.settings_model.clone_from(&settings.llm_model);
        self.chats.settings_effort = spectrum_ai::ModelRole::Main.effort(&settings);
    }

    /// The chat's model when the provider still offers it.
    pub(crate) fn chat_model(&self) -> Option<String> {
        self.chats
            .thread
            .model
            .clone()
            .filter(|m| self.chats.models.iter().any(|(id, _)| id == m))
    }

    pub(crate) fn chat_effort(&self) -> Effort {
        self.chats
            .thread
            .effort
            .as_deref()
            .and_then(effort_of)
            .unwrap_or(self.chats.settings_effort)
    }

    fn list_chats(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.chats.root.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move { thread::list_chats(&root) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.chats.list = list;
                cx.notify();
            });
        })
        .detach();
    }

    /// Keeps the chat after an answer (off the UI thread); its first message names it.
    pub(crate) fn save_chat(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.chats.root.clone() else {
            return;
        };
        let now = thread::now();
        let t = &mut self.chats.thread;
        let had = t.messages.len();
        let said: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| !e.error && !e.text.trim().is_empty())
            .collect();
        for e in said.iter().skip(had) {
            t.messages.push(ChatMessage {
                role: if e.user { "user" } else { "assistant" }.into(),
                content: e.text.clone(),
                created_at: now.clone(),
                meta: None,
            });
        }
        if t.messages.is_empty() {
            return;
        }
        if t.id.is_empty() {
            t.id = thread::new_id();
            t.created_at.clone_from(&now);
            "assistant".clone_into(&mut t.mode);
        }
        if t.title.is_empty()
            && let Some(first) = t.messages.iter().find(|m| m.role == "user")
        {
            t.title = thread::title_of(&first.content);
        }
        t.updated_at = now;
        let (chat, base) = (t.clone(), self.chats.base.clone());
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_spawn(async move { thread::save(&root, &chat, base.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match saved {
                    Ok(t) if t.id == this.chats.thread.id => {
                        this.chats.base = Some(t.updated_at.clone());
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!(%e, "the Assistant's chat wasn't saved"),
                }
                this.list_chats(cx);
            });
        })
        .detach();
    }

    /// Opens a saved chat: its messages, model and effort.
    pub(crate) fn open_chat(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(root) = self.chats.root.clone() else {
            return;
        };
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move { thread::load(&root, &id) })
                .await;
            let _ = this.update(cx, |this, cx| match loaded {
                Ok(t) => this.show_chat(t, cx),
                Err(e) => this.say_error(&e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn show_chat(&mut self, t: Thread, cx: &mut Context<Self>) {
        self.new_chat(cx);
        for m in &t.messages {
            self.entries.push(Entry::user(m.content.clone()));
            if m.role != "user" {
                let ix = self.entries.len() - 1;
                self.entries[ix].user = false;
                self.reparse(ix, cx);
                self.entries[ix].preparing = false;
            }
        }
        self.chats.base = Some(t.updated_at.clone());
        self.chats.thread = t;
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Deletes the open chat's file and starts a new one.
    pub(crate) fn delete_chat(&mut self, cx: &mut Context<Self>) {
        let (Some(root), id) = (self.chats.root.clone(), self.chats.thread.id.clone()) else {
            return;
        };
        self.new_chat(cx);
        if id.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let gone = cx
                .background_spawn(async move { thread::delete(&root, &id) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = gone {
                    this.say_error(&format!("The chat couldn’t be deleted: {e}"), cx);
                }
                this.list_chats(cx);
            });
        })
        .detach();
    }

    /// History: the project's chats, newest first, to open again; and Delete this chat.
    pub(crate) fn history_menu(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let mut menu = MenuButton::new(
            "assistant-history",
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(6.))
                .h(px(22.))
                .rounded(px(6.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(icon(spectrum_ui::IconName::Clock, 11., theme.text_tertiary))
                .child("History"),
        )
        .label("History")
        .max_height(380.);
        if self.chats.list.is_empty() {
            menu = menu.item(MenuItem::new("No saved chats yet").disabled(true));
        }
        let open = &self.chats.thread.id;
        for s in self.chats.list.iter().take(50) {
            let weak = cx.entity().downgrade();
            let id = s.id.clone();
            menu = menu.item(
                MenuItem::new(format!(
                    "{} · {}",
                    s.title,
                    crate::home::time_ago(&s.updated_at, std::time::SystemTime::now())
                ))
                .checked(s.id == *open)
                .on_click(move |_, cx| {
                    let id = id.clone();
                    let _ = weak.update(cx, |this, cx| this.open_chat(&id, cx));
                }),
            );
        }
        if !open.is_empty() {
            let weak = cx.entity().downgrade();
            menu =
                menu.separator()
                    .item(MenuItem::new("Delete this chat").destructive().on_click(
                        move |_, cx| {
                            let _ = weak.update(cx, AssistantPanel::delete_chat);
                        },
                    ));
        }
        menu.into_any_element()
    }

    /// The model and effort beside Send, kept with the chat (A9): models 1 to 9, the effort levels, Manage models….
    pub(crate) fn model_menu(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let colours = [
            theme.eff_off,
            theme.eff_low,
            theme.eff_med,
            theme.eff_high,
            theme.eff_xhigh,
            theme.eff_max,
        ];
        let effort_now = self.chat_effort();
        let (word, slot) = effort_word(effort_now);
        let model_now = self
            .chat_model()
            .unwrap_or_else(|| self.chats.settings_model.clone());
        let label = self
            .chats
            .models
            .iter()
            .find(|(id, _)| *id == model_now)
            .map_or(model_now.clone(), |(_, l)| l.clone());
        let mut menu = MenuButton::new(
            "assistant-model",
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .max_w(px(220.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(spectrum_ui::dot(colours[slot.min(5)], 7.))
                .when(!label.is_empty(), |d| {
                    d.child(div().min_w_0().truncate().child(label))
                        .child(div().text_color(theme.text_tertiary).child("·"))
                })
                .child(div().flex_none().child(word))
                .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary)),
        )
        .label("Model and effort")
        .max_height(420.);
        if self.chats.models.len() > 1 {
            menu = menu.heading("Model");
            for (i, (id, label)) in self.chats.models.iter().enumerate() {
                let weak = cx.entity().downgrade();
                let id = id.clone();
                let mut item = MenuItem::new(label.clone()).checked(id == model_now);
                if let Some(key) =
                    char::from_digit(u32::try_from(i + 1).unwrap_or(0), 10).filter(|_| i < 9)
                {
                    item = item.key(key);
                }
                menu = menu.item(item.on_click(move |_, cx| {
                    let id = id.clone();
                    let _ = weak.update(cx, |this, cx| {
                        this.chats.thread.model = Some(id);
                        cx.notify();
                    });
                }));
            }
            menu = menu.separator();
        }
        menu = menu.heading("Effort");
        let levels =
            std::iter::once(Effort::Default).chain(EffortLevel::ALL.into_iter().map(Effort::Level));
        for e in levels {
            let (word, slot) = effort_word(e);
            let weak = cx.entity().downgrade();
            menu = menu.item(
                MenuItem::new(word)
                    .swatch(colours[slot.min(5)])
                    .checked(e == effort_now)
                    .on_click(move |_, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.chats.thread.effort = Some(match e {
                                Effort::Default => "default".into(),
                                Effort::Fast => "fast".into(),
                                Effort::Level(l) => l.as_str().into(),
                            });
                            cx.notify();
                        });
                    }),
            );
        }
        menu.separator()
            .item(MenuItem::new("Manage models…").on_click(|window, cx| {
                cx.set_global(crate::settings::OpenAt(
                    crate::settings::catalogue::Pane::Models,
                ));
                window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
            }))
            .into_any_element()
    }
}
