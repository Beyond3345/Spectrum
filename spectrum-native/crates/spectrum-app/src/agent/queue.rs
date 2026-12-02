//! Messages sent while the agent works (AG15, 2.8's queue): each waits above the message box, Queued until
//! Steer now hands it over between the agent's steps, or the turn ends and the next one is sent as the next
//! turn. The queue is kept in the thread's file, so it is still there after the app or the project reopens.

use gpui_kit::{Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use serde::{Deserialize, Serialize};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::tr;

use super::panel::AgentPanel;
use super::panel::Next;
use super::thread::Thread;
use super::view::{Tone, button};

/// The thread file's key for its queue (beside 2.8's own keys, which it keeps).
const KEY: &str = "spectrumQueue";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    pub text: String,
    /// Handed to the agent, not read yet.
    #[serde(default)]
    pub steering: bool,
}

/// A thread's queue as it was saved; with no turn running, a message handed over and read is in the thread
/// already, and the rest wait again.
pub fn read(thread: &Thread, running: bool) -> Vec<Queued> {
    let mut queue: Vec<Queued> = thread
        .extra
        .get(KEY)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    if !running {
        let said: Vec<String> = thread
            .messages
            .iter()
            .flat_map(|m| m.meta().says)
            .filter(|s| s.user)
            .map(|s| s.text)
            .collect();
        queue.retain(|q| !q.steering || !said.contains(&q.text));
        for q in &mut queue {
            q.steering = false;
        }
    }
    queue
}

pub fn write(thread: &mut Thread, queue: &[Queued]) {
    if queue.is_empty() {
        thread.extra.remove(KEY);
    } else if let Ok(value) = serde_json::to_value(queue) {
        thread.extra.insert(KEY.into(), value);
    }
}

/// A steered message the agent has read: it is in the transcript now.
pub fn heard(queue: &mut Vec<Queued>, text: &str) -> bool {
    let at = queue.iter().position(|q| q.steering && q.text == text);
    at.map(|i| queue.remove(i)).is_some()
}

/// After a turn: messages steered too late wait again; after a turn that ended as it should (a question or a
/// plan waits for the user's own answer) the first waiting message comes off the queue as the next turn.
pub fn after_turn(queue: &mut Vec<Queued>, unsent: &[String], go_on: bool) -> Option<String> {
    for q in queue.iter_mut() {
        if !q.steering || unsent.contains(&q.text) {
            q.steering = false;
        }
    }
    queue.retain(|q| !q.steering);
    (go_on && !queue.is_empty()).then(|| queue.remove(0).text)
}

impl AgentPanel {
    pub(super) fn save_queue(&mut self, cx: &mut Context<Self>) {
        write(&mut self.thread, &self.queue);
        self.save_thread(cx);
        cx.notify();
    }

    pub(super) fn queue_message(&mut self, text: String, cx: &mut Context<Self>) {
        self.queue.push(Queued {
            text,
            steering: false,
        });
        self.save_queue(cx);
    }

    /// Steer now: hands it to the agent between its steps, without waiting for the answer.
    fn steer_now(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(running) = self.running.as_ref().filter(|r| !r.stopping) else {
            return;
        };
        let Some(q) = self.queue.get_mut(ix).filter(|q| !q.steering) else {
            return;
        };
        running
            .steer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(q.text.clone());
        q.steering = true;
        self.save_queue(cx);
    }

    /// Send: with no turn running, a waiting message is the next turn.
    fn send_queued(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.running.is_some() || ix >= self.queue.len() {
            return;
        }
        let text = self.queue.remove(ix).text;
        write(&mut self.thread, &self.queue);
        self.send(text, &Next::default(), cx);
    }

    fn remove_queued(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.queue.get(ix).is_some_and(|q| !q.steering) {
            self.queue.remove(ix);
            self.save_queue(cx);
        }
    }

    /// The waiting messages above the message box.
    pub(super) fn queue_rows(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if self.queue.is_empty() {
            return None;
        }
        let running = self.running.as_ref().map(|r| r.stopping);
        let rows = self.queue.iter().enumerate().map(|(ix, q)| {
            let act = match running {
                Some(stopping) => button(
                    SharedString::from(format!("agent-steer-{ix}")),
                    tr(cx, T::SteerNow),
                    Tone::Plain,
                    theme,
                )
                .when(!q.steering && !stopping, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| this.steer_now(ix, cx)))
                })
                .when(q.steering || stopping, |b| b.opacity(0.45)),
                None => button(
                    SharedString::from(format!("agent-send-queued-{ix}")),
                    tr(cx, T::Send),
                    Tone::Plain,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.send_queued(ix, cx))),
            };
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(11.5))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(10.5))
                        .text_color(theme.text_tertiary)
                        .whitespace_nowrap()
                        .child(tr(cx, if q.steering { T::Steering } else { T::Queued })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.text_secondary)
                        .child(format!("“{}”", q.text)),
                )
                .child(act)
                .child(
                    button(
                        SharedString::from(format!("agent-unqueue-{ix}")),
                        tr(cx, T::Remove),
                        Tone::Plain,
                        theme,
                    )
                    .when(!q.steering, |b| {
                        b.on_click(cx.listener(move |this, _, _, cx| this.remove_queued(ix, cx)))
                    })
                    .when(q.steering, |b| b.opacity(0.45)),
                )
        });
        Some(
            div()
                .flex_none()
                .mx(px(8.))
                .mt(px(6.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(rows),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(text: &str, steering: bool) -> Queued {
        Queued {
            text: text.into(),
            steering,
        }
    }

    #[test]
    fn a_queue_hands_over_waits_again_and_sends_the_next() {
        let mut queue = vec![q("a", true), q("b", true), q("c", false)];
        assert!(heard(&mut queue, "a"));
        assert!(!heard(&mut queue, "c"));
        // b came too late: it waits again, and is the next turn
        assert_eq!(
            after_turn(&mut queue, &["b".into()], true),
            Some("b".into())
        );
        assert_eq!(queue, vec![q("c", false)]);
        // a question waits for the user's own answer
        assert_eq!(after_turn(&mut queue, &[], false), None);
        assert_eq!(queue, vec![q("c", false)]);
    }

    #[test]
    fn a_saved_queue_comes_back_with_the_thread() {
        let mut thread = Thread::default();
        write(&mut thread, &[q("x", true), q("y", false)]);
        let text = serde_json::to_string(&thread).unwrap_or_default();
        let back: Thread = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(read(&back, true), vec![q("x", true), q("y", false)]);
        // reopened with no turn running: x was never read, so it waits again
        assert_eq!(read(&back, false), vec![q("x", false), q("y", false)]);
        write(&mut thread, &[]);
        assert!(!thread.extra.contains_key(KEY));
    }
}
