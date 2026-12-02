//! An open file changed on disk (another app, a pull) while it has unsaved changes here: 2.8's
//! banner as a sheet. Compare shows what differs; Use theirs takes the text on disk as one undo
//! step, so yours is a ⌘Z away; Keep mine first saves a checkpoint with the text on disk, then
//! saves yours over it. Until the user says, the file isn't saved.

use super::WorkspaceView;
use super::documents::replace_text;
use crate::github::{CompareLine, compare};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window,
    div, px,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, Tone, sheet, sheet_actions, show_notice};
use std::path::{Path, PathBuf};

pub(super) struct DiskAsk {
    pub rel: PathBuf,
    /// The text on disk now.
    theirs: String,
    /// Shown after Compare: yours (−) against theirs (+).
    compare: Option<Vec<CompareLine>>,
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
        // a second change while asked: the newest text on disk is what's offered
        self.disk_ask = Some(DiskAsk {
            rel,
            theirs,
            compare: None,
        });
        cx.notify();
    }

    fn disk_compare(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = &self.disk_ask else {
            return;
        };
        let Some(ix) = self.doc_index(&ask.rel) else {
            return;
        };
        let mine = self.docs[ix].document.read(cx).buffer().text();
        let lines = compare(&mine, &ask.theirs);
        if let Some(ask) = &mut self.disk_ask {
            ask.compare = Some(lines);
        }
        cx.notify();
    }

    fn disk_use_theirs(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.disk_ask.take() else {
            return;
        };
        if let Some(ix) = self.doc_index(&ask.rel) {
            replace_text(&self.docs[ix].document.clone(), &ask.theirs, cx);
        }
        cx.notify();
    }

    fn disk_keep_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.disk_ask.take() else {
            return;
        };
        let root = self.root.clone();
        let label = checkpoint_label(&ask.rel);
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
                if let Err(err) = made {
                    // 2.8 wrote nothing over theirs without its checkpoint: asked again
                    show_notice(window, cx, &err.notice(), Tone::Error);
                    this.disk_ask = Some(ask);
                    cx.notify();
                    return;
                }
                if let Some(ix) = this.doc_index(&ask.rel) {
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
        let ask = self.disk_ask.as_ref()?;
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
            .child(
                "It has changes here that aren’t saved, so it isn’t saved until you choose. \
                 Keep mine saves a checkpoint with the text on disk first; Use theirs can be undone.",
            );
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
                        .text_color(theme.red)
                        .child(div().font_weight(FontWeight::BOLD).child("−"))
                        .child("Yours"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(5.))
                        .text_color(theme.green)
                        .child(div().font_weight(FontWeight::BOLD).child("+"))
                        .child("On disk"),
                );
            div()
                .child(legend)
                .child(Self::compare_body(lines, theme, cx))
        });
        let body = div()
            .child(message)
            .children(compared)
            .child(sheet_actions([
                PillButton::secondary("disk-compare", "Compare")
                    .disabled(ask.compare.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.disk_compare(cx)))
                    .into_any_element(),
                PillButton::secondary("disk-theirs", "Use theirs")
                    .on_click(cx.listener(|this, _, _, cx| this.disk_use_theirs(cx)))
                    .into_any_element(),
                PillButton::primary("disk-mine", "Keep mine")
                    .on_click(cx.listener(|this, _, window, cx| this.disk_keep_mine(window, cx)))
                    .into_any_element(),
            ]));
        let width = if ask.compare.is_some() { 760. } else { 460. };
        Some(
            sheet(
                "disk-change-sheet",
                theme,
                width,
                format!("“{name}” changed on disk"),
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
