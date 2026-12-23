//! What Home's menus do (2.8's `menuFor`, `folderMenu`, `tagMenu`): open, rename, duplicate, tags, move
//! to a folder, save as template, show in Finder, archive, remove from the list, move to the Bin,
//! Locate…; folders' New folder, rename, Customise Folder (their colour, symbol and emoji live there
//! only) and delete; tags' rename and colour.
//! Blocking work runs off the UI thread through `HomeView::background`.

use super::sheets::{PromptFor, Sheet};
use super::sidebar::tag_colour_name;
use super::{HomeEvent, HomeView, Place, ProjectCard, tilde};
use crate::locale::per_os;
use gpui_kit::{AppContext as _, Context, Entity, PathPromptOptions, Window, px};
use spectrum_core::folders::{Item, ProjectFolder, TAG_COLOURS};
use spectrum_core::project;
use spectrum_core::{CoreError, UserNotice};
use spectrum_i18n::shell::Key as K;
use spectrum_ui::menu::{PopupMenu, PopupMenuItem};
use spectrum_ui::{SpectrumIcon, Tone, confirm, icon, menu_button, show_notice};
use spectrum_ui::{tr, tr_fill};
use std::path::PathBuf;

const FILE_MANAGER: K = per_os(K::ShowInFinder, K::ShowInFileExplorer);

/// A menu row that runs `f` on Home.
fn item(
    entity: &Entity<HomeView>,
    label: &'static str,
    f: impl Fn(&mut HomeView, &mut Window, &mut Context<HomeView>) + 'static,
) -> PopupMenuItem {
    let entity = entity.clone();
    PopupMenuItem::new(label).on_click(move |_, window, cx| {
        entity.update(cx, |this, cx| f(this, window, cx));
    })
}

impl HomeView {
    /// Convert to Typst / LaTeX project…: the sheet over Home; Open new project opens what it made.
    pub(super) fn begin_convert(
        &mut self,
        root: PathBuf,
        doc: String,
        to: spectrum_convert::Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::convert::{ConvertAsk, ConvertEvent, ConvertView};
        let defaults = spectrum_core::settings::load_app_settings(&self.paths.settings_file())
            .map(|s| s.compile_defaults)
            .unwrap_or_default();
        let ask = ConvertAsk {
            root,
            doc,
            to,
            engine: crate::workspace::latex_engine(defaults.engine),
            typst_version: defaults.typst_version,
        };
        let view = cx.new(|cx| ConvertView::new(ask, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, event: &ConvertEvent, window, cx| {
                this.close_sheet(window, cx);
                if let ConvertEvent::Open(root) = event {
                    crate::workspace::offer_import_tidy(root, cx);
                    cx.emit(HomeEvent::Open(root.clone()));
                }
            },
        );
        self.sheet = Some(Sheet::Convert {
            view,
            _subscription: sub,
        });
        cx.notify();
    }

    /// A project's menu (also its right-click menu).
    pub(super) fn project_menu(
        entity: &Entity<Self>,
        p: &ProjectCard,
        menu: PopupMenu,
        _: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let menu = menu.min_w(px(210.));
        let (a, b, c, d, e, f, g, h, i, j) = (
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let sync = p.clone();
        if p.missing {
            let menu = if p.damaged {
                menu.item(item(
                    entity,
                    tr(cx, K::RepairAndOpen),
                    move |this, w, cx| {
                        this.open_project(&c, w, cx);
                    },
                ))
            } else {
                menu
            };
            return menu
                .item(item(entity, tr(cx, K::Locate), move |this, w, cx| {
                    this.locate(&a, w, cx);
                }))
                .separator()
                .item(item(
                    entity,
                    tr(cx, K::RemoveFromList),
                    move |this, w, cx| {
                        this.remove(&b, w, cx);
                    },
                ));
        }
        let convert = p
            .main_file
            .as_deref()
            .and_then(crate::convert::target_for)
            .zip(p.main_file.clone());
        let menu = menu
            .item(item(entity, tr(cx, K::Open), move |this, w, cx| {
                this.open_project(&a, w, cx);
            }))
            .separator()
            .item(item(entity, tr(cx, K::RenameMenu), move |this, w, cx| {
                this.prompt(PromptFor::RenameProject(b.path.clone()), &b.name, w, cx);
            }))
            .item(item(entity, tr(cx, K::Duplicate), move |this, w, cx| {
                this.duplicate(&c, w, cx);
            }))
            .item(item(entity, tr(cx, K::TagsMenu), move |this, w, cx| {
                this.open_tags(&d, w, cx);
            }))
            .item(item(
                entity,
                tr(cx, K::MoveToFolderMenu),
                move |this, _, cx| {
                    this.sheet = Some(Sheet::Move(this.taking(&Item::Project(e.id.clone()), cx)));
                    cx.notify();
                },
            ))
            .item(item(
                entity,
                tr(cx, K::SaveAsTemplate),
                move |this, w, cx| {
                    this.begin_save_template(&f, w, cx);
                },
            ));
        // as the editor's project menu offers it: a new project in the other language from the main file
        let menu = match convert {
            Some((to, doc)) => {
                let root = p.path.clone();
                let label = tr(cx, crate::convert::target_label(to));
                menu.item(item(entity, label, move |this, w, cx| {
                    this.begin_convert(root.clone(), doc.clone(), to, w, cx);
                }))
            }
            None => menu,
        };
        menu.item(item(entity, tr(cx, FILE_MANAGER), move |_, _, cx| {
            cx.reveal_path(&g.path);
        }))
        .item(item(
            entity,
            tr(cx, K::CmdSyncGithub),
            move |this, w, cx| {
                this.sync_project(&sync, w, cx);
            },
        ))
        .separator()
        .item(item(
            entity,
            tr(cx, if p.archived { K::Unarchive } else { K::Archive }),
            move |this, w, cx| this.toggle_archive(&h, w, cx),
        ))
        .item(item(
            entity,
            tr(cx, K::RemoveFromList),
            move |this, w, cx| {
                this.remove(&i, w, cx);
            },
        ))
        .item(item(
            entity,
            tr(cx, per_os(K::MoveToBinMenu, K::MoveToRecycleBinMenu)),
            move |this, w, cx| this.move_to_bin(&j, w, cx),
        ))
    }

    /// A folder's menu.
    pub(super) fn folder_menu(
        entity: &Entity<Self>,
        f: &ProjectFolder,
        menu: PopupMenu,
        _: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let (a, b, c, d, e, g) = (
            f.id.clone(),
            f.id.clone(),
            f.clone(),
            f.id.clone(),
            f.id.clone(),
            f.clone(),
        );
        menu.min_w(px(200.))
            .item(item(entity, tr(cx, K::Open), move |this, _, cx| {
                this.open_folder(Some(a.clone()), cx);
            }))
            .item(item(entity, tr(cx, K::CmdNewFolder), move |this, w, cx| {
                this.begin_new_folder(Some(b.clone()), w, cx);
            }))
            .item(item(entity, tr(cx, K::RenameMenu), move |this, w, cx| {
                this.prompt(PromptFor::RenameFolder(c.id.clone()), &c.name, w, cx);
            }))
            .item(item(
                entity,
                tr(cx, K::CustomiseFolderMenu),
                move |this, w, cx| {
                    this.open_customise(d.clone(), w, cx);
                },
            ))
            .item(item(
                entity,
                tr(cx, K::MoveToFolderMenu),
                move |this, _, cx| {
                    this.sheet = Some(Sheet::Move(this.taking(&Item::Folder(e.clone()), cx)));
                    cx.notify();
                },
            ))
            .separator()
            .item(item(entity, tr(cx, K::DeleteMenu), move |this, w, cx| {
                this.delete_folder(&g, w, cx);
            }))
    }

    /// A tag's menu: Rename… and its colour (Automatic picks one from its name).
    pub(super) fn tag_menu(
        entity: &Entity<Self>,
        tag: &str,
        menu: PopupMenu,
        _: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let chosen = entity.read(cx).tag_colours.get(tag).cloned();
        let t = tag.to_owned();
        let mut menu = menu
            .min_w(px(180.))
            .item(item(entity, tr(cx, K::RenameMenu), move |this, w, cx| {
                this.prompt(PromptFor::RenameTag(t.clone()), &t, w, cx);
            }))
            .separator()
            .label(tr(cx, K::Colour));
        for colour in TAG_COLOURS {
            let t = tag.to_owned();
            menu = menu.item(
                item(
                    entity,
                    tr(cx, tag_colour_name(colour)),
                    move |this, w, cx| {
                        let t = t.clone();
                        this.change_tag_colours(w, cx, move |c| {
                            c.insert(t.clone(), colour.to_owned());
                        });
                    },
                )
                .checked(chosen.as_deref() == Some(colour)),
            );
        }
        let t = tag.to_owned();
        menu.item(
            item(entity, tr(cx, K::Automatic), move |this, w, cx| {
                let t = t.clone();
                this.change_tag_colours(w, cx, move |c| {
                    c.remove(&t);
                });
            })
            .checked(chosen.is_none()),
        )
    }

    /// + New in the title bar: a blank project, a template, a .zip, arXiv, Typst Universe or a folder.
    pub(super) fn new_button(
        &self,
        theme: &spectrum_theme::SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement + use<> {
        use gpui_kit::{FontWeight, ParentElement, Styled, div};
        let entity = cx.entity();
        let (fill, ink) = (theme.accent_muted, theme.accent_muted_label);
        menu_button(
            "home-new",
            div()
                .h(px(24.))
                .px(px(11.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(spectrum_theme::RADIUS_CONTROL))
                .bg(fill)
                .text_color(ink)
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon(SpectrumIcon::Insert, 13., ink))
                .child(tr(cx, K::NewButton)),
            move |menu, _, cx| {
                menu.min_w(px(220.))
                    .item(item(&entity, tr(cx, K::BlankProject), |this, w, cx| {
                        this.begin_blank(w, cx);
                    }))
                    .item(item(&entity, tr(cx, K::FromTemplate), |this, w, cx| {
                        this.open_gallery(w, cx);
                    }))
                    .item(item(&entity, tr(cx, K::FromUniverse), |this, w, cx| {
                        this.open_universe(w, cx);
                    }))
                    .separator()
                    .item(item(&entity, tr(cx, K::CmdNewFolder), |this, w, cx| {
                        let at = match &this.place {
                            Place::Home(at) => at.clone(),
                            _ => None,
                        };
                        this.begin_new_folder(at, w, cx);
                    }))
                    .separator()
                    .item(item(&entity, tr(cx, K::UploadZip), |this, w, cx| {
                        this.import_zip(w, cx);
                    }))
                    .item(item(&entity, tr(cx, K::FromArxiv), |this, w, cx| {
                        this.begin_arxiv(w, cx);
                    }))
                    .item(item(
                        &entity,
                        tr(cx, K::OpenExistingFolder),
                        |this, w, cx| {
                            this.open_existing(w, cx);
                        },
                    ))
            },
        )
    }

    /// The Home folder new things go in (`None` off Home).
    pub(super) fn here(&self) -> Option<String> {
        match &self.place {
            Place::Home(at) => at.clone(),
            _ => None,
        }
    }

    /// Where a new project goes on disk: the open Home folder's place under the projects folder.
    pub(super) fn new_location(&self) -> PathBuf {
        let base = spectrum_core::settings::load_app_settings(&self.paths.settings_file())
            .unwrap_or_default()
            .projects_folder(&self.paths);
        self.tree.project_location(&base, self.here().as_deref())
    }

    /// A project made from Home lands in the open folder, then opens.
    pub(super) fn made(
        &mut self,
        root: PathBuf,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(folder) = self.here() {
            let id = id.to_owned();
            self.change_tree(window, cx, move |t| t.place_project(&id, Some(&folder)));
        }
        cx.emit(HomeEvent::Open(root));
    }

    /// Projects and folders dropped on a folder (or Home's top).
    pub(super) fn move_items(
        &mut self,
        items: Vec<Item>,
        to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items: Vec<Item> = items
            .into_iter()
            .filter(|i| !matches!((i, &to), (Item::Folder(f), Some(t)) if f == t))
            .collect();
        if let Some(to) = &to
            && items
                .iter()
                .any(|i| matches!(i, Item::Folder(f) if self.tree.is_within(to, f)))
        {
            let notice =
                UserNotice::new(tr(cx, K::CantMoveFolder), tr(cx, K::CantMoveFolderDetail));
            show_notice(window, cx, &notice, Tone::Error);
        }
        self.clear_selection();
        self.change_tree(window, cx, move |t| t.move_items(&items, to.as_deref()));
    }

    pub(super) fn begin_new_folder(
        &mut self,
        parent: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt(PromptFor::NewFolder(parent), "", window, cx);
    }

    fn delete_folder(&mut self, f: &ProjectFolder, window: &mut Window, cx: &mut Context<Self>) {
        let parent = f.parent.as_deref().and_then(|p| self.tree.folder(p));
        let message = match parent {
            Some(p) => tr_fill(cx, K::DeleteFolderInto, &[("name", &p.name)]),
            None => tr(cx, K::DeleteFolderTop).to_owned(),
        };
        let entity = cx.entity();
        let f = f.clone();
        let title = tr_fill(cx, K::DeleteFolderAsk, &[("name", &f.name)]);
        let button = tr(cx, K::Delete);
        confirm(
            window,
            cx,
            title,
            message,
            button.into(),
            move |window, cx| {
                entity.update(cx, |this, cx| {
                    if this.place == Place::Home(Some(f.id.clone())) {
                        this.place = Place::Home(f.parent.clone());
                    }
                    let id = f.id.clone();
                    this.change_tree(window, cx, move |t| t.delete(&id));
                });
            },
        );
    }

    fn duplicate(&mut self, p: &ProjectCard, window: &mut Window, cx: &mut Context<Self>) {
        let (paths, root) = (self.paths.clone(), p.path.clone());
        let folder = self.tree.place_of(&p.id).map(str::to_owned);
        self.background(
            window,
            cx,
            move || project::duplicate_project(&paths, &root, None),
            move |this, (_, meta), window, cx| {
                if let Some(folder) = folder {
                    let id = meta.id.clone();
                    this.change_tree(window, cx, move |t| t.place_project(&id, Some(&folder)));
                }
                this.reload(window, cx);
            },
        );
    }

    fn toggle_archive(&mut self, p: &ProjectCard, window: &mut Window, cx: &mut Context<Self>) {
        let (file, root, archived, name) = (
            self.paths.registry_file(),
            p.path.clone(),
            !p.archived,
            p.name.clone(),
        );
        self.background(
            window,
            cx,
            move || project::set_archived(&file, &root, archived),
            move |this, _, window, cx| {
                let line = tr_fill(
                    cx,
                    if archived { K::Archived } else { K::Unarchived },
                    &[("name", &name)],
                );
                show_notice(window, cx, &UserNotice::new(line, ""), Tone::Success);
                this.reload(window, cx);
            },
        );
    }

    fn remove(&mut self, p: &ProjectCard, window: &mut Window, cx: &mut Context<Self>) {
        let entity = cx.entity();
        let (file, id) = (self.paths.registry_file(), p.id.clone());
        let title = tr_fill(cx, K::RemoveAsk, &[("name", &p.name)]);
        let (detail, button) = (tr(cx, K::RemoveAskDetail), tr(cx, K::Remove));
        confirm(
            window,
            cx,
            title,
            detail.into(),
            button.into(),
            move |window, cx| {
                let (file, id) = (file.clone(), id.clone());
                entity.update(cx, |this, cx| {
                    this.background(
                        window,
                        cx,
                        move || project::remove_project(&file, &id),
                        |this, (), window, cx| this.reload(window, cx),
                    );
                });
            },
        );
    }

    fn move_to_bin(&mut self, p: &ProjectCard, window: &mut Window, cx: &mut Context<Self>) {
        let entity = cx.entity();
        let (file, id, root, name) = (
            self.paths.registry_file(),
            p.id.clone(),
            p.path.clone(),
            p.name.clone(),
        );
        let home = std::env::home_dir().unwrap_or_default();
        let roots = spectrum_core::paths::detect_sync_roots(&home);
        let sync = spectrum_core::paths::place_of(&root, &home, &roots)
            .map(|place| {
                tr_fill(
                    cx,
                    K::GoesFromOtherComputers,
                    &[("provider", &place.provider.label())],
                )
            })
            .unwrap_or_default();
        let title = tr_fill(
            cx,
            per_os(K::MoveToBinAsk, K::MoveToRecycleBinAsk),
            &[("name", &name)],
        );
        let detail = tr_fill(
            cx,
            per_os(K::ProjectToBin, K::ProjectToRecycleBin),
            &[("path", &tilde(&root)), ("sync", &sync)],
        );
        let button = tr(cx, per_os(K::MoveToBinButton, K::MoveToRecycleBinButton));
        let failed = tr(cx, per_os(K::CouldntBinProject, K::CouldntRecycleProject));
        let moved = per_os(K::MovedProjectToBin, K::MovedProjectToRecycleBin);
        confirm(
            window,
            cx,
            title,
            detail,
            button.into(),
            move |window, cx| {
                let (file, id, root, name) = (file.clone(), id.clone(), root.clone(), name.clone());
                entity.update(cx, |this, cx| {
                    this.background(
                        window,
                        cx,
                        move || {
                            crate::file_ops::to_bin(&root).map_err(|e| CoreError::Refused {
                                title: failed.to_owned(),
                                detail: e.to_string(),
                            })?;
                            project::remove_project(&file, &id)
                        },
                        move |this, (), window, cx| {
                            let line = tr_fill(cx, moved, &[("name", &name)]);
                            show_notice(window, cx, &UserNotice::new(line, ""), Tone::Success);
                            this.reload(window, cx);
                        },
                    );
                });
            },
        );
    }

    /// The folders that can't be a project: the drive, home, Desktop, Documents, Downloads, the data and
    /// projects folders and sync apps' own folders (2.8's `resolveExistingFolder`).
    fn refused_folders(&self) -> Vec<PathBuf> {
        super::refused_folders(&self.paths)
    }

    fn locate(&mut self, p: &ProjectCard, window: &mut Window, cx: &mut Context<Self>) {
        let (file, id, name) = (self.paths.registry_file(), p.id.clone(), p.name.clone());
        let refused = self.refused_folders();
        self.pick_folder(window, cx, move |this, folder, window, cx| {
            let (file, id, refused) = (file.clone(), id.clone(), refused.clone());
            let name = name.clone();
            this.background(
                window,
                cx,
                move || project::relocate_project(&file, &id, &folder, &refused),
                move |this, _, window, cx| {
                    let found = UserNotice::new(tr_fill(cx, K::Found, &[("name", &name)]), "");
                    show_notice(window, cx, &found, Tone::Success);
                    this.reload(window, cx);
                },
            );
        });
    }

    /// Asks for a folder with the system's picker, then `then` with it.
    pub(super) fn pick_folder(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.pick(window, cx, true, then);
    }

    pub(super) fn pick(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        directories: bool,
        then: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut picked))) = answer.await else {
                return;
            };
            let Some(path) = picked.pop() else { return };
            let _ = this.update_in(cx, |this, window, cx| then(this, path, window, cx));
        })
        .detach();
    }

    /// Open existing folder…: the folder becomes a project in place, in the open Home folder.
    pub(super) fn open_existing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        self.pick_folder(window, cx, move |this, folder, window, cx| {
            this.background(
                window,
                cx,
                move || {
                    let refused = super::refused_folders(&paths);
                    let home = std::env::home_dir().unwrap_or_default();
                    let roots = spectrum_core::paths::detect_sync_roots(&home);
                    let root =
                        project::check_open_folder(&paths, &folder, &refused, &home, &roots)?;
                    crate::file_ops::migrate_project_layout(&root)?;
                    project::open_folder(&paths.registry_file(), &root)
                },
                |this, (root, meta), window, cx| this.made(root, &meta.id, window, cx),
            );
        });
    }

    fn import_zip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick(window, cx, false, |this, zip, window, cx| {
            let (paths, parent) = (this.paths.clone(), this.new_location());
            this.background(
                window,
                cx,
                move || spectrum_core::import::import_zip(&paths, &parent, &zip, ""),
                |this, (root, meta), window, cx| {
                    crate::workspace::offer_import_tidy(&root, cx);
                    this.made(root, &meta.id, window, cx);
                },
            );
        });
    }
}
