//! Settings' flat labelled rows (Blueprint 3): a label and a line of help on the left, one control on
//! the right, a hairline under each. The controls: a switch, a choice menu, a field box.

use crate::menu::{MenuButton, MenuEntry, MenuItem};
use crate::{SpectrumIcon, icon};
use gpui_kit::base::input::{InputBaseState, InputModeKind};
use gpui_kit::{
    AnyElement, App, Bounds, Div, ElementId, Entity, FontWeight, IntoElement, ParentElement,
    Pixels, SharedString, Styled, TruncateFrom, Window, div, prelude::*, px, rems,
};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme};
use std::rc::Rc;

/// One setting: `label` (bold) over `help`, then `control` at the right. `found` tints the row, for a
/// search that matched it.
pub fn setting_row(
    theme: &SpectrumTheme,
    label: impl Into<SharedString>,
    help: impl Into<SharedString>,
    found: bool,
    control: impl IntoElement,
) -> Div {
    let help: SharedString = help.into();
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .py(px(9.))
        .px(px(8.))
        .rounded(px(RADIUS_CONTROL))
        .border_b_1()
        .border_color(theme.border)
        .when(found, |d| d.bg(theme.accent_soft))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(label.into()),
                )
                .when(!help.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child(help),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(control),
        )
}

/// A heading between groups of rows in one pane.
pub fn setting_heading(theme: &SpectrumTheme, text: impl Into<SharedString>) -> Div {
    div()
        .pt(px(14.))
        .pb(px(4.))
        .px(px(8.))
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_tertiary)
        .child(text.into())
}

/// As the `on_prepaint` of the box around a text field: its placeholder `hint` ends in an ellipsis where the field
/// is too narrow for it (the kit stops it mid-letter). Give the field `hint` as its `aria_label` too.
pub fn fit_hint<M: InputModeKind>(
    state: &Entity<InputBaseState<M>>,
    hint: impl Into<SharedString>,
) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    let (state, hint) = (state.downgrade(), hint.into());
    move |_, window, cx| {
        let (state, hint, font) = (state.clone(), hint.clone(), window.text_style().font());
        // once drawn, so the field knows its width
        window.defer(cx, move |window, cx| {
            let _ = state.update(cx, |state, cx| {
                let width = state.input_bounds().size.width - px(2.);
                if width <= px(0.) {
                    return;
                }
                // the kit's text size in a field of its middle size
                let size = rems(0.875).to_pixels(window.rem_size());
                let (shown, _) = window.text_system().line_wrapper(font, size).truncate_line(
                    hint,
                    width,
                    "…",
                    &[],
                    TruncateFrom::End,
                );
                if *state.presentation().placeholder() != shown {
                    state.set_placeholder(shown, window, cx);
                }
            });
        });
    }
}

/// An on/off switch in the accent colour.
pub fn toggle(
    id: impl Into<ElementId>,
    on: bool,
    label: impl Into<SharedString>,
    f: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    gpui_kit::component::switch::Switch::new(id)
        .checked(on)
        .accessibility_label(label)
        .on_click(f)
}

type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A choice: the current label with a chevron, opening a menu of `options` (the chosen one ticked).
pub fn choice_menu(
    id: impl Into<ElementId>,
    _theme: &SpectrumTheme,
    options: Vec<SharedString>,
    selected: Option<usize>,
    f: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ChoiceMenu {
        id: id.into(),
        options,
        selected,
        pick: Rc::new(f),
    }
}

/// [`choice_menu`], made when drawn: "Choose…" with nothing chosen is in the UI's language.
#[derive(IntoElement)]
struct ChoiceMenu {
    id: ElementId,
    options: Vec<SharedString>,
    selected: Option<usize>,
    pick: Pick,
}

impl RenderOnce for ChoiceMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self
            .selected
            .and_then(|ix| self.options.get(ix).cloned())
            .unwrap_or_else(|| crate::tr(cx, spectrum_i18n::ui::Key::Choose).into());
        let pick = self.pick;
        pick_menu(
            self.id,
            cx.global::<SpectrumTheme>(),
            label,
            self.options,
            self.selected,
            move |ix, window, cx| pick(ix, window, cx),
        )
    }
}

/// A menu of `options` behind a button reading `label` (Add a language…), the `selected` one ticked.
pub fn pick_menu(
    id: impl Into<ElementId>,
    theme: &SpectrumTheme,
    label: impl Into<SharedString>,
    options: Vec<SharedString>,
    selected: Option<usize>,
    f: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (id, current): (ElementId, SharedString) = (id.into(), label.into());
    let chevron = format!("chevron-{id}");
    let pick: Pick = Rc::new(f);
    let entries = options.into_iter().enumerate().map(|(ix, label)| {
        let pick = pick.clone();
        MenuEntry::Item(
            MenuItem::new(label)
                .checked(selected == Some(ix))
                .on_click(move |window, cx| pick(ix, window, cx)),
        )
    });
    MenuButton::new(
        id,
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(theme.text)
            // with little room the words are cut, never the chevron that says it is a menu
            .child(div().min_w_0().truncate().child(current))
            .child(div().flex_none().debug_selector(|| chevron).child(icon(
                SpectrumIcon::ChevronDown,
                11.,
                theme.text_tertiary,
            ))),
    )
    .max_height(360.)
    .items(entries)
}

/// The bordered box a field or a fixed value sits in, `width` wide.
pub fn field_box(theme: &SpectrumTheme, width: f32) -> Div {
    div()
        .w(px(width))
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.bg_panel)
        .text_size(px(12.))
}

/// A small status chip: `ok` green, otherwise amber, with its words (never colour alone).
pub fn status_chip(theme: &SpectrumTheme, ok: bool, text: impl Into<SharedString>) -> AnyElement {
    let (fg, bg) = if ok {
        (theme.green_text(), theme.green_soft)
    } else {
        (theme.amber_text(), theme.amber_soft)
    };
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .whitespace_nowrap()
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
        .into_any_element()
}
