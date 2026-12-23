//! How the panels' lists scroll: a thread follows its foot while an answer is written, until the user scrolls
//! up to read, and a review keeps the change its keys are on in view.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Pixels, ScrollHandle, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, prelude::*, px,
};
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

/// For the row a list's keys are on, as its `on_prepaint`: once `wanted` is set, the list scrolls just enough to
/// show it.
pub(crate) fn reveal(
    scroll: &ScrollHandle,
    wanted: &Rc<Cell<bool>>,
) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    let (scroll, wanted) = (scroll.clone(), wanted.clone());
    move |row, window, cx| {
        if !wanted.take() {
            return;
        }
        let list = scroll.bounds();
        let by = if row.top() < list.top() || row.size.height > list.size.height {
            list.top() - row.top()
        } else if row.bottom() > list.bottom() {
            list.bottom() - row.bottom()
        } else {
            return;
        };
        let mut offset = scroll.offset();
        offset.y += by;
        scroll.set_offset(offset);
        window.defer(cx, |window, _| window.refresh());
    }
}

/// Over the foot of a list that is cut there: while there is more below, its last row fades out, so it reads as
/// scrolling and not as cut.
pub(crate) fn fade(scroll: &ScrollHandle, theme: &SpectrumTheme) -> impl IntoElement + use<> {
    let (scroll, panel) = (scroll.clone(), theme.bg_panel);
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            // asked when painting, once this frame's list has its size
            if -scroll.offset().y + px(1.) < scroll.max_offset().y {
                window.paint_quad(fill(
                    bounds,
                    linear_gradient(
                        180.,
                        linear_color_stop(panel.opacity(0.), 0.),
                        linear_color_stop(panel, 1.),
                    ),
                ));
            }
        },
    )
    .absolute()
    .bottom_0()
    .left_0()
    .right_0()
    .h(px(28.))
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
