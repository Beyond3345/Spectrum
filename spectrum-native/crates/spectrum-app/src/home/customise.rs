//! Customise Folder… (2.8's `CustomiseFolderSheet`, in the plan's system): the folder as it will look
//! with its name, a colour row (No colour and the seven), then ~190 symbols by Finder's categories or an
//! emoji. Every choice shows on the folder at once and is saved as it is made.

use super::HomeView;
use super::sheets::Sheet;
use super::sidebar::{folder_badge, folder_tint};
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, IntoElement, ParentElement, Render,
    Styled, WeakEntity, Window, div, prelude::*, px,
};
use spectrum_core::folders::{
    FOLDER_SYMBOLS, FolderColour, FolderMark, ProjectFolder, is_folder_emoji,
};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::IconLabel as _;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, SpectrumIcon, folder_symbol, icon, sheet, sheet_actions, tr};

/// A few to start from; the system's emoji viewer has the rest (2.8's list).
const EMOJI: [&str; 46] = [
    "📚", "📖", "✏️", "📝", "🎓", "🏫", "🔬", "🧪", "🧬", "🔭", "🧮", "📐", "📊", "💼", "💡", "📌",
    "🎵", "🎨", "🎭", "🎬", "📷", "💻", "🗂️", "📦", "⭐", "❤️", "🔥", "✨", "🌱", "🌏", "☀️", "🌙",
    "🐶", "🐱", "🍎", "☕", "🏠", "✈️", "🚗", "⚽", "🏏", "🎮", "🎁", "🎉", "✅", "❓",
];

/// How to open the system's emoji viewer.
const VIEWER: K = crate::locale::per_os(K::EmojiViewerMac, K::EmojiViewerWindows);

/// A symbol group's heading (spectrum-core names them in English) in the UI's language.
fn symbol_group<'a>(category: &'a str, cx: &gpui_kit::App) -> &'a str {
    let key = match category {
        "People" => K::GroupPeople,
        "Animals & Nature" => K::GroupNature,
        "Food & Drink" => K::GroupFood,
        "Activities" => K::GroupActivities,
        "Travel & Places" => K::GroupTravel,
        "Objects" => K::GroupObjects,
        "Symbols" => K::Symbols,
        _ => return category,
    };
    tr(cx, key)
}

/// A folder colour's name, as Finder says it.
fn colour_name(colour: Option<FolderColour>) -> K {
    match colour {
        None => K::NoColour,
        Some(FolderColour::Red) => K::TagRed,
        Some(FolderColour::Orange) => K::TagOrange,
        Some(FolderColour::Yellow) => K::TagYellow,
        Some(FolderColour::Green) => K::TagGreen,
        Some(FolderColour::Blue) => K::TagBlue,
        Some(FolderColour::Purple) => K::TagPurple,
        Some(FolderColour::Grey) => K::TagGrey,
    }
}

pub(crate) struct CustomiseView {
    home: WeakEntity<HomeView>,
    folder: String,
    emoji_open: bool,
    typed: Entity<InputState>,
    focus_handle: FocusHandle,
    _typed_sub: gpui_kit::Subscription,
}

impl HomeView {
    pub(super) fn open_customise(
        &mut self,
        folder: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let emoji_open = self.tree.folder(&folder).is_some_and(|f| f.emoji.is_some());
        let home = cx.entity().downgrade();
        let view = cx.new(|cx| CustomiseView::new(home, folder, emoji_open, window, cx));
        self.sheet = Some(Sheet::Customise(view));
        cx.notify();
    }
}

impl CustomiseView {
    fn new(
        home: WeakEntity<HomeView>,
        folder: String,
        emoji_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = tr(cx, K::TypeEmoji);
        let typed = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let sub = cx.subscribe_in(
            &typed,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if let InputEvent::Change = event {
                    let value = input.read(cx).value().trim().to_owned();
                    if is_folder_emoji(&value) {
                        this.mark(FolderMark::Emoji(value), window, cx);
                    }
                    cx.notify();
                }
            },
        );
        Self {
            home,
            folder,
            emoji_open,
            typed,
            focus_handle: cx.focus_handle(),
            _typed_sub: sub,
        }
    }

    fn folder(&self, cx: &Context<Self>) -> Option<ProjectFolder> {
        let home = self.home.upgrade()?;
        home.read(cx).tree.folder(&self.folder).cloned()
    }

    fn change(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl Fn(&mut spectrum_core::folders::ProjectFolders) + Send + 'static,
    ) {
        if let Some(home) = self.home.upgrade() {
            home.update(cx, |home, cx| home.change_tree(window, cx, f));
        }
        cx.notify();
    }

    fn colour(&self, colour: Option<FolderColour>, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.folder.clone();
        self.change(window, cx, move |t| t.set_colour(&id, colour));
    }

    fn mark(&self, mark: FolderMark, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.folder.clone();
        self.change(window, cx, move |t| t.set_mark(&id, mark.clone()));
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(home) = self.home.upgrade() {
            home.update(cx, |home, cx| home.close_sheet(window, cx));
        }
    }

    fn colour_row(
        &self,
        f: &ProjectFolder,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let choices = std::iter::once(None).chain(FolderColour::ALL.into_iter().map(Some));
        div()
            .flex()
            .justify_center()
            .gap(px(10.))
            .children(choices.enumerate().map(|(ix, colour)| {
                let on = f.colour == colour;
                let tint = folder_tint(theme, colour);
                let ring = if on { theme.text } else { theme.border };
                div()
                    .id(("colour", ix))
                    .size(px(26.))
                    .rounded_full()
                    .border_2()
                    .border_color(ring)
                    .p(px(2.))
                    .cursor_pointer()
                    .child(
                        div()
                            .size_full()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .map(|d| match colour {
                                // No colour: the plain folder's blue as an outline, with its folder icon
                                None => d.border_1().border_color(tint).child(icon(
                                    SpectrumIcon::Folder,
                                    11.,
                                    tint,
                                )),
                                Some(_) => d.bg(tint).when(on, |d| {
                                    d.child(icon(
                                        SpectrumIcon::Check,
                                        11.,
                                        spectrum_theme::ink_on(tint),
                                    ))
                                }),
                            }),
                    )
                    .icon_label(tr(cx, colour_name(colour)))
                    .aria_selected(on)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.colour(colour, window, cx)),
                    )
            }))
    }

    fn choice(
        id: (&'static str, usize),
        on: bool,
        theme: &SpectrumTheme,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let hover = theme.bg_hover;
        div()
            .id(id)
            .size(px(34.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .cursor_pointer()
            .when(on, |d| {
                d.bg(theme.accent_soft)
                    .border_1()
                    .border_color(theme.accent)
            })
            .when(!on, |d| d.hover(move |s| s.bg(hover)))
    }

    fn symbols(
        &self,
        f: &ProjectFolder,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tint = folder_tint(theme, f.colour);
        let mut ix = 0;
        let mut sections = Vec::new();
        for (category, names) in FOLDER_SYMBOLS {
            let mut cells = Vec::new();
            for name in *names {
                let on = f.symbol.as_deref() == Some(*name);
                let symbol = (*name).to_owned();
                cells.push(
                    Self::choice(("symbol", ix), on, theme)
                        .child(folder_symbol(
                            name,
                            18.,
                            if on { tint } else { theme.text_secondary },
                        ))
                        .icon_label(name.replace('.', " "))
                        .aria_selected(on)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.mark(FolderMark::Symbol(symbol.clone()), window, cx);
                        })),
                );
                ix += 1;
            }
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_tertiary)
                            .child(symbol_group(category, cx).to_uppercase()),
                    )
                    .child(div().flex().flex_wrap().gap(px(2.)).children(cells)),
            );
        }
        div()
            .id("symbols")
            .h(px(260.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(sections)
            .into_any_element()
    }

    fn emoji(
        &self,
        f: &ProjectFolder,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let typed = self.typed.read(cx).value().trim().to_owned();
        let bad = !typed.is_empty() && !is_folder_emoji(&typed);
        let cells = EMOJI.iter().enumerate().map(|(ix, e)| {
            let on = f.emoji.as_deref() == Some(*e);
            let value = (*e).to_owned();
            Self::choice(("emoji", ix), on, theme)
                .text_size(px(19.))
                .child(*e)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.mark(FolderMark::Emoji(value.clone()), window, cx);
                }))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(RADIUS_CONTROL))
                    .bg(theme.bg_subtle)
                    .border_1()
                    .border_color(if bad { theme.red } else { theme.border })
                    .text_size(px(13.))
                    .child(Input::new(&self.typed).appearance(false)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(if bad {
                        theme.red_text()
                    } else {
                        theme.text_tertiary
                    })
                    .child(tr(cx, if bad { K::NotOneEmoji } else { VIEWER })),
            )
            .child(div().flex().flex_wrap().gap(px(2.)).children(cells))
            .into_any_element()
    }
}

impl Render for CustomiseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let Some(f) = self.folder(cx) else {
            return div().into_any_element();
        };
        let tint = folder_tint(&theme, f.colour);
        let preview = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .size(px(88.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(18.))
                    .bg(tint.opacity(0.09))
                    .border_1()
                    .border_color(tint.opacity(0.28))
                    .child(folder_badge(&theme, &f, 56.)),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(f.name.clone()),
            );
        let marked = f.symbol.is_some() || f.emoji.is_some();
        let picker = if self.emoji_open {
            self.emoji(&f, &theme, cx)
        } else {
            self.symbols(&f, &theme, cx)
        };
        let home = self.home.clone();
        let dismiss = move |window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(home) = home.upgrade() {
                home.update(cx, |home, cx| home.close_sheet(window, cx));
            }
        };
        let _ = window;
        sheet(
            "customise-sheet",
            &theme,
            480.,
            tr(cx, K::CustomiseFolder),
            dismiss,
            div()
                .track_focus(&self.focus_handle)
                .child(
                    div()
                        .px(px(20.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(preview)
                        .child(self.colour_row(&f, &theme, cx))
                        .child(picker),
                )
                .child(sheet_actions([
                    PillButton::secondary("customise-clear", tr(cx, K::Clear))
                        .disabled(!marked)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.mark(FolderMark::None, window, cx);
                        }))
                        .into_any_element(),
                    PillButton::secondary(
                        "customise-switch",
                        tr(
                            cx,
                            if self.emoji_open {
                                K::Symbols
                            } else {
                                K::Emoji
                            },
                        ),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.emoji_open = !this.emoji_open;
                        if this.emoji_open {
                            this.typed.update(cx, |i, cx| i.focus(window, cx));
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                    PillButton::primary("customise-done", tr(cx, K::Done))
                        .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                        .into_any_element(),
                ])),
        )
        .into_any_element()
    }
}
