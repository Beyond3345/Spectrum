//! Small pieces the composer's parts share, in Blueprint 9's own language: the mono tag, the
//! studio chip, a banner, and the starters' card drawings.

use crate::catalogue::Starter;
use crate::studio::StudioId;
use gpui_kit::{
    AnyElement, ClickEvent, Div, FontWeight, Hsla, Image, ImageFormat, IntoElement, ParentElement,
    Rgba, SharedString, Stateful, Styled, div, prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{Icon, SpectrumIcon, icon};
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) fn alpha(colour: Hsla, a: f32) -> Hsla {
    Hsla { a, ..colour }
}

/// The plan's `.tag`: a mono label in a bordered pill of 6 px corners; `on` is the chosen one of
/// a set (Draw, a sub-tab), in the text colour and bold.
pub(crate) fn tag(theme: &SpectrumTheme, label: impl Into<SharedString>, on: bool) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .font_family(editor_font_family())
        .text_size(px(11.))
        .font_weight(if on {
            FontWeight::BOLD
        } else {
            FontWeight::SEMIBOLD
        })
        .text_color(if on { theme.text } else { theme.text_secondary })
        .child(label.into())
}

/// A tag that is a button.
pub(crate) fn tag_button(
    theme: &SpectrumTheme,
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    f: impl Fn(&ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> Stateful<Div> {
    let (hover, pressed, focus) = (theme.bg_hover, theme.bg_selected, theme.accent);
    let id = id.into();
    let name = id.to_string();
    tag(theme, label, on)
        .id(id)
        .debug_selector(|| name)
        .occlude()
        .tab_index(0)
        .role(gpui_kit::Role::Button)
        .focus_visible(move |s| s.border_color(focus))
        // a click leaves the keys with the drawing
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| {
            window.prevent_default();
        })
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .on_click(f)
}

pub(crate) fn studio_icon(studio: StudioId) -> SpectrumIcon {
    match studio {
        StudioId::Circuits => SpectrumIcon::ComposerCircuits,
        StudioId::Structures => SpectrumIcon::ComposerStructures,
        StudioId::Maths => SpectrumIcon::ComposerVectors,
        StudioId::Plots => SpectrumIcon::ComposerPlots,
        StudioId::Graphs => SpectrumIcon::ComposerFlow,
    }
}

/// The header's chip: the studio's line icon and name on a 15 % tint of its hue.
pub(crate) fn chip(
    theme: &SpectrumTheme,
    glyph: impl Into<Icon>,
    hue: Hsla,
    label: impl Into<SharedString>,
) -> Div {
    let _ = theme;
    div()
        .flex()
        // in a narrow window its name gives way, down to the icon
        .min_w(px(25.))
        .overflow_hidden()
        .items_center()
        .gap(px(4.))
        .px(px(7.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(alpha(hue, 0.15))
        .font_family(editor_font_family())
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hue)
        .child(div().flex_none().child(icon(glyph, 11., hue)))
        .child(div().min_w_0().truncate().child(label.into()))
}

/// A line under the header: what happened to the file, and what can be done about it.
pub(crate) fn banner(
    theme: &SpectrumTheme,
    warning: bool,
    text: impl Into<SharedString>,
    actions: Vec<AnyElement>,
) -> Div {
    let (colour, soft) = if warning {
        (theme.amber_text(), theme.amber_soft)
    } else {
        (theme.text_secondary, theme.bg_subtle)
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .bg(soft)
        .text_size(px(12.))
        .text_color(if warning {
            colour
        } else {
            theme.text_secondary
        })
        .child(div().flex_1().min_w(px(160.)).child(text.into()))
        .children(actions)
}

pub(crate) fn hex(colour: Hsla) -> String {
    let c = Rgba::from(colour);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0 to 255"
    )]
    let part = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", part(c.r), part(c.g), part(c.b))
}

/// The starters' card drawings (2.8's `thumbs.tsx`, 64 × 40 line drawings), as images in the
/// colour asked for, made once each.
#[derive(Default)]
pub(crate) struct Thumbs(HashMap<(String, String), Arc<Image>>);

impl Thumbs {
    pub fn get(&mut self, starter: &Starter, colour: Hsla) -> Arc<Image> {
        let colour = hex(colour);
        self.0
            .entry((starter.thumb.clone(), colour.clone()))
            .or_insert_with(|| {
                let inner = starter
                    .thumb()
                    .replace("class=\"fill\"", &format!("fill=\"{colour}\" stroke=\"none\""));
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="40" viewBox="0 0 64 40" fill="none" stroke="{colour}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{inner}</svg>"#
                );
                Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
            })
            .clone()
    }
}

/// A group's heading in a panel: small, bold, in the studio's hue.
pub(crate) fn heading(hue: Hsla, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(hue)
        .child(text.into())
}
