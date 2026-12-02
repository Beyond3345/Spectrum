//! Convert to Typst / LaTeX project… from the project switcher's menu (2.8's editor project menu): saves the open
//! files, then the convert sheet over the workspace; Open new project switches to what it made.

use gpui_kit::{AnyElement, App, AppContext, Context, Entity, Subscription, Window};

use super::compile::{latex_engine, slashed};
use super::{WorkspaceEvent, WorkspaceView};
use crate::convert::{ConvertAsk, ConvertEvent, ConvertView, target_for, target_label};
use crate::switcher::SwitchTo;

impl WorkspaceView {
    /// The switcher menu's convert item: its label, when the main file is LaTeX or Typst and this isn't a
    /// template's working copy.
    pub(super) fn convert_offer(&self, cx: &App) -> Option<&'static str> {
        if self.template_draft.is_some() {
            return None;
        }
        let main = slashed(self.main_file.as_ref()?);
        target_for(&main).map(|(to, _)| spectrum_ui::tr(cx, target_label(to)))
    }

    pub fn begin_convert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(main) = self.main_file.as_ref().map(|m| slashed(m)) else {
            return;
        };
        let Some((to, _)) = target_for(&main) else {
            return;
        };
        let ask = ConvertAsk {
            root: self.root.clone(),
            doc: main,
            to,
            engine: latex_engine(self.engine()),
            typst_version: self.settings.compile_defaults.typst_version.clone(),
        };
        let saved = self.save_all(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let view = cx.new(|cx| ConvertView::new(ask, cx));
                let sub = cx.subscribe_in(&view, window, |this, _, event: &ConvertEvent, _, cx| {
                    this.convert = None;
                    if let ConvertEvent::Open(root) = event {
                        super::offer_import_tidy(root, cx);
                        cx.emit(WorkspaceEvent::Switch(SwitchTo::Project(root.clone())));
                    }
                    cx.notify();
                });
                this.convert = Some((view, sub));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn convert_view(&self) -> Option<&Entity<ConvertView>> {
        self.convert.as_ref().map(|(v, _)| v)
    }

    pub(super) fn convert_sheet(&self) -> Option<AnyElement> {
        use gpui_kit::IntoElement as _;
        self.convert
            .as_ref()
            .map(|(v, _): &(Entity<ConvertView>, Subscription)| v.clone().into_any_element())
    }
}
