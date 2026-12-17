//! Sheets over a screen (a dimmed backdrop and a centred 16 px panel, as the palette draws itself), pill
//! buttons, the header's Spectrum mark, and the pastel a user's choice (a folder or tag colour) is drawn in.

use crate::buttons::ClickHandler;
use crate::{Icon, SpectrumIcon, icon};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla,
    IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Stateful, Styled, Window,
    div, prelude::*, px, rgb, white,
};
use spectrum_theme::{RADIUS_CONTROL, RADIUS_PANEL, SpectrumTheme, ToolbarSlot};
use std::rc::Rc;
use std::time::Duration;

/// A toolbar pastel at full hue in both colour styles: for what the user picked (a folder's or a tag's
/// colour), which Simple style mustn't take away.
pub fn pastel(theme: &SpectrumTheme, slot: ToolbarSlot) -> Hsla {
    let (light, dark) = slot.colours();
    rgb(if theme.is_dark() { dark } else { light }).into()
}

/// The header's Spectrum mark (Option C): a line squircle with a folded page, and four pastel bars in
/// Spectrum style (mono in Simple). 19 px in title bars.
pub fn spectrum_mark(theme: &SpectrumTheme, size: f32) -> Div {
    let k = size / 24.;
    let simple = theme.toolbar(ToolbarSlot::Insert).fg == theme.text_secondary;
    let bars = [
        (ToolbarSlot::Insert, 10., 4.8),
        (ToolbarSlot::Figure, 12., 4.0),
        (ToolbarSlot::Diagram, 14., 4.9),
        (ToolbarSlot::Grammar, 16., 2.7),
    ];
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .map(|d| {
            if simple {
                d.child(icon(SpectrumIcon::SpectrumMark, size, theme.text))
            } else {
                // the squircle and page alone (assets/icons/mark/frame.svg), the bars drawn in their pastels
                d.child(
                    gpui_kit::svg()
                        .path("icons/mark/frame.svg")
                        .size(px(size))
                        .text_color(theme.text),
                )
            }
        })
        .when(!simple, |d| {
            d.children(bars.into_iter().map(|(slot, y, w)| {
                div()
                    .absolute()
                    .left(px(8.7 * k))
                    .top(px((y - 0.55) * k))
                    .w(px((w + 1.6) * k))
                    .h(px(1.1 * k))
                    .rounded_full()
                    .bg(pastel(theme, slot))
            }))
        })
}

/// A sheet: the backdrop (a click on it calls `on_dismiss`) and the panel with its title row. Put the
/// body and the actions in with `.child`. The panel is at most 640 px tall and never taller than the window
/// leaves it: a body that should scroll rather than push its actions off the window is `flex_1().min_h_0()`
/// with `overflow_y_scroll`. It comes in once, the screen behind stepping back as the panel settles.
pub fn sheet(
    id: impl Into<ElementId>,
    theme: &SpectrumTheme,
    width: f32,
    title: impl Into<SharedString>,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
    body: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .occlude()
        .absolute()
        .inset_0()
        .flex()
        .justify_center()
        .items_start()
        .pt(px(64.))
        .pb(px(16.))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_dismiss(window, cx);
        })
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(gpui_kit::black().opacity(if theme.is_dark() { 0.3 } else { 0.12 }))
                .with_animation("sheet-backdrop", entrance(), Styled::opacity),
        )
        .child(
            // the window's height bounds the wrapper, the wrapper shrinks the panel
            div()
                .max_h_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("sheet-panel")
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .w(px(width))
                        .max_h(px(640.))
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .bg(theme.bg_panel)
                        .text_color(theme.text)
                        .border_1()
                        .border_color(theme.border_strong)
                        .rounded(px(RADIUS_PANEL))
                        .shadow_lg()
                        .overflow_hidden()
                        .child(
                            div()
                                .flex_none()
                                .px(px(20.))
                                .pt(px(16.))
                                .pb(px(10.))
                                .text_size(px(15.))
                                .font_weight(FontWeight::BOLD)
                                .child(title.into()),
                        )
                        .child(body),
                )
                .with_animation("sheet-entrance", entrance(), |d, at| {
                    d.relative().top(px(8. * (1. - at))).opacity(at)
                }),
        )
}

/// A sheet's way in: quick to start and slow to settle.
fn entrance() -> Animation {
    Animation::new(Duration::from_millis(160)).with_easing(gpui_kit::ease_out_quint())
}

/// A sheet's footer: its buttons, right-aligned.
pub fn sheet_actions(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex_none()
        .px(px(20.))
        .py(px(14.))
        .flex()
        .justify_end()
        .gap(px(8.))
        .children(buttons)
}

/// A pill button: `primary` is the solid Calm Slate of Compile and + New, `secondary` a quiet outline,
/// `danger` red text for what can't be undone.
#[derive(IntoElement)]
pub struct PillButton {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    glyph: Option<AnyElement>,
    kind: Kind,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Primary,
    Secondary,
    Danger,
}

impl PillButton {
    fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: Kind) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            glyph: None,
            kind,
            disabled: false,
            on_click: None,
        }
    }

    pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, Kind::Primary)
    }

    pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, Kind::Secondary)
    }

    pub fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, Kind::Danger)
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A glyph drawn already (a [`crate::CopyButton`]'s), in the icon's place.
    pub fn glyph(mut self, glyph: AnyElement) -> Self {
        self.glyph = Some(glyph);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for PillButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        let (bg, fg, border) = match self.kind {
            Kind::Primary => (theme.accent_muted, white(), theme.accent_muted),
            Kind::Secondary => (theme.bg_panel, theme.text, theme.border_strong),
            Kind::Danger => (theme.bg_panel, theme.red, theme.border_strong),
        };
        let (hover, pressed) = if self.kind == Kind::Primary {
            (bg.opacity(0.9), bg.opacity(0.75))
        } else {
            (theme.bg_subtle, theme.bg_selected)
        };
        div()
            .id(self.id)
            .occlude()
            .flex_none()
            .h(px(28.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(RADIUS_CONTROL))
            .whitespace_nowrap()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_color(fg)
            .text_size(px(13.))
            .font_weight(if self.kind == Kind::Primary {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .when(self.disabled, |d| d.opacity(0.45))
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            })
            .when_some(self.icon, |d, glyph| d.child(icon(glyph, 14., fg)))
            .children(self.glyph)
            .child(self.label)
            .when_some(self.on_click.filter(|_| !self.disabled), |d, f| {
                d.on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}

/// Three dots, the "More" glyph on a card (no line icon draws it).
pub fn more_dots(colour: Hsla) -> Div {
    div()
        .flex()
        .gap(px(2.5))
        .children((0..3).map(move |_| div().size(px(3.5)).rounded_full().bg(colour)))
}

/// A hover label for `.tooltip(tip(…))` on any interactive element.
pub fn tip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    let text = text.into();
    move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
}

/// Names an icon-only control (AX2): a button for screen readers, called `label`.
/// `icon_label` also shows `label` as the hover tooltip; `aria_button` is for one that already has a
/// tooltip of its own (GPUI takes one tooltip per element).
pub trait IconLabel: StatefulInteractiveElement + Sized {
    fn icon_label(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.aria_button(label.clone()).tooltip(tip(label))
    }

    fn aria_button(self, label: impl Into<SharedString>) -> Self {
        self.role(gpui_kit::Role::Button).aria_label(label)
    }
}

impl<E: StatefulInteractiveElement> IconLabel for E {}

/// A tag's or status's dot: the one place dots belong.
pub fn dot(colour: Hsla, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(colour)
}

/// A quiet button that opens a menu below it, its right edges aligned (a card's More, + New, Sort).
pub fn menu_button(
    id: impl Into<ElementId>,
    trigger: impl IntoElement,
    f: impl Fn(
        gpui_kit::component::menu::PopupMenu,
        &mut Window,
        &mut gpui_kit::Context<gpui_kit::component::menu::PopupMenu>,
    ) -> gpui_kit::component::menu::PopupMenu
    + 'static,
) -> impl IntoElement {
    menu(id, None, trigger, f)
}

/// A menu button whose trigger is a glyph alone (a row of dots): `label` is the name a screen reader
/// announces, which the glyph cannot give it.
pub fn icon_menu_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    trigger: impl IntoElement,
    f: impl Fn(
        gpui_kit::component::menu::PopupMenu,
        &mut Window,
        &mut gpui_kit::Context<gpui_kit::component::menu::PopupMenu>,
    ) -> gpui_kit::component::menu::PopupMenu
    + 'static,
) -> impl IntoElement {
    menu(id, Some(label.into()), trigger, f)
}

fn menu(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    trigger: impl IntoElement,
    f: impl Fn(
        gpui_kit::component::menu::PopupMenu,
        &mut Window,
        &mut gpui_kit::Context<gpui_kit::component::menu::PopupMenu>,
    ) -> gpui_kit::component::menu::PopupMenu
    + 'static,
) -> impl IntoElement {
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::menu::DropdownMenu as _;
    let button = Button::new(id).ghost().compact().child(trigger);
    let button = match label {
        Some(label) => button.accessibility_label(label),
        None => button,
    };
    button.dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, f)
}

/// A quiet button that opens a small card of any content below it, right-aligned (History's search and
/// list). The caller keeps it open or shut: `open` with `on_open_change` (a click outside or Escape shuts
/// it); `focus` is given focus as it opens (its search field).
pub fn popover_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    trigger: impl IntoElement,
    open: bool,
    focus: Option<&gpui_kit::FocusHandle>,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> impl IntoElement {
    use gpui_kit::base::Popover;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    let id = id.into();
    let button = Button::new(id.clone())
        .ghost()
        .compact()
        .child(trigger)
        .accessibility_label(label.into());
    let popover = Popover::new(id)
        .anchor(gpui_kit::Anchor::TopRight)
        .offset(px(4.))
        .trigger(button)
        .open(open)
        .on_open_change(on_open_change)
        // the menus' surface: the kit's popover draws none around content of its own
        .content(move |_, window, cx| {
            use gpui_kit::component::ThemeStyled as _;
            div().popover_style(cx).p(px(8.)).child(content(window, cx))
        });
    match focus {
        Some(handle) => popover.track_focus(handle),
        None => popover,
    }
}
