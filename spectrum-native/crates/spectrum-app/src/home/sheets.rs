//! Home's sheets: a name (new folder, renames), a project's tags, Move to folder…, New project (name,
//! Write in, template, where), From arXiv… with progress, and Save as template…. Customise Folder, the
//! template gallery and Typst Universe are views of their own (`customise.rs`, `gallery.rs`,
//! `universe.rs`).

use super::customise::CustomiseView;
use super::gallery::GalleryView;
use super::universe::UniverseView;
use super::{HomeView, Kind, Place, ProjectCard};
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Task, Window,
    div, px,
};
use spectrum_core::folders::Item;
use spectrum_core::project::{self, ProjectMeta};
use spectrum_core::template::{Category, Templates};
use spectrum_core::universe::UniverseTemplate;
use spectrum_core::{AppPaths, CoreError, UserNotice};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{Tone, show_notice};
use std::path::{Path, PathBuf};

/// What a name sheet names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PromptFor {
    NewFolder(Option<String>),
    RenameFolder(String),
    RenameProject(PathBuf),
    RenameTag(String),
}

pub(crate) struct NewSheet {
    pub name: Entity<InputState>,
    pub kind: Kind,
    /// A bundled or user template (id, label); `None` is a blank project.
    pub template: Option<(String, String)>,
    pub universe: Option<UniverseTemplate>,
    pub parent: PathBuf,
}

pub(crate) struct SaveSheet {
    pub(super) root: PathBuf,
    pub(super) name: Entity<InputState>,
    pub(super) description: Entity<InputState>,
    pub(super) categories: Vec<Category>,
    pub(super) category: usize,
}

pub(crate) enum Sheet {
    Prompt(PromptFor, Entity<InputState>),
    Tags(ProjectCard, Entity<InputState>),
    Move(Vec<Item>),
    New(NewSheet),
    Arxiv(Entity<InputState>, Option<String>, Option<Task<()>>),
    Save(SaveSheet),
    Customise(Entity<CustomiseView>),
    Gallery(Entity<GalleryView>),
    Universe(Entity<UniverseView>),
    /// Convert to Typst / LaTeX project… (P29).
    Convert {
        view: Entity<crate::convert::ConvertView>,
        _subscription: gpui_kit::Subscription,
    },
}

/// The templates Spectrum ships.
pub(crate) fn templates(paths: &AppPaths) -> Templates {
    Templates::new(paths, templates_dir())
}

/// Where the bundled templates are: `$SPECTRUM_TEMPLATES`, the app bundle's (`Resources/templates`,
/// or `templates` beside the program on Windows), else the repository's in a dev build.
pub(crate) fn templates_dir() -> PathBuf {
    std::env::var_os("SPECTRUM_TEMPLATES")
        .map(PathBuf::from)
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let dir = exe.parent()?;
            [dir.join("../Resources/templates"), dir.join("templates")]
                .into_iter()
                .find(|d| d.join("manifest.json").is_file())
        })
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates"))
}

/// 2.8's blank projects for Typst and Markdown; LaTeX's is the Simple document.
fn blank_project(
    paths: &AppPaths,
    parent: &Path,
    name: &str,
    kind: Kind,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    let quoted = serde_json_quote(name.trim());
    let (file, text) = match kind {
        Kind::Latex => {
            let root =
                super::new_project_in(paths, parent, name).map_err(|n| CoreError::Refused {
                    title: n.title,
                    detail: n.detail,
                })?;
            let meta = project::read_meta(&root)?.unwrap_or_default();
            return Ok((root, meta));
        }
        Kind::Typst => (
            "main.typ",
            format!(
                "#set document(title: {quoted})\n#set page(paper: \"a4\", margin: 25mm, numbering: \"1\")\n#set text(size: 11pt, lang: \"en\", region: \"AU\")\n#set heading(numbering: \"1.1\")\n\n#title()\n\n= Introduction\n\n"
            ),
        ),
        Kind::Markdown => (
            "main.md",
            format!("---\ntitle: {quoted}\n---\n\n# Introduction\n\n"),
        ),
    };
    project::create_project(&paths.registry_file(), parent, name, |root| {
        std::fs::write(root.join(file), &text).map_err(|e| CoreError::Io {
            action: "couldn't write",
            path: root.join(file),
            source: e,
        })
    })
}

/// A string as JSON quotes it, which Typst and YAML both read (2.8's `JSON.stringify`).
fn serde_json_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => {
                let _ =
                    std::fmt::Write::write_fmt(&mut out, format_args!("\\u{:04x}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(super) fn field(theme: &SpectrumTheme, input: &Entity<InputState>) -> impl IntoElement {
    div()
        .h(px(32.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(RADIUS_CONTROL))
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
        .text_size(px(13.))
        .child(Input::new(input).appearance(false))
}

pub(super) fn caption(theme: &SpectrumTheme, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .text_color(theme.text_tertiary)
        .child(text.into())
}

impl HomeView {
    fn text_input(
        &mut self,
        placeholder: &'static str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_enter: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Entity<InputState> {
        let value = value.to_owned();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(value)
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    on_enter(this, window, cx);
                }
            },
        );
        self.subscriptions.push(sub);
        input
    }

    pub(super) fn close_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet = None;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    /// A name sheet: New folder, Rename….
    pub(super) fn prompt(
        &mut self,
        what: PromptFor,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = match what {
            PromptFor::NewFolder(_) | PromptFor::RenameFolder(_) => "Folder name",
            PromptFor::RenameProject(_) => "Project name",
            PromptFor::RenameTag(_) => "Tag",
        };
        let input = self.text_input(placeholder, value, window, cx, Self::finish_prompt);
        self.sheet = Some(Sheet::Prompt(what, input));
        cx.notify();
    }

    pub(super) fn finish_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sheet::Prompt(what, input)) = &self.sheet else {
            return;
        };
        let (what, name) = (what.clone(), input.read(cx).value().trim().to_owned());
        if name.is_empty() {
            return;
        }
        self.close_sheet(window, cx);
        match what {
            PromptFor::NewFolder(parent) => {
                if let Some(p) = &parent {
                    self.prefs.closed_folders.retain(|c| c != p);
                    self.save_prefs(cx);
                }
                self.change_tree(window, cx, move |t| {
                    if let Err(err) = t.add(&name, parent.as_deref()) {
                        tracing::warn!(%err, "couldn't make a folder id");
                    }
                });
            }
            PromptFor::RenameFolder(id) => {
                self.change_tree(window, cx, move |t| t.rename(&id, &name));
            }
            PromptFor::RenameProject(root) => {
                let file = self.paths.registry_file();
                self.background(
                    window,
                    cx,
                    move || project::rename_project(&file, &root, &name),
                    |this, _, window, cx| this.reload(window, cx),
                );
            }
            PromptFor::RenameTag(old) => self.rename_tag(&old, &name, window, cx),
        }
    }

    /// Renames the tag on every project that has it (into an existing tag, the two become one), keeping
    /// its colour.
    fn rename_tag(&mut self, old: &str, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if old == name {
            return;
        }
        let (o, n) = (old.to_owned(), name.to_owned());
        self.change_tag_colours(window, cx, move |c| {
            if let Some(colour) = c.remove(&o)
                && !c.contains_key(&n)
            {
                c.insert(n, colour);
            }
        });
        if self.place == Place::Tag(old.to_owned()) {
            self.place = Place::Tag(name.to_owned());
        }
        let file = self.paths.registry_file();
        let roots: Vec<(PathBuf, Vec<String>)> = self
            .projects
            .iter()
            .filter(|p| p.tags.iter().any(|t| t == old) && !p.missing)
            .map(|p| {
                let tags = p
                    .tags
                    .iter()
                    .map(|t| if t == old { name.to_owned() } else { t.clone() })
                    .collect();
                (p.path.clone(), tags)
            })
            .collect();
        self.background(
            window,
            cx,
            move || {
                for (root, tags) in roots {
                    project::set_tags(&file, &root, &tags)?;
                }
                Ok(())
            },
            |this, (), window, cx| this.reload(window, cx),
        );
    }

    pub(super) fn open_tags(
        &mut self,
        p: &ProjectCard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = self.text_input("New tag", "", window, cx, |this, window, cx| {
            let Some(Sheet::Tags(p, input)) = &this.sheet else {
                return;
            };
            let tag = input.read(cx).value().trim().to_owned();
            if tag.is_empty() || p.tags.contains(&tag) {
                return;
            }
            let mut tags = p.tags.clone();
            tags.push(tag);
            let p = p.clone();
            input.update(cx, |i, cx| i.set_value("", window, cx));
            this.set_project_tags(&p, tags, window, cx);
        });
        self.sheet = Some(Sheet::Tags(p.clone(), input));
        cx.notify();
    }

    pub(super) fn set_project_tags(
        &mut self,
        p: &ProjectCard,
        tags: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Sheet::Tags(open, _)) = &mut self.sheet {
            open.tags.clone_from(&tags);
        }
        if let Some(listed) = self.projects.iter_mut().find(|q| q.id == p.id) {
            listed.tags.clone_from(&tags);
        }
        cx.notify();
        let (file, root) = (self.paths.registry_file(), p.path.clone());
        self.background(
            window,
            cx,
            move || project::set_tags(&file, &root, &tags),
            |_, _, _, _| {},
        );
    }

    pub(super) fn begin_blank(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_new(None, None, window, cx);
    }

    /// New project with a template or Universe template already chosen (from the gallery).
    pub(super) fn begin_new(
        &mut self,
        template: Option<(String, String)>,
        universe: Option<UniverseTemplate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let suggested = template
            .as_ref()
            .map(|(_, label)| label.clone())
            .or_else(|| universe.as_ref().map(|u| u.name.clone()))
            .unwrap_or_default();
        let name = self.text_input("Project name", &suggested, window, cx, Self::create_new);
        let kind = if universe.is_some() {
            Kind::Typst
        } else {
            Kind::Latex
        };
        self.sheet = Some(Sheet::New(NewSheet {
            name,
            kind,
            template,
            universe,
            parent: self.new_location(),
        }));
        cx.notify();
    }

    pub(super) fn create_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sheet::New(new)) = &self.sheet else {
            return;
        };
        let name = new.name.read(cx).value().trim().to_owned();
        let (kind, template, universe, parent) = (
            new.kind,
            new.template.clone(),
            new.universe.clone(),
            new.parent.clone(),
        );
        let paths = self.paths.clone();
        self.close_sheet(window, cx);
        if let Some(u) = universe {
            cx.spawn_in(window, async move |this, cx| {
                let made = spawn_tokio(async move {
                    spectrum_core::universe::create_universe_project(
                        &paths, &parent, &name, &u.name, &u.version,
                    )
                    .await
                })
                .await;
                let _ = this.update_in(cx, |this, window, cx| match made {
                    Ok(Ok((root, meta))) => this.made(root, &meta.id, window, cx),
                    Ok(Err(err)) => show_notice(window, cx, &err.notice(), Tone::Error),
                    Err(err) => {
                        let n = UserNotice::new("Couldn’t make the project", err.to_string());
                        show_notice(window, cx, &n, Tone::Error);
                    }
                });
            })
            .detach();
            return;
        }
        self.background(
            window,
            cx,
            move || match template {
                Some((id, _)) => super::sheets::templates(&paths).new_project(&id, &parent, &name),
                None => blank_project(&paths, &parent, &name, kind),
            },
            |this, (root, meta), window, cx| this.made(root, &meta.id, window, cx),
        );
    }

    pub(super) fn begin_arxiv(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.text_input("arXiv ID or link", "", window, cx, Self::start_arxiv);
        self.sheet = Some(Sheet::Arxiv(input, None, None));
        cx.notify();
    }

    pub(super) fn start_arxiv(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sheet::Arxiv(input, status, task)) = &mut self.sheet else {
            return;
        };
        if task.is_some() {
            return;
        }
        let typed = input.read(cx).value().trim().to_owned();
        if spectrum_core::import::arxiv_id(&typed).is_none() {
            *status = Some("That isn’t an arXiv ID or link.".into());
            cx.notify();
            return;
        }
        *status = Some("Downloading…".into());
        let (paths, parent) = (self.paths.clone(), self.new_location());
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<String>();
        let job = cx.spawn_in(window, async move |this, cx| {
            let made = spawn_tokio(async move {
                spectrum_core::import::import_arxiv(&paths, &parent, &typed, "", move |p| {
                    let line = match p.percent() {
                        Some(pc) => format!("Downloading… {pc}%"),
                        None => "Unpacking…".into(),
                    };
                    let _ = tx.unbounded_send(line);
                })
                .await
            });
            let progress = {
                let this = this.clone();
                let cx = cx.clone();
                async move {
                    use futures::StreamExt as _;
                    let mut cx = cx;
                    while let Some(line) = rx.next().await {
                        let _ = this.update(&mut cx, |this, cx| {
                            if let Some(Sheet::Arxiv(_, status, _)) = &mut this.sheet {
                                *status = Some(line);
                                cx.notify();
                            }
                        });
                    }
                }
            };
            let (made, ()) = futures::join!(made, progress);
            let _ = this.update_in(cx, |this, window, cx| {
                this.close_sheet(window, cx);
                match made {
                    Ok(Ok((root, meta))) => this.made(root, &meta.id, window, cx),
                    Ok(Err(err)) => show_notice(window, cx, &err.notice(), Tone::Error),
                    Err(err) => {
                        let n = UserNotice::new("Couldn’t import from arXiv", err.to_string());
                        show_notice(window, cx, &n, Tone::Error);
                    }
                }
            });
        });
        if let Some(Sheet::Arxiv(_, _, task)) = &mut self.sheet {
            *task = Some(job);
        }
        cx.notify();
    }

    pub(super) fn begin_save_template(
        &mut self,
        p: &ProjectCard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self.text_input("Template name", &p.name, window, cx, Self::finish_save);
        let description =
            cx.new(|cx| InputState::new(window, cx).placeholder("One line on what it’s for"));
        let categories: Vec<Category> = templates(&self.paths)
            .list()
            .categories
            .into_iter()
            .filter(|c| c.id != "all")
            .collect();
        self.sheet = Some(Sheet::Save(SaveSheet {
            root: p.path.clone(),
            name,
            description,
            categories,
            category: 0,
        }));
        cx.notify();
    }

    pub(super) fn finish_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sheet::Save(s)) = &self.sheet else {
            return;
        };
        let (root, label, description) = (
            s.root.clone(),
            s.name.read(cx).value().trim().to_owned(),
            s.description.read(cx).value().trim().to_owned(),
        );
        let category = s
            .categories
            .get(s.category)
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let paths = self.paths.clone();
        self.close_sheet(window, cx);
        self.background(
            window,
            cx,
            move || templates(&paths).save_as(&root, &label, &category, &description),
            |_, t, window, cx| {
                let line = format!("Saved “{}” as a template.", t.label);
                show_notice(window, cx, &UserNotice::new(line, ""), Tone::Success);
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_projects_quote_their_names_as_2_8_does() {
        assert_eq!(
            serde_json_quote(r#"My "big" \ paper"#),
            r#""My \"big\" \\ paper""#
        );
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(
            dir.path().join("d"),
            dir.path().join("l"),
            dir.path().join("S"),
        );
        let (root, meta) =
            blank_project(&paths, &paths.projects_dir, "Notes", Kind::Typst).unwrap();
        assert_eq!(meta.main_file.as_deref(), Some("main.typ"));
        let text = std::fs::read_to_string(root.join("main.typ")).unwrap();
        assert!(text.starts_with("#set document(title: \"Notes\")"));
        let (_, meta) = blank_project(&paths, &paths.projects_dir, "Doc", Kind::Latex).unwrap();
        assert_eq!(meta.main_file.as_deref(), Some("main.tex"));
        let shipped = templates(&paths);
        shipped.seed().unwrap();
        assert!(shipped.list().templates.len() >= 24);
    }
}
