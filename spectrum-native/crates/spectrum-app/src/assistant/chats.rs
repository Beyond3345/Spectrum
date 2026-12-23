//! The Assistant's chats kept with the project (A7, A15; 2.8's `ChatsList` and `chats.js`): each chat in
//! `.spectrum/chats/<id>.json` as 2.8 wrote it (not `agent`), saved after every answer, with its own model and
//! effort (A9); History lists them newest first, to open again or delete.

use std::path::PathBuf;

use gpui_kit::{
    AnyElement, Context, Focusable as _, FontWeight, IntoElement, ParentElement, Styled, Window,
    div, prelude::*, px,
};
use spectrum_ai::{Effort, EffortLevel};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::Input;
use spectrum_ui::menu::{MenuButton, MenuItem};
use spectrum_ui::{
    IconButton, IconName, PillButton, SpectrumIcon, confirm, field_box, icon, popover_button, tr,
    tr_fill,
};

use super::{AssistantEvent, AssistantPanel, Entry};
use crate::agent::thread::{self, ChatMessage, Summary, Thread};
use crate::agent::{effort_of, effort_word};

/// The chats whose title holds `needle`, ignoring case (History's search); all of them for an empty one.
pub(crate) fn matching<'a>(list: &'a [Summary], needle: &str) -> Vec<&'a Summary> {
    let needle = needle.trim().to_lowercase();
    list.iter()
        .filter(|s| needle.is_empty() || s.title.to_lowercase().contains(&needle))
        .collect()
}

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
    /// History's popover is open (A7).
    history_open: bool,
    /// The chat the user was last told isn't saved.
    told_unsaved: Option<String>,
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
        let locale = spectrum_ui::locale(cx);
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move { thread::list_chats(&root, locale) })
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
        let persona = self.told.persona.as_ref().map(|p| p.id.clone());
        let t = &mut self.chats.thread;
        t.persona = persona;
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
        let (locale, id) = (spectrum_ui::locale(cx), t.id.clone());
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_spawn(
                    async move { thread::save(&root, &chat, base.as_deref(), locale) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                match saved {
                    Ok(t) => {
                        if this.chats.told_unsaved.as_ref() == Some(&t.id) {
                            this.chats.told_unsaved = None;
                        }
                        if t.id == this.chats.thread.id {
                            this.chats.base = Some(t.updated_at.clone());
                        }
                    }
                    Err(e) => {
                        tracing::warn!(%e, "the Assistant's chat wasn't saved");
                        // every save from here on fails the same way: said once
                        if this.chats.told_unsaved.as_ref() != Some(&id) {
                            let title = tr(cx, spectrum_ui::i18n::notices::Key::CouldntSave);
                            cx.emit(AssistantEvent::Failed(spectrum_core::UserNotice::new(
                                title, e,
                            )));
                            this.chats.told_unsaved = Some(id);
                        }
                    }
                }
                this.list_chats(cx);
            });
        })
        .detach();
    }

    /// Opens a saved chat: its messages, model and effort.
    pub(crate) fn open_chat(&mut self, id: &str, cx: &mut Context<Self>) {
        // the chat shown, its answer still being written: the file has less of it
        if self.is_running() && id == self.chats.thread.id {
            return;
        }
        let Some(root) = self.chats.root.clone() else {
            return;
        };
        let (id, locale) = (id.to_owned(), spectrum_ui::locale(cx));
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move { thread::load(&root, &id, locale) })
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
        // the persona the chat was kept with (A8); one deleted since gives the default instructions
        self.told.persona = t.persona.as_ref().and_then(|id| {
            super::told::saved_personas(cx)
                .0
                .into_iter()
                .find(|p| p.id == *id)
        });
        self.chats.thread = t;
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Deletes a chat's file; the open one gives way to a new chat.
    pub(crate) fn remove_chat(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(root) = self.chats.root.clone() else {
            return;
        };
        if id == self.chats.thread.id {
            // not kept: a save now could bring the file back
            self.cut_off(cx);
            self.new_chat(cx);
        }
        if id.is_empty() {
            return;
        }
        let locale = spectrum_ui::locale(cx);
        cx.spawn(async move |this, cx| {
            let gone = cx
                .background_spawn(async move { thread::delete(&root, &id, locale) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = gone {
                    this.say_error(&tr_fill(cx, T::ChatNotDeleted, &[("error", &e)]), cx);
                }
                this.list_chats(cx);
            });
        })
        .detach();
    }

    /// Opens or shuts History; it opens with its search empty.
    pub fn set_history_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if open && !self.chats.history_open {
            self.history_search
                .update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.chats.history_open = open;
        cx.notify();
    }

    /// Types `text` into History's search (snapshots).
    pub fn search_history(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.history_search
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// History: a small popover with a search field over the project's Assistant and References chats,
    /// newest first; a row opens its chat, its × deletes it (2.8's `ChatsList`).
    pub(crate) fn history_menu(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let trigger = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(6.))
            .h(px(22.))
            .rounded(px(6.))
            .text_size(px(11.))
            .text_color(theme.text_secondary)
            .child(icon(IconName::Clock, 11., theme.text_tertiary))
            .child(tr(cx, T::History));
        let (shut, card) = (cx.entity().downgrade(), cx.entity().downgrade());
        let focus = self.history_search.focus_handle(cx);
        popover_button(
            "assistant-history",
            tr(cx, T::History),
            trigger,
            self.chats.history_open,
            Some(&focus),
            move |open, window, cx| {
                let _ = shut.update(cx, |this, cx| this.set_history_open(*open, window, cx));
            },
            move |window, cx| {
                card.update(cx, |this, cx| this.history_card(window, cx))
                    .unwrap_or_else(|_| div().into_any_element())
            },
        )
        .into_any_element()
    }

    fn history_card(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let needle = self.history_search.read(cx).value().to_string();
        let shown: Vec<Summary> = matching(&self.chats.list, &needle)
            .into_iter()
            .cloned()
            .collect();
        let rows: Vec<AnyElement> = shown
            .iter()
            .enumerate()
            .map(|(ix, s)| self.history_row(ix, s, &theme, cx))
            .collect();
        let empty = shown.is_empty().then(|| {
            let searching = !needle.trim().is_empty();
            div()
                .py(px(10.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(tr(
                    cx,
                    if searching {
                        T::NoMatchingChats
                    } else {
                        T::NoChatsYet
                    },
                ))
                .when(!searching, |d| {
                    d.child(
                        PillButton::secondary("assistant-history-new", tr(cx, T::NewChat))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set_history_open(false, window, cx);
                                this.new_chat(cx);
                            })),
                    )
                })
        });
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                field_box(&theme, 300.)
                    .gap(px(6.))
                    .child(icon(IconName::Search, 12., theme.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.history_search).appearance(false)),
                    ),
            )
            .child(
                div()
                    .id("assistant-history-list")
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .max_h(px(300.))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .children(empty)
            .into_any_element()
    }

    /// One chat in History: its mark (Assistant or References), title and age to open it; × to delete it.
    fn history_row(
        &self,
        ix: usize,
        s: &Summary,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = s.id == self.chats.thread.id;
        let (id, gone, title) = (s.id.clone(), s.id.clone(), s.title.clone());
        let mark = if s.references {
            SpectrumIcon::Cite
        } else {
            SpectrumIcon::Assistant
        };
        let open = div()
            .id(("assistant-history-row", ix))
            .flex_1()
            .min_w_0()
            .h(px(28.))
            .pl(px(7.))
            .flex()
            .items_center()
            .gap(px(7.))
            .cursor_pointer()
            .child(icon(mark, 12., theme.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(theme.text)
                    .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(s.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(crate::home::time_ago(
                        &s.updated_at,
                        std::time::SystemTime::now(),
                    )),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_history_open(false, window, cx);
                this.open_chat(&id, cx);
            }));
        let delete = IconButton::plain(("assistant-history-delete", ix), IconName::Close, theme)
            .size(22.)
            .tooltip(tr(cx, T::DeleteChat))
            .on_click(cx.listener(move |_, _, window, cx| {
                let this = cx.entity().downgrade();
                let gone = gone.clone();
                let ask = tr_fill(cx, T::DeleteChatAsk, &[("title", &title)]);
                let (detail, delete) = (tr(cx, T::DeleteChatDetail), tr(cx, T::Delete));
                confirm(
                    window,
                    cx,
                    ask,
                    detail.into(),
                    delete.into(),
                    move |_, cx| {
                        let gone = gone.clone();
                        let _ = this.update(cx, |this, cx| this.remove_chat(gone, cx));
                    },
                );
            }));
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .rounded(px(8.))
            .when(on, |d| d.bg(theme.bg_selected))
            .hover(|d| d.bg(theme.bg_hover))
            .child(open)
            .child(delete)
            .into_any_element()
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
                .child(div().flex_none().child(tr(cx, word)))
                .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary)),
        )
        .label(tr(cx, T::ModelAndEffort))
        .max_height(420.);
        if self.chats.models.len() > 1 {
            menu = menu.heading(tr(cx, T::ModelHeading));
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
        menu = menu.heading(tr(cx, T::EffortHeading));
        let levels =
            std::iter::once(Effort::Default).chain(EffortLevel::ALL.into_iter().map(Effort::Level));
        for e in levels {
            let (word, slot) = effort_word(e);
            let weak = cx.entity().downgrade();
            menu = menu.item(
                MenuItem::new(tr(cx, word))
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
            .item(
                MenuItem::new(tr(cx, T::ManageModels)).on_click(|window, cx| {
                    cx.set_global(crate::settings::OpenAt(
                        crate::settings::catalogue::Pane::Models,
                    ));
                    window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                }),
            )
            .into_any_element()
    }
}
