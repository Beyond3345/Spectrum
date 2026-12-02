//! Applies of an isolated session that did not finish (2.8's recovery journals, AG32): each one this project's
//! sessions left (`apply-<id>/journal.json` in a run folder, 2.8's or the engine's `apply_changes`) offered as a
//! row in the Local agents tab, to put back what its files held before without overwriting newer edits (2.8's
//! Recover), or to keep the files as they are.

use std::path::Path;

use gpui_kit::{
    AnyElement, AppContext as _, Context, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px,
};
use serde_json::Value;
use spectrum_ai::workspace::{Mode, Recovery, Run, dismiss_recovery, recover_apply, recoveries};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::i18n::{Locale, Message as _};
use spectrum_ui::{IconName, icon, tr, tr_fill};

use super::panel::AgentPanel;
use super::transcript::Item;
use super::view::{Tone, button, card_box};

/// An unfinished apply and the session folder it is in.
#[derive(Debug, Clone)]
pub struct Leftover {
    pub run: Run,
    pub recovery: Recovery,
}

/// The unfinished applies of this project's sessions in `runs`: a session whose `history.json` names the project
/// (3.0's), or whose `session.json` names its id (2.8's).
pub fn leftovers(runs: &Path, root: &Path) -> Vec<Leftover> {
    let json = |file: &Path| {
        std::fs::read(file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    };
    // the folder however it is spelt (`/var/…` and `/private/var/…`)
    let real = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    let root_text = root.to_string_lossy();
    let real_root = real(&root_text);
    let id = json(&spectrum_core::project::meta_file(root))
        .and_then(|m| m["id"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let mut found = Vec::new();
    for dir in std::fs::read_dir(runs).into_iter().flatten().flatten() {
        let dir = dir.path();
        let ours = json(&dir.join("history.json"))
            .is_some_and(|h| h["root"].as_str().map(real).as_ref() == Some(&real_root))
            || (!id.is_empty()
                && json(&dir.join("session.json")).is_some_and(|s| s["projectId"] == id.as_str()));
        if !ours {
            continue;
        }
        let run = Run {
            root: root.to_path_buf(),
            workspace: dir.join("work"),
            dir,
            mode: Mode::Isolated,
            withheld: Vec::new(),
            busy: false,
        };
        for recovery in recoveries(&run).unwrap_or_default() {
            found.push(Leftover {
                run: run.clone(),
                recovery,
            });
        }
    }
    found
}

impl AgentPanel {
    /// The Local agents tab with no agent listed, and this project's unfinished applies (snapshots: listing the
    /// agents reads the keychain).
    pub fn show_leftovers_alone(&mut self, cx: &mut Context<Self>) {
        self.tab = super::panel::Tab::Local;
        self.local.agents = Some(Vec::new());
        self.local_find_leftovers(cx);
    }

    /// Looks for this project's unfinished applies (off the UI thread).
    pub(super) fn local_find_leftovers(&mut self, cx: &mut Context<Self>) {
        let Some(runs) = self
            .agents_here(cx)
            .and_then(|a| a.run_dir("x").parent().map(Path::to_path_buf))
        else {
            return;
        };
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move { leftovers(&runs, &root) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.local.leftovers = found;
                cx.notify();
            });
        })
        .detach();
    }

    /// Puts back what an unfinished apply's files held before (`put_back`), or keeps them as they are.
    fn local_recover(&mut self, id: &str, put_back: bool, cx: &mut Context<Self>) {
        let Some(left) = self
            .local
            .leftovers
            .iter()
            .find(|l| l.recovery.id == id)
            .cloned()
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let (run, id) = (left.run.clone(), left.recovery.id.clone());
            let done = cx
                .background_spawn(async move {
                    if put_back {
                        recover_apply(&run, &id)
                    } else {
                        dismiss_recovery(&run, &id)
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok(()) => {
                        this.local
                            .leftovers
                            .retain(|l| l.recovery.id != left.recovery.id);
                        if put_back {
                            let n = left.recovery.files.len();
                            this.local.items.push(Item::Notice {
                                text: tr_fill(
                                    cx,
                                    if n == 1 {
                                        T::PutBackOne
                                    } else {
                                        T::PutBackMany
                                    },
                                    &[("n", &n)],
                                ),
                                error: false,
                            });
                        }
                    }
                    Err(e) => this.local.items.push(Item::Notice {
                        text: e.to_string(),
                        error: true,
                    }),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A row for each unfinished apply: Recover, or Keep as they are.
    pub(super) fn local_leftovers_view(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let busy = self.local.busy.is_some();
        self.local
            .leftovers
            .iter()
            .map(|l| {
                let n = l.recovery.files.len();
                let (recover, keep) = (l.recovery.id.clone(), l.recovery.id.clone());
                card_box(theme)
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(6.))
                            .child(div().flex_none().pt(px(2.)).child(icon(
                                IconName::TriangleAlert,
                                13.,
                                theme.amber,
                            )))
                            .child(div().flex_1().min_w_0().child(tr_fill(
                                cx,
                                if n == 1 {
                                    T::ApplyInterruptedOne
                                } else {
                                    T::ApplyInterruptedMany
                                },
                                &[("n", &n), ("names", &names(&l.recovery.files, locale(cx)))],
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(
                                button(
                                    SharedString::from(format!("agent-recover-{recover}")),
                                    tr_fill(
                                        cx,
                                        if n == 1 {
                                            T::RecoverOne
                                        } else {
                                            T::RecoverMany
                                        },
                                        &[("n", &n)],
                                    ),
                                    Tone::Apply,
                                    theme,
                                )
                                .when(!busy, |b| {
                                    b.on_click(cx.listener(move |this, _, _, cx| {
                                        this.local_recover(&recover, true, cx);
                                    }))
                                }),
                            )
                            .child(
                                button(
                                    SharedString::from(format!("agent-recover-keep-{keep}")),
                                    tr(cx, T::KeepAsTheyAre),
                                    Tone::Plain,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.local_recover(&keep, false, cx);
                                    },
                                )),
                            ),
                    )
                    .into_any_element()
            })
            .collect()
    }
}

fn locale(cx: &gpui_kit::App) -> Locale {
    spectrum_ui::locale(cx)
}

/// "main.tex, figure.png and 2 more".
fn names(files: &[String], locale: Locale) -> String {
    let shown: Vec<&str> = files.iter().take(2).map(String::as_str).collect();
    let list = shown.join(T::ListSeparator.text(locale));
    match files.len() {
        0..=2 => list,
        n => T::NamesAndMore.fill(locale, &[("names", &list), ("n", &(n - 2))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal(dir: &Path, id: &str, state: &str) {
        let txn = dir.join(id);
        std::fs::create_dir_all(&txn).unwrap_or_else(|e| panic!("{e}"));
        let journal = serde_json::json!({
            "state": state,
            "files": [{ "path": "main.tex", "before": null, "after": null, "applied": true }],
        });
        std::fs::write(txn.join("journal.json"), journal.to_string())
            .unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn a_projects_unfinished_applies_are_found_in_its_own_sessions_2_8_s_too() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let (runs, root) = (dir.path().join("runs"), dir.path().join("project"));
        std::fs::create_dir_all(root.join(".spectrum")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(root.join(".spectrum/project.json"), r#"{"id":"p1"}"#)
            .unwrap_or_else(|e| panic!("{e}"));
        let id = "apply-0123abcd-0123-4abc-8abc-0123456789ab";
        let id2 = "apply-1123abcd-0123-4abc-8abc-0123456789ab";
        let write = |run: &str, file: &str, text: String| {
            std::fs::create_dir_all(runs.join(run)).unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(runs.join(run).join(file), text).unwrap_or_else(|e| panic!("{e}"));
        };
        // 3.0's session, by its root; 2.8's, by the project's id; another project's; a finished apply
        write(
            "a",
            "history.json",
            serde_json::json!({ "root": root }).to_string(),
        );
        journal(&runs.join("a"), id, "partial");
        write("b", "session.json", r#"{"projectId":"p1"}"#.into());
        journal(&runs.join("b"), id2, "prepared");
        journal(
            &runs.join("b"),
            "apply-2123abcd-0123-4abc-8abc-0123456789ab",
            "complete",
        );
        write("c", "session.json", r#"{"projectId":"p2"}"#.into());
        journal(&runs.join("c"), id, "partial");
        let mut found: Vec<String> = leftovers(&runs, &root)
            .into_iter()
            .map(|l| {
                format!(
                    "{}/{}",
                    l.run
                        .dir
                        .file_name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_default(),
                    l.recovery.id
                )
            })
            .collect();
        found.sort();
        assert_eq!(found, [format!("a/{id}"), format!("b/{id2}")]);
        assert_eq!(
            names(&["a".into(), "b".into(), "c".into()], Locale::EnAu),
            "a, b and 1 more"
        );
    }
}
