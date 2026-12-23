//! Local agents' sessions kept on this computer (AG31, DK10; 2.8's Sessions menu): each session's transcript in
//! its run folder (`DATA_DIR/agents/runs/<id>/history.json`) after every turn, listed for the project newest
//! first. A past session reopens with its transcript; its next message starts the agent again, told what was
//! said so far.

use std::path::{Path, PathBuf};

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use serde::{Deserialize, Serialize};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::menu::{MenuButton, MenuItem};
use spectrum_ui::{IconName, icon, tr};

use super::panel::AgentPanel;
use super::transcript::Item;

const FILE: &str = "history.json";
/// Sessions the menu lists, at most.
const LISTED: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// "user", "agent", "thought" or "notice".
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub agent: String,
    pub root: PathBuf,
    pub created_at: String,
    /// Its first task, which tells two sessions of one agent apart.
    pub title: String,
    pub said: Vec<Said>,
}

/// What the transcript said, without its tool cards and waiting cards.
pub fn said_of(items: &[Item]) -> Vec<Said> {
    items
        .iter()
        .filter_map(|item| {
            let (role, text) = match item {
                Item::User { text, .. } => ("user", text),
                Item::Assistant(text) => ("agent", text),
                Item::Thought(text) => ("thought", text),
                Item::Notice { text, .. } => ("notice", text),
                _ => return None,
            };
            Some(Said {
                role: role.into(),
                text: text.clone(),
            })
        })
        .collect()
}

pub fn items_of(said: &[Said]) -> Vec<Item> {
    said.iter()
        .map(|s| match s.role.as_str() {
            "user" => Item::User {
                text: s.text.clone(),
                pictures: Vec::new(),
            },
            "agent" => Item::Assistant(s.text.clone()),
            "thought" => Item::Thought(s.text.clone()),
            _ => Item::Notice {
                text: s.text.clone(),
                error: false,
            },
        })
        .collect()
}

/// The conversation so far, for the agent started again on a reopened session.
pub fn earlier(said: &[Said]) -> String {
    said.iter()
        .filter(|s| s.role == "user" || s.role == "agent")
        .map(|s| {
            format!(
                "{}: {}",
                if s.role == "user" { "User" } else { "You" },
                s.text.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn save(run_dir: &Path, history: &History) -> std::io::Result<()> {
    let text = serde_json::to_vec_pretty(history).map_err(std::io::Error::other)?;
    std::fs::create_dir_all(run_dir)?;
    std::fs::write(run_dir.join(FILE), text)
}

/// The project's sessions in `runs`, newest first.
pub fn list(runs: &Path, root: &Path) -> Vec<History> {
    let mut found: Vec<History> = std::fs::read_dir(runs)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read(e.path().join(FILE)).ok())
        .filter_map(|bytes| serde_json::from_slice::<History>(&bytes).ok())
        .filter(|h| h.root == root)
        .collect();
    found.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    found.truncate(LISTED);
    found
}

impl AgentPanel {
    /// Keeps the session's transcript in its run folder (off the UI thread).
    pub(super) fn local_save_history(&mut self, cx: &mut Context<Self>) {
        let (Some(session), Some(agent)) = (self.local_session(), self.local.session_agent) else {
            return;
        };
        let said = said_of(&self.local.items);
        let Some(first) = said.iter().find(|s| s.role == "user") else {
            return;
        };
        let created_at = self
            .local
            .created_at
            .get_or_insert_with(super::thread::now)
            .clone();
        let history = History {
            agent: agent.to_owned(),
            root: self.root.clone(),
            created_at,
            title: first.text.chars().take(80).collect(),
            said,
        };
        cx.background_spawn(crate::runtime::spawn_tokio(async move {
            let dir = session.lock().await.run.dir.clone();
            let kept = tokio::task::spawn_blocking(move || save(&dir, &history)).await;
            // the write's own failure too, not only a task that died
            if let Err(err) = kept.map_err(std::io::Error::other).and_then(|kept| kept) {
                tracing::warn!(%err, "local session not kept");
            }
        }))
        .detach();
        self.local_list_sessions(cx);
    }

    /// Reads the project's past sessions for the menu.
    pub(super) fn local_list_sessions(&mut self, cx: &mut Context<Self>) {
        let Some(runs) = self
            .agents_here(cx)
            .and_then(|a| a.run_dir("x").parent().map(Path::to_path_buf))
        else {
            return;
        };
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async move { list(&runs, &root) }).await;
            let _ = this.update(cx, |this, cx| {
                this.local.sessions = found;
                cx.notify();
            });
        })
        .detach();
    }

    /// A past session, reopened: its transcript shows, and its next message starts the agent told it.
    fn local_reopen(&mut self, history: History, cx: &mut Context<Self>) {
        self.local_new_session(cx);
        if let Some(entry) = self
            .local
            .agents
            .as_ref()
            .and_then(|a| a.iter().find(|e| e.id() == history.agent))
        {
            self.local.picked = Some(entry.id());
        }
        self.local.items = items_of(&history.said);
        self.local.earlier = history.said;
        cx.notify();
    }

    /// The Sessions menu: this project's past sessions with local agents.
    pub(super) fn local_sessions_menu(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.local.sessions.is_empty() {
            return None;
        }
        let mut menu = MenuButton::new(
            "agent-local-sessions",
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(icon(IconName::Clock, 11., theme.text_tertiary))
                .child(tr(cx, T::Sessions)),
        )
        .label(tr(cx, T::Sessions))
        .max_height(360.);
        let names = self.local.agents.clone().unwrap_or_default();
        for h in &self.local.sessions {
            let name = names
                .iter()
                .find(|a| a.id() == h.agent)
                .map_or(h.agent.clone(), |a| a.name().to_owned());
            let weak = cx.entity().downgrade();
            let picked = h.clone();
            menu = menu.item(
                MenuItem::new(format!(
                    "{name} · {} · {}",
                    h.title,
                    crate::home::time_ago(&h.created_at, std::time::SystemTime::now())
                ))
                .on_click(move |window, cx| {
                    let picked = picked.clone();
                    let _ = weak.update(cx, |this, cx| {
                        let reopen = move |this: &mut Self, cx: &mut Context<Self>| {
                            this.local_reopen(picked.clone(), cx);
                        };
                        this.local_leaving(reopen, window, cx);
                    });
                }),
            );
        }
        Some(div().flex_none().child(menu).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_kept_listed_for_its_project_and_reopened() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let runs = dir.path().join("runs");
        let items = vec![
            Item::User {
                text: "Fix the intro".into(),
                pictures: Vec::new(),
            },
            Item::Thought("hmm".into()),
            Item::Assistant("Done.".into()),
        ];
        let said = said_of(&items);
        for (run, root, at) in [
            ("a", "/p", "2026-01-01"),
            ("b", "/p", "2026-02-01"),
            ("c", "/q", "2026-03-01"),
        ] {
            let h = History {
                agent: "codex".into(),
                root: root.into(),
                created_at: at.into(),
                title: "Fix the intro".into(),
                said: said.clone(),
            };
            save(&runs.join(run), &h).unwrap_or_else(|e| panic!("{e}"));
        }
        let listed = list(&runs, Path::new("/p"));
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].created_at, "2026-02-01");
        assert_eq!(items_of(&listed[0].said), items);
        assert_eq!(earlier(&said), "User: Fix the intro\n\nYou: Done.");
    }
}
