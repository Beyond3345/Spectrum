//! The left sidebar: the Files / Research / To-dos strip, the Files tree with its name field and
//! right-click menu, and the Outline and Settings docked at its foot.

use super::files::{self, FileItem};
use super::{FileKind, NameFor, WorkspaceView};
use crate::actions::{EditDiagram, MoveFileToBin, NewFile, NewFolder, RefreshFiles, RenameFile};
use crate::file_ops;
use crate::locale::per_os;
use gpui_kit::{
    AnyElement, Context, Focusable, FontWeight, Hsla, IntoElement, MouseButton, ParentElement,
    PathPromptOptions, Styled, WeakEntity, Window, div, prelude::*, px,
};
use spectrum_core::UserNotice;
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{SidebarTab, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use spectrum_ui::{
    FileRow, Icon, IconButton, SpectrumIcon, Tone, icon, icon_menu_button, more_dots, panel,
    show_notice, sidebar_tabs,
};
use spectrum_ui::{tr, tr_fill};
use std::path::{Path, PathBuf};

/// What the platform calls the file manager (the label Home's project menu uses).
const FILE_MANAGER: K = per_os(K::ShowInFinder, K::ShowInFileExplorer);

/// An Outline float's title in the UI's words: the outline (and Tinymist) give `Figure: caption`
/// or `Figure 1: caption` in English, which Insights reads as it is.
fn float_title(title: &str, cx: &gpui_kit::App) -> Option<String> {
    let (head, caption) = title.split_once(": ")?;
    let (kind, n) = head
        .split_once(' ')
        .map_or((head, None), |(k, n)| (k, Some(n)));
    let kind = match kind {
        "Figure" => K::OutlineFigure,
        "Table" => K::OutlineTable,
        "Algorithm" => K::OutlineAlgorithm,
        "Listing" => K::OutlineListing,
        _ => return None,
    };
    let kind = tr(cx, kind);
    Some(match n {
        None => tr_fill(
            cx,
            K::OutlineFloat,
            &[("kind", &kind), ("caption", &caption)],
        ),
        Some(n) if n.chars().all(|c| c.is_ascii_digit() || c == '.') => tr_fill(
            cx,
            K::OutlineFloatNumbered,
            &[("kind", &kind), ("n", &n), ("caption", &caption)],
        ),
        Some(_) => return None,
    })
}

/// A row's line icon in the calm pastels Blueprint 1 gives it: sources coral, `.bib` teal,
/// diagrams and the `diagrams/` folder green, images apricot, other folders and files grey
/// (neutral in Simple style).
pub(super) fn glyph(theme: &SpectrumTheme, item: &FileItem, open: bool) -> (Icon, Hsla) {
    let diagram = theme.toolbar(ToolbarSlot::Diagram).fg;
    match item.kind {
        FileKind::Source => (
            SpectrumIcon::FileText.into(),
            theme.sidebar_tab(SidebarTab::Files).fg,
        ),
        FileKind::Bibliography => (
            SpectrumIcon::FileBib.into(),
            theme.sidebar_tab(SidebarTab::Research).fg,
        ),
        FileKind::Diagram => (SpectrumIcon::FileDiagram.into(), diagram),
        FileKind::Image => (
            SpectrumIcon::FileImage.into(),
            theme.toolbar(ToolbarSlot::Figure).fg,
        ),
        FileKind::Other => (SpectrumIcon::File.into(), theme.text_tertiary),
        FileKind::Folder => {
            let folder = if open {
                SpectrumIcon::FolderOpen
            } else {
                SpectrumIcon::Folder
            };
            let top_diagrams = item.depth == 0 && item.label.eq_ignore_ascii_case("diagrams");
            (
                folder.into(),
                if top_diagrams {
                    diagram
                } else {
                    theme.text_tertiary
                },
            )
        }
    }
}

/// The tree's right-click menu. `folder` is where a new bibliography or an upload goes (the row's
/// own folder, or the project's top); `reveal` is the absolute path Show in Finder opens, for a
/// row; `set_main` is the document the row can make the project's main file.
#[allow(
    clippy::too_many_arguments,
    reason = "the row's facts, and `cx` for the menu's words"
)]
fn menu(
    menu: PopupMenu,
    on_file: bool,
    diagram: bool,
    entity: &WeakEntity<WorkspaceView>,
    folder: PathBuf,
    reveal: Option<PathBuf>,
    set_main: Option<PathBuf>,
    cx: &gpui_kit::App,
) -> PopupMenu {
    let menu = if diagram {
        menu.menu(tr(cx, K::EditDiagram), Box::new(EditDiagram))
            .separator()
    } else {
        menu
    };
    let new_bib = {
        let entity = entity.clone();
        let folder = folder.clone();
        PopupMenuItem::new(tr(cx, K::NewBib)).on_click(move |_, window, cx| {
            let _ = entity.update(cx, |this, cx| this.new_bib(&folder, window, cx));
        })
    };
    let upload_files = {
        let entity = entity.clone();
        let folder = folder.clone();
        PopupMenuItem::new(tr(cx, K::UploadFiles)).on_click(move |_, window, cx| {
            let _ = entity.update(cx, |_, cx| {
                WorkspaceView::upload(&folder, false, window, cx);
            });
        })
    };
    let upload_folder = {
        let entity = entity.clone();
        PopupMenuItem::new(tr(cx, K::UploadFolder)).on_click(move |_, window, cx| {
            let _ = entity.update(cx, |_, cx| WorkspaceView::upload(&folder, true, window, cx));
        })
    };
    let menu = menu
        .menu(tr(cx, K::CmdNewFile), Box::new(NewFile))
        .menu(tr(cx, K::CmdNewFolder), Box::new(NewFolder))
        .item(new_bib)
        .separator()
        .item(upload_files)
        .item(upload_folder);
    let set_main = set_main.map(|rel| {
        let entity = entity.clone();
        PopupMenuItem::new(tr(cx, K::SetAsMainFile)).on_click(move |_, window, cx| {
            let _ = entity.update(cx, |this, cx| this.set_main_file(&rel, window, cx));
        })
    });
    let menu = if on_file {
        let menu = menu.separator();
        let menu = if let Some(item) = set_main {
            menu.item(item)
        } else {
            menu
        };
        menu.menu(tr(cx, K::RenameMenu), Box::new(RenameFile)).menu(
            tr(cx, per_os(K::MoveToBinMenu, K::MoveToRecycleBinMenu)),
            Box::new(MoveFileToBin),
        )
    } else {
        menu
    };
    let menu = match reveal {
        Some(path) => menu.separator().item(
            PopupMenuItem::new(tr(cx, FILE_MANAGER))
                .on_click(move |_, _, cx| cx.reveal_path(&path)),
        ),
        None => menu,
    };
    menu.separator()
        .menu(tr(cx, K::Refresh), Box::new(RefreshFiles))
}

impl WorkspaceView {
    /// Shows a sidebar tab, as a click on it would.
    pub fn show_sidebar_tab(
        &mut self,
        tab: SidebarTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab = tab;
        self.sidebar_tab_changed(tab, window, cx);
        cx.notify();
    }

    /// Expand all: every folder in the Files tree open.
    fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.expanded = files::expand_all(&self.items);
        self.remember_expanded(cx);
        cx.notify();
    }

    /// Collapse all: every folder in the Files tree closed.
    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.expanded = files::collapse_all();
        self.remember_expanded(cx);
        cx.notify();
    }

    /// New .bib…: a bibliography in `folder` (the project's top when empty), `references.bib` or
    /// the first free `references-N.bib`, with a starter comment; opened in the editor.
    fn new_bib(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let folder = folder.to_path_buf();
        let task = cx.spawn_in(window, async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move { file_ops::create_bib(&root, &folder) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(rel) => {
                    this.selected = Some(rel.clone());
                    this.reveal(&rel, cx);
                    this.show_file(&rel, window, cx);
                    this.refresh(window, cx);
                    cx.notify();
                }
                Err(notice) => show_notice(window, cx, &notice, Tone::Error),
            });
        });
        task.detach();
    }

    /// Upload files… / Upload folder…: the system's picker, then a copy into `folder` (the
    /// project's top when empty) under fresh names, then the tree again.
    fn upload(folder: &Path, directories: bool, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple: !directories,
            prompt: None,
        });
        let folder = folder.to_path_buf();
        let task = cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut picked))) = answer.await else {
                return;
            };
            if directories {
                picked.truncate(1);
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.copy_in(&folder, picked, window, cx);
            });
        });
        task.detach();
    }

    /// Copies files or folders (picked, or dropped from Finder or Explorer) into `folder`
    /// (the project's top when empty) under fresh names, then the tree again.
    pub(super) fn copy_in(
        &mut self,
        folder: &Path,
        picked: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if picked.is_empty() {
            return;
        }
        let root = self.root.clone();
        let folder = folder.to_path_buf();
        let task = cx.spawn_in(window, async move |this, cx| {
            let (job_root, job_folder) = (root.clone(), folder.clone());
            let made = cx
                .background_executor()
                .spawn(async move { file_ops::copy_into(&job_root, &job_folder, &picked) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(paths) if paths.is_empty() => {
                    let notice = UserNotice::new(
                        tr(cx, K::NothingUploaded),
                        tr(cx, K::NothingUploadedDetail),
                    );
                    show_notice(window, cx, &notice, Tone::Info);
                }
                Ok(paths) => {
                    if let Some(first) = paths.first() {
                        this.selected = Some(first.clone());
                        this.reveal(first, cx);
                    }
                    let line = match paths.as_slice() {
                        [one] => tr_fill(
                            cx,
                            K::UploadedOne,
                            &[(
                                "name",
                                &one.file_name().unwrap_or(one.as_os_str()).to_string_lossy(),
                            )],
                        ),
                        _ => tr_fill(cx, K::UploadedMany, &[("count", &paths.len())]),
                    };
                    this.refresh(window, cx);
                    show_notice(window, cx, &UserNotice::new(line, ""), Tone::Success);
                }
                Err(notice) => show_notice(window, cx, &notice, Tone::Error),
            });
        });
        task.detach();
    }

    fn name_field(&self, theme: &SpectrumTheme) -> Option<AnyElement> {
        let naming = self.naming.as_ref()?;
        Some(
            div()
                .h(px(30.))
                .px(px(2.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme.accent)
                .text_size(px(13.))
                .child(Input::new(&naming.input).appearance(false))
                .into_any_element(),
        )
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the tree's rows, their badges and their menus, in one place"
    )]
    fn files(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let renaming = self.naming.as_ref().and_then(|n| match &n.what {
            NameFor::Rename(rel) => Some(rel.clone()),
            _ => None,
        });
        let creating = self.naming.is_some() && renaming.is_none();
        let query = self.filter.read(cx).value().trim().to_owned();
        let filtering = !query.is_empty();
        let shown = files::filter_visible(&self.items, &self.expanded, &query);
        let entity = cx.entity().downgrade();
        let mut rows: Vec<AnyElement> = Vec::new();
        if creating && let Some(field) = self.name_field(theme) {
            rows.push(field);
        }
        for &ix in &shown {
            let item = &self.items[ix];
            if renaming.as_ref() == Some(&item.rel) {
                if let Some(field) = self.name_field(theme) {
                    rows.push(field);
                }
                continue;
            }
            let rel = item.rel.clone();
            let pick = rel.clone();
            // while filtering the matches are shown under their folders whatever the tree's state
            let open = item.is_dir() && (filtering || self.expanded.contains(&item.rel));
            let (glyph, tint) = glyph(theme, item, open);
            let is_dir = item.is_dir();
            let diagram = self.is_diagram(&item.rel);
            let folder = if is_dir {
                item.rel.clone()
            } else {
                item.rel.parent().map(Path::to_path_buf).unwrap_or_default()
            };
            let reveal = self.root.join(&item.rel);
            let set_main = (!is_dir
                && self.main_file.as_ref() != Some(&item.rel)
                && files::is_main_document(&item.rel))
            .then(|| item.rel.clone());
            let menu_entity = entity.clone();
            let row = FileRow::new(("file", ix), item.label.clone(), glyph, tint)
                .depth(item.depth)
                .when(is_dir, |r| r.folder(open))
                .when(is_dir && !open && item.children > 0, |r| {
                    r.count(item.children)
                })
                .when(self.main_file.as_ref() == Some(&item.rel), |r| {
                    r.badge(tr(cx, K::BadgeMain))
                })
                // a conflicted copy (a pull's or a sync app's), which the banner offers
                .when(
                    !is_dir
                        && self
                            .conflict_copies()
                            .contains_key(&super::compile::slashed(&item.rel)),
                    |r| r.badge(tr(cx, K::BadgeCopy)),
                )
                .active(self.open_file.as_ref() == Some(&item.rel))
                .selected(self.selected.as_ref() == Some(&item.rel))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.tree_focus.focus(window, cx);
                    if is_dir {
                        this.selected = Some(rel.clone());
                        this.set_expanded(&rel, !open, cx);
                        cx.notify();
                    } else {
                        this.open(&rel, window, cx);
                    }
                }));
            let wrapper = div()
                .id(("file-menu", ix))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, window, cx| {
                        this.tree_focus.focus(window, cx);
                        this.selected = Some(pick.clone());
                        cx.notify();
                    }),
                )
                .child(row);
            rows.push(
                self.drag_row(wrapper, item, !filtering, theme, cx)
                    .context_menu(move |m, _, cx| {
                        menu(
                            m,
                            true,
                            diagram,
                            &menu_entity,
                            folder.clone(),
                            Some(reveal.clone()),
                            set_main.clone(),
                            cx,
                        )
                    })
                    .into_any_element(),
            );
        }
        let empty = if filtering && shown.is_empty() && !creating {
            Some(
                div()
                    .px(px(9.))
                    .py(px(6.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .child(tr_fill(cx, K::NoFileMatches, &[("query", &query)])),
            )
        } else if self.loaded && self.items.is_empty() && !creating {
            Some(
                div()
                    .px(px(9.))
                    .py(px(6.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .child(tr(cx, K::NoFilesYet)),
            )
        } else {
            None
        };
        let on = theme.bg_subtle;
        let list = div()
            .id("file-list")
            .track_focus(&self.tree_focus)
            .focus_visible(move |s| s.bg(on))
            .key_context("FileTree")
            .on_key_down(cx.listener(Self::on_tree_key))
            .track_scroll(&self.tree_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(rows)
            .children(empty)
            .children(self.text_search_section(theme, cx));
        Self::drop_on_list(list, cx).context_menu(move |m, _, cx| {
            menu(m, false, false, &entity, PathBuf::new(), None, None, cx)
        })
    }

    fn header(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(9.))
            .pr(px(2.))
            .pt(px(2.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text_tertiary)
                    .child(self.name.clone()),
            )
            .child(
                IconButton::plain("new-file", SpectrumIcon::FilePlus, theme)
                    .tooltip(tr(cx, K::TipNewFile))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.begin_naming(NameFor::NewFile, window, cx);
                    })),
            )
            .child(
                IconButton::plain("new-folder", SpectrumIcon::FolderPlus, theme)
                    .tooltip(tr(cx, K::TipNewFolder))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.begin_naming(NameFor::NewFolder, window, cx);
                    })),
            )
            .child(
                IconButton::plain("refresh", SpectrumIcon::Refresh, theme)
                    .tooltip(tr(cx, K::Refresh))
                    .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx))),
            )
            .child({
                let entity = cx.entity().downgrade();
                icon_menu_button(
                    "files-actions",
                    tr(cx, K::FilesActions),
                    more_dots(theme.text_tertiary),
                    move |menu, _, cx| {
                        let expand = entity.clone();
                        let collapse = entity.clone();
                        let upload_files = entity.clone();
                        let upload_folder = entity.clone();
                        menu.item(PopupMenuItem::new(tr(cx, K::UploadFiles)).on_click(
                            move |_, window, cx| {
                                let _ = upload_files.update(cx, |_, cx| {
                                    Self::upload(Path::new(""), false, window, cx);
                                });
                            },
                        ))
                        .item(PopupMenuItem::new(tr(cx, K::UploadFolder)).on_click(
                            move |_, window, cx| {
                                let _ = upload_folder.update(cx, |_, cx| {
                                    Self::upload(Path::new(""), true, window, cx);
                                });
                            },
                        ))
                        .separator()
                        .item(
                            PopupMenuItem::new(tr(cx, K::ExpandAll)).on_click(move |_, _, cx| {
                                let _ = expand.update(cx, Self::expand_all);
                            }),
                        )
                        .item(
                            PopupMenuItem::new(tr(cx, K::CollapseAll)).on_click(move |_, _, cx| {
                                let _ = collapse.update(cx, Self::collapse_all);
                            }),
                        )
                    },
                )
            })
    }

    /// The Files pane's filter box: a name filter over the tree (F16). The query lives in the input
    /// state, which `files` reads each frame; a change re-renders the pane through its subscription.
    fn filter_field(&self, theme: &SpectrumTheme) -> impl IntoElement + use<> {
        div()
            .mx(px(9.))
            .h(px(26.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .child(icon(SpectrumIcon::Search, 12., theme.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.filter).appearance(false)),
            )
    }

    /// The Outline docked at the sidebar's foot (2.8.1's place for it): the open file's headings,
    /// collapsible. A click goes to the heading.
    fn outline_dock(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let title = match self.open_file.as_ref().and_then(|f| f.file_name()) {
            Some(n) => tr_fill(cx, K::OutlineOf, &[("file", &n.to_string_lossy())]),
            None => tr(cx, K::Outline).to_owned(),
        };
        let open = self.outline_open;
        let hover = theme.bg_hover;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .pt(px(6.))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("outline-toggle")
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_secondary)
                    .hover(move |s| s.bg(hover))
                    .cursor_pointer()
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .child(icon(
                        if open {
                            SpectrumIcon::ChevronDown
                        } else {
                            SpectrumIcon::ChevronRight
                        },
                        12.,
                        theme.text_tertiary,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.outline_open = !this.outline_open;
                        cx.notify();
                    })),
            )
            .when(open, |d| {
                let top = self.outline.iter().map(|i| i.level).min().unwrap_or(0);
                let rows = self.outline.iter().enumerate().map(|(ix, item)| {
                    let line = item.line;
                    let file = item.file.clone();
                    let float = item.kind != spectrum_editor::OutlineKind::Heading;
                    div()
                        .id(("outline", ix))
                        .flex_none()
                        .h(px(22.))
                        .pl(px(9. + 10. * f32::from(item.level - top)))
                        .pr(px(6.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .text_size(px(12.))
                        .text_color(if float {
                            theme.text_tertiary
                        } else {
                            theme.text_secondary
                        })
                        .hover(move |s| s.bg(hover))
                        .cursor_pointer()
                        .child(
                            div().min_w_0().truncate().child(
                                if item.kind == spectrum_editor::OutlineKind::Float {
                                    float_title(&item.title, cx)
                                } else {
                                    None
                                }
                                .unwrap_or_else(|| item.title.clone()),
                            ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            // a heading in a file the document pulls in opens that file there
                            if let Some(file) = &file {
                                this.jump_to(file, super::jump::Jump::Line(line), window, cx);
                            } else if let Some(editor) = this.editor() {
                                editor.update(cx, |editor, cx| editor.go_to_line(line, cx));
                                editor.focus_handle(cx).focus(window, cx);
                            }
                        }))
                });
                d.child(
                    div()
                        .id("outline-list")
                        .max_h(px(180.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(rows)
                        .when(self.outline.is_empty(), |d| {
                            d.child(
                                div()
                                    .px(px(9.))
                                    .pb(px(4.))
                                    .text_size(px(12.))
                                    .text_color(theme.text_tertiary)
                                    .child(tr(
                                        cx,
                                        if self.editor().is_some() {
                                            K::NoHeadings
                                        } else {
                                            K::OpenForHeadings
                                        },
                                    )),
                            )
                        }),
                )
            })
    }

    /// The Settings entry under the Outline.
    fn settings_row(theme: &SpectrumTheme, cx: &gpui_kit::App) -> impl IntoElement + use<> {
        let hover = theme.bg_hover;
        div()
            .flex_none()
            .pt(px(4.))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("settings")
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .hover(move |s| s.bg(hover))
                    .cursor_pointer()
                    .child(icon(SpectrumIcon::Settings, 14., theme.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(tr(cx, K::SidebarSettings)),
                    )
                    // the app's version lives here, not in the title bar
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family(spectrum_theme::editor_font_family())
                            .text_color(theme.text_tertiary)
                            .child(crate::VERSION),
                    )
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                    }),
            )
    }

    pub(super) fn sidebar(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tabs = sidebar_tabs("sidebar-tabs", self.tab, theme, cx)
            .count(2, self.open_todos(cx))
            .on_select(cx.listener(|this, ix: &usize, window, cx| {
                this.tab = SidebarTab::ALL[*ix];
                this.sidebar_tab_changed(this.tab, window, cx);
                cx.notify();
            }));
        let body = match self.tab {
            SidebarTab::Files => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(self.header(theme, cx))
                .child(self.filter_field(theme))
                .child(self.files(theme, cx))
                .into_any_element(),
            SidebarTab::Research if self.refs.research.is_some() => div()
                .flex_1()
                .min_h_0()
                .children(self.refs.research.clone())
                .into_any_element(),
            SidebarTab::Todos => self.todos_tab().into_any_element(),
            tab @ SidebarTab::Research => {
                let comes = tr(cx, K::OpeningResearch);
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .px(px(9.))
                    .pt(px(8.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.sidebar_tab(tab).text)
                            .child(spectrum_ui::sidebar_tab_name(tab, cx)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_tertiary)
                            .child(comes),
                    )
                    .into_any_element()
            }
        };
        panel(theme)
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(8.))
            .child(tabs)
            .child(body)
            .child(self.outline_dock(theme, cx))
            .child(Self::settings_row(theme, cx))
    }
}
