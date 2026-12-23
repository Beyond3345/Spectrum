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
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{IconLabel as _, KeyButton as _, SpectrumIcon, tr, tr_fill};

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
    /// How many Replace all has just replaced.
    pub replaced: Option<usize>,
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
        let (find_hint, replace_hint) = (tr(cx, T::FindField), tr(cx, T::Replace));
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(find_hint));
        let replace = cx.new(|cx| InputState::new(window, cx).placeholder(replace_hint));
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

    #[cfg(test)]
    pub fn replaced(&self) -> Option<usize> {
        self.status.replaced
    }

    pub fn set_status(&mut self, status: FindStatus, cx: &mut Context<Self>) {
        if self.status != status {
            self.status = status;
            cx.notify();
        }
    }

    fn count_label(&self, cx: &App) -> SharedString {
        if self.status.error.is_some() {
            return tr(cx, T::NotAPattern).into();
        }
        if self.find.read(cx).value().is_empty() {
            return SharedString::default();
        }
        if let Some(count) = self.status.replaced.filter(|count| *count > 0) {
            return tr_fill(cx, T::ReplacedCount, &[("total", &count)]).into();
        }
        match (self.status.total, self.status.active) {
            (0, _) => tr(cx, T::NoResults).into(),
            (total, Some(active)) => tr_fill(
                cx,
                T::FindCount,
                &[("active", &(active + 1)), ("total", &total)],
            )
            .into(),
            (total, None) => tr_fill(cx, T::FoundCount, &[("total", &total)]).into(),
        }
    }

    fn count(&self, theme: &SpectrumTheme, cx: &App) -> gpui::Div {
        let status = &self.status;
        let found = status.error.is_none() && (status.total > 0 || status.replaced.is_some());
        div()
            .flex_none()
            .min_w(px(72.))
            .whitespace_nowrap()
            .text_size(px(11.))
            .text_right()
            .text_color(if found {
                theme.text_secondary
            } else {
                theme.text_tertiary
            })
            .child(self.count_label(cx))
    }

    /// The language changed while the bar is open: the fields' hints follow it.
    fn follow_language(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (input, key) in [(&self.find, T::FindField), (&self.replace, T::Replace)] {
            let hint = tr(cx, key);
            if input.read(cx).presentation().placeholder() != hint {
                input.update(cx, |i, cx| i.set_placeholder(hint, window, cx));
            }
        }
    }

    fn on_key(_: &mut Self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            cx.emit(FindEvent::Close);
            cx.stop_propagation();
        }
    }
}

/// Tab goes from the find field to the replace field, then to the buttons.
const AFTER_FIELDS: isize = 1;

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
        .key_button(theme)
        .tab_index(AFTER_FIELDS)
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
        .key_button(theme)
        .tab_index(AFTER_FIELDS)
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
        .whitespace_nowrap()
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
        .text_size(px(12.))
        .text_color(theme.text_secondary)
        .hover(|d| d.bg(theme.bg_hover).text_color(theme.text))
        .cursor_pointer()
        .key_button(theme)
        .tab_index(AFTER_FIELDS)
        .aria_label(label)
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        self.follow_language(window, cx);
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
                ("Aa", tr(cx, T::MatchCase)),
                self.case_sensitive,
                &theme,
                cx,
                |b| b.case_sensitive = !b.case_sensitive,
            ))
            .child(toggle(
                "find-word",
                ("ab", tr(cx, T::WholeWord)),
                self.whole_word,
                &theme,
                cx,
                |b| b.whole_word = !b.whole_word,
            ))
            .child(toggle(
                "find-regex",
                (".*", tr(cx, T::RegularExpression)),
                self.regex,
                &theme,
                cx,
                |b| b.regex = !b.regex,
            ))
            .child(self.count(&theme, cx))
            .child(
                icon_button(
                    "find-previous",
                    SpectrumIcon::ChevronDown,
                    tr(cx, T::PreviousMatch),
                    true,
                    &theme,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(FindEvent::Previous))),
            )
            .child(
                icon_button(
                    "find-next",
                    SpectrumIcon::ChevronDown,
                    tr(cx, T::NextMatch),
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
                pill("find-replace", tr(cx, T::Replace), &theme).on_click(cx.listener(
                    move |this, _, _, cx| cx.emit(FindEvent::Replace(replace_text(this, cx))),
                )),
            )
            .child(
                pill("find-replace-all", tr(cx, T::ReplaceAll), &theme).on_click(cx.listener(
                    move |this, _, _, cx| cx.emit(FindEvent::ReplaceAll(replace_text(this, cx))),
                )),
            )
            .child(
                pill("find-done", tr(cx, T::Done), &theme)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FindEvent::Close))),
            );
        div()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .tab_group()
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
