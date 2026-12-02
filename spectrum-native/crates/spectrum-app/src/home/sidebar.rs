//! Home's sidebar (Blueprint 4): Home and All Projects, the nested folder tree with counts (each
//! folder can be closed, and takes dropped projects), Tags with their colour dots, GitHub and Archived,
//! and Templates · Typst Universe and Settings with the version at the foot.

use super::content::Dragged;
use super::{HomeView, Place};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Stateful,
    Styled, div, prelude::*, px,
};
use spectrum_core::folders::{FolderColour, ProjectFolder, tag_colour};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::IconLabel as _;
use spectrum_ui::menu::{ContextMenuExt, PopupMenuItem};
use spectrum_ui::{SpectrumIcon, dot, folder_symbol, icon, pastel, tr};

const WIDTH: f32 = 248.;
const INDENT: f32 = 14.;

/// A folder's colour as the calm pastel it is drawn in; no colour is the Home blue (2.8's light blue
/// folder).
pub(crate) fn folder_tint(theme: &SpectrumTheme, colour: Option<FolderColour>) -> Hsla {
    let slot = match colour {
        None => ToolbarSlot::Grammar,
        Some(FolderColour::Red) => ToolbarSlot::Insert,
        Some(FolderColour::Orange) => ToolbarSlot::Figure,
        Some(FolderColour::Yellow) => ToolbarSlot::Table,
        Some(FolderColour::Green) => ToolbarSlot::Diagram,
        Some(FolderColour::Blue) => ToolbarSlot::Insights,
        Some(FolderColour::Purple) => ToolbarSlot::Assistant,
        Some(FolderColour::Grey) => return theme.text_tertiary,
    };
    pastel(theme, slot)
}

/// A tag colour name (2.8's seven) as its pastel.
pub(crate) fn tag_tint(theme: &SpectrumTheme, name: &str) -> Hsla {
    let slot = match name {
        "green" => ToolbarSlot::Diagram,
        "orange" => ToolbarSlot::Figure,
        "red" => ToolbarSlot::Insert,
        "yellow" => ToolbarSlot::Table,
        "purple" => ToolbarSlot::Assistant,
        "teal" => ToolbarSlot::Jyutping,
        _ => ToolbarSlot::Grammar,
    };
    pastel(theme, slot)
}

/// Finder's names for the tag colours, as 2.8's menu lists them.
pub(crate) fn tag_colour_name(name: &str) -> K {
    match name {
        "green" => K::TagGreen,
        "orange" => K::TagOrange,
        "red" => K::TagRed,
        "yellow" => K::TagYellow,
        "purple" => K::TagPurple,
        "teal" => K::TagTeal,
        _ => K::TagBlue,
    }
}

/// A large folder: the line folder in its colour with its symbol or emoji inside, as 2.8's folders wear
/// them (Customise Folder's preview).
pub(crate) fn folder_badge(theme: &SpectrumTheme, f: &ProjectFolder, size: f32) -> AnyElement {
    let tint = folder_tint(theme, f.colour);
    let mark = size * 0.36;
    let inner: Option<AnyElement> = if let Some(emoji) = &f.emoji {
        Some(
            div()
                .text_size(px(mark))
                .line_height(px(mark))
                .child(emoji.clone())
                .into_any_element(),
        )
    } else {
        f.symbol
            .as_deref()
            .map(|s| folder_symbol(s, mark, tint).into_any_element())
    };
    div()
        .relative()
        .size(px(size))
        .child(icon(SpectrumIcon::Folder, size, tint))
        .children(inner.map(|inner| {
            div()
                .absolute()
                .inset_0()
                .pt(px(size * 0.12))
                .flex()
                .items_center()
                .justify_center()
                .child(inner)
        }))
        .into_any_element()
}

/// A folder's glyph: its emoji, its symbol, or the line folder, in its colour.
pub(crate) fn folder_glyph(theme: &SpectrumTheme, f: &ProjectFolder, size: f32) -> AnyElement {
    let tint = folder_tint(theme, f.colour);
    if let Some(emoji) = &f.emoji {
        div()
            .flex_none()
            .w(px(size))
            .text_size(px(size * 0.9))
            .line_height(px(size))
            .child(emoji.clone())
            .into_any_element()
    } else if let Some(symbol) = &f.symbol {
        folder_symbol(symbol, size, tint).into_any_element()
    } else {
        icon(SpectrumIcon::Folder, size, tint).into_any_element()
    }
}

fn row(id: impl Into<SharedString>, theme: &SpectrumTheme, active: bool) -> Stateful<Div> {
    let hover = theme.bg_hover;
    div()
        .id(id.into())
        .flex_none()
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .text_size(px(13.))
        .cursor_pointer()
        .map(|d| {
            if active {
                // Blueprint 4's `.mk-file.on`: the Files rose at 13%, as the workspace's open file
                d.bg(theme.sidebar_tab(spectrum_theme::SidebarTab::Files).active)
                    .text_color(theme.text)
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                d.text_color(theme.text_secondary)
                    .hover(move |s| s.bg(hover))
            }
        })
}

fn label(text: impl Into<SharedString>) -> Div {
    div().flex_1().min_w_0().truncate().child(text.into())
}

fn count(theme: &SpectrumTheme, n: usize) -> Div {
    div()
        .flex_none()
        .text_size(px(11.))
        .text_color(theme.text_tertiary)
        .child(n.to_string())
}

fn heading(theme: &SpectrumTheme, text: &'static str) -> Div {
    div()
        .flex_none()
        .mt(px(10.))
        .mb(px(2.))
        .px(px(8.))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_tertiary)
        .child(text)
}

impl HomeView {
    /// A row that takes dropped projects and folders into `folder` (`None`: Home's top).
    fn drop_into(
        &self,
        el: Stateful<Div>,
        folder: Option<String>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let over = theme.accent_soft;
        el.drag_over::<Dragged>(move |s, _, _, _| s.bg(over))
            .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                this.move_items(dragged.items.clone(), folder.clone(), window, cx);
            }))
    }

    fn folder_rows(
        &self,
        parent: Option<&str>,
        depth: usize,
        theme: &SpectrumTheme,
        counts: &std::collections::HashMap<String, usize>,
        cx: &mut Context<Self>,
        out: &mut Vec<AnyElement>,
    ) {
        let children: Vec<ProjectFolder> =
            self.tree.children(parent).into_iter().cloned().collect();
        for f in children {
            let has_children = !self.tree.children(Some(&f.id)).is_empty();
            let open = !self.prefs.closed_folders.contains(&f.id);
            let active = self.place == Place::Home(Some(f.id.clone()));
            #[allow(clippy::cast_precision_loss)]
            let indent = depth as f32 * INDENT;
            let (id, toggle_id) = (f.id.clone(), f.id.clone());
            let disclosure = div()
                .id(SharedString::from(format!("toggle-{}", f.id)))
                .flex_none()
                .size(px(12.))
                .when(has_children, |d| {
                    d.child(icon(
                        if open {
                            SpectrumIcon::ChevronDown
                        } else {
                            SpectrumIcon::ChevronRight
                        },
                        12.,
                        theme.text_tertiary,
                    ))
                    .icon_label(tr(
                        cx,
                        if open {
                            K::CollapseFolder
                        } else {
                            K::ExpandFolder
                        },
                    ))
                    .aria_expanded(open)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let closed = &mut this.prefs.closed_folders;
                        if let Some(ix) = closed.iter().position(|c| *c == toggle_id) {
                            closed.remove(ix);
                        } else {
                            closed.push(toggle_id.clone());
                        }
                        this.save_prefs(cx);
                        cx.notify();
                    }))
                });
            let menu_folder = f.clone();
            let el = row(format!("folder-{}", f.id), theme, active)
                .pl(px(4. + indent))
                .child(disclosure)
                .child(folder_glyph(theme, &f, 15.))
                .child(label(f.name.clone()))
                .child(count(theme, counts.get(&f.id).copied().unwrap_or(0)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_folder(Some(id.clone()), cx);
                }));
            let el = self.drop_into(el, Some(f.id.clone()), theme, cx);
            let entity = cx.entity();
            out.push(
                el.context_menu(move |menu, window, cx| {
                    HomeView::folder_menu(&entity, &menu_folder, menu, window, cx)
                })
                .into_any_element(),
            );
            if has_children && open {
                self.folder_rows(Some(&f.id), depth + 1, theme, counts, cx, out);
            }
        }
    }

    pub(super) fn sidebar(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let live: Vec<&str> = self
            .projects
            .iter()
            .filter(|p| !p.archived)
            .map(|p| p.id.as_str())
            .collect();
        let counts = self.tree.counts(live.iter().copied());
        let archived = self.projects.iter().filter(|p| p.archived).count();
        let blue = pastel(theme, ToolbarSlot::Grammar);
        let indigo = pastel(theme, ToolbarSlot::Tools);

        let home = row("nav-home", theme, self.place == Place::Home(None))
            .child(icon(SpectrumIcon::Home, 15., blue))
            .child(label(tr(cx, K::PlaceHome)))
            .on_click(cx.listener(|this, _, _, cx| this.open_folder(None, cx)));
        let home = self.drop_into(home, None, theme, cx);
        let entity = cx.entity();
        let home = home.context_menu(move |menu, window, cx| {
            menu.item(PopupMenuItem::new(tr(cx, K::CmdNewFolder)).on_click({
                let entity = entity.clone();
                move |_, window, cx| {
                    entity.update(cx, |this, cx| this.begin_new_folder(None, window, cx));
                }
            }))
            .min_w(px(180.))
            .action_context(window.focused(cx).unwrap_or_else(|| cx.focus_handle()))
        });
        let all = row("nav-all", theme, self.place == Place::All)
            .child(icon(SpectrumIcon::AllProjects, 15., indigo))
            .child(label(tr(cx, K::PlaceAll)))
            .child(count(theme, live.len()))
            .on_click(cx.listener(|this, _, _, cx| this.go(Place::All, cx)));

        let mut folders = Vec::new();
        self.folder_rows(None, 0, theme, &counts, cx, &mut folders);

        let mut tags: Vec<(String, usize)> = Vec::new();
        for p in self.projects.iter().filter(|p| !p.archived) {
            for t in &p.tags {
                match tags.iter_mut().find(|(n, _)| n == t) {
                    Some((_, n)) => *n += 1,
                    None => tags.push((t.clone(), 1)),
                }
            }
        }
        tags.sort_by(|a, b| spectrum_core::folders::by_name(&a.0, &b.0));
        let tag_rows: Vec<AnyElement> = tags
            .into_iter()
            .map(|(tag, n)| {
                let colour = tag_tint(theme, tag_colour(&tag, &self.tag_colours));
                let (go, menu_tag) = (tag.clone(), tag.clone());
                let entity = cx.entity();
                row(
                    format!("tag-{tag}"),
                    theme,
                    self.place == Place::Tag(tag.clone()),
                )
                .child(
                    div()
                        .w(px(15.))
                        .flex()
                        .justify_center()
                        .child(dot(colour, 8.)),
                )
                .child(label(tag))
                .child(count(theme, n))
                .on_click(cx.listener(move |this, _, _, cx| this.go(Place::Tag(go.clone()), cx)))
                .context_menu(move |menu, window, cx| {
                    HomeView::tag_menu(&entity, &menu_tag, menu, window, cx)
                })
                .into_any_element()
            })
            .collect();
        let tags_open = self.prefs.tags_open;
        let tags_heading = heading(theme, tr(cx, K::HeadingTags))
            .id("tags-heading")
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .child(icon(
                if tags_open {
                    SpectrumIcon::ChevronDown
                } else {
                    SpectrumIcon::ChevronRight
                },
                11.,
                theme.text_tertiary,
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.prefs.tags_open = !this.prefs.tags_open;
                this.save_prefs(cx);
                cx.notify();
            }));

        let github = row("nav-github", theme, self.place == Place::GitHub)
            .child(icon(SpectrumIcon::Github, 15., indigo))
            .child(label(tr(cx, K::PlaceGithub)))
            .on_click(cx.listener(|this, _, _, cx| this.go(Place::GitHub, cx)));
        let archive = row("nav-archived", theme, self.place == Place::Archived)
            .child(icon(SpectrumIcon::Archive, 15., theme.text_tertiary))
            .child(label(tr(cx, K::PlaceArchived)))
            .child(count(theme, archived))
            .on_click(cx.listener(|this, _, _, cx| this.go(Place::Archived, cx)));

        let link = |id: &'static str, text: &'static str| {
            let hover = theme.text;
            div()
                .id(id)
                .cursor_pointer()
                .text_color(theme.text_secondary)
                .hover(move |s| s.text_color(hover))
                .child(text)
        };
        let foot =
            div()
                .flex_none()
                .pt(px(6.))
                .border_t_1()
                .border_color(theme.border)
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .child(link("open-templates", tr(cx, K::Templates)).on_click(
                            cx.listener(|this, _, window, cx| this.open_gallery(window, cx)),
                        ))
                        .child(div().text_color(theme.text_tertiary).child("·"))
                        .child(link("open-universe", "Typst Universe").on_click(
                            cx.listener(|this, _, window, cx| this.open_universe(window, cx)),
                        )),
                )
                .child(
                    row("nav-settings", theme, false)
                        .child(icon(SpectrumIcon::Settings, 15., theme.text_tertiary))
                        .child(label(tr(cx, K::SidebarSettings)))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .font_family(spectrum_theme::editor_font_family())
                                .text_color(theme.text_tertiary)
                                .child(crate::VERSION),
                        )
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                        }),
                );

        div()
            .id("home-sidebar")
            .flex_none()
            .w(px(WIDTH))
            .h_full()
            .px(px(8.))
            .pt(px(8.))
            .pb(px(8.))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("home-nav")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(home)
                    .child(all)
                    .child(div().h(px(4.)))
                    .children(folders)
                    .child(tags_heading)
                    .when(tags_open, |d| {
                        d.when(tag_rows.is_empty(), |d| {
                            d.child(
                                div()
                                    .px(px(8.))
                                    .text_size(px(12.))
                                    .text_color(theme.text_tertiary)
                                    .child(tr(cx, K::TagsHint)),
                            )
                        })
                        .children(tag_rows)
                    })
                    .child(heading(theme, tr(cx, K::HeadingSources)))
                    .child(github)
                    .child(archive),
            )
            .child(foot)
    }
}
