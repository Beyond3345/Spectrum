//! The Diagram Composer's windows (Blueprint 9, 2.8's `open_diagram`): Draw a diagram and Edit
//! diagram each open a window beside the main one, a diagram already open has its window brought
//! forward, and what a composer asks for (the files rescanned, Insert as figure, its Settings pane)
//! happens in the workspace. The preview compiles the saved diagram through the project's own
//! engine on the Tokio runtime.

mod sheets;

use super::WorkspaceView;
use super::compile::{latex_engine, slashed, toolchain};
use crate::insert::FloatsTab;
use crate::runtime::spawn_tokio;
use crate::shell::Paths;
use futures::future::BoxFuture;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Subscription, Task, WeakEntity,
    Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};
use sheets::with_folder;
use spectrum_compile::{
    CompileOutcome, CompileRequest, CompileStatus, LatexEngine, Runner, Severity, Trust,
};
use spectrum_core::UserNotice;
use spectrum_diagram::preview::SheetOutcome;
use spectrum_diagram::studio::Sheet;
use spectrum_diagram::{
    ComposerEvent, ComposerOptions, ComposerView, DiagramLanguage, PreviewCompiler, PreviewError,
    PreviewJob, PreviewOutcome, has_drawing,
};
use spectrum_editor::Language;
use spectrum_ui::i18n::diagram::Key as D;
use spectrum_ui::{Tone, show_notice, tr};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A drawing is far smaller than this; a longer file isn't read to look for one.
const LARGEST_DIAGRAM: u64 = 4 * 1024 * 1024;

/// A file the composer could have written.
fn composer_opens(rel: &Path) -> bool {
    rel.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["tex", "typ", "mmd"]
            .iter()
            .any(|d| e.eq_ignore_ascii_case(d))
    })
}

/// Those of `files` that end with a drawing, and the Mermaid files.
fn diagrams_among(root: &Path, files: Vec<PathBuf>) -> HashSet<PathBuf> {
    files
        .into_iter()
        .filter(|rel| {
            if rel
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("mmd"))
            {
                return true;
            }
            let path = root.join(rel);
            std::fs::metadata(&path).is_ok_and(|m| m.len() <= LARGEST_DIAGRAM)
                && std::fs::read_to_string(&path).is_ok_and(|text| has_drawing(&text))
        })
        .collect()
}

/// One composer window.
struct Open {
    window: AnyWindowHandle,
    view: WeakEntity<ComposerView>,
    _subscription: Subscription,
}

/// The project's composer windows.
#[derive(Default)]
pub(super) struct Composers {
    open: Vec<Open>,
    opening: Option<Task<()>>,
    /// The files Edit diagram is offered for.
    files: HashSet<PathBuf>,
    finding: Option<Task<()>>,
    /// Closes the windows with the project.
    closing: Option<Subscription>,
}

impl Composers {
    /// The windows still open.
    fn views(&self) -> impl Iterator<Item = (AnyWindowHandle, Entity<ComposerView>)> + '_ {
        self.open
            .iter()
            .filter_map(|o| Some((o.window, o.view.upgrade()?)))
    }
}

/// Compiles a diagram as its project would: the project's engine and trust, Settings' TeX folder.
struct Compiler {
    tools: super::compile::SharedToolchain,
    runner: Arc<Runner>,
    cache_dir: PathBuf,
    engine: LatexEngine,
    tex_folder: String,
    trusted: bool,
}

/// The request a diagram's preview compiles with: the file itself as the document, built in the
/// project's cache so its PDF lands beside it, as 2.8's did.
fn request(job: &PreviewJob, cache_dir: &Path, engine: LatexEngine) -> CompileRequest {
    let main = PathBuf::from(&job.rel);
    let out_dir = cache_dir.join("build").join(&main);
    let mut request = CompileRequest::new(job.root.clone(), main, out_dir);
    request.cache_dir = Some(cache_dir.to_path_buf());
    // latexmk's extra passes buy a picture nothing
    request.engine = if engine == LatexEngine::Latexmk {
        LatexEngine::Auto
    } else {
        engine
    };
    if job.language == DiagramLanguage::Typst {
        request
            .typst_inputs
            .push(("spectrum-diagram".into(), "standalone".into()));
        // the version its fletcher import line was written for
        request.typst_version = Some(job.typst_version.clone()).filter(|v| !v.is_empty());
    }
    request
}

/// What the preview shows of a compile: the errors at lines of the diagram itself.
fn outcome(compiled: CompileOutcome, rel: &str) -> PreviewOutcome {
    let errors = compiled
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| PreviewError {
            // a line of another file (a package, the document class) isn't one to jump to
            line: d
                .line
                .filter(|_| {
                    d.path
                        .as_deref()
                        .is_none_or(|p| p.to_string_lossy().replace('\\', "/") == rel)
                })
                .map(|l| l as usize),
            message: d.message.clone(),
        })
        .collect();
    PreviewOutcome {
        pdf: compiled.pdf,
        errors,
        log: compiled.log,
        failure: compiled.error,
        stopped: compiled.status == CompileStatus::Stopped,
    }
}

fn failed(why: impl Into<String>) -> PreviewOutcome {
    PreviewOutcome {
        failure: Some(why.into()),
        ..PreviewOutcome::default()
    }
}

impl PreviewCompiler for Compiler {
    fn compile(&self, job: PreviewJob) -> BoxFuture<'static, PreviewOutcome> {
        let (tools, runner) = (self.tools.clone(), self.runner.clone());
        let mut request = request(&job, &self.cache_dir, self.engine);
        if self.trusted {
            request.trust = Trust::Trusted;
        }
        let tex_folder = self.tex_folder.clone();
        Box::pin(async move {
            let Some(tools) = tools.await else {
                return failed(spectrum_core::notice_text(D::NoEnginesFound));
            };
            let compiled = spawn_tokio(async move {
                runner
                    .compile(&with_folder(&tools, &tex_folder), &request, None)
                    .await
            })
            .await;
            match compiled {
                Ok(compiled) => outcome(compiled, &job.rel),
                Err(error) => failed(error.to_string()),
            }
        })
    }

    fn stop(&self) {
        self.runner.cancel();
    }

    fn draw_sheet(&self, sheet: Sheet) -> BoxFuture<'static, SheetOutcome> {
        sheets::draw(self, sheet)
    }
}

impl WorkspaceView {
    /// Draw a diagram… (`None`: the gallery) or Edit diagram (a diagram file of the project, with
    /// `/`): a composer window of its own, or the one that already shows that file.
    pub fn open_composer(
        &mut self,
        file: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composers.open.retain(|o| o.view.upgrade().is_some());
        if let Some(rel) = &file {
            let shown = self
                .composers
                .views()
                .find(|(_, view)| view.read(cx).file() == Some(rel.as_str()));
            if let Some((shown, _)) = shown {
                let _ = shown.update(cx, |_, window, _| window.activate_window());
                return;
            }
        }
        let tools = toolchain(cx);
        let paths = cx.try_global::<Paths>().map(|p| p.0.clone());
        let (root, id) = (self.root.clone(), self.project_id.clone());
        let typst_document = self
            .active()
            .is_some_and(|d| Language::from_path(&d.rel) == Some(Language::Typst));
        let typst_version = self.options.typst_version.clone();
        let (cache_dir, engine) = (self.cache_dir.clone(), self.options.engine);
        let tex_folder = self.settings.tex_folder.clone();
        let main = window.window_handle();
        // the preamble's packages and TikZ libraries, for the Symbol sets rows' clash notes (DC24)
        let tex_main = self
            .main_file
            .clone()
            .filter(|m| Language::from_path(m) == Some(Language::Latex));
        let files: HashSet<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let loads = cx.background_spawn({
            let root = root.clone();
            async move {
                let Some(tex_main) = tex_main else {
                    return (HashSet::new(), HashSet::new());
                };
                let mut read = |p: &Path| std::fs::read_to_string(root.join(p)).ok();
                let packages =
                    spectrum_editor::insert::preamble_inputs(&tex_main, &files, false, &mut read);
                let libraries =
                    spectrum_editor::insert::preamble_inputs(&tex_main, &files, true, &mut read);
                (
                    packages.into_iter().collect::<HashSet<_>>(),
                    libraries.into_iter().collect::<HashSet<_>>(),
                )
            }
        });
        self.composers.opening = Some(cx.spawn_in(window, async move |this, cx| {
            // what only the disk can say, off the UI thread: Spectrum's own Typst, and the trust
            let found = tools.clone().await;
            let (typst_built_in, trusted) = cx
                .background_executor()
                .spawn({
                    let (paths, root) = (paths.clone(), root.clone());
                    async move {
                        (
                            found.is_some_and(|t| t.engines.built_in("typst").is_some()),
                            paths.is_some_and(|p| spectrum_compile::is_trusted(&p, &id, &root)),
                        )
                    }
                })
                .await;
            let options = ComposerOptions {
                root,
                settings_file: paths.map(|p| p.settings_file()),
                studios: spectrum_diagram::studios::built_in(),
                // ponytail: the project's engine and Typst as they were when the window opened
                // (2.8 read them once too); reopen the diagram after changing them
                compiler: Arc::new(Compiler {
                    tools,
                    runner: Arc::new(Runner::new()),
                    cache_dir,
                    engine: latex_engine(engine),
                    tex_folder,
                    trusted,
                }),
                typst_version,
                typst_document,
                typst_built_in,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.open_composer_window(options, file, main, loads, window, cx);
            });
        }));
    }

    fn open_composer_window(
        &mut self,
        options: ComposerOptions,
        file: Option<String>,
        main: AnyWindowHandle,
        loads: Task<(HashSet<String>, HashSet<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let window_options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1180.), px(760.)),
                cx,
            ))),
            titlebar: Some(spectrum_ui::titlebar_options(tr(
                cx,
                spectrum_ui::i18n::diagram::gallery::Key::DrawADiagram,
            ))),
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::Blurred,
            window_min_size: Some(size(px(860.), px(520.))),
            app_id: Some("com.beyond3345.spectrum".into()),
            ..WindowOptions::default()
        };
        // the document open in the editor, unsaved changes and all, so Import table… lists its tables first
        let workspace = cx.weak_entity();
        let open_document = move |cx: &App| {
            let workspace = workspace.upgrade()?;
            let open = workspace.read(cx).active()?;
            let text = open.document.read(cx).buffer().text();
            Some((slashed(&open.rel), text))
        };
        let opened = gpui_kit::open_window(window_options, cx, |window, cx| {
            cx.new(|cx| {
                let mut view = ComposerView::new(options, file, window, cx);
                view.set_open_document(open_document);
                view
            })
        });
        // the project left (another opened, or Home): its composers close, saving as they go
        self.composers.closing.get_or_insert_with(|| {
            cx.on_release(|this: &mut Self, cx| {
                for open in this.composers.open.drain(..) {
                    let _ = open
                        .window
                        .update(cx, |_, window, _| window.remove_window());
                }
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let opened = opened.await;
            let window = opened.as_ref().ok().map(|(composer, _)| *composer);
            let kept = this.update_in(cx, |this, window, cx| match opened {
                Ok((composer, view)) => this.composer_opened(composer, &view, main, loads, cx),
                Err(error) => {
                    tracing::error!(%error, "can't open a composer window");
                    let notice = UserNotice::new(tr(cx, D::CouldntOpenComposer), "");
                    show_notice(window, cx, &notice, Tone::Error);
                }
            });
            // the project was left while its composer was opening
            if let (Err(_), Some(composer)) = (kept, window) {
                let _ = composer.update(cx, |_, window, _| window.remove_window());
            }
        })
        .detach();
    }

    /// The composer's window is up: name it, bring it forward and follow what it does.
    fn composer_opened(
        &mut self,
        composer: AnyWindowHandle,
        view: &Entity<ComposerView>,
        main: AnyWindowHandle,
        loads: Task<(HashSet<String>, HashSet<String>)>,
        cx: &mut Context<Self>,
    ) {
        let _ = composer.update(cx, |_, window, cx| {
            window.set_window_title(&view.read(cx).title());
            window.activate_window();
        });
        let shown = view.downgrade();
        cx.spawn(async move |_, cx| {
            let (packages, libraries) = loads.await;
            let _ = composer.update(cx, |_, _, cx| {
                let _ = shown.update(cx, |v, cx| {
                    v.set_project_loads(packages, libraries, cx);
                });
            });
        })
        .detach();
        let subscription = cx.subscribe(view, move |_, view, event, cx| {
            // the composer's window is being updated now: the workspace's turn comes after
            let (view, event) = (view.downgrade(), event.clone());
            cx.spawn(async move |this, cx| {
                let _ = main.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.on_composer_event(composer, &view, event, window, cx);
                    });
                });
            })
            .detach();
        });
        self.composers.open.push(Open {
            window: composer,
            view: view.downgrade(),
            _subscription: subscription,
        });
    }

    fn on_composer_event(
        &mut self,
        composer: AnyWindowHandle,
        view: &WeakEntity<ComposerView>,
        event: ComposerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ComposerEvent::Saved(_) => self.refresh(window, cx),
            ComposerEvent::Insert { rel, .. } => {
                window.activate_window();
                self.open_floats(FloatsTab::Figure, window, cx);
                if let Some(panel) = self.floats().cloned() {
                    panel.update(cx, |p, cx| p.pick_project_file(&rel, false, window, cx));
                }
            }
            ComposerEvent::OpenSettings => {
                window.activate_window();
                cx.set_global(crate::settings::OpenAt(
                    crate::settings::catalogue::Pane::Composer,
                ));
                window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
            }
            ComposerEvent::Showing(_) => {
                let Some(title) = view.upgrade().map(|v| v.read(cx).title()) else {
                    return;
                };
                let _ = composer.update(cx, |_, window, _| window.set_window_title(&title));
            }
        }
    }

    /// Writes every open diagram now, or keeps it in a copy beside its file; the ones that could be
    /// neither written nor kept, with why (leaving the project and quitting stop for them).
    pub(super) fn flush_composers(&self, cx: &mut Context<Self>) -> Vec<(PathBuf, String)> {
        let mut failed = Vec::new();
        for (_, view) in self.composers.views().collect::<Vec<_>>() {
            let Some((file, why)) = view.update(cx, |composer, cx| {
                // its window shows what happened to the file
                cx.notify();
                composer.flush()
            }) else {
                continue;
            };
            let rel = file.strip_prefix(&self.root).unwrap_or(&file);
            failed.push((rel.to_path_buf(), why));
        }
        failed
    }

    /// Settings changed: the open composers' canvases, tool keys and defaults follow.
    pub(super) fn composers_use_settings(&self, cx: &mut Context<Self>) {
        for (_, view) in self.composers.views().collect::<Vec<_>>() {
            view.update(cx, |v, cx| v.use_settings(&self.settings, cx));
        }
    }

    /// Finds the files Edit diagram is offered for, as 2.8's file tree did: figures that end with
    /// their drawing, and Mermaid files. Read off the UI thread after each scan of the folder.
    pub(super) fn find_diagrams(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let files: Vec<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir() && composer_opens(&i.rel))
            .map(|i| i.rel.clone())
            .collect();
        self.composers.finding = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { diagrams_among(&root, files) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.composers.files = found;
                cx.notify();
            });
        }));
    }

    /// Whether the file tree offers Edit diagram for `rel`.
    pub(super) fn is_diagram(&self, rel: &Path) -> bool {
        self.composers.files.contains(rel)
    }

    /// Edit diagram on the file tree's selected file.
    pub(super) fn edit_selected_diagram(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rel) = self.selected.clone().filter(|rel| self.is_diagram(rel)) else {
            return;
        };
        self.open_composer(Some(super::compile::slashed(&rel)), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_compile::{Diagnostic, DiagnosticKind};

    /// A compiler that answers at once: no engine in these tests.
    #[cfg(unix)]
    struct NoEngine;

    #[cfg(unix)]
    impl PreviewCompiler for NoEngine {
        fn compile(&self, _: PreviewJob) -> BoxFuture<'static, PreviewOutcome> {
            Box::pin(async { PreviewOutcome::default() })
        }
    }

    /// B-333: Home, another project and the setup page all go through the workspace's
    /// `flush_now`, as quitting does.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn a_project_is_not_left_while_its_diagram_cannot_be_saved(cx: &mut gpui_kit::TestAppContext) {
        use std::os::unix::fs::PermissionsExt as _;
        let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
        let folder = t.root.join("diagrams");
        std::fs::create_dir_all(&folder).unwrap();
        let ladder = spectrum_diagram::catalogue::starter("rc-ladder")
            .and_then(spectrum_diagram::catalogue::Starter::file_text)
            .unwrap();
        std::fs::write(folder.join("ladder.tex"), ladder).unwrap();
        let options = ComposerOptions {
            root: t.root.clone(),
            settings_file: None,
            studios: spectrum_diagram::studios::built_in(),
            compiler: Arc::new(NoEngine),
            typst_version: String::new(),
            typst_document: false,
            typst_built_in: true,
        };
        t.update(|w, window, cx| {
            let (main, file) = (window.window_handle(), Some("diagrams/ladder.tex".into()));
            let loads = Task::ready((HashSet::new(), HashSet::new()));
            w.open_composer_window(options, file, main, loads, window, cx);
        });
        t.wait("the composer", |w, cx| {
            let mut views = w.composers.views();
            views.any(|(_, view)| view.read(cx).session().is_some())
        });
        let (composer, view) = t.update(|w, _, _| w.composers.views().next().unwrap());
        // a resistor is deleted, and the file changes outside before that is saved
        let mut drawing = gpui_kit::VisualTestContext::from_window(composer, t.cx);
        drawing.update(|window, cx| {
            view.update(cx, |v, cx| {
                v.select(&["t4".into()], cx);
                v.set_tab(spectrum_diagram::Tab::Draw, window, cx);
            });
        });
        drawing.run_until_parked();
        drawing.simulate_keystrokes("backspace");
        let changed = |cx: &gpui_kit::App| {
            view.read(cx)
                .session()
                .is_some_and(spectrum_diagram::Session::is_changed)
        };
        assert!(t.cx.read(changed), "the test changed nothing");
        std::fs::write(folder.join("ladder.tex"), "changed outside").unwrap();
        let allow = |mode| {
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o555);
        let shell = t.shell.clone();
        t.cx.update(|window, cx| shell.update(cx, |s, cx| s.show_home(window, cx)));
        t.cx.run_until_parked();
        allow(0o755);
        let said = t.cx.pending_prompt();
        let stayed = t.cx.read(|cx| shell.read(cx).workspace().is_some());
        assert!(stayed, "the project was left");
        assert!(t.cx.read(changed), "the drawing is gone");
        let (title, detail) = said.expect("it says why");
        assert_eq!(title, "Changes weren’t saved");
        assert!(detail.starts_with("“diagrams/ladder.tex”: "), "{detail}");
        t.cx.simulate_prompt_answer("OK");
        // once a copy can be kept beside the file, the project is left
        t.cx.update(|window, cx| shell.update(cx, |s, cx| s.show_home(window, cx)));
        t.cx.run_until_parked();
        assert!(t.cx.read(|cx| shell.read(cx).workspace().is_none()));
        let kept = std::fs::read_dir(&folder).unwrap().count();
        assert_eq!(kept, 2, "the file and the copy of the drawing");
    }

    fn job(language: DiagramLanguage) -> PreviewJob {
        PreviewJob {
            root: PathBuf::from("/p"),
            rel: "diagrams/flow.tex".into(),
            language,
            typst_version: "0.13.1".into(),
        }
    }

    #[test]
    fn a_diagram_compiles_as_its_own_document_in_the_projects_cache() {
        let r = request(
            &job(DiagramLanguage::Tikz),
            Path::new("/cache"),
            LatexEngine::Latexmk,
        );
        assert_eq!(r.main_file, PathBuf::from("diagrams/flow.tex"));
        assert_eq!(r.cache_dir.as_deref(), Some(Path::new("/cache")));
        // latexmk's passes are for documents
        assert_eq!(r.engine, LatexEngine::Auto);
        assert!(r.typst_inputs.is_empty() && r.typst_version.is_none());

        let r = request(
            &job(DiagramLanguage::Typst),
            Path::new("/cache"),
            LatexEngine::XeLatex,
        );
        assert_eq!(
            r.typst_inputs,
            vec![("spectrum-diagram".to_owned(), "standalone".to_owned())]
        );
        assert_eq!(r.typst_version.as_deref(), Some("0.13.1"));
        assert_eq!(r.engine, LatexEngine::XeLatex);
    }

    #[test]
    fn edit_diagram_is_for_files_that_end_with_a_drawing_and_mermaid() {
        let dir = tempfile::tempdir().unwrap();
        // one of 2.8's own starter files, which end with their drawing
        let drawn = spectrum_diagram::catalogue::standard()
            .iter()
            .filter_map(|s| s.file_text())
            .find(|text| has_drawing(text))
            .unwrap();
        std::fs::write(dir.path().join("fig.tex"), drawn).unwrap();
        std::fs::write(dir.path().join("main.tex"), "\\documentclass{article}").unwrap();
        std::fs::write(dir.path().join("flow.mmd"), "graph TD").unwrap();
        let files = ["fig.tex", "main.tex", "flow.mmd", "notes.md"]
            .map(PathBuf::from)
            .into_iter()
            .filter(|f| composer_opens(f))
            .collect();
        let found = diagrams_among(dir.path(), files);
        assert_eq!(
            found,
            HashSet::from([PathBuf::from("fig.tex"), PathBuf::from("flow.mmd")])
        );
    }

    #[test]
    fn only_errors_show_and_only_the_diagrams_own_lines_are_jumped_to() {
        let diagnostic = |path: Option<&str>, severity| Diagnostic {
            path: path.map(PathBuf::from),
            line: Some(7),
            column: None,
            severity,
            message: "Undefined control sequence".into(),
            kind: DiagnosticKind::General,
            context: None,
        };
        let mut compiled = CompileOutcome::refused("pdflatex", "No PDF");
        compiled.status = CompileStatus::Failed;
        compiled.diagnostics = vec![
            diagnostic(Some("diagrams/flow.tex"), Severity::Error),
            diagnostic(Some("preamble.tex"), Severity::Error),
            diagnostic(None, Severity::Warning),
        ];
        let shown = outcome(compiled, "diagrams/flow.tex");
        assert_eq!(shown.errors.len(), 2);
        assert_eq!(shown.errors[0].line, Some(7));
        assert_eq!(shown.errors[1].line, None);
        assert_eq!(shown.failure.as_deref(), Some("No PDF"));
        assert!(!shown.stopped);
    }
}
