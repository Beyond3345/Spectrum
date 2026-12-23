//! The pastel toolbar button, the Calm Slate Compile split button (plan Section 3B, Snippet B) and
//! the prism bar for brand moments.

use crate::{Icon, IconLabel, IconName, KeyButton as _, SpectrumIcon, alpha, icon};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, ClipboardItem, ElementId,
    FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Task, Window,
    div, ease_out_quint, linear_color_stop, linear_gradient, prelude::*, px, transparent_black,
};
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use std::rc::Rc;
use std::time::Duration;

pub(crate) type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A square icon button. Its `tooltip` is also its name for screen readers, so give it one. `pastel` draws a toolbar slot's calm pastel icon with nothing behind it,
/// a faint tint on hover and the plan's 12% tint (with a soft ring) when on; `plain` is neutral
/// chrome.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: Icon,
    fg: Hsla,
    rest: Hsla,
    hover: Hsla,
    active_bg: Hsla,
    active: bool,
    size: f32,
    compact: bool,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    pub fn pastel(
        id: impl Into<ElementId>,
        icon: impl Into<Icon>,
        slot: ToolbarSlot,
        theme: &SpectrumTheme,
    ) -> Self {
        let calm = theme.toolbar(slot);
        Self::build(
            id.into(),
            icon.into(),
            calm.fg,
            transparent_black(),
            calm.hover,
            calm.active,
        )
    }

    pub fn plain(id: impl Into<ElementId>, icon: impl Into<Icon>, theme: &SpectrumTheme) -> Self {
        Self::build(
            id.into(),
            icon.into(),
            theme.text_secondary,
            transparent_black(),
            theme.bg_hover,
            theme.bg_selected,
        )
        .size(24.)
    }

    fn build(
        id: ElementId,
        icon: Icon,
        fg: Hsla,
        rest: Hsla,
        hover: Hsla,
        active_bg: Hsla,
    ) -> Self {
        Self {
            id,
            icon,
            fg,
            rest,
            hover,
            active_bg,
            active: false,
            size: 28.,
            compact: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Side length in pixels (28 for the toolbar, 24 for small chrome).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// For a dense row: a 10 px icon in 18 px of room that still takes clicks 24 px across.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self.size(24.)
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        let (hover, pressed) = (self.hover, alpha(self.fg, 0.2));
        let glyph = if self.compact {
            10.
        } else {
            (self.size * 0.57).round()
        };
        div()
            .debug_selector({
                let id = self.id.to_string();
                move || id
            })
            .id(self.id)
            .occlude()
            .size(px(self.size))
            .when(self.compact, |d| d.m(px(-3.)))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px((self.size / 3.5).round()))
            .border_1()
            .border_color(if self.active {
                alpha(self.fg, 0.35)
            } else {
                transparent_black()
            })
            .bg(if self.active {
                self.active_bg
            } else {
                self.rest
            })
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .cursor_pointer()
            .child(icon(self.icon, glyph, self.fg))
            .when_some(self.tooltip, IconLabel::icon_label)
            .when_some(self.on_click, |d, f| {
                d.key_button(theme).on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}

/// A pill of the six-hue prism (the logo's `--logo-spectrum`) for brand moments; the caller sizes
/// it. GPUI gradients take two stops, so the fill is five segments with rounded ends.
pub fn prism_bar(theme: &SpectrumTheme) -> gpui_kit::Div {
    let p = theme.prism();
    let last = p.len() - 2;
    div()
        .relative()
        .flex_none()
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .children((0..=last).map(|i| {
                    div()
                        .flex_1()
                        .h_full()
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(p[i], 0.),
                            linear_color_stop(p[i + 1], 1.),
                        ))
                        .when(i == 0, Styled::rounded_l_full)
                        .when(i == last, Styled::rounded_r_full)
                })),
        )
}

/// The Compile split button: a solid Calm Slate pill (`theme.accent_muted`) with a semibold
/// label, a run part and a menu chevron. While compiling, a turning ring replaces the play icon; a
/// tick does for a moment once it worked.
#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: SharedString,
    fill: Hsla,
    ink: Hsla,
    compiling: bool,
    done: bool,
    on_click: Option<ClickHandler>,
    on_menu: Option<ClickHandler>,
}

impl SplitButton {
    pub fn primary(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        theme: &SpectrumTheme,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            fill: theme.accent_muted,
            ink: theme.accent_muted_label,
            compiling: false,
            done: false,
            on_click: None,
            on_menu: None,
        }
    }

    /// Shows the subtle in-progress ring.
    pub fn compiling(mut self, compiling: bool) -> Self {
        self.compiling = compiling;
        self
    }

    /// Shows the tick that says it worked.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn on_menu(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_menu = Some(Rc::new(f));
        self
    }
}

/// The run part's leading glyph: play, a turning ring while compiling, then a tick. All are one size,
/// so the label never moves.
fn run_glyph(compiling: bool, done: bool, ink: Hsla) -> AnyElement {
    if compiling {
        icon(SpectrumIcon::Spinner, 11., ink.opacity(0.85))
    } else if done {
        tick(11., ink)
    } else {
        icon(SpectrumIcon::Compile, 11., ink)
    }
}

/// A tick that fades in: what was asked for is done.
fn tick(size: f32, colour: Hsla) -> AnyElement {
    div()
        .flex_none()
        .debug_selector(|| "tick".into())
        .child(icon(SpectrumIcon::Check, size, colour))
        .with_animation(
            "tick",
            Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
            gpui_kit::Styled::opacity,
        )
        .into_any_element()
}

/// How long a tick stays before the button is itself again.
pub const TICK: Duration = Duration::from_millis(1400);

/// A button that copies `text` and says so in place: `draw` gets the glyph to show (the copy icon, or a
/// tick just after a click), at the size and colour asked for, and the click to attach.
#[derive(IntoElement)]
pub struct CopyButton {
    key: ElementId,
    text: String,
    glyph: (f32, Hsla),
    draw: Draw,
}

type Draw = Box<dyn FnOnce(AnyElement, ClickHandler) -> AnyElement>;

impl CopyButton {
    pub fn new(
        key: impl Into<ElementId>,
        text: impl Into<String>,
        size: f32,
        colour: Hsla,
        draw: impl FnOnce(AnyElement, ClickHandler) -> AnyElement + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            glyph: (size, colour),
            draw: Box::new(draw),
        }
    }
}

/// Copied just now: the task that forgets it.
type Copied = Option<Task<()>>;

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let copied = window.use_keyed_state(self.key, cx, |_, _| Copied::None);
        let (size, colour) = self.glyph;
        let glyph = if copied.read(cx).is_some() {
            tick(size, colour)
        } else {
            icon(IconName::Copy, size, colour)
        };
        let text = self.text;
        let click: ClickHandler = Rc::new(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            copied.update(cx, |state, cx| {
                *state = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(TICK).await;
                    let _ = this.update(cx, |state: &mut Copied, cx| {
                        *state = None;
                        cx.notify();
                    });
                }));
                cx.notify();
            });
        });
        (self.draw)(glyph, click)
    }
}

impl RenderOnce for SplitButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = self.ink;
        let theme = cx.global::<SpectrumTheme>();
        let menu_tip = SharedString::from(crate::tr_fill(
            cx,
            spectrum_i18n::ui::Key::MenuOptions,
            &[("name", &self.label)],
        ));
        let press = |d: gpui_kit::Stateful<gpui_kit::Div>| {
            d.hover(|s| s.bg(ink.opacity(0.1)))
                .active(|s| s.bg(ink.opacity(0.22)))
        };
        div()
            .id(self.id)
            .occlude()
            .flex_none()
            .h(px(26.))
            .flex()
            .items_center()
            .rounded_full()
            .whitespace_nowrap()
            .bg(self.fill)
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(
                press(div().id("run"))
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(12.))
                    .pr(px(9.))
                    .rounded_l_full()
                    .cursor_pointer()
                    .child(run_glyph(self.compiling, self.done, ink))
                    .aria_label(self.label.clone())
                    .child(self.label)
                    .when_some(self.on_click, |d, f| {
                        d.key_button(theme).on_click(move |e, w, cx| f(e, w, cx))
                    }),
            )
            .child(div().w(px(1.)).h(px(12.)).bg(ink.opacity(0.4)))
            .child(
                press(div().id("menu"))
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(7.))
                    .pr(px(10.))
                    .rounded_r_full()
                    .cursor_pointer()
                    .child(icon(SpectrumIcon::ChevronDown, 12., ink.opacity(0.9)))
                    .icon_label(menu_tip)
                    .when_some(self.on_menu, |d, f| {
                        d.key_button(theme).on_click(move |e, w, cx| f(e, w, cx))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test helpers")]

    use super::*;
    use gpui_kit::{Context, Modifiers, Render, TestAppContext, point};

    struct Copying;

    impl Render for Copying {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            CopyButton::new(
                "copy",
                "\\cite{knuth}",
                11.,
                gpui_kit::black(),
                |glyph, copy| {
                    div()
                        .id("copy")
                        .size(px(40.))
                        .child(glyph)
                        .on_click(move |e, window, cx| copy(e, window, cx))
                        .into_any_element()
                },
            )
        }
    }

    #[gpui_kit::test]
    fn a_copy_ticks_then_the_button_is_itself_again(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Copying);
        assert!(cx.debug_bounds("tick").is_none());
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
        assert_eq!(
            cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
            Some("\\cite{knuth}")
        );
        assert!(cx.debug_bounds("tick").is_some());
        cx.executor().advance_clock(TICK);
        cx.run_until_parked();
        assert!(cx.debug_bounds("tick").is_none());
    }
}
