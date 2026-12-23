//! The small pieces both tools are built from, in the plan's Blueprint 13 style: tag chips, tick
//! boxes, labelled field boxes and section headings.

use gpui_kit::{
    App, ClickEvent, Div, ElementId, FontWeight, Hsla, IntoElement, ParentElement, SharedString,
    Stateful, Styled, Window, div, prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{SpectrumIcon, icon};

/// A tag chip (the mockup's `.tag`): a bordered 6 px pill in the mono face; `on` fills it with
/// the tool's tint.
pub(crate) fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    tint: Hsla,
    theme: &SpectrumTheme,
) -> Stateful<Div> {
    let (hover, pressed) = (theme.bg_hover, theme.bg_selected);
    div()
        .id(id)
        .flex_none()
        .h(px(22.))
        .px(px(7.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(px(6.))
        .border_1()
        .text_size(px(11.))
        .font_family(editor_font_family())
        .whitespace_nowrap()
        .cursor_pointer()
        .map(|d| {
            if on {
                d.bg(tint.opacity(0.16))
                    .border_color(gpui_kit::transparent_black())
                    .text_color(theme.words(tint, tint.opacity(0.16)))
                    .font_weight(FontWeight::BOLD)
            } else {
                d.bg(theme.bg_panel)
                    .border_color(theme.border)
                    .text_color(theme.text)
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            }
        })
        .child(label.into())
}

/// A tick box with its label; never colour alone: the box shows a tick.
pub(crate) fn tick(
    id: impl Into<ElementId>,
    label: impl IntoElement,
    on: bool,
    theme: &SpectrumTheme,
    f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(11.))
        .text_color(theme.text_secondary)
        .cursor_pointer()
        .child(
            div()
                .flex_none()
                .size(px(12.))
                .rounded(px(3.))
                .border_1()
                .border_color(if on {
                    theme.accent_muted
                } else {
                    theme.border_strong
                })
                .bg(if on {
                    theme.accent_muted
                } else {
                    theme.bg_panel
                })
                .flex()
                .items_center()
                .justify_center()
                .when(on, |d| {
                    d.child(icon(SpectrumIcon::Check, 10., theme.accent_muted_label))
                }),
        )
        .min_w_0()
        .child(div().min_w_0().flex_shrink(1.).child(label))
        .on_click(f)
}

/// A labelled box around a field or a group of controls (the mockup's subtle 7 px cards).
pub(crate) fn field(theme: &SpectrumTheme, label: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .min_w_0()
        .px(px(8.))
        .py(px(5.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_subtle)
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme.text_tertiary)
                .child(label),
        )
}

/// An upper-case section heading (SIZE & CROP, PLACEMENT).
pub(crate) fn heading(theme: &SpectrumTheme, text: &'static str) -> Div {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_tertiary)
        .child(text)
}

/// Code as the mockup sets it inline: mono, in a faint box.
pub(crate) fn code(theme: &SpectrumTheme, text: impl Into<SharedString>) -> Div {
    div()
        .px(px(4.))
        .rounded(px(4.))
        .bg(theme.bg_code)
        .border_1()
        .border_color(theme.bg_code_border)
        .font_family(editor_font_family())
        .text_size(px(11.))
        .child(text.into())
}

/// A whole sentence whose `{code}` shows `text` as [`code`]: the words around it stay one template.
pub(crate) fn with_code(
    theme: &SpectrumTheme,
    sentence: &str,
    text: &str,
) -> Vec<gpui_kit::AnyElement> {
    let (before, after) = sentence.split_once("{code}").unwrap_or((sentence, ""));
    [before.trim(), after.trim()]
        .into_iter()
        .enumerate()
        .flat_map(|(i, words)| {
            let words =
                (!words.is_empty()).then(|| div().child(words.to_owned()).into_any_element());
            let shown = (i == 0 && sentence.contains("{code}"))
                .then(|| code(theme, text.to_owned()).into_any_element());
            words.into_iter().chain(shown)
        })
        .collect()
}

/// A one-line note: an error in red with its icon, anything else quiet.
pub(crate) fn note(theme: &SpectrumTheme, text: &str, error: bool) -> Div {
    div()
        .flex()
        .gap(px(5.))
        .items_start()
        .text_size(px(11.))
        .text_color(if error {
            theme.red_text()
        } else {
            theme.text_tertiary
        })
        .when(error, |d| d.child(icon(SpectrumIcon::Logs, 12., theme.red)))
        .child(div().min_w_0().child(text.to_owned()))
}
