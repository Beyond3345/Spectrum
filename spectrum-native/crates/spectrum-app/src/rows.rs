//! The keys of a panel's list: Up, Down, Home and End move the focus from row to row, and Enter or Space presses
//! the row it is on, as they press any button. The list is one stop for Tab, at the row last used. Rows are
//! known by their place, so when one goes (fixed, dropped) the focus is on the next.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::{App, Div, FocusHandle, KeyDownEvent, ScrollHandle, Stateful, Window, prelude::*};
use spectrum_theme::SpectrumTheme;

#[derive(Default)]
pub(crate) struct RowKeys {
    rows: RefCell<Vec<FocusHandle>>,
    /// How many rows this frame drew.
    drawn: Cell<usize>,
    /// The row the focus is or was on.
    current: Cell<usize>,
    reveal: Rc<Cell<bool>>,
    /// The list's scroll, for the caller's scrolling element.
    pub scroll: ScrollHandle,
}

impl RowKeys {
    /// The row the focus is on.
    pub fn at(&self, window: &Window) -> Option<usize> {
        self.rows.borrow().iter().position(|r| r.is_focused(window))
    }

    /// Before the frame's rows are drawn.
    pub fn begin(&self, window: &Window) {
        if let Some(ix) = self.at(window) {
            self.current.set(ix);
        }
        self.drawn.set(0);
    }

    /// The list's next row, top to bottom.
    pub fn row(&self, row: Stateful<Div>, theme: &SpectrumTheme, cx: &App) -> Stateful<Div> {
        let ix = self.drawn.get();
        self.drawn.set(ix + 1);
        let mut rows = self.rows.borrow_mut();
        if rows.len() <= ix {
            rows.push(cx.focus_handle());
        }
        let here = self.current.get() == ix;
        let handle = rows[ix].clone().tab_index(0).tab_stop(here);
        let (ring, on) = (theme.accent, theme.bg_selected);
        row.track_focus(&handle)
            .focus_visible(move |s| s.border_color(ring).bg(on))
            .when(here, |d| {
                d.on_prepaint(crate::foot::reveal(&self.scroll, &self.reveal))
            })
    }

    /// After them: a focus left on a row that is gone moves to the last one, or to the `panel`.
    pub fn end(&self, panel: &FocusHandle, window: &mut Window, cx: &mut App) {
        let last = self.drawn.get().checked_sub(1);
        if self.current.get() > last.unwrap_or(0) {
            self.current.set(last.unwrap_or(0));
            window.defer(cx, |window, _| window.refresh());
        }
        if self.at(window).is_some_and(|ix| Some(ix) > last) {
            let next = last.map_or_else(|| panel.clone(), |ix| self.rows.borrow()[ix].clone());
            window.defer(cx, move |window, cx| next.focus(window, cx));
        }
    }

    /// A key pressed in the panel; whether it moved the focus. A field in the panel keeps its own keys.
    pub fn on_key(
        &self,
        event: &KeyDownEvent,
        panel: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let at = self.at(window);
        let Some(last) = self.drawn.get().checked_sub(1) else {
            return false;
        };
        if event.keystroke.modifiers.modified() || (at.is_none() && !panel.is_focused(window)) {
            return false;
        }
        let next = match event.keystroke.key.as_str() {
            "down" => at.map_or(self.current.get(), |ix| ix + 1).min(last),
            "up" => at.map_or(last, |ix| ix.saturating_sub(1)),
            "home" => 0,
            "end" => last,
            _ => return false,
        };
        cx.stop_propagation();
        self.current.set(next);
        self.reveal.set(true);
        let row = self.rows.borrow()[next].clone();
        row.focus(window, cx);
        window.refresh();
        true
    }
}

/// Presses and lets go of Enter: a focused row is pressed when the key comes up.
#[cfg(test)]
pub(crate) fn press_enter(cx: &mut gpui_kit::VisualTestContext) {
    cx.simulate_keystrokes("enter");
    let keystroke = gpui_kit::Keystroke::parse("enter").unwrap_or_default();
    cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    cx.run_until_parked();
}
