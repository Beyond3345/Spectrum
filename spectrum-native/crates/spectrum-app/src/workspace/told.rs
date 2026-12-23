//! What the Assistant is told in this project (session 6g): its link to the project, the Project instructions
//! sheet over the workspace, and a saved instruction file approved as the user's own.

use std::path::Path;

use gpui_kit::{AppContext as _, Context, Window};

use super::WorkspaceView;
use super::compile::slashed;
use crate::instructions::ProjectLink;
use crate::instructions::sheet::{InstructionsEvent, InstructionsSheet};

impl WorkspaceView {
    /// The project as the Assistant and the agents' instructions need it.
    pub fn project_link(&self) -> ProjectLink {
        ProjectLink {
            root: self.root.clone(),
            id: self.project_id.clone(),
            cache_dir: self.cache_dir.clone(),
            main_file: self.main_file.as_deref().map(slashed),
        }
    }

    /// Opens the Project instructions sheet: `AGENTS.md`, the remembered lines, other agents' files.
    pub fn show_instructions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
            return;
        };
        let link = self.project_link();
        let sheet = cx.new(|cx| InstructionsSheet::new(link, paths, window, cx));
        let sub = cx.subscribe_in(
            &sheet,
            window,
            |this, _, event: &InstructionsEvent, window, cx| match event {
                InstructionsEvent::Close => {
                    this.instructions_sheet = None;
                    cx.notify();
                }
                InstructionsEvent::Open(rel) => {
                    this.instructions_sheet = None;
                    this.open(Path::new(rel), window, cx);
                }
                InstructionsEvent::Changed => this.refresh_told(cx),
            },
        );
        self.instructions_sheet = Some((sheet, sub));
        cx.notify();
    }

    /// The Project instructions sheet, while open.
    pub fn instructions_sheet(&self) -> Option<gpui_kit::Entity<InstructionsSheet>> {
        self.instructions_sheet.as_ref().map(|(s, _)| s.clone())
    }

    fn refresh_told(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = self.assistant() {
            panel.update(cx, super::super::assistant::AssistantPanel::refresh_told);
        }
    }

    /// An instruction file was saved from the editor as typed here: approved as the user's own, off the UI
    /// thread, then the Assistant reads what it is told again.
    pub(super) fn instructions_saved(&mut self, rel: String, text: String, cx: &mut Context<Self>) {
        let rules = self.project_link().instructions();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move { rules.saved(&rel, &text) })
                .await;
            if let Err(err) = done {
                tracing::warn!(%err, "a saved instruction file wasn't approved");
                cx.update(|cx| crate::saving::say(&err.notice(), cx));
            }
            let _ = this.update(cx, super::WorkspaceView::refresh_told);
        })
        .detach();
    }
}
