//! Drawing the To-dos tab in Blueprint 8's language: a calm add field and search, the Open / Done / All strip with
//! counts, rows with a coloured dot and a mono place tag, group titles with their colour, starter chips, and the
//! marks from the files.

use super::{DraggedTodo, SOURCE, TodosPanel};
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use spectrum_core::todos::{
    self as core, LineLink, PICKER_HUES, STARTER_GROUPS, Show, Todo, TodoLink, group_of,
    ordered_groups,
};
use spectrum_i18n::research::Key as K;
use spectrum_theme::{SidebarTab, SpectrumTheme, editor_font_family};
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::menu::{MenuButton, MenuEntry, MenuItem};
use spectrum_ui::{Icon, IconButton, Segmented, SpectrumIcon, dot, icon, more_dots, tr, tr_fill};

/// A quiet rounded field holding an input (the plan's control: 10 px radius, hairline).
pub(super) fn field(theme: &SpectrumTheme, input: &gpui_kit::Entity<InputState>) -> gpui_kit::Div {
    div()
        .flex_1()
        .min_w_0()
        .h(px(28.))
        .px(px(4.))
        .flex()
        .items_center()
        .rounded(px(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(12.))
        .child(Input::new(input).appearance(false))
}

pub(super) fn small(text: impl Into<SharedString>, colour: Hsla) -> gpui_kit::Div {
    div()
        .text_size(px(11.))
        .text_color(colour)
        .child(text.into())
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The group colours' names, in `HUE_NAMES`' order.
const HUE_KEYS: [K; 11] = [
    K::TodoHueRed,
    K::TodoHueOrange,
    K::TodoHueAmber,
    K::TodoHueYellow,
    K::TodoHueGreen,
    K::TodoHueMint,
    K::TodoHueTeal,
    K::TodoHueCyan,
    K::TodoHueBlue,
    K::TodoHueIndigo,
    K::TodoHuePurple,
];

/// What a row says a line link points at (core's `range_label`, in the UI's words): `main.tex:33`, or for a
/// range its line or lines and its words, or that they were removed (here) or changed (elsewhere) since.
fn range_label(
    name: &str,
    link: &LineLink,
    start: u32,
    end_line: Option<u32>,
    found: bool,
    cx: &gpui_kit::App,
) -> String {
    let Some(range) = &link.range else {
        return format!("{name}:{start}");
    };
    let end = end_line.unwrap_or(start);
    let quoted = core::quote_of(&range.text);
    let words = quoted.trim_start_matches('“').trim_end_matches('”');
    let key = match (end > start, found, link.removed) {
        (false, true, _) => K::TodoLinkLine,
        (true, true, _) => K::TodoLinkLines,
        (false, false, true) => K::TodoLinkLineRemoved,
        (true, false, true) => K::TodoLinkLinesRemoved,
        (false, false, false) => K::TodoLinkLineChanged,
        (true, false, false) => K::TodoLinkLinesChanged,
    };
    tr_fill(
        cx,
        key,
        &[
            ("name", &name),
            ("line", &start),
            ("start", &start),
            ("end", &end),
            ("words", &words),
        ],
    )
}

/// The list's line when it shows nothing (core's `empty_text`, in the UI's words).
fn empty_text(total: usize, show: Show, search: &str, cx: &gpui_kit::App) -> String {
    if total == 0 {
        tr(cx, K::TodoEmptyNone).to_owned()
    } else if !search.is_empty() {
        tr_fill(cx, K::TodoEmptySearch, &[("search", &search)])
    } else if show == Show::Done {
        tr(cx, K::TodoEmptyDone).to_owned()
    } else {
        tr(cx, K::TodoEmptyAllDone).to_owned()
    }
}

impl TodosPanel {
    /// What a row says its link points at, and what the search finds it by.
    pub(super) fn link_label(&self, todo: &Todo, cx: &gpui_kit::App) -> Option<String> {
        let store = self.store.read(cx);
        Some(match todo.link.as_ref()? {
            TodoLink::Line(l) => {
                let (line, end, found) = store.where_is(l);
                range_label(name_of(&l.file), l, line, end, found, cx)
            }
            TodoLink::Page { doc, page, .. } => {
                if self.main_file.as_deref() == Some(doc.as_str()) {
                    tr_fill(cx, K::TodoPage, &[("page", page)])
                } else {
                    let name = name_of(doc);
                    let stem = name.strip_suffix(".tex").unwrap_or(name);
                    tr_fill(cx, K::TodoFilePage, &[("name", &stem), ("page", page)])
                }
            }
            TodoLink::Key { key, .. } => key.clone(),
            TodoLink::Other(_) => return None,
        })
    }

    fn head(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let store = self.store.read(cx);
        let groups = store.groups().clone();
        let counts = store.counts();
        let target = Some(self.add_to.clone()).filter(|g| groups.contains_key(g));
        let tint = theme.sidebar_tab(SidebarTab::Todos);
        let group_menu = (!groups.is_empty()).then(|| {
            let me = cx.entity().downgrade();
            let chosen = target.clone();
            let list: Vec<(String, String)> = ordered_groups(&groups)
                .into_iter()
                .map(|(id, g)| (id.clone(), g.name.clone()))
                .collect();
            let entries: Vec<MenuEntry> =
                std::iter::once((String::new(), tr(cx, K::TodoNoGroup).to_owned()))
                    .chain(list)
                    .map(|(id, name)| {
                        let me = me.clone();
                        let on = chosen.as_deref().unwrap_or("") == id;
                        MenuEntry::Item(MenuItem::new(name).checked(on).on_click(move |_, cx| {
                            let id = id.clone();
                            let _ = me.update(cx, |this, cx| {
                                this.add_to = id;
                                cx.notify();
                            });
                        }))
                    })
                    .collect();
            MenuButton::new(
                "todo-add-to",
                icon(
                    SpectrumIcon::Folder,
                    14.,
                    if chosen.is_some() {
                        tint.fg
                    } else {
                        theme.text_tertiary
                    },
                ),
            )
            .label(tr(cx, K::TodoChooseGroup))
            .heading(tr(cx, K::TodoAddTo))
            .items(entries)
        });
        let placeholder = target.as_ref().map_or_else(
            || tr(cx, K::TodoAddPlaceholder).to_owned(),
            |g| tr_fill(cx, K::TodoAddToGroup, &[("group", &groups[g].name)]),
        );
        if placeholder != self.add_placeholder {
            self.add_placeholder.clone_from(&placeholder);
            self.add_input
                .update(cx, |i, cx| i.set_placeholder(placeholder, window, cx));
        }
        let show = match self.show {
            Show::Open => 0,
            Show::Done => 1,
            Show::All => 2,
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(field(theme, &self.add_input))
                    .children(group_menu)
                    .child(
                        IconButton::plain("todo-add", SpectrumIcon::Insert, theme)
                            .tooltip(tr(cx, K::TodoAddTip))
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .pl(px(9.))
                    .pr(px(4.))
                    .gap(px(2.))
                    .rounded(px(10.))
                    .bg(theme.bg_subtle)
                    .text_size(px(12.))
                    .child(search_icon(theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.search).appearance(false)),
                    ),
            )
            .child(
                Segmented::new("todo-show")
                    .fill()
                    .item(tr(cx, K::TodoShowOpen))
                    .item(tr(cx, K::TodoShowDone))
                    .item(tr(cx, K::TodoShowAll))
                    .count(0, counts.open)
                    .count(1, counts.done)
                    .count(2, counts.all)
                    .selected(show)
                    .on_select(cx.listener(|this, ix: &usize, _, cx| {
                        this.show = [Show::Open, Show::Done, Show::All][*ix];
                        cx.notify();
                    })),
            )
    }

    /// A title that folds what is under it away, with its colour and count.
    fn fold_title(
        &self,
        key: &str,
        label: String,
        count: usize,
        hue: Option<Hsla>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let folded = self.folded.contains(key);
        let key = key.to_owned();
        let hover = theme.bg_hover;
        div()
            .id(SharedString::from(format!("todo-fold-{key}")))
            .flex_1()
            .min_w_0()
            .h(px(24.))
            .px(px(4.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .children(hue.map(|h| dot(h, 8.)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .font_family(editor_font_family())
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(count.to_string()),
            )
            .child(div().flex_1())
            .child(icon(
                if folded {
                    SpectrumIcon::ChevronRight
                } else {
                    SpectrumIcon::ChevronDown
                },
                12.,
                theme.text_tertiary,
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.folded.remove(&key) {
                    this.folded.insert(key.clone());
                }
                cx.notify();
            }))
    }

    fn group_menu(
        &self,
        id: &str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let groups = self.store.read(cx).groups().clone();
        let ordered: Vec<String> = ordered_groups(&groups)
            .into_iter()
            .map(|(i, _)| i.clone())
            .collect();
        let first = ordered.first() == Some(&id.to_owned());
        let last = ordered.last() == Some(&id.to_owned());
        let hue = core::group_hues(&groups).get(id).copied();
        let colours: Vec<(usize, Hsla)> = PICKER_HUES
            .iter()
            .map(|&h| (h, theme.todo_hue(h)))
            .collect();
        let me = cx.entity().downgrade();
        let id = id.to_owned();
        let name = groups.get(&id).map(|g| g.name.clone()).unwrap_or_default();
        let act = |f: fn(&mut TodosPanel, &str, &mut Window, &mut Context<TodosPanel>)| {
            let (me, id) = (me.clone(), id.clone());
            move |window: &mut Window, cx: &mut gpui_kit::App| {
                let _ = me.update(cx, |this, cx| f(this, &id, window, cx));
            }
        };
        let mut menu = MenuButton::new(
            SharedString::from(format!("todo-group-menu-{id}")),
            more_dots(theme.text_tertiary),
        )
        .label(tr(cx, K::TodoGroupActions))
        .heading(name)
        .item(MenuItem::new(tr(cx, K::TodoRename)).on_click(act(TodosPanel::begin_naming)))
        .item(
            MenuItem::new(tr(cx, K::TodoMoveUp))
                .disabled(first)
                .on_click(act(|t, id, _, cx| t.move_group(id, -1, cx))),
        )
        .item(
            MenuItem::new(tr(cx, K::TodoMoveDown))
                .disabled(last)
                .on_click(act(|t, id, _, cx| t.move_group(id, 1, cx))),
        )
        .separator()
        .heading(tr(cx, K::TodoColour));
        for &(h, colour) in &colours {
            let me = me.clone();
            let id = id.clone();
            menu = menu.item(
                MenuItem::new(tr(cx, HUE_KEYS[h]))
                    .swatch(colour)
                    .checked(hue == Some(h))
                    .on_click(move |_, cx| {
                        let _ = me.update(cx, |this, cx| this.colour_group(&id, h, cx));
                    }),
            );
        }
        menu.separator().item(
            MenuItem::new(tr(cx, K::TodoDeleteGroup))
                .destructive()
                .on_click(act(TodosPanel::delete_group)),
        )
    }

    fn name_field(&self, theme: &SpectrumTheme) -> Option<AnyElement> {
        let naming = self.naming.as_ref()?;
        Some(
            div()
                .flex()
                .child(field(theme, &naming.input).border_color(theme.accent))
                .into_any_element(),
        )
    }

    /// A zone a dragged to-do can land in: `""` the top, else a group.
    fn zone(
        zone: &str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let lit = theme.sidebar_tab(SidebarTab::Todos).active;
        let key = zone.to_owned();
        div()
            .id(SharedString::from(format!("todo-zone-{zone}")))
            .flex()
            .flex_col()
            .gap(px(1.))
            .rounded(px(10.))
            .drag_over::<DraggedTodo>(move |s, _, _, _| s.bg(lit))
            .on_drop(cx.listener(move |this, dragged: &DraggedTodo, window, cx| {
                this.dropped(dragged, &key, window, cx);
            }))
    }

    #[allow(clippy::too_many_lines, reason = "the tab's sections in order")]
    fn items(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let needle = self.needle(cx);
        self.row_bounds.borrow_mut().clear();
        let shown = self.shown(cx);
        let (mine, groups, source, loaded) = {
            let s = self.store.read(cx);
            (
                s.mine().to_vec(),
                s.groups().clone(),
                s.source().to_vec(),
                s.is_loaded(),
            )
        };
        let counts = core::counts(&mine, source.len());
        let hues = core::todo_hues(&mine, &groups);
        let by_group = core::group_hues(&groups);
        let shown_source: Vec<_> = if self.show == Show::Done {
            Vec::new()
        } else {
            source
                .iter()
                .filter(|s| {
                    needle.is_empty()
                        || s.text.to_lowercase().contains(&needle)
                        || s.file.to_string_lossy().to_lowercase().contains(&needle)
                })
                .cloned()
                .collect()
        };
        let done_ids: Vec<String> = shown
            .iter()
            .filter(|t| t.done)
            .map(|t| t.id.clone())
            .collect();
        let ungrouped: Vec<&Todo> = shown
            .iter()
            .filter(|t| group_of(t, &groups).is_empty())
            .collect();
        let dragging_grouped = cx.has_active_drag();
        let search = self.search.read(cx).value().trim().to_owned();
        let empty = (loaded && shown.is_empty() && shown_source.is_empty())
            .then(|| empty_text(counts.all, self.show, &search, cx));
        let starters: Vec<&str> = STARTER_GROUPS
            .iter()
            .copied()
            .filter(|n| core::group_named(&groups, n).is_none())
            .collect();
        let offer = self.naming.as_ref().is_some_and(|n| n.id.is_empty())
            || groups
                .values()
                .all(|g| STARTER_GROUPS.contains(&g.name.as_str()));
        let starter_card = needle.is_empty() && loaded && offer && !starters.is_empty();
        let mut body: Vec<AnyElement> = Vec::new();
        let empty_in_card =
            empty.is_some() && starter_card && groups.is_empty() && ungrouped.is_empty();
        if let Some(text) = empty.clone().filter(|_| !empty_in_card) {
            body.push(
                small(text, theme.text_tertiary)
                    .px(px(4.))
                    .py(px(6.))
                    .into_any_element(),
            );
        }
        if !ungrouped.is_empty() || dragging_grouped {
            let rows: Vec<AnyElement> = ungrouped
                .iter()
                .map(|t| self.row(t, hues.get(&t.id).copied(), theme, cx))
                .collect();
            let hint = ungrouped.is_empty().then(|| {
                small(tr(cx, K::TodoDropNoGroup), theme.text_tertiary)
                    .px(px(4.))
                    .py(px(6.))
            });
            body.push(
                Self::zone("", theme, cx)
                    .children(rows)
                    .children(hint)
                    .into_any_element(),
            );
        }
        for (id, g) in ordered_groups(&groups) {
            let in_group: Vec<&Todo> = shown
                .iter()
                .filter(|t| group_of(t, &groups) == id)
                .collect();
            if in_group.is_empty() && (!needle.is_empty() || self.show == Show::Done) {
                continue;
            }
            let title: AnyElement = match self.naming.as_ref().filter(|n| &n.id == id) {
                Some(_) => self
                    .name_field(theme)
                    .unwrap_or_else(|| div().into_any_element()),
                None => div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(self.fold_title(
                        id,
                        g.name.clone(),
                        in_group.len(),
                        by_group.get(id).map(|h| theme.todo_hue(*h)),
                        theme,
                        cx,
                    ))
                    .child(self.group_menu(id, theme, cx))
                    .into_any_element(),
            };
            let mut zone = Self::zone(id, theme, cx).pt(px(4.)).child(title);
            if !self.folded.contains(id) {
                if in_group.is_empty() {
                    let any = mine.iter().any(|t| group_of(t, &groups) == id);
                    zone = zone.child(
                        small(
                            tr(
                                cx,
                                if any {
                                    K::TodoNothingOpen
                                } else {
                                    K::TodoNothingYet
                                },
                            ),
                            theme.text_tertiary,
                        )
                        .px(px(4.))
                        .py(px(4.)),
                    );
                } else {
                    for t in in_group {
                        zone = zone.child(self.row(t, hues.get(&t.id).copied(), theme, cx));
                    }
                }
            }
            body.push(zone.into_any_element());
        }
        if !done_ids.is_empty() {
            body.push(
                pill("todo-clear-done", tr(cx, K::TodoClearDone), theme)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.delete(&done_ids, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        if needle.is_empty() && loaded {
            let mut new_group = div().flex().flex_col().gap(px(6.)).pt(px(4.));
            if starter_card {
                let taken = core::loose_hues(&mine, &groups);
                let chips = starters.iter().map(|name| {
                    let colour = theme.todo_hue(
                        core::hue_of(core::new_group(&groups, name, &taken).hue).unwrap_or(0),
                    );
                    let name = (*name).to_owned();
                    pill(
                        SharedString::from(format!("todo-starter-{name}")),
                        name.clone(),
                        theme,
                    )
                    .child(dot(colour, 7.))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.name_group(&name, "", window, cx) {
                            this.naming = None;
                        }
                    }))
                });
                new_group = new_group.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(8.))
                        .rounded(px(12.))
                        .bg(theme.bg_subtle)
                        .children(
                            empty
                                .filter(|_| empty_in_card)
                                .map(|t| small(t, theme.text_secondary)),
                        )
                        .child(
                            small(tr(cx, K::TodoStarterGroups), theme.text_tertiary)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(div().flex().flex_wrap().gap(px(4.)).children(chips)),
                );
            }
            new_group = match self.naming.as_ref().filter(|n| n.id.is_empty()) {
                Some(_) => new_group.children(self.name_field(theme)),
                None => new_group.child(
                    pill("todo-new-group", tr(cx, K::TodoNewGroup), theme)
                        .child(icon(SpectrumIcon::FolderPlus, 13., theme.text_secondary))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.begin_naming("", window, cx)),
                        ),
                ),
            };
            body.push(new_group.into_any_element());
        }
        if !shown_source.is_empty() {
            let mut section = div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .pt(px(6.))
                .border_t_1()
                .border_color(theme.border)
                .child(div().flex().child(self.fold_title(
                    SOURCE,
                    tr(cx, K::TodoFromComments).into(),
                    shown_source.len(),
                    None,
                    theme,
                    cx,
                )));
            if !self.folded.contains(SOURCE) {
                section = section.child(
                    small(tr(cx, K::TodoFromCommentsHelp), theme.text_tertiary)
                        .px(px(4.))
                        .pb(px(4.)),
                );
                for (ix, s) in shown_source.into_iter().enumerate() {
                    section = section.child(Self::source_row(ix, &s, theme, cx));
                }
            }
            body.push(section.into_any_element());
        }
        div()
            .id("todo-items")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(body)
    }
}

/// A pill button in the plan's control style (outline, rounded, 11.5 px).
pub(super) fn pill(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (hover, pressed) = (theme.bg_hover, theme.bg_selected);
    div()
        .id(id)
        .flex_none()
        .h(px(24.))
        .px(px(9.))
        .flex()
        // an icon given after the words is drawn before them
        .flex_row_reverse()
        .justify_start()
        .items_center()
        .gap(px(5.))
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .cursor_pointer()
        .child(label.into())
}

impl Render for TodosPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        div()
            .id("todos")
            .track_focus(&self.focus_handle)
            .tab_index(0)
            .key_context("Todos")
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" && this.escape(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                this.on_key(e, window, cx);
            }))
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.head(&theme, window, cx))
            .child(self.items(&theme, cx))
    }
}

/// The search field's line icon, drawn in front of the input.
pub(super) fn search_icon(theme: &SpectrumTheme) -> impl IntoElement {
    icon(Icon::from(SpectrumIcon::Search), 13., theme.text_tertiary)
}
