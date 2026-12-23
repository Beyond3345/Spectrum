//! How the panels' lists scroll: a thread follows its foot while an answer is written, until the user scrolls
//! up to read, and a review keeps the change its keys are on in view.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{AnyElement, App, Bounds, Pixels, ScrollHandle, Window, div, prelude::*, px};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{SpectrumIcon, icon};

/// Whether the thread is at its foot, or within a line or two of it.
fn at_foot(scroll: &ScrollHandle) -> bool {
    -scroll.offset().y + px(32.) >= scroll.max_offset().y
}

/// Something was added at the foot: it is scrolled to, unless the user has scrolled away from it.
pub(crate) fn follow(scroll: &ScrollHandle) {
    if at_foot(scroll) {
        scroll.scroll_to_bottom();
    }
}

/// The button over the thread's foot that goes back to it, while the user has scrolled away.
pub(crate) fn latest(
    scroll: &ScrollHandle,
    label: &'static str,
    theme: &SpectrumTheme,
) -> Option<AnyElement> {
    if at_foot(scroll) {
        return None;
    }
    let (scroll, hover) = (scroll.clone(), theme.bg_hover);
    Some(
        div()
            .absolute()
            .bottom(px(8.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("thread-latest")
                    .debug_selector(|| "thread-latest".into())
                    .occlude()
                    .h(px(28.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_panel)
                    .shadow_md()
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(icon(SpectrumIcon::ChevronDown, 11., theme.text_secondary))
                    .child(label)
                    .on_click(move |_, window, _| {
                        scroll.scroll_to_bottom();
                        window.refresh();
                    }),
            )
            .into_any_element(),
    )
}
