//! The plan's `.tag` (600 11 px mono, 3×7 padding, 6 px radius, a hairline border): the pills of Blueprints 6
//! and 6B — tabs, source pills, badges, `+ Cite`, the standards — in its three looks.

use gpui_kit::{
    ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement as _, Styled, div, px,
};
use spectrum_theme::{Calm, SpectrumTheme, ToolbarSlot, editor_font_family};

#[derive(Clone, Copy)]
pub(crate) enum Look {
    /// Panel background, hairline border, secondary text.
    Plain,
    /// Plain, its words in a colour (a source pill).
    Text(Hsla),
    /// A 15% tint and the colour, no border (active tab, badge, `+ Cite`).
    Tint(Calm),
    /// The subtle background with the text colour, bold (`+ Sources ▾`).
    Subtle,
}

pub(crate) fn tag(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    look: Look,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let base = div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(7.))
        .py(px(3.))
        .rounded(px(6.))
        .border_1()
        .font_family(editor_font_family())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(11.));
    let (hover, pressed) = (theme.bg_hover, theme.bg_selected);
    let styled = match look {
        Look::Plain => base
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .text_color(theme.text_secondary),
        Look::Text(colour) => base
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .text_color(colour),
        Look::Tint(calm) => base
            .border_color(gpui_kit::transparent_black())
            .bg(calm.active)
            .text_color(calm.text),
        Look::Subtle => base
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .text_color(theme.text),
    };
    styled
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(label.into())
}

/// The plan's pastel for a badge or pill colour named by its toolbar slot (blue Grammar, teal Jyutping, red
/// Insert, apricot Figure, green Diagram, ochre Table …).
pub(crate) fn hue(theme: &SpectrumTheme, slot: ToolbarSlot) -> Calm {
    theme.toolbar(slot)
}

/// A badge that isn't a button.
pub(crate) fn badge(label: impl Into<SharedString>, calm: Calm) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(calm.active)
        .font_family(editor_font_family())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(10.))
        .text_color(calm.text)
        .child(label.into())
}
