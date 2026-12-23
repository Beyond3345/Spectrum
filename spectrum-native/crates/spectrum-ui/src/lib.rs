//! Spectrum-themed facade over the GPUI component kit. Every other crate takes its widgets from
//! here, so kit defaults never leak into the UI and a kit upgrade touches one crate.

// builder methods (`.active(true)`) only ever sit in chains; must_use on each adds nothing
#![allow(clippy::return_self_not_must_use)]

mod buttons;
mod controls;
pub mod fuzzy;
mod icons;
mod locale;
mod notice;
mod palette;
mod rows;
mod sheet;

pub use buttons::{CopyButton, IconButton, SplitButton, TICK, prism_bar};
pub use controls::{
    FileRow, PANEL_CORNER, PalettePill, Segmented, card, corners, key_tag, pane_bar, panel,
    sidebar_tab_name, sidebar_tabs,
};
pub use locale::{locale, set_locale, tr, tr_fill};
pub use notice::{
    LastNotice, Tone, ask, confirm, notice_message, question, show_action, show_notice, show_undo,
};
pub use palette::{PaletteEvent, PaletteItem, PaletteText, PaletteView};
pub use rows::{
    choice_menu, field_box, fit_hint, pick_menu, setting_heading, setting_row, status_chip, toggle,
};
/// The UI's languages and their tables (one module per area): `tr(cx, i18n::ui::Key::Cancel)`.
pub use spectrum_i18n as i18n;
pub use spectrum_i18n::{Locale, Message};

/// The kit's Lucide icons: the fallback where none of the 92 line icons fits.
pub use gpui_kit::assets::IconName;
pub use icons::{Assets, Icon, SpectrumIcon, folder_symbol, icon};
pub use sheet::{
    IconLabel, KeyButton, PillButton, dot, icon_menu_button, menu_button, more_dots, pastel,
    popover_button, sheet, sheet_actions, spectrum_mark, tip,
};

/// Text fields: a kit input with Spectrum's theme applied through spectrum-theme.
pub mod input {
    pub use gpui_kit::component::Sizable;
    pub use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
}

/// A colour of any kind: the kit's palette, sliders and hex box behind a swatch.
pub mod color_picker {
    pub use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
}

/// Popup menus: the kit's menu types and triggers, and Spectrum's keyboard-operated `MenuButton`.
pub mod menu;

/// The icon-size slider.
pub mod slider {
    pub use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
}

/// Resizable pane groups (the workspace's sidebar | editor | PDF split).
pub mod resizable {
    pub use gpui_kit::base::ResizablePanelEvent;
    use gpui_kit::base::{ResizablePanelGroup, ResizeHandleState};
    pub use gpui_kit::component::{ResizableState, resizable_panel};
    use gpui_kit::{ElementId, IntoElement, ParentElement, Styled, div, px};
    use spectrum_theme::SpectrumTheme;
    use std::rc::Rc;

    /// Side-by-side panes for Spectrum's floating panels: the gap between panels is the divider,
    /// so nothing is drawn at rest (the kit draws a hairline); hovering or dragging shows a pill.
    pub fn h_resizable(id: impl Into<ElementId>) -> ResizablePanelGroup {
        gpui_kit::base::h_resizable(id).with_handle_appearance(Rc::new(|handle, _, cx| {
            let theme = cx.global::<SpectrumTheme>();
            let (length, colour) = match handle.state() {
                ResizeHandleState::Idle => return Some(div().into_any_element()),
                ResizeHandleState::Hovered => (28., theme.text_tertiary.opacity(0.6)),
                _ => (44., theme.accent),
            };
            Some(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h_full()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_none()
                            .ml(px(-1.))
                            .w(px(3.))
                            .h(px(length))
                            .rounded_full()
                            .bg(colour),
                    )
                    .into_any_element(),
            )
        }))
    }

    /// Stacked panes (e.g. editor/PDF above the Tools/Logs drawer): nothing drawn at rest;
    /// hovering or dragging the gap shows a horizontal pill.
    pub fn v_resizable(id: impl Into<ElementId>) -> ResizablePanelGroup {
        gpui_kit::base::v_resizable(id).with_handle_appearance(Rc::new(|handle, _, cx| {
            let theme = cx.global::<SpectrumTheme>();
            let (length, colour) = match handle.state() {
                ResizeHandleState::Idle => return Some(div().into_any_element()),
                ResizeHandleState::Hovered => (28., theme.text_tertiary.opacity(0.6)),
                _ => (44., theme.accent),
            };
            Some(
                div()
                    .flex_none()
                    .h(px(1.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .flex_none()
                            .mt(px(-1.))
                            .h(px(3.))
                            .w(px(length))
                            .rounded_full()
                            .bg(colour),
                    )
                    .into_any_element(),
            )
        }))
    }
}

/// The window title bar: drags the window, leaves room for the traffic lights on macOS and draws
/// the caption buttons on Windows.
pub use gpui_kit::component::TitleBar;

use gpui_kit::{Action, Hsla, KeyContext, Keystroke, Window, px};

pub(crate) fn alpha(colour: Hsla, a: f32) -> Hsla {
    Hsla { a, ..colour }
}

/// The key binding of `action` as the platform writes it (`⇧⌘P`, `Ctrl+Shift+P`): the first
/// binding in one of `contexts` (key contexts, most specific first), else one that applies where
/// focus is now.
pub fn shortcut_label(action: &dyn Action, contexts: &[&str], window: &Window) -> Option<String> {
    let binding = contexts
        .iter()
        .filter_map(|c| KeyContext::parse(c).ok())
        .find_map(|c| window.highest_precedence_binding_for_action_in_context(action, c))
        .or_else(|| window.highest_precedence_binding_for_action(action))?;
    let stroke = binding.keystrokes().first()?;
    Some(format_keystroke(&Keystroke {
        modifiers: *stroke.modifiers(),
        key: stroke.key().into(),
        key_char: None,
    }))
}

fn format_keystroke(key: &Keystroke) -> String {
    gpui_kit::component::kbd::Kbd::format(key)
}

/// Window options' title bar for Spectrum's own drawn bar: transparent, traffic lights centred in
/// its 36 px height (the mockup's `.mockup-titlebar`).
pub fn titlebar_options(title: &str) -> gpui_kit::TitlebarOptions {
    gpui_kit::TitlebarOptions {
        title: Some(title.to_owned().into()),
        appears_transparent: true,
        traffic_light_position: Some(gpui_kit::point(px(12.), px(11.))),
    }
}

/// Height of [`TitleBar`] as Spectrum draws it.
pub const TITLE_BAR_HEIGHT: f32 = 36.;

/// The one child to give a [`TitleBar`]: it fills the bar and lets its parts give way in a narrow
/// window (the kit's bar never shrinks below its children's widths, so loose children clip at the
/// right edge). Put the left part, the palette pill and the right part in it.
pub fn title_bar_row() -> gpui_kit::Div {
    use gpui_kit::{Styled as _, div};
    div()
        .w(px(0.))
        .flex_grow(1.)
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .justify_between()
}
