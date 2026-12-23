//! An open file changed on disk (another app, a pull) while it has unsaved changes here: 2.8's
//! banner as a sheet. Compare shows what differs; Use theirs takes the text on disk as one undo
//! step, so yours is a ⌘Z away; Keep mine first saves a checkpoint with the text on disk, then
//! saves yours over it. Until the user says, and until that checkpoint is made, the file isn't saved.

use super::WorkspaceView;
use super::documents::replace_text;
use crate::github::{CompareLine, compare};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window,
    div, px,
};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, Tone, sheet, sheet_actions, show_notice, tr, tr_fill};
use std::path::{Path, PathBuf};

pub(super) struct DiskAsk {
    pub rel: PathBuf,
    /// The text on disk now.
    theirs: String,
    /// Shown after Compare: yours (−) against theirs (+).
    compare: Option<Vec<CompareLine>>,
    /// Keep mine was chosen and its checkpoint is being made: no longer shown, but the file is
    /// still held, or a save in that time would put yours where the checkpoint looks for theirs.
    pub keeping: bool,
}

fn name_of(rel: &Path) -> String {
    rel.file_name().map_or_else(
        || rel.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The checkpoint Keep mine saves first, as 2.8 labelled it.
fn checkpoint_label(rel: &Path) -> String {
    format!("{} as changed on disk", name_of(rel))
}

impl WorkspaceView {
    pub(super) fn ask_disk_change(&mut self, rel: PathBuf, theirs: String, cx: &mut Context<Self>) {
        // each file has its own question; a second change to one offers its newest text on disk
        self.disk_ask.retain(|a| a.rel != rel);
        self.disk_ask.push(DiskAsk {
            rel,
            theirs,
            compare: None,
            keeping: false,
        });
        cx.notify();
    }

    /// Before quitting or leaving writes over files still asked about: one checkpoint with their
    /// text on disk, as Keep mine makes. `Err` says why there is none, and they stay unwritten.
    pub(super) fn checkpoint_asked(&mut self, cx: &App) -> Result<(), String> {
        let Some(first) = self.disk_ask.first() else {
            return Ok(());
        };
        let made = spectrum_git::history::create(
            &self.root,
            &checkpoint_label(&first.rel),
            spectrum_git::history::Reason::Manual,
        )
        .map_err(|err| err.words())?;
        // a file the checkpoint couldn't take in (a link out of the project) has no copy there
        let left_out = self
            .disk_ask
            .iter()
            .find(|a| made.skipped.contains(&super::compile::slashed(&a.rel)));
        if let Some(ask) = left_out {
            return Err(tr_fill(
                cx,
                K::ChangedOnDisk,
                &[("name", &name_of(&ask.rel))],
            ));
        }
        self.disk_ask.clear();
        Ok(())
    }

    /// The question showing: the first not answered yet.
    fn asked(&self) -> Option<usize> {
        self.disk_ask.iter().position(|a| !a.keeping)
    }

    fn disk_compare(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.asked() else {
            return;
        };
        let ask = &self.disk_ask[at];
        let Some(ix) = self.doc_index(&ask.rel) else {
            return;
        };
        let mine = self.docs[ix].document.read(cx).buffer().text();
        let lines = compare(&mine, &ask.theirs);
        self.disk_ask[at].compare = Some(lines);
        cx.notify();
    }

    fn disk_use_theirs(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.asked() else {
            return;
        };
        let ask = self.disk_ask.remove(at);
        if let Some(ix) = self.doc_index(&ask.rel) {
            replace_text(&self.docs[ix].document.clone(), &ask.theirs, cx);
        }
        cx.notify();
    }

    pub(super) fn disk_keep_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.asked() else {
            return;
        };
        self.disk_ask[at].keeping = true;
        let rel = self.disk_ask[at].rel.clone();
        let root = self.root.clone();
        let label = checkpoint_label(&rel);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move {
                    spectrum_git::history::create(
                        &root,
                        &label,
                        spectrum_git::history::Reason::Manual,
                    )
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // gone when the file changed again and is asked about afresh, or a quit wrote it
                let at = this.disk_ask.iter().position(|a| a.keeping && a.rel == rel);
                if let Err(err) = made {
                    // 2.8 wrote nothing over theirs without its checkpoint: asked again
                    show_notice(window, cx, &err.notice(), Tone::Error);
                    if let Some(at) = at {
                        this.disk_ask[at].keeping = false;
                    }
                    cx.notify();
                    return;
                }
                let Some(at) = at else {
                    return;
                };
                this.disk_ask.remove(at);
                if let Some(ix) = this.doc_index(&rel) {
                    this.save(ix, window, cx).detach();
                }
            });
        })
        .detach();
    }

    /// The sheet asking which text to keep, when one is asked.
    pub(super) fn disk_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ask = &self.disk_ask[self.asked()?];
        let name = name_of(&ask.rel);
        let this = cx.entity().downgrade();
        // dismissing keeps the question: the file stays unsaved until it's answered
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |_, cx| cx.notify());
        };
        let message = div()
            .px(px(20.))
            .pb(px(8.))
            .text_size(px(12.5))
            .line_height(px(18.))
            .text_color(theme.text_secondary)
            .child(tr(cx, K::DiskChangedDetail));
        let compared = ask.compare.as_ref().map(|lines| {
            let legend = div()
                .px(px(20.))
                .pb(px(8.))
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .text_size(px(11.5))
                .child(
                    div()
                        .flex()
                        .gap(px(5.))
                        .text_color(theme.red_text())
                        .child(div().font_weight(FontWeight::BOLD).child("−"))
                        .child(tr(cx, K::DiskYours)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(5.))
                        .text_color(theme.green_text())
                        .child(div().font_weight(FontWeight::BOLD).child("+"))
                        .child(tr(cx, K::DiskOnDisk)),
                );
            div()
                .child(legend)
                .child(Self::compare_body(lines, theme, cx))
        });
        let body = div()
            .child(message)
            .children(compared)
            .child(sheet_actions([
                PillButton::secondary("disk-compare", tr(cx, K::Compare))
                    .disabled(ask.compare.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.disk_compare(cx)))
                    .into_any_element(),
                PillButton::secondary("disk-theirs", tr(cx, K::UseTheirs))
                    .on_click(cx.listener(|this, _, _, cx| this.disk_use_theirs(cx)))
                    .into_any_element(),
                PillButton::primary("disk-mine", tr(cx, K::KeepMine))
                    .on_click(cx.listener(|this, _, window, cx| this.disk_keep_mine(window, cx)))
                    .into_any_element(),
            ]));
        let width = if ask.compare.is_some() { 760. } else { 460. };
        Some(
            sheet(
                "disk-change-sheet",
                theme,
                width,
                tr_fill(cx, K::ChangedOnDisk, &[("name", &name)]),
                dismiss,
                body,
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_mine_names_its_checkpoint_as_2_8() {
        assert_eq!(
            checkpoint_label(Path::new("chapters/one.tex")),
            "one.tex as changed on disk"
        );
    }
}
