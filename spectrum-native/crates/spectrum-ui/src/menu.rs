//! Popup menus: the kit's menu types and triggers, and Spectrum's own keyboard-operated menu.
//!
//! 2.8.1's `Menu.tsx` is the behaviour reference. Arrows move the highlight and skip separators,
//! headings and disabled items; Home and End jump to the first and last item; Enter or Space
//! chooses; Escape closes and gives focus back to where it was. The kit's `PopupMenu` (also
//! re-exported here) draws menus that need submenus or custom element items, and handles its own
//! arrows, Enter and Escape without Home, End or Space. Spectrum's own menus use
//! [`MenuButton`], which implements the whole set.

use crate::{Icon, icon};
use gpui_kit::base::{Popover, PopoverState};
use gpui_kit::component::ThemeStyled as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{
    Anchor, AnyElement, App, Context, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ParentElement, Render,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled,
    WeakEntity, Window, div, prelude::FluentBuilder as _, px, transparent_black,
};
use spectrum_theme::SpectrumTheme;
use std::rc::Rc;

pub use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};

/// A line icon (or a Lucide one) for a menu row (`PopupMenuItem::icon`, `submenu_with_icon`).
pub fn menu_icon(icon: impl Into<crate::Icon>) -> gpui_kit::component::Icon {
    gpui_kit::component::Icon::empty().path(icon.into().path())
}

/// A key a menu understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    Home,
    End,
    Enter,
    Space,
    Escape,
}

impl MenuKey {
    /// The menu key a keystroke is, if it is one: plain arrows, Home, End, Enter, Space or Escape.
    /// Modified strokes belong to the control the menu opened from.
    pub fn from_keystroke(keystroke: &Keystroke) -> Option<Self> {
        if keystroke.modifiers.modified() {
            return None;
        }
        Some(match keystroke.key.as_str() {
            "up" => Self::Up,
            "down" => Self::Down,
            "home" => Self::Home,
            "end" => Self::End,
            "enter" => Self::Enter,
            "space" => Self::Space,
            "escape" => Self::Escape,
            _ => return None,
        })
    }
}

/// A row of a menu, as the keyboard sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuRow {
    /// A choice (`enabled: false` is drawn, but stepped over).
    Item { enabled: bool },
    /// A separator or a heading: drawn, never highlighted or chosen.
    Decoration,
}

impl MenuRow {
    /// Whether the highlight can rest on this row.
    pub fn is_selectable(self) -> bool {
        matches!(self, Self::Item { enabled: true })
    }
}

/// What a key did to a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuStep {
    /// The highlight moved to this row.
    Selected(usize),
    /// The highlighted row was chosen: run it, then close.
    Chosen(usize),
    /// Escape: close and restore focus.
    Dismiss,
}

/// The highlight of a menu, moved by the keyboard and the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuNav {
    selected: Option<usize>,
}

impl MenuNav {
    /// The highlighted row, if any.
    pub fn selected(self) -> Option<usize> {
        self.selected
    }

    /// Puts the highlight on a row, if it can take it (the pointer's hover and click).
    pub fn focus(&mut self, rows: &[MenuRow], ix: usize) -> bool {
        if rows.get(ix).copied().is_some_and(MenuRow::is_selectable) {
            self.selected = Some(ix);
            return true;
        }
        false
    }

    /// Forgets the highlight.
    pub fn clear(&mut self) {
        self.selected = None;
    }

    /// Applies `key`: moves the highlight, chooses the row or dismisses. `None` when the key
    /// changes nothing (an empty menu, a disabled row under the highlight, Enter with no highlight).
    pub fn apply(&mut self, rows: &[MenuRow], key: MenuKey) -> Option<MenuStep> {
        match key {
            MenuKey::Escape => Some(MenuStep::Dismiss),
            MenuKey::Enter | MenuKey::Space => {
                let ix = self.selected?;
                rows.get(ix)
                    .copied()
                    .is_some_and(MenuRow::is_selectable)
                    .then_some(MenuStep::Chosen(ix))
            }
            MenuKey::Down => self.move_to(rows, true),
            MenuKey::Up => self.move_to(rows, false),
            MenuKey::Home => self.land_on(first(rows)),
            MenuKey::End => self.land_on(last(rows)),
        }
    }

    fn move_to(&mut self, rows: &[MenuRow], down: bool) -> Option<MenuStep> {
        let next = match self.selected {
            Some(ix) if down => (ix + 1..rows.len())
                .find(|&i| rows[i].is_selectable())
                .or_else(|| first(rows)),
            Some(ix) => (0..ix)
                .rev()
                .find(|&i| rows[i].is_selectable())
                .or_else(|| last(rows)),
            None if down => first(rows),
            None => last(rows),
        };
        self.land_on(next)
    }

    fn land_on(&mut self, ix: Option<usize>) -> Option<MenuStep> {
        let ix = ix?;
        self.selected = Some(ix);
        Some(MenuStep::Selected(ix))
    }
}

/// The first row the highlight can rest on.
fn first(rows: &[MenuRow]) -> Option<usize> {
    rows.iter().position(|row| row.is_selectable())
}

/// The last row the highlight can rest on.
fn last(rows: &[MenuRow]) -> Option<usize> {
    rows.iter().rposition(|row| row.is_selectable())
}

/// What choosing a menu item runs.
type Click = Rc<dyn Fn(&mut Window, &mut App)>;

/// One choice in a [`MenuButton`].
#[derive(Clone)]
pub struct MenuItem {
    label: SharedString,
    icon: Option<Icon>,
    swatch: Option<Hsla>,
    checked: Option<bool>,
    disabled: bool,
    destructive: bool,
    key: Option<char>,
    on_click: Option<Click>,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            swatch: None,
            checked: None,
            disabled: false,
            destructive: false,
            key: None,
            on_click: None,
        }
    }

    /// A key that chooses this item while the menu is open (the model menu's 1 to 9), shown at its right.
    pub fn key(mut self, key: char) -> Self {
        self.key = Some(key);
        self
    }

    /// A tick in the leading column, and announced as a checked menu item.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Drawn dimmed, and stepped over by the keyboard and the pointer.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A line icon in the leading column.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A colour dot in the leading column (the to-do groups' colours).
    pub fn swatch(mut self, colour: Hsla) -> Self {
        self.swatch = Some(colour);
        self
    }

    /// Red, for what cannot be undone.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

/// One row of a [`MenuButton`].
#[derive(Clone)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
    /// A section's name above its items, as macOS menus have.
    Heading(SharedString),
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

/// A quiet button that opens Spectrum's own menu below it, right edges aligned.
///
/// The keyboard drives the whole menu: Up and Down move the highlight over the selectable rows
/// (wrapping, separators, headings and disabled items passed over), Home and End jump to the
/// ends, Enter or Space chooses, and Escape closes and restores focus. A menu opened from the
/// keyboard starts on its first item; one opened with the pointer starts with nothing highlighted.
#[derive(IntoElement)]
pub struct MenuButton {
    id: ElementId,
    label: Option<SharedString>,
    anchor: Anchor,
    entries: Vec<MenuEntry>,
    max_height: Option<f32>,
    trigger: AnyElement,
}

impl MenuButton {
    pub fn new(id: impl Into<ElementId>, trigger: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            label: None,
            anchor: Anchor::TopRight,
            entries: Vec::new(),
            max_height: None,
            trigger: trigger.into_any_element(),
        }
    }

    /// The name a screen reader announces for an icon-only trigger.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Which corner of the trigger the menu hangs from (`TopRight`: below it, right-aligned).
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// Hides the overflow and scrolls the menu past this height.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    pub fn item(mut self, entry: impl Into<MenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    pub fn items(mut self, entries: impl IntoIterator<Item = MenuEntry>) -> Self {
        self.entries.extend(entries);
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }

    /// A section's name above its items.
    pub fn heading(mut self, text: impl Into<SharedString>) -> Self {
        self.entries.push(MenuEntry::Heading(text.into()));
        self
    }
}

impl RenderOnce for MenuButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut button = Button::new(self.id.clone())
            .ghost()
            .compact()
            .child(self.trigger);
        if let Some(label) = self.label {
            button = button.accessibility_label(label);
        }
        let entries = self.entries;
        let max_height = self.max_height;
        Popover::new(self.id)
            .anchor(self.anchor)
            .offset(px(4.))
            .trigger(button)
            .content(move |_, window, cx| {
                let popover = cx.entity().downgrade();
                window
                    .use_keyed_state("spectrum-menu", cx, move |window, cx| {
                        Menu::new(entries, max_height, popover, window, cx)
                    })
                    .into_any_element()
            })
    }
}

/// The open menu: its rows, its highlight, and the popover it closes.
struct Menu {
    focus_handle: FocusHandle,
    popover: WeakEntity<PopoverState>,
    entries: Vec<MenuEntry>,
    rows: Vec<MenuRow>,
    nav: MenuNav,
    max_height: Option<f32>,
    scroll: ScrollHandle,
}

impl Menu {
    fn new(
        entries: Vec<MenuEntry>,
        max_height: Option<f32>,
        popover: WeakEntity<PopoverState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows = rows_of(&entries);
        let mut nav = MenuNav::default();
        // opened from the keyboard (Enter or Space on the trigger): start on the first item
        if window.last_input_was_keyboard() {
            let _ = nav.apply(&rows, MenuKey::Home);
        }
        let this = Self {
            focus_handle: cx.focus_handle(),
            popover,
            entries,
            rows,
            nav,
            max_height,
            scroll: ScrollHandle::new(),
        };
        this.focus_handle.focus(window, cx);
        this
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = keyed(&self.entries, &event.keystroke) {
            cx.stop_propagation();
            self.choose(ix, window, cx);
            return;
        }
        let Some(key) = MenuKey::from_keystroke(&event.keystroke) else {
            return;
        };
        let Some(step) = self.nav.apply(&self.rows, key) else {
            return;
        };
        cx.stop_propagation();
        match step {
            MenuStep::Selected(ix) => {
                self.scroll.scroll_to_item(ix);
                cx.notify();
            }
            MenuStep::Chosen(ix) => self.choose(ix, window, cx),
            MenuStep::Dismiss => self.dismiss(window, cx),
        }
    }

    /// The pointer's hover: the highlight follows it, unless the row cannot take it.
    fn hover(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.nav.selected() != Some(ix) && self.nav.focus(&self.rows, ix) {
            cx.notify();
        }
    }

    /// Runs a row and closes the menu; a disabled row, a separator or a heading does nothing.
    fn choose(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(MenuEntry::Item(item)) = self.entries.get(ix) else {
            return;
        };
        if item.disabled {
            return;
        }
        let action = item.on_click.clone();
        self.dismiss(window, cx);
        if let Some(action) = action {
            action(window, cx);
        }
    }

    /// Closes the menu; the popover gives focus back to where it was when it opened.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.nav.clear();
        if let Some(popover) = self.popover.upgrade() {
            popover.update(cx, |state, cx| state.dismiss(window, cx));
        }
        cx.notify();
    }

    fn render_item(
        &self,
        ix: usize,
        item: &MenuItem,
        leading: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = self.nav.selected() == Some(ix);
        let colour = if item.destructive {
            theme.red_text()
        } else if item.disabled {
            theme.text_tertiary
        } else {
            theme.text
        };
        let lead = leading.then(|| {
            div()
                .flex_none()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .children(item.swatch.map(|swatch| crate::dot(swatch, 8.)))
                .children(
                    item.icon
                        .map(|glyph| icon(glyph, 14., theme.text_secondary)),
                )
                .children(
                    item.checked
                        .filter(|checked| *checked)
                        .map(|_| icon(crate::SpectrumIcon::Check, 12., theme.accent)),
                )
        });
        div()
            .id(("spectrum-menu-item", ix))
            .role(Role::MenuItem)
            .aria_selected(on)
            .when_some(item.checked, |this, checked| {
                this.aria_toggled(if checked {
                    gpui_kit::accesskit::Toggled::True
                } else {
                    gpui_kit::accesskit::Toggled::False
                })
            })
            .h(px(26.))
            .px(px(7.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(if on {
                theme.accent
            } else {
                transparent_black()
            })
            .when(on, |this| this.bg(theme.bg_selected))
            .text_size(px(13.))
            .text_color(colour)
            .when(item.disabled, |this| this.opacity(0.45))
            .when(!item.disabled, |this| {
                this.cursor_pointer()
                    .hover(|this| this.bg(theme.bg_hover))
                    .on_mouse_move(cx.listener(move |this, _, _, cx| this.hover(ix, cx)))
                    .on_click(cx.listener(move |this, _, window, cx| this.choose(ix, window, cx)))
            })
            .children(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(item.label.clone()),
            )
            .children(item.key.map(|key| {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(key.to_string())
            }))
            .into_any_element()
    }
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let leading = self.entries.iter().any(|entry| {
            matches!(
                entry,
                MenuEntry::Item(item)
                    if item.icon.is_some() || item.swatch.is_some() || item.checked.is_some()
            )
        });
        let rows: Vec<AnyElement> = self
            .entries
            .iter()
            .enumerate()
            .map(|(ix, entry)| match entry {
                MenuEntry::Item(item) => self.render_item(ix, item, leading, &theme, cx),
                MenuEntry::Separator => div()
                    .mx(px(-4.))
                    .my(px(3.))
                    .h(px(1.))
                    .bg(theme.border)
                    .into_any_element(),
                MenuEntry::Heading(text) => div()
                    .px(px(7.))
                    .pt(px(5.))
                    .pb(px(2.))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_tertiary)
                    .child(text.clone())
                    .into_any_element(),
            })
            .collect();
        div()
            .id("spectrum-menu")
            .role(Role::Menu)
            .track_focus(&self.focus_handle)
            .key_context("SpectrumMenu")
            .on_key_down(cx.listener(Self::on_key))
            .popover_style(cx)
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .min_w(px(160.))
            .max_w(px(360.))
            .when_some(self.max_height, |this, height| {
                this.max_h(px(height))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
            })
            .children(rows)
    }
}

/// The item an unmodified keystroke chooses by its own key, if one has it.
fn keyed(entries: &[MenuEntry], keystroke: &Keystroke) -> Option<usize> {
    if keystroke.modifiers.modified() {
        return None;
    }
    let mut chars = keystroke.key.chars();
    let (Some(typed), None) = (chars.next(), chars.next()) else {
        return None;
    };
    entries.iter().position(
        |entry| matches!(entry, MenuEntry::Item(item) if item.key == Some(typed) && !item.disabled),
    )
}

/// The keyboard's view of a menu's entries.
fn rows_of(entries: &[MenuEntry]) -> Vec<MenuRow> {
    entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item(item) => MenuRow::Item {
                enabled: !item.disabled,
            },
            MenuEntry::Separator | MenuEntry::Heading(_) => MenuRow::Decoration,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test helpers")]

    use super::*;

    fn rows() -> Vec<MenuRow> {
        [
            MenuRow::Item { enabled: true },
            MenuRow::Decoration,
            MenuRow::Item { enabled: false },
            MenuRow::Item { enabled: true },
            MenuRow::Decoration,
            MenuRow::Item { enabled: true },
        ]
        .to_vec()
    }

    #[test]
    fn an_items_own_key_chooses_it() {
        let entries = vec![
            MenuEntry::Heading("Model".into()),
            MenuItem::new("A").key('1').into(),
            MenuItem::new("B").key('2').disabled(true).into(),
        ];
        let stroke = |s: &'static str| Keystroke::parse(s).unwrap();
        assert_eq!(keyed(&entries, &stroke("1")), Some(1));
        assert_eq!(keyed(&entries, &stroke("2")), None);
        assert_eq!(keyed(&entries, &stroke("cmd-1")), None);
        assert_eq!(keyed(&entries, &stroke("down")), None);
    }

    fn selected(nav: &mut MenuNav, rows: &[MenuRow], key: MenuKey) -> Option<usize> {
        let _ = nav.apply(rows, key);
        nav.selected()
    }

    #[test]
    fn arrows_move_over_items_and_skip_separators_and_disabled_rows() {
        let rows = rows();
        let mut nav = MenuNav::default();
        // from nothing, Down lands on the first item; Up on the last
        assert_eq!(selected(&mut nav, &rows, MenuKey::Down), Some(0));
        assert_eq!(selected(&mut nav, &rows, MenuKey::Down), Some(3));
        assert_eq!(selected(&mut nav, &rows, MenuKey::Down), Some(5));
        assert_eq!(selected(&mut nav, &rows, MenuKey::Up), Some(3));
        assert_eq!(selected(&mut nav, &rows, MenuKey::Up), Some(0));
        nav.clear();
        assert_eq!(selected(&mut nav, &rows, MenuKey::Up), Some(5));
    }

    #[test]
    fn arrows_wrap_once_at_each_end() {
        let rows = rows();
        let mut nav = MenuNav::default();
        let _ = nav.apply(&rows, MenuKey::End);
        assert_eq!(selected(&mut nav, &rows, MenuKey::Down), Some(0));
        let _ = nav.apply(&rows, MenuKey::Home);
        assert_eq!(selected(&mut nav, &rows, MenuKey::Up), Some(5));
    }

    #[test]
    fn home_and_end_jump_to_the_first_and_last_items() {
        let rows = rows();
        let mut nav = MenuNav::default();
        let _ = nav.apply(&rows, MenuKey::Home);
        assert_eq!(nav.selected(), Some(0));
        let _ = nav.apply(&rows, MenuKey::End);
        assert_eq!(nav.selected(), Some(5));
        // a menu of separators and headings alone has nowhere to land
        let empty = vec![MenuRow::Decoration, MenuRow::Decoration];
        let mut nav = MenuNav::default();
        assert_eq!(nav.apply(&empty, MenuKey::Home), None);
        assert_eq!(nav.apply(&empty, MenuKey::End), None);
        assert_eq!(nav.selected(), None);
    }

    #[test]
    fn enter_and_space_choose_the_highlighted_row_only() {
        let rows = rows();
        let mut nav = MenuNav::default();
        assert_eq!(nav.apply(&rows, MenuKey::Enter), None);
        let _ = nav.apply(&rows, MenuKey::Down);
        assert_eq!(nav.selected(), Some(0));
        assert_eq!(nav.apply(&rows, MenuKey::Enter), Some(MenuStep::Chosen(0)));
        assert_eq!(nav.apply(&rows, MenuKey::Space), Some(MenuStep::Chosen(0)));
        // a disabled row can never be the highlight, but a stale one is not chosen either
        let mut nav = MenuNav { selected: Some(2) };
        assert_eq!(nav.apply(&rows, MenuKey::Enter), None);
        assert_eq!(nav.apply(&rows, MenuKey::Space), None);
    }

    #[test]
    fn escape_dismisses_from_any_where() {
        let rows = rows();
        let mut nav = MenuNav::default();
        assert_eq!(nav.apply(&rows, MenuKey::Escape), Some(MenuStep::Dismiss));
        let _ = nav.apply(&rows, MenuKey::Down);
        assert_eq!(nav.apply(&rows, MenuKey::Escape), Some(MenuStep::Dismiss));
    }

    #[test]
    fn the_pointer_cannot_rest_the_highlight_on_a_separator_or_a_disabled_row() {
        let rows = rows();
        let mut nav = MenuNav::default();
        assert!(!nav.focus(&rows, 1));
        assert!(!nav.focus(&rows, 2));
        assert_eq!(nav.selected(), None);
        assert!(nav.focus(&rows, 3));
        assert_eq!(nav.selected(), Some(3));
    }

    #[test]
    fn keys_map_from_plain_strokes_only() {
        for (key, want) in [
            ("up", MenuKey::Up),
            ("down", MenuKey::Down),
            ("home", MenuKey::Home),
            ("end", MenuKey::End),
            ("enter", MenuKey::Enter),
            ("space", MenuKey::Space),
            ("escape", MenuKey::Escape),
        ] {
            let stroke = Keystroke::parse(key).unwrap();
            assert_eq!(MenuKey::from_keystroke(&stroke), Some(want), "{key}");
        }
        let shifted = Keystroke::parse("shift-down").unwrap();
        assert_eq!(MenuKey::from_keystroke(&shifted), None);
        let other = Keystroke::parse("a").unwrap();
        assert_eq!(MenuKey::from_keystroke(&other), None);
    }

    #[test]
    fn the_keyboard_view_of_entries_marks_decorations() {
        let entries = vec![
            MenuEntry::Item(MenuItem::new("One")),
            MenuEntry::Separator,
            MenuEntry::Heading("More".into()),
            MenuEntry::Item(MenuItem::new("Two").disabled(true)),
            MenuEntry::Item(MenuItem::new("Three")),
        ];
        assert_eq!(
            rows_of(&entries),
            [
                MenuRow::Item { enabled: true },
                MenuRow::Decoration,
                MenuRow::Decoration,
                MenuRow::Item { enabled: false },
                MenuRow::Item { enabled: true },
            ]
        );
    }
}
#[cfg(test)]
mod window_tests {
    #![allow(clippy::unwrap_used, reason = "test helpers")]

    use super::*;
    use gpui_kit::{TestAppContext, size};
    use spectrum_theme::{ColourStyle, ThemeMode};
    use std::cell::RefCell;

    struct Harness {
        clicks: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let one = self.clicks.clone();
            let three = self.clicks.clone();
            div().size_full().p(px(20.)).child(
                MenuButton::new("menu", div().px(px(8.)).py(px(2.)).child("Options"))
                    .item(MenuItem::new("One").on_click(move |_, _| one.borrow_mut().push("one")))
                    .item(MenuItem::new("Two").disabled(true))
                    .separator()
                    .item(
                        MenuItem::new("Three")
                            .on_click(move |_, _| three.borrow_mut().push("three")),
                    ),
            )
        }
    }

    /// The menu a user opens from the keyboard: arrows, Home and End, Space, and Escape, with
    /// focus going back to the trigger each time it closes.
    #[gpui_kit::test]
    fn the_keyboard_walks_the_menu_and_escape_closes_it(cx: &mut TestAppContext) {
        cx.update(|cx| {
            spectrum_theme::init(cx);
            cx.set_global(SpectrumTheme::new(
                ThemeMode::Light,
                ColourStyle::Spectrum,
                gpui_kit::WindowAppearance::Light,
            ));
        });
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let clicks = clicks.clone();
            move |_, _| Harness { clicks }
        });
        cx.simulate_resize(size(px(400.), px(400.)));
        // the trigger is the window's only tab stop
        cx.update(gpui_kit::Window::focus_next);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert_eq!(
            *clicks.borrow(),
            ["one"],
            "a menu opened from the keyboard starts on its first item, and Space chooses it"
        );
        // closing gave focus back to the trigger: Enter opens it again
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("end");
        cx.run_until_parked();
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert_eq!(
            *clicks.borrow(),
            ["one", "three"],
            "End lands on the last item"
        );
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(clicks.borrow().len(), 2, "Escape chooses nothing");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("down space");
        cx.run_until_parked();
        assert_eq!(
            *clicks.borrow(),
            ["one", "three", "three"],
            "Down steps over the disabled row and the separator"
        );
    }
}
