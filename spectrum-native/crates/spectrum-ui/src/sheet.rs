//! Sheets over a screen (a dimmed backdrop and a centred 16 px panel, as the palette draws itself), pill
//! buttons, the header's Spectrum mark, and the pastel a user's choice (a folder or tag colour) is drawn in.

use crate::buttons::ClickHandler;
use crate::{Icon, SpectrumIcon, icon};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, ClickEvent, Div, ElementId,
    FontWeight, Hsla, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Stateful,
    Styled, Window, div, prelude::*, px, rgb,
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
            // the window's size bounds the wrapper, the wrapper shrinks the panel
            div()
                .max_h_full()
                .max_w_full()
                .px(px(12.))
                .flex()
                .flex_col()
                .child(SheetPanel(
                    div()
                        .id("sheet-panel")
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .w(px(width))
                        .max_w_full()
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
                ))
                .with_animation("sheet-entrance", entrance(), |d, at| {
                    d.relative().top(px(8. * (1. - at))).opacity(at)
                }),
        )
}

/// The panel as the place the keys are in while the sheet is up: Tab goes round its fields and buttons and
/// not to the screen behind, and once it shuts the keys are back where they were.
#[derive(IntoElement)]
struct SheetPanel(Stateful<Div>);

impl RenderOnce for SheetPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::FocusTrapElement as _;
        let focus = window.use_keyed_state("sheet-focus", cx, |window, cx| {
            let before = window.focused(cx).map(|focus| focus.downgrade());
            let panel = cx.focus_handle();
            let here = panel.clone();
            window.defer(cx, move |window, cx| {
                // the sheet may have put them in a field of its own
                if !here.contains_focused(window, cx) {
                    here.focus(window, cx);
                }
            });
            window
                .observe_release(&cx.entity(), cx, move |_, window, cx| {
                    window.defer(cx, move |window, cx| {
                        if window.focused(cx).is_none()
                            && let Some(before) = before.and_then(|focus| focus.upgrade())
                        {
                            before.focus(window, cx);
                        }
                    });
                })
                .detach();
            panel
        });
        let focus = focus.read(cx).clone();
        self.0
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .focus_trap("sheet-panel", &focus)
    }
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

    /// Its fill, words and border.
    fn colours(&self, theme: &SpectrumTheme) -> (Hsla, Hsla, Hsla) {
        match self.kind {
            // fading it left white words on pale blue
            Kind::Primary if self.disabled => (
                theme.accent_soft,
                theme.text_secondary,
                gpui_kit::transparent_black(),
            ),
            Kind::Primary => (
                theme.accent_muted,
                theme.accent_muted_label,
                theme.accent_muted,
            ),
            Kind::Secondary => (theme.bg_panel, theme.text, theme.border_strong),
            Kind::Danger => (theme.bg_panel, theme.red_text(), theme.border_strong),
        }
    }
}

impl RenderOnce for PillButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        // the words of a primary button that is off stay readable; the others fade
        let faded = self.disabled && self.kind != Kind::Primary;
        let (bg, fg, border) = self.colours(theme);
        let (hover, pressed) = if self.kind == Kind::Primary {
            (bg.opacity(0.9), bg.opacity(0.75))
        } else {
            (theme.bg_subtle, theme.bg_selected)
        };
        div()
            .debug_selector(|| format!("pill-{}", self.id))
            .id(self.id.clone())
            .occlude()
            .flex_none()
            // never wider than its place: the words end in an ellipsis
            .max_w_full()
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
            .when(faded, |d| d.opacity(0.45))
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            })
            .when_some(self.icon, |d, glyph| d.child(icon(glyph, 14., fg)))
            .children(self.glyph)
            .child(div().min_w_0().truncate().child(self.label))
            .when_some(self.on_click.filter(|_| !self.disabled), |d, f| {
                d.key_button(theme).on_click(move |e, w, cx| f(e, w, cx))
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

/// Makes a box with a click handler a button for the keyboard too: a stop for Tab that Enter and Space
/// press, with a ring shown only while the keys are in use. A click leaves the focus where it was, as the
/// kit's buttons do.
pub trait KeyButton: StatefulInteractiveElement + Sized {
    fn key_button(self, theme: &SpectrumTheme) -> Self {
        let (gap, ring) = (theme.bg_panel, theme.accent);
        self.role(gpui_kit::Role::Button)
            .tab_index(0)
            .focus_visible(move |s| {
                s.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), ring).spread_radius(px(3.)),
                    BoxShadow::new(px(0.), px(0.), gap).spread_radius(px(1.)),
                ])
            })
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            // the press is this button's: a list or a sheet round it takes Enter and Space for its own
            .on_key_down(|event, _, cx| {
                let key = &event.keystroke;
                if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                    cx.stop_propagation();
                }
            })
    }
}

impl<E: StatefulInteractiveElement> KeyButton for E {}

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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test helpers")]

    use super::*;
    use crate::{IconButton, PalettePill, Segmented, SplitButton};
    use gpui_kit::{Context, FocusHandle, KeyUpEvent, Keystroke, Modifiers, Render, point};
    use gpui_kit::{TestAppContext, VisualTestContext, WindowAppearance};
    use spectrum_theme::{ColourStyle, ThemeMode};

    /// Every shared button, and a sheet over them when asked; what each press and the keys that got past
    /// the buttons were.
    struct Buttons {
        focus: FocusHandle,
        pressed: Vec<&'static str>,
        passed: Vec<String>,
        sheet: bool,
    }

    impl Render for Buttons {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = cx.global::<SpectrumTheme>().clone();
            let press = |name: &'static str| {
                cx.listener(move |this: &mut Self, _: &ClickEvent, _, _| this.pressed.push(name))
            };
            div()
                .track_focus(&self.focus)
                .size_full()
                .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, _, _| {
                    this.passed.push(event.keystroke.key.clone());
                }))
                .child(
                    IconButton::plain("icon", SpectrumIcon::Check, &theme)
                        .tooltip("Icon")
                        .on_click(press("icon")),
                )
                .child(IconButton::plain("dead", SpectrumIcon::Check, &theme).tooltip("Dead"))
                .child(PillButton::primary("pill", "Pill").on_click(press("pill")))
                .child(
                    PillButton::primary("off", "Off")
                        .disabled(true)
                        .on_click(press("off")),
                )
                .child(
                    SplitButton::primary("split", "Compile", &theme)
                        .on_click(press("run"))
                        .on_menu(press("menu")),
                )
                .child(
                    Segmented::new("segments")
                        .item("A")
                        .item("B")
                        .on_select(cx.listener(|this, ix: &usize, _, _| {
                            this.pressed.push(["a", "b"][*ix]);
                        })),
                )
                .child(PalettePill::new("palette", "Search").on_click(press("palette")))
                .children(self.sheet.then(|| {
                    let entity = cx.entity();
                    sheet(
                        "sheet",
                        &theme,
                        300.,
                        "Sheet",
                        |_, _| {},
                        sheet_actions([
                            PillButton::secondary("cancel", "Cancel")
                                .on_click(move |_, _, cx| {
                                    entity.update(cx, |this, cx| {
                                        this.pressed.push("cancel");
                                        this.sheet = false;
                                        cx.notify();
                                    });
                                })
                                .into_any_element(),
                            PillButton::primary("ok", "OK")
                                .on_click(press("ok"))
                                .into_any_element(),
                        ]),
                    )
                }))
        }
    }

    fn buttons(cx: &mut TestAppContext) -> (gpui_kit::Entity<Buttons>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(SpectrumTheme::new(
                ThemeMode::Light,
                ColourStyle::Spectrum,
                WindowAppearance::Light,
            ));
        });
        let mut view = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let buttons = cx.new(|cx| Buttons {
                focus: cx.focus_handle(),
                pressed: Vec::new(),
                passed: Vec::new(),
                sheet: false,
            });
            buttons.read(cx).focus.clone().focus(window, cx);
            view = Some(buttons.clone());
            gpui_kit::base::Root::new(buttons, window, cx)
        });
        cx.run_until_parked();
        (view.unwrap(), cx)
    }

    /// A primary button that is off: its words read on its fill, in both modes.
    #[gpui_kit::test]
    fn a_primary_button_that_is_off_can_be_read(cx: &mut TestAppContext) {
        use gpui_kit::Rgba;
        let light = |c: Rgba| {
            let part = |v: f32| {
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
        };
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let theme = SpectrumTheme::new(mode, ColourStyle::Spectrum, WindowAppearance::Light);
            let button = PillButton::primary("off", "Off").disabled(true);
            let (fill, words, _) = button.colours(&theme);
            let fill = Rgba::from(theme.bg_panel.blend(fill));
            let words = Rgba::from(Hsla::from(fill).blend(words));
            let (a, b) = (light(fill), light(words));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= 4.5, "{mode:?} {ratio:.2}");
        }
        cx.run_until_parked();
    }

    /// A button in a narrow place stays inside it, and a text field's hint ends in an ellipsis.
    #[gpui_kit::test]
    fn long_words_end_in_an_ellipsis_in_a_narrow_place(cx: &mut TestAppContext) {
        struct Narrow(gpui_kit::Entity<crate::input::InputState>);
        use gpui_kit::component::ElementExt as _;
        const HINT: &str = "What are you looking for in the papers";
        impl Render for Narrow {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(120.))
                    .flex()
                    .flex_col()
                    .child(
                        div().debug_selector(|| "place".into()).child(
                            div().flex().child(
                                PillButton::secondary("long", "Add 1 kept paper to references.bib")
                                    .on_click(|_, _, _| {}),
                            ),
                        ),
                    )
                    .child(
                        div()
                            .on_prepaint(crate::fit_hint(&self.0, HINT))
                            .child(crate::input::Input::new(&self.0)),
                    )
            }
        }
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(SpectrumTheme::new(
                ThemeMode::Light,
                ColourStyle::Spectrum,
                WindowAppearance::Light,
            ));
        });
        let mut field = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let input = cx.new(|cx| crate::input::InputState::new(window, cx).placeholder(HINT));
            field = Some(input.clone());
            let view = cx.new(|_| Narrow(input));
            gpui_kit::base::Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let shown = cx.read(|cx| {
            let field = field.unwrap();
            field.read(cx).presentation().placeholder().to_string()
        });
        assert!(shown.ends_with('…') && shown.len() < HINT.len(), "{shown}");
        let button = cx.debug_bounds("pill-long").unwrap();
        assert!(button.size.width <= px(120.), "{button:?}");
    }

    /// Presses and lets go: a button is pressed when the key comes up.
    fn press(cx: &mut VisualTestContext, key: &'static str) {
        cx.simulate_keystrokes(key);
        cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn tab_reaches_every_shared_button_and_enter_or_space_presses_it(cx: &mut TestAppContext) {
        let (view, cx) = buttons(cx);
        for key in [
            "enter", "space", "enter", "space", "enter", "space", "enter",
        ] {
            press(cx, "tab");
            press(cx, key);
        }
        cx.read(|cx| {
            let view = view.read(cx);
            // not the one with nothing to do, nor the disabled one
            assert_eq!(
                view.pressed,
                ["icon", "pill", "run", "menu", "a", "b", "palette"]
            );
            assert!(
                view.passed.iter().all(|key| key == "tab"),
                "{:?}",
                view.passed
            );
        });
    }

    #[gpui_kit::test]
    fn a_click_leaves_the_focus_where_it_was(cx: &mut TestAppContext) {
        let (view, cx) = buttons(cx);
        cx.simulate_click(point(px(12.), px(12.)), Modifiers::default());
        let focused = cx.update(|window, cx| view.read(cx).focus.is_focused(window));
        assert_eq!(cx.read(|cx| view.read(cx).pressed.clone()), ["icon"]);
        assert!(focused);
    }

    #[gpui_kit::test]
    fn a_sheet_keeps_tab_and_gives_the_focus_back(cx: &mut TestAppContext) {
        let (view, cx) = buttons(cx);
        view.update(cx, |this, cx| {
            this.sheet = true;
            cx.notify();
        });
        cx.run_until_parked();
        for key in ["enter", "enter", "enter"] {
            // Cancel is the first stop: pass it twice, so OK is pressed, and again
            press(cx, "tab");
            press(cx, "tab");
            press(cx, key);
        }
        assert_eq!(cx.read(|cx| view.read(cx).pressed.clone()), ["ok"; 3]);
        press(cx, "tab");
        press(cx, "space");
        assert_eq!(
            cx.read(|cx| view.read(cx).pressed.last().copied()),
            Some("cancel")
        );
        assert!(cx.update(|window, cx| view.read(cx).focus.is_focused(window)));
    }
}
