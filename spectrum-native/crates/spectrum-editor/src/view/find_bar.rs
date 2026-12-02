//! The find and replace bar over the editor's top right: a find field with match case, whole
//! word and regular expression, the live count, previous and next; a replace field with Replace
//! and All. Calm: a floating card in the panel colour, line icons, tinted pills when on. It
//! only reports what was asked ([`FindEvent`]); the editor searches and tells it the count.

use gpui::{
    App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyBinding, KeyDownEvent, MouseButton, SharedString, Subscription, Transformation, Window,
    actions, div, percentage, prelude::*, px, svg,
};
use spectrum_theme::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{IconLabel as _, SpectrumIcon};

use crate::SearchQuery;

/// The bar's key context, outside the editor's so its keys never edit the text.
pub(crate) const FIND_CONTEXT: &str = "EditorFind";

actions!(editor, [FindNext, FindPrevious]);

pub(crate) fn bind_keys(bindings: &mut Vec<KeyBinding>) {
    for context in [super::KEY_CONTEXT, FIND_CONTEXT] {
        #[cfg(target_os = "macos")]
        bindings.extend([
            KeyBinding::new("cmd-g", FindNext, Some(context)),
            KeyBinding::new("cmd-shift-g", FindPrevious, Some(context)),
        ]);
        #[cfg(not(target_os = "macos"))]
        bindings.extend([
            KeyBinding::new("f3", FindNext, Some(context)),
            KeyBinding::new("shift-f3", FindPrevious, Some(context)),
        ]);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FindEvent {
    Query(SearchQuery),
    Next,
    Previous,
    Replace(String),
    ReplaceAll(String),
    Close,
}

/// What the editor found, as the bar shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FindStatus {
    pub total: usize,
    /// The current match, from 0.
    pub active: Option<usize>,
    pub error: Option<String>,
}

pub(crate) struct FindBar {
    find: Entity<InputState>,
    replace: Entity<InputState>,
    case_sensitive: bool,
    whole_word: bool,
    regex: bool,
    status: FindStatus,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<FindEvent> for FindBar {}

impl Focusable for FindBar {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.find.read(cx).focus_handle(cx)
    }
}

impl FindBar {
    pub fn new(query: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        let replace = cx.new(|cx| InputState::new(window, cx).placeholder("Replace"));
        find.update(cx, |input, cx| {
            input.set_value(query.to_owned(), window, cx);
        });
        let subscriptions = vec![
            cx.subscribe(&find, |this, _, event: &InputEvent, cx| match event {
                InputEvent::Change => this.send_query(cx),
                InputEvent::PressEnter { shift, .. } => cx.emit(if *shift {
                    FindEvent::Previous
                } else {
                    FindEvent::Next
                }),
                _ => {}
            }),
            cx.subscribe(&replace, |this, input, event: &InputEvent, cx| {
                if let InputEvent::PressEnter { secondary, .. } = event {
                    let text = input.read(cx).value().to_string();
                    let _ = this;
                    cx.emit(if *secondary {
                        FindEvent::ReplaceAll(text)
                    } else {
                        FindEvent::Replace(text)
                    });
                }
            }),
        ];
        Self {
            find,
            replace,
            case_sensitive: false,
            whole_word: false,
            regex: false,
            status: FindStatus::default(),
            _subscriptions: subscriptions,
        }
    }

    pub fn query(&self, cx: &App) -> SearchQuery {
        SearchQuery {
            text: self.find.read(cx).value().to_string(),
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            regex: self.regex,
        }
    }

    fn send_query(&mut self, cx: &mut Context<Self>) {
        cx.emit(FindEvent::Query(self.query(cx)));
        cx.notify();
    }

    /// Puts `text` in the find field and selects it, as ⌘F does with the selection.
    pub fn focus_find(&mut self, text: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.find.update(cx, |input, cx| {
            if let Some(text) = text {
                input.set_value(text.to_owned(), window, cx);
            }
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        if text.is_some() {
            self.send_query(cx);
        }
    }

    pub fn set_status(&mut self, status: FindStatus, cx: &mut Context<Self>) {
        if self.status != status {
            self.status = status;
            cx.notify();
        }
    }

    fn count_label(&self, cx: &App) -> SharedString {
        if self.status.error.is_some() {
            return "Not a pattern".into();
        }
        if self.find.read(cx).value().is_empty() {
            return SharedString::default();
        }
        match (self.status.total, self.status.active) {
            (0, _) => "No results".into(),
            (total, Some(active)) => format!("{} of {total}", active + 1).into(),
            (total, None) => format!("{total} found").into(),
        }
    }

    fn on_key(_: &mut Self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            cx.emit(FindEvent::Close);
            cx.stop_propagation();
        }
    }
}

/// A small text pill that is on or off: Aa, whole word, .*; `name` says what it is to a screen
/// reader and on hover.
fn toggle(
    id: &'static str,
    (label, name): (&'static str, &'static str),
    on: bool,
    theme: &SpectrumTheme,
    cx: &mut Context<FindBar>,
    flip: fn(&mut FindBar),
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .h(px(22.))
        .min_w(px(24.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if on {
            theme.accent
        } else {
            theme.text_secondary
        })
        .when(on, |d| d.bg(theme.accent_soft))
        .when(!on, |d| d.hover(|d| d.bg(theme.bg_hover)))
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_toggled(on.into())
        .aria_label(name)
        .tooltip(spectrum_ui::tip(name))
        // whole word: ab underlined, as editors draw it
        .when(label == "ab", Styled::underline)
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            flip(this);
            this.send_query(cx);
        }))
}

/// A square icon button with a line icon, named `label`; `turned` points it the other way.
fn icon_button(
    id: impl Into<ElementId>,
    icon: SpectrumIcon,
    label: &'static str,
    turned: bool,
    theme: &SpectrumTheme,
) -> gpui::Stateful<gpui::Div> {
    let mut glyph = svg()
        .path(icon.path())
        .size(px(14.))
        .text_color(theme.text_secondary);
    if turned {
        glyph = glyph.with_transformation(Transformation::rotate(percentage(0.5)));
    }
    div()
        .id(id.into())
        .flex_none()
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .hover(|d| d.bg(theme.bg_hover))
        .cursor_pointer()
        .icon_label(label)
        .child(glyph)
}

/// A text pill for an action: Replace, All, Done.
pub(super) fn pill(
    id: &'static str,
    label: &'static str,
    theme: &SpectrumTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
        .text_size(px(12.))
        .text_color(theme.text_secondary)
        .hover(|d| d.bg(theme.bg_hover).text_color(theme.text))
        .cursor_pointer()
        .child(label)
}

pub(super) fn field(input: &Entity<InputState>, theme: &SpectrumTheme) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(80.))
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(RADIUS_CONTROL - 2.))
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
        .text_size(px(13.))
        .child(Input::new(input).appearance(false))
}

impl Render for FindBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let count = self.count_label(cx);
        let failed = self.status.error.is_some() || count.as_ref() == "No results";
        let find_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .child(
                svg()
                    .path(SpectrumIcon::Search.path())
                    .flex_none()
                    .size(px(14.))
                    .mr(px(2.))
                    .text_color(theme.text_tertiary),
            )
            .child(field(&self.find, &theme))
            .child(toggle(
                "find-case",
                ("Aa", "Match case"),
                self.case_sensitive,
                &theme,
                cx,
                |b| b.case_sensitive = !b.case_sensitive,
            ))
            .child(toggle(
                "find-word",
                ("ab", "Whole word"),
                self.whole_word,
                &theme,
                cx,
                |b| b.whole_word = !b.whole_word,
            ))
            .child(toggle(
                "find-regex",
                (".*", "Regular expression"),
                self.regex,
                &theme,
                cx,
                |b| b.regex = !b.regex,
            ))
            .child(
                div()
                    .flex_none()
                    .w(px(72.))
                    .text_size(px(11.))
                    .text_right()
                    .text_color(if failed {
                        theme.text_tertiary
                    } else {
                        theme.text_secondary
                    })
                    .child(count),
            )
            .child(
                icon_button(
                    "find-previous",
                    SpectrumIcon::ChevronDown,
                    "Previous match",
                    true,
                    &theme,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(FindEvent::Previous))),
            )
            .child(
                icon_button(
                    "find-next",
                    SpectrumIcon::ChevronDown,
                    "Next match",
                    false,
                    &theme,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(FindEvent::Next))),
            );
        let replace_text = |this: &FindBar, cx: &App| this.replace.read(cx).value().to_string();
        let replace_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .pl(px(18.))
            .child(field(&self.replace, &theme))
            .child(
                pill("find-replace", "Replace", &theme).on_click(cx.listener(
                    move |this, _, _, cx| cx.emit(FindEvent::Replace(replace_text(this, cx))),
                )),
            )
            .child(
                pill("find-replace-all", "All", &theme).on_click(cx.listener(
                    move |this, _, _, cx| cx.emit(FindEvent::ReplaceAll(replace_text(this, cx))),
                )),
            )
            .child(
                pill("find-done", "Done", &theme)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FindEvent::Close))),
            );
        div()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .key_context(FIND_CONTEXT)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(|_, _: &FindNext, _, cx| cx.emit(FindEvent::Next)))
            .on_action(cx.listener(|_, _: &FindPrevious, _, cx| cx.emit(FindEvent::Previous)))
            .w(px(460.))
            .flex_shrink(1.)
            .min_w_0()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .rounded(px(RADIUS_CARD))
            .shadow_md()
            .child(find_row)
            .child(replace_row)
    }
}
