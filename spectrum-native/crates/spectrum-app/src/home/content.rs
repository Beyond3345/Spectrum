//! Home's main panel: the open place's title and count, search, sort, Grid | List and the icon-size
//! slider, then its folders and projects as tiles (folders tinted with their colour, projects with the
//! first page of their PDF) or as a list. Projects and folders drag onto folders.

use super::projects::{Item, home_order, list_order, newest_in};
use super::sidebar::{folder_glyph, folder_tint, tag_tint};
use super::{HomeView, Kind, Place, ProjectCard, time_ago};
use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FontWeight, Hsla, ImageSource, IntoElement, ObjectFit,
    ParentElement, Render, SharedString, Styled, Window, div, img, prelude::*, px,
};
use spectrum_core::folders::{self, DateField, HomeSort, Layout, ProjectFolder, SortDir, SortKey};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::menu::{ContextMenuExt, PopupMenuItem};
use spectrum_ui::slider::Slider;
use spectrum_ui::{
    Segmented, SpectrumIcon, dot, icon, icon_menu_button, menu_button, more_dots, panel, pastel,
};
use spectrum_ui::{tr, tr_fill};
use std::time::SystemTime;

/// What is being dragged: projects and folders on their way to a folder.
#[derive(Clone)]
pub(crate) struct Dragged {
    pub items: Vec<folders::Item>,
    pub label: SharedString,
}

/// The chip that follows the pointer while dragging.
struct DragGhost(SharedString);

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        div()
            .px(px(10.))
            .py(px(5.))
            .rounded(px(RADIUS_CONTROL))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_md()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(self.0.clone())
    }
}

/// A project kind's colour: TeX the Figure apricot, Typst the teal, Markdown the Grammar blue.
pub(crate) fn kind_tint(theme: &SpectrumTheme, kind: Kind) -> Hsla {
    pastel(
        theme,
        match kind {
            Kind::Latex => ToolbarSlot::Figure,
            Kind::Typst => ToolbarSlot::Jyutping,
            Kind::Markdown => ToolbarSlot::Grammar,
        },
    )
}

/// The kind's short mark as a soft tag (`TeX`, `Typ`, `MD`).
pub(crate) fn kind_tag(theme: &SpectrumTheme, kind: Kind) -> impl IntoElement {
    let tint = kind_tint(theme, kind);
    div()
        .flex_none()
        .px(px(5.))
        .py(px(1.))
        .rounded(px(5.))
        .bg(tint.opacity(0.12))
        .text_color(theme.words(tint, tint.opacity(0.12)))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(kind.mark())
}

/// `n` things in the UI's language, a whole template for one and for more.
fn count_of(cx: &App, n: usize, one: K, many: K) -> String {
    tr_fill(cx, if n == 1 { one } else { many }, &[("n", &n)])
}

/// A Home folder's sort, as its menu names it.
fn home_sort(sort: HomeSort) -> K {
    match sort {
        HomeSort::Name => K::SortName,
        HomeSort::Updated => K::SortDateChanged,
        HomeSort::Created => K::SortDateCreated,
    }
}

impl HomeView {
    /// What the open place shows, in order, and whether a search is on.
    pub(super) fn items(&self, cx: &App) -> Vec<Item> {
        let query = self.query(cx);
        let live = || self.projects.iter().filter(|p| !p.archived);
        match &self.place {
            Place::Home(at) => {
                let sort = self.prefs.home_view(at.as_deref()).1;
                let field = if sort == HomeSort::Created {
                    DateField::Created
                } else {
                    DateField::Updated
                };
                let all: Vec<&ProjectCard> = live().collect();
                let newest = newest_in(&self.tree, &all, field);
                if query.is_empty() {
                    let here: Vec<&ProjectCard> = all
                        .into_iter()
                        .filter(|p| self.tree.place_of(&p.id) == at.as_deref())
                        .collect();
                    home_order(self.tree.children(at.as_deref()), here, sort, &newest)
                } else {
                    let q = query.to_lowercase();
                    let folders: Vec<&ProjectFolder> = self
                        .tree
                        .folders
                        .iter()
                        .filter(|f| f.name.to_lowercase().contains(&q))
                        .collect();
                    let mut items = home_order(folders, Vec::new(), sort, &newest);
                    items.extend(
                        self.found(&query, false)
                            .into_iter()
                            .map(|p| Item::Project(p.clone())),
                    );
                    items
                }
            }
            Place::GitHub => Vec::new(),
            place => {
                let mut list: Vec<&ProjectCard> = if query.is_empty() {
                    self.projects
                        .iter()
                        .filter(|p| p.archived == (*place == Place::Archived))
                        .collect()
                } else {
                    self.found(&query, *place == Place::Archived)
                };
                if let Place::Tag(tag) = place {
                    list.retain(|p| p.tags.contains(tag));
                }
                if query.is_empty() {
                    list_order(&mut list, &self.prefs);
                }
                list.into_iter().map(|p| Item::Project(p.clone())).collect()
            }
        }
    }

    /// What a drag from `key` carries: the selection when it starts in it.
    fn dragged(&self, key: &folders::Item, name: &str, cx: &App) -> Dragged {
        let items = self.taking(key, cx);
        let label = if items.len() > 1 {
            count_of(cx, items.len(), K::ItemsOne, K::ItemsMany)
        } else {
            name.to_owned()
        };
        Dragged {
            items,
            label: label.into(),
        }
    }

    fn place_title(&self, cx: &App) -> String {
        match &self.place {
            Place::Home(None) => tr(cx, K::PlaceHome).into(),
            Place::Home(Some(id)) => self
                .tree
                .folder(id)
                .map_or_else(|| tr(cx, K::PlaceHome).into(), |f| f.name.clone()),
            Place::All => tr(cx, K::PlaceAll).into(),
            Place::Archived => tr(cx, K::PlaceArchived).into(),
            Place::Tag(tag) => tag.clone(),
            Place::GitHub => tr(cx, K::PlaceGithub).into(),
        }
    }

    /// Home's path to a folder while searching: `Home › Y2T1 › Notes`.
    fn where_is(&self, folder: Option<&str>, cx: &App) -> String {
        std::iter::once(tr(cx, K::PlaceHome).to_owned())
            .chain(self.tree.path(folder).into_iter().map(|f| f.name.clone()))
            .collect::<Vec<_>>()
            .join(" › ")
    }

    fn sort_label(&self) -> K {
        match &self.place {
            Place::Home(at) => home_sort(self.prefs.home_view(at.as_deref()).1),
            _ => match (self.prefs.sort_key, self.prefs.date_field) {
                (SortKey::Name, _) => K::SortName,
                (SortKey::Date, DateField::Updated) => K::SortModified,
                (SortKey::Date, DateField::Created) => K::SortCreated,
            },
        }
    }

    fn set_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        match self.place.clone() {
            Place::Home(at) => {
                let sort = self.prefs.home_view(at.as_deref()).1;
                self.prefs.set_home_view(at.as_deref(), layout, sort);
            }
            _ => self.prefs.layout = layout,
        }
        self.save_prefs(cx);
        cx.notify();
    }

    fn toolbar(
        &self,
        theme: &SpectrumTheme,
        count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let grid = self.layout() == Layout::Grid;
        // 220 px, giving way first in a narrow window so the place's name keeps its room
        let search = div()
            .w(px(220.))
            .flex_shrink(1.)
            .min_w(px(110.))
            .h(px(28.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(RADIUS_CONTROL))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .child(icon(SpectrumIcon::Search, 13., theme.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.search).appearance(false)),
            );
        let entity = cx.entity();
        let place = self.place.clone();
        let prefs = self.prefs.clone();
        let sort = menu_button(
            "home-sort",
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(tr_fill(
                    cx,
                    K::SortBy,
                    &[("sort", &tr(cx, self.sort_label()))],
                ))
                .child(icon(SpectrumIcon::ChevronDown, 11., theme.text_tertiary)),
            move |menu, _, cx| {
                let mut menu = menu.min_w(px(170.));
                if let Place::Home(at) = &place {
                    let (layout, current) = prefs.home_view(at.as_deref());
                    for sort in HomeSort::ALL {
                        let (entity, at) = (entity.clone(), at.clone());
                        menu = menu.item(
                            PopupMenuItem::new(tr(cx, home_sort(sort)))
                                .checked(sort == current)
                                .on_click(move |_, _, cx| {
                                    entity.update(cx, |this, cx| {
                                        this.prefs.set_home_view(at.as_deref(), layout, sort);
                                        this.save_prefs(cx);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                } else {
                    let choices = [
                        (K::SortName, SortKey::Name, prefs.date_field, SortDir::Asc),
                        (
                            K::SortModified,
                            SortKey::Date,
                            DateField::Updated,
                            prefs.sort_dir,
                        ),
                        (
                            K::SortCreated,
                            SortKey::Date,
                            DateField::Created,
                            prefs.sort_dir,
                        ),
                    ];
                    for (label, key, field, dir) in choices {
                        let entity = entity.clone();
                        let checked = prefs.sort_key == key
                            && (key == SortKey::Name || prefs.date_field == field);
                        menu =
                            menu.item(PopupMenuItem::new(tr(cx, label)).checked(checked).on_click(
                                move |_, _, cx| {
                                    entity.update(cx, |this, cx| {
                                        this.prefs.sort_key = key;
                                        this.prefs.date_field = field;
                                        this.prefs.sort_dir = dir;
                                        this.save_prefs(cx);
                                        cx.notify();
                                    });
                                },
                            ));
                    }
                    menu = menu.separator();
                    for (label, dir) in [
                        (K::NewestFirst, SortDir::Desc),
                        (K::OldestFirst, SortDir::Asc),
                    ] {
                        let entity = entity.clone();
                        let checked = prefs.sort_key == SortKey::Date && prefs.sort_dir == dir;
                        menu =
                            menu.item(PopupMenuItem::new(tr(cx, label)).checked(checked).on_click(
                                move |_, _, cx| {
                                    entity.update(cx, |this, cx| {
                                        this.prefs.sort_key = SortKey::Date;
                                        this.prefs.sort_dir = dir;
                                        this.save_prefs(cx);
                                        cx.notify();
                                    });
                                },
                            ));
                    }
                }
                menu
            },
        );
        let layout = Segmented::new("home-layout")
            .icon_item(SpectrumIcon::ViewGrid, tr(cx, K::LayoutGrid))
            .icon_item(SpectrumIcon::ViewList, tr(cx, K::LayoutList))
            .selected(usize::from(!grid))
            .on_select(cx.listener(|this, ix: &usize, _, cx| {
                this.set_layout(if *ix == 0 { Layout::Grid } else { Layout::List }, cx);
            }));
        let collapsed = self.prefs.sidebar_collapsed;
        div()
            .flex_none()
            .h(px(52.))
            .px(px(18.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .when(collapsed, |d| {
                d.child(
                    spectrum_ui::IconButton::plain("show-sidebar", SpectrumIcon::Sidebar, theme)
                        .tooltip(tr(cx, K::ShowTheSidebar))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.prefs.sidebar_collapsed = false;
                            this.save_prefs(cx);
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(110.))
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(self.place_title(cx)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(theme.text_tertiary)
                            .child(count_of(cx, count, K::ItemsOne, K::ItemsMany)),
                    ),
            )
            .when(self.place != Place::GitHub, |d| {
                d.when(grid, |d| {
                    d.child(
                        div()
                            .w(px(84.))
                            .flex()
                            .items_center()
                            .child(Slider::new(&self.icon_size).horizontal()),
                    )
                })
                .child(search)
                .child(sort)
                .child(layout)
            })
    }

    fn date_of(&self, p: &ProjectCard, cx: &App) -> String {
        let created = match &self.place {
            Place::Home(at) => self.prefs.home_view(at.as_deref()).1 == HomeSort::Created,
            _ => {
                self.prefs.sort_key == SortKey::Date && self.prefs.date_field == DateField::Created
            }
        };
        let when = time_ago(
            if created {
                &p.created_at
            } else {
                &p.updated_at
            },
            SystemTime::now(),
        );
        match (created, when.is_empty()) {
            (_, true) => String::new(),
            (true, false) => tr_fill(cx, K::CreatedWhen, &[("when", &when.to_lowercase())]),
            (false, false) => tr_fill(cx, K::UpdatedWhen, &[("when", &when.to_lowercase())]),
        }
    }

    fn project_meta(&self, p: &ProjectCard, searching: bool, cx: &App) -> (String, bool) {
        if p.damaged {
            return (tr(cx, K::NeedsRepair).into(), true);
        }
        if p.missing {
            return (tr(cx, K::FolderMissing).into(), true);
        }
        let mut meta = self.date_of(p, cx);
        if searching {
            let place = self.where_is(self.tree.place_of(&p.id), cx);
            meta = tr_fill(cx, K::MetaIn, &[("meta", &meta), ("place", &place)]);
        }
        (meta, false)
    }

    fn project_tile(
        &self,
        ix: usize,
        p: &ProjectCard,
        theme: &SpectrumTheme,
        searching: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let grid = self.layout() == Layout::Grid;
        let (meta, missing) = self.project_meta(p, searching, cx);
        let meta_colour = if missing {
            theme.red_text()
        } else {
            theme.text_tertiary
        };
        #[allow(clippy::cast_possible_truncation)]
        let scale = self.prefs.icon_size.clamp(0.75, 2.) as f32;
        let width = 176. * scale;
        let thumb: AnyElement = match super::thumbs::of(&p.id, cx) {
            Some(image) => img(ImageSource::Render(image))
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icon(
                    super::kind_icon(p.kind()),
                    if grid { 22. * scale } else { 14. },
                    theme.text_tertiary.opacity(0.6),
                ))
                .into_any_element(),
        };
        let thumb_frame = div()
            .flex_none()
            .overflow_hidden()
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .child(thumb);
        let tags: Vec<AnyElement> = p
            .tags
            .iter()
            .take(3)
            .map(|t| {
                dot(
                    tag_tint(theme, folders::tag_colour(t, &self.tag_colours)),
                    7.,
                )
                .into_any_element()
            })
            .collect();
        let entity = cx.entity();
        let card = p.clone();
        let menu_card = p.clone();
        let more = icon_menu_button(
            SharedString::from(format!("more-{}", p.id)),
            tr(cx, K::ProjectActions),
            div()
                .px(px(4.))
                .py(px(6.))
                .child(more_dots(theme.text_tertiary)),
            move |menu, window, cx| HomeView::project_menu(&entity, &menu_card, menu, window, cx),
        );
        let key = folders::Item::Project(p.id.clone());
        let drag = self.dragged(&key, &p.name, cx);
        let selected = self.selected.contains(&key);
        let ring = self.cursor == Some(ix);
        let entity = cx.entity();
        let ctx_card = p.clone();
        let strong = theme.border_strong;
        let hover = theme.bg_hover;
        let base = div()
            .id(("project", ix))
            .cursor_pointer()
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if this.select_click(&key, e.modifiers(), cx) {
                    this.open_project(&card, window, cx);
                }
            }))
            .on_drag(drag, |d: &Dragged, _, _, cx| {
                cx.new(|_| DragGhost(d.label.clone()))
            });
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(p.name.clone());
        let el = if grid {
            base.w(px(width))
                .p(px(10.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded(px(RADIUS_CARD))
                .bg(if selected {
                    theme.accent_soft
                } else {
                    theme.bg_subtle
                })
                .border_1()
                .border_color(if selected || ring {
                    theme.accent
                } else {
                    theme.border
                })
                .when(!selected, |d| d.hover(move |s| s.border_color(strong)))
                .child(thumb_frame.h(px(width * 0.56)).rounded(px(6.)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(name)
                        .children(tags)
                        .child(kind_tag(theme, p.kind())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(meta_colour)
                                .child(meta),
                        )
                        .child(more),
                )
                .into_any_element()
        } else {
            base.h(px(44.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(px(RADIUS_CONTROL))
                .when(selected, |d| d.bg(theme.accent_soft))
                .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                .when(ring, |d| d.border_1().border_color(theme.accent))
                .child(thumb_frame.w(px(34.)).h(px(26.)).rounded(px(4.)))
                .child(name)
                .children(tags)
                .child(kind_tag(theme, p.kind()))
                .child(
                    div()
                        .w(px(260.))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(meta_colour)
                        .child(meta),
                )
                .child(more)
                .into_any_element()
        };
        div()
            .id(("project-menu", ix))
            .child(el)
            .on_prepaint(self.tile_painted(ix))
            .context_menu(move |menu, window, cx| {
                HomeView::project_menu(&entity, &ctx_card, menu, window, cx)
            })
            .into_any_element()
    }

    fn folder_tile(
        &self,
        ix: usize,
        f: &ProjectFolder,
        count: usize,
        theme: &SpectrumTheme,
        searching: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let grid = self.layout() == Layout::Grid;
        let tint = folder_tint(theme, f.colour);
        #[allow(clippy::cast_possible_truncation)]
        let scale = self.prefs.icon_size.clamp(0.75, 2.) as f32;
        let id = f.id.clone();
        let key = folders::Item::Folder(f.id.clone());
        let drag = self.dragged(&key, &f.name, cx);
        let selected = self.selected.contains(&key);
        let ring = self.cursor == Some(ix);
        let over = theme.accent_soft;
        let drop_id = f.id.clone();
        let sub = if searching {
            let place = self.where_is(f.parent.as_deref(), cx);
            tr_fill(cx, K::InPlace, &[("place", &place)])
        } else {
            tr(cx, K::Folder).to_owned()
        };
        let base = div()
            .id(("folder", ix))
            .cursor_pointer()
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                if this.select_click(&key, e.modifiers(), cx) {
                    this.open_folder(Some(id.clone()), cx);
                }
            }))
            .on_drag(drag, |d: &Dragged, _, _, cx| {
                cx.new(|_| DragGhost(d.label.clone()))
            })
            .drag_over::<Dragged>(move |s, _, _, _| s.bg(over))
            .on_drop(cx.listener(move |this, d: &Dragged, window, cx| {
                this.move_items(d.items.clone(), Some(drop_id.clone()), window, cx);
            }));
        let count_tag = div()
            .flex_none()
            .px(px(6.))
            .py(px(1.))
            .rounded(px(5.))
            .bg(tint.opacity(0.14))
            .text_color(theme.words(tint, tint.opacity(0.14)))
            .text_size(px(11.))
            .child(count_of(cx, count, K::ProjectsOne, K::ProjectsMany));
        let name = div()
            .min_w_0()
            .truncate()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(f.name.clone());
        let entity = cx.entity();
        let menu_folder = f.clone();
        let el = if grid {
            // the project card's size and three rows, so folders and projects line up on a row
            let width = 176. * scale;
            let (menu_entity, more_folder) = (entity.clone(), f.clone());
            let more = icon_menu_button(
                SharedString::from(format!("folder-more-{}", f.id)),
                tr(cx, K::FolderActions),
                div()
                    .px(px(4.))
                    .py(px(6.))
                    .child(more_dots(theme.text_tertiary)),
                move |menu, window, cx| {
                    HomeView::folder_menu(&menu_entity, &more_folder, menu, window, cx)
                },
            );
            let (border, hover) = (tint.opacity(0.28), tint.opacity(0.55));
            base.w(px(width))
                .p(px(10.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded(px(RADIUS_CARD))
                .bg(if selected {
                    theme.accent_soft
                } else {
                    theme.bg_subtle
                })
                .border_1()
                .border_color(if selected || ring {
                    theme.accent
                } else {
                    border
                })
                .when(!selected, |d| d.hover(move |s| s.border_color(hover)))
                .child(
                    div()
                        .flex_none()
                        .h(px(width * 0.56))
                        .rounded(px(6.))
                        .bg(tint.opacity(0.10))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(folder_glyph(theme, f, 34. * scale.sqrt())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(name.flex_1())
                        .child(count_tag),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(theme.text_tertiary)
                                .child(sub),
                        )
                        .child(more),
                )
                .into_any_element()
        } else {
            let hover = theme.bg_hover;
            base.h(px(44.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(px(RADIUS_CONTROL))
                .when(selected, |d| d.bg(theme.accent_soft))
                .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                .when(ring, |d| d.border_1().border_color(theme.accent))
                .child(
                    div()
                        .w(px(34.))
                        .flex()
                        .justify_center()
                        .child(folder_glyph(theme, f, 18.)),
                )
                .child(name.flex_1())
                .child(count_tag)
                .child(
                    div()
                        .w(px(260.))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child(sub),
                )
                .into_any_element()
        };
        div()
            .id(("folder-menu", ix))
            .child(el)
            .on_prepaint(self.tile_painted(ix))
            .context_menu(move |menu, window, cx| {
                HomeView::folder_menu(&entity, &menu_folder, menu, window, cx)
            })
            .into_any_element()
    }

    /// Notes where tile `ix` painted, for the keyboard's grid moves and scrolling (AX3).
    fn tile_painted(
        &self,
        ix: usize,
    ) -> impl FnOnce(gpui_kit::Bounds<gpui_kit::Pixels>, &mut Window, &mut App) + 'static {
        let tiles = self.tiles.clone();
        move |bounds, _, _| {
            let mut tiles = tiles.borrow_mut();
            if tiles.len() <= ix {
                tiles.resize(ix + 1, gpui_kit::Bounds::default());
            }
            tiles[ix] = bounds;
        }
    }

    fn empty(&self, theme: &SpectrumTheme, searching: bool, cx: &App) -> AnyElement {
        let (title, line) = if searching {
            (K::NothingHasName, K::NothingHasNameHint)
        } else {
            match &self.place {
                Place::Home(None) if self.projects.is_empty() => {
                    (K::NoProjectsYet, K::NoProjectsYetHint)
                }
                Place::Home(_) => (K::FolderEmpty, K::FolderEmptyHint),
                Place::Archived => (K::NothingArchived, K::NothingArchivedHint),
                Place::Tag(_) => (K::NoTaggedProject, K::NoTaggedProjectHint),
                // the GitHub view draws its own notes (`github.rs`)
                Place::GitHub => (K::PlaceGithub, K::PlaceGithub),
                Place::All => (K::NoProjectsYet, K::NoProjectsYetShort),
            }
        };
        let (title, line) = if self.place == Place::GitHub && !searching {
            ("", "")
        } else {
            (tr(cx, title), tr(cx, line))
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(icon(
                if self.place == Place::GitHub {
                    SpectrumIcon::Github
                } else {
                    SpectrumIcon::FolderOpen
                },
                30.,
                theme.text_tertiary,
            ))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.text_tertiary)
                    .child(line),
            )
            .into_any_element()
    }

    pub(super) fn content(
        &self,
        theme: &SpectrumTheme,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let items = self.items(cx);
        self.tiles.borrow_mut().clear();
        let searching = !self.query(cx).is_empty();
        let live: Vec<&str> = self
            .projects
            .iter()
            .filter(|p| !p.archived)
            .map(|p| p.id.as_str())
            .collect();
        let counts = self.tree.counts(live);
        let grid = self.layout() == Layout::Grid;
        let tiles: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .map(|(ix, item)| match item {
                Item::Folder(f) => {
                    let n = counts.get(&f.id).copied().unwrap_or(0);
                    self.folder_tile(ix, f, n, theme, searching, cx)
                }
                Item::Project(p) => self.project_tile(ix, p, theme, searching, cx),
            })
            .collect();
        let github = self.place == Place::GitHub;
        let count = if github {
            self.github_count(cx)
        } else {
            items.len()
        };
        let body = if github {
            self.github_body(theme, cx)
        } else if !self.loaded {
            div().flex_1().into_any_element()
        } else if tiles.is_empty() {
            self.empty(theme, searching, cx)
        } else {
            div()
                .id("home-items")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.items_scroll)
                .p(px(16.))
                .child(
                    div()
                        .flex()
                        .when(grid, |d| d.flex_wrap().gap(px(12.)))
                        .when(!grid, |d| d.flex_col().gap(px(2.)))
                        .children(tiles),
                )
                .into_any_element()
        };
        panel(theme)
            .size_full()
            .flex()
            .flex_col()
            .child(self.toolbar(theme, count, cx))
            // a newer Spectrum (session 10a)
            .children(crate::update::banner(theme, cx))
            .child(body)
    }
}
