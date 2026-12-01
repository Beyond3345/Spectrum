//! IM11: after an import (a .zip, arXiv, Convert's new project) the workspace that opens it offers, once,
//! to tidy it with the agent: a new thread with the `spectrum-import-refine` skill and a message waiting to
//! be sent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui_kit::{
    AnyElement, App, Context, FontWeight, Global, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::{PillButton, SpectrumIcon, icon};

use super::WorkspaceView;
use crate::assistant::told;

/// The skill the offer attaches (`skills/spectrum-import-refine`).
pub const IMPORT_SKILL: &str = "spectrum-import-refine";

const PROMPT: &str = "Tidy this imported project: get it compiling, then clear out what the import \
left behind. Keep every word, equation, figure, label and citation as it is.";

/// Projects imported in this run whose workspace hasn't opened yet.
#[derive(Default)]
struct ImportOffers(HashSet<PathBuf>);

impl Global for ImportOffers {}

/// A successful import made `root`: the workspace that opens it next offers to tidy it.
pub fn offer_import_tidy(root: &Path, cx: &mut App) {
    cx.default_global::<ImportOffers>()
        .0
        .insert(root.to_path_buf());
}

/// Whether `root` was just imported (asked once: the offer is the workspace's from here on).
pub(super) fn take(root: &Path, cx: &mut App) -> bool {
    cx.has_global::<ImportOffers>() && cx.global_mut::<ImportOffers>().0.remove(root)
}

impl WorkspaceView {
    /// Whether the offer to tidy the import is showing.
    pub fn import_offered(&self) -> bool {
        self.import_offer
    }

    /// Not now: the offer goes for good.
    pub fn dismiss_import_offer(&mut self, cx: &mut Context<Self>) {
        self.import_offer = false;
        cx.notify();
    }

    /// Tidy with the agent: the agent opens on a new thread with the skill picked and the message in its
    /// box, for the user to read and send.
    pub fn take_import_offer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import_offer = false;
        self.set_agent_open(true, window, cx);
        if let Some(a) = &self.agent {
            a.panel.update(cx, |p, cx| {
                p.new_thread(cx);
                // picked straight away, not through take_task: the skills list may not be read yet
                told::pick_skill(p, IMPORT_SKILL.to_owned(), window, cx);
                p.set_message(PROMPT, window, cx);
            });
        }
        cx.notify();
    }

    /// The slim banner under the title bar, in the Agent button's calm colours.
    pub(super) fn import_banner(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.import_offer {
            return None;
        }
        let calm = theme.toolbar(ToolbarSlot::Agent);
        Some(
            div()
                .id("import-offer")
                .flex_none()
                .min_h(px(40.))
                .px(px(14.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .bg(calm.active)
                .border_b_1()
                .border_color(theme.border)
                .child(icon(SpectrumIcon::Agent, 15., calm.fg))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child("Imported. Tidy it with the agent?"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme.text_secondary)
                                .child(
                                    "It gets the project compiling and clears out what the \
                                     import left behind. You review every change.",
                                ),
                        ),
                )
                .child(
                    PillButton::secondary("import-offer-later", "Not now")
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_import_offer(cx))),
                )
                .child(
                    PillButton::primary("import-offer-tidy", "Tidy with the agent").on_click(
                        cx.listener(|this, _, window, cx| this.take_import_offer(window, cx)),
                    ),
                )
                .into_any_element(),
        )
    }
}
