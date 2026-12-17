//! The writing loop in a headless window, with the engines on this computer: open → edit → save →
//! compile → PDF loaded → forward and inverse jumps, for a LaTeX and a Typst project. A test
//! whose engine (or PDFium, `cargo xtask fetch-pdfium`) is missing prints why it skipped.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use spectrum_app::shell::ShellView;
use spectrum_app::workspace::{ViewMode, WorkspaceView};
use spectrum_compile::{
    CompileStatus, EngineManifest, Engines, Toolchain, find_executable, unix_search_path,
};
use spectrum_core::AppPaths;
use spectrum_editor::SelectionSet;
use spectrum_theme::{ColourStyle, ThemeMode};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAIN_TEX: &str = "\\documentclass{article}\n\\begin{document}\n\\section{Functions}\nA function sends every element of its domain to exactly one element of its co-domain.\n\n\\input{chapters/one}\n\\end{document}\n";
/// CRLF, as a file from Windows: saving must keep it.
const ONE_TEX: &str = "\\section{A worked example}\r\nFind the domain of the square root function.\r\n\r\nSketch the graph on the interval from zero to four.\r\n";
const MAIN_TYP: &str = "= Domains and co-domains\n\nA function sends every element of its domain to exactly one element of its co-domain.\n\nSketch the graph on the interval from zero to four.\n";

fn search_path() -> OsString {
    let path = std::env::var("PATH").unwrap_or_default();
    if cfg!(windows) {
        return path.into();
    }
    unix_search_path(&path, &std::env::var("HOME").unwrap_or_default()).into()
}

struct Loop<'a> {
    cx: &'a mut VisualTestContext,
    workspace: Entity<WorkspaceView>,
    root: PathBuf,
    _dir: tempfile::TempDir,
}

/// Whether the PDF pane can work here.
fn pdfium() -> bool {
    let found = spectrum_pdf::find_library().is_some();
    if !found {
        eprintln!("skipped: PDFium isn't fetched (cargo xtask fetch-pdfium)");
    }
    found
}

fn has(program: &str) -> bool {
    let found = find_executable(program, &search_path()).is_some();
    if !found {
        eprintln!("skipped: {program} isn't installed on this computer");
    }
    found
}

/// A project of `files` open in the workspace, with this computer's Typst and Tectonic carried
/// as the app carries them.
fn open<'a>(files: &[(&str, &str)], cx: &'a mut TestAppContext) -> Loop<'a> {
    cx.executor().allow_parking();
    spectrum_app::runtime::init().unwrap();
    let dir = tempfile::tempdir().unwrap();
    // FSEvents names the real path
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join("project");
    for (rel, text) in files {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let bundled = base.join("app");
    std::fs::create_dir_all(&bundled).unwrap();
    let path = search_path();
    for name in ["typst", "tectonic"] {
        if let Some(found) = find_executable(name, &path) {
            let to = bundled.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            #[cfg(unix)]
            std::os::unix::fs::symlink(&found, &to).unwrap();
            #[cfg(not(unix))]
            std::fs::copy(&found, &to).unwrap();
        }
    }
    let data = base.join("data");
    let paths = AppPaths::new(data.clone(), data.join("logs"), base.join("Spectrum"));
    let engines = Engines::new(
        &paths,
        Some(bundled),
        path,
        &EngineManifest::bundled().unwrap(),
    );
    cx.update(|cx| {
        spectrum_app::init(ThemeMode::Light, ColourStyle::Spectrum, cx);
        spectrum_app::workspace::set_toolchain(Toolchain::new(engines, &data), cx);
    });
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| ShellView::new(paths, window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1280.), px(800.)));
    let project = root.clone();
    cx.update(|window, cx| shell.update(cx, |s, cx| s.open_project(project, window, cx)));
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    let mut this = Loop {
        cx,
        workspace,
        root,
        _dir: dir,
    };
    this.wait("the main file to open", |w, _| w.editor().is_some());
    this
}

impl Loop<'_> {
    /// Runs the app (timers too) until `done`, for as long as a slow compile may take.
    fn wait(&mut self, what: &str, done: impl Fn(&WorkspaceView, &gpui_kit::App) -> bool) {
        let started = Instant::now();
        loop {
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.cx.run_until_parked();
            let workspace = self.workspace.clone();
            if self.cx.read(|cx| done(workspace.read(cx), cx)) {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(180),
                "timed out waiting for {what}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn update<R>(
        &mut self,
        f: impl FnOnce(
            &mut WorkspaceView,
            &mut gpui_kit::Window,
            &mut gpui_kit::Context<WorkspaceView>,
        ) -> R,
    ) -> R {
        let workspace = self.workspace.clone();
        self.cx
            .update(|window, cx| workspace.update(cx, |w, cx| f(w, window, cx)))
    }

    fn open_file(&mut self, rel: &str) {
        self.update(|w, window, cx| w.open(Path::new(rel), window, cx));
        let rel = PathBuf::from(rel);
        self.wait("the file to open", move |w, _| {
            w.open_file() == Some(rel.as_path()) && w.editor().is_some()
        });
    }

    /// The open file's text and the line its cursor is on.
    fn editor(&mut self) -> (String, usize) {
        let workspace = self.workspace.clone();
        self.cx.read(|cx| {
            let editor = workspace.read(cx).editor().unwrap();
            let editor = editor.read(cx);
            let buffer = editor.document().read(cx).buffer();
            let head = editor.selections().primary().head;
            (buffer.text(), buffer.offset_to_point(head).line)
        })
    }

    fn put_cursor(&mut self, needle: &str) {
        let (text, _) = self.editor();
        let at = text.find(needle).unwrap();
        self.update(|w, _, cx| {
            w.editor()
                .unwrap()
                .update(cx, |e, cx| e.set_selections(SelectionSet::cursor(at), cx));
        });
    }

    fn compile(&mut self) -> CompileStatus {
        self.update(|w, window, cx| w.compile(false, window, cx));
        self.wait("the compile", |w, _| !w.is_compiling());
        let workspace = self.workspace.clone();
        self.cx
            .read(|cx| workspace.read(cx).last_compile().unwrap().status)
    }

    fn pdf_pages(&mut self) -> Option<usize> {
        let workspace = self.workspace.clone();
        self.cx
            .read(|cx| workspace.read(cx).pdf().read(cx).page().map(|(_, n)| n))
    }

    fn clear_pulse(&mut self) {
        self.update(|w, _, cx| {
            w.pdf().update(cx, |p, cx| {
                p.pulse(Vec::new(), gpui_kit::red(), Duration::ZERO, cx);
            });
        });
    }

    /// Where the cursor's line went in the PDF: the first pulsed box.
    fn forward(&mut self) -> spectrum_pdf::PageBox {
        self.update(WorkspaceView::show_in_pdf);
        self.wait("the pulse", |w, cx| !w.pdf().read(cx).pulsing().is_empty());
        let workspace = self.workspace.clone();
        self.cx
            .read(|cx| workspace.read(cx).pdf().read(cx).pulsing()[0])
    }
}

#[gpui_kit::test]
fn latex_loop_edit_save_compile_and_jump(cx: &mut TestAppContext) {
    if !pdfium() || !(has("pdflatex") || has("tectonic")) {
        return;
    }
    let mut t = open(&[("main.tex", MAIN_TEX), ("chapters/one.tex", ONE_TEX)], cx);
    assert_eq!(t.editor().0, MAIN_TEX, "the main file opens by itself");
    t.cx.read(|cx| {
        let w = t.workspace.read(cx);
        assert_eq!(w.view_mode(), ViewMode::Split);
        assert_eq!(w.outline()[0].title, "Functions");
    });

    // edit and save: the dirty mark comes and goes, the CRLF file stays CRLF, nothing half-written
    t.open_file("chapters/one.tex");
    assert_eq!(t.editor().0, ONE_TEX.replace("\r\n", "\n"));
    t.put_cursor("Sketch");
    t.update(|w, _, cx| {
        w.editor()
            .unwrap()
            .update(cx, |e, cx| e.type_text("Then s", cx));
    });
    let one = PathBuf::from("chapters/one.tex");
    let dirty = one.clone();
    t.cx.read(|cx| assert!(t.workspace.read(cx).is_dirty(&dirty, cx)));
    t.update(WorkspaceView::save_active);
    let saved = one.clone();
    t.wait("the save", move |w, cx| !w.is_dirty(&saved, cx));
    let on_disk = std::fs::read_to_string(t.root.join(&one)).unwrap();
    assert_eq!(
        on_disk,
        ONE_TEX.replace("Sketch the graph", "Then sSketch the graph")
    );
    assert_eq!(t.cx.read(|cx| t.workspace.read(cx).tabs().len()), 2);

    // a change made outside the app reloads a clean file
    let outside = ONE_TEX.replace("square root", "cube root");
    std::fs::write(t.root.join(&one), &outside).unwrap();
    t.wait("the outside change", |w, cx| {
        let editor = w.editor().unwrap();
        let text = editor.read(cx).document().read(cx).buffer().text();
        text.contains("cube root")
    });
    assert!(!t.cx.read(|cx| t.workspace.read(cx).is_dirty(&one, cx)));

    // compile: the PDF loads, nothing to report
    assert_eq!(t.compile(), CompileStatus::Succeeded);
    // the button ticks, for a moment only
    assert!(t.cx.debug_bounds("tick").is_some());
    t.cx.executor().advance_clock(spectrum_ui::TICK);
    t.cx.run_until_parked();
    assert!(t.cx.debug_bounds("tick").is_none());
    // and not at all for an automatic compile
    t.update(|w, window, cx| w.compile(true, window, cx));
    t.wait("the automatic compile", |w, _| !w.is_compiling());
    assert!(t.cx.debug_bounds("tick").is_none());
    t.wait("the PDF", |w, cx| w.pdf().read(cx).page().is_some());
    assert_eq!(t.pdf_pages(), Some(1));
    assert!(t.cx.read(|cx| t.workspace.read(cx).diagnostics().is_empty()));
    assert!(
        t.root.join("main.pdf").is_file(),
        "the copy beside the source"
    );

    // forward: the chapter's line is on page 1, below the main file's paragraph
    t.put_cursor("Sketch the graph");
    let sketch = t.forward();
    assert_eq!(sketch.page, 0);
    t.open_file("main.tex");
    t.put_cursor("A function sends");
    t.clear_pulse();
    let function = t.forward();
    assert!(
        function.y < sketch.y,
        "main.tex's paragraph is above the chapter's: {function:?} {sketch:?}"
    );

    // inverse: a double-click on the chapter's line opens the chapter there
    let (x, y) = (sketch.x + sketch.width / 2., sketch.y + sketch.height / 2.);
    t.update(|w, window, cx| w.jump_from_pdf(0, x, y, window, cx));
    t.wait("the jump to the source", |w, _| {
        w.open_file() == Some(Path::new("chapters/one.tex"))
    });
    t.cx.run_until_parked();
    assert_eq!(t.editor().1, 3, "the Sketch line");

    // an error: the compile fails, the Logs list and the editor's underline name the line
    t.put_cursor("Find the domain");
    t.update(|w, _, cx| {
        w.editor()
            .unwrap()
            .update(cx, |e, cx| e.type_text("\\nosuchcommand ", cx));
    });
    assert_eq!(t.compile(), CompileStatus::Failed);
    t.cx.read(|cx| {
        let w = t.workspace.read(cx);
        let error = &w.diagnostics()[0];
        assert_eq!(error.path.as_deref(), Some(Path::new("chapters/one.tex")));
        assert_eq!(error.line, Some(2));
        let marks = w.squiggles(Path::new("chapters/one.tex"));
        let text = w
            .editor()
            .unwrap()
            .read(cx)
            .document()
            .read(cx)
            .buffer()
            .text();
        assert!(
            marks
                .iter()
                .any(|m| text[m.range.clone()].contains("nosuchcommand")),
            "{marks:?}"
        );
        assert!(
            w.compile_summary(cx).contains("1 error"),
            "{}",
            w.compile_summary(cx)
        );
    });
    // the compile saved the file first
    assert!(
        std::fs::read_to_string(t.root.join(&one))
            .unwrap()
            .contains("\\nosuchcommand")
    );

    deleted_outside(&mut t, &one);
}

/// A file deleted outside the app is marked in its tab, and typing on doesn't put it back.
fn deleted_outside(t: &mut Loop<'_>, one: &Path) {
    std::fs::remove_file(t.root.join(one)).unwrap();
    let gone = one.to_path_buf();
    t.wait("the deleted mark", move |w, _| w.is_deleted(&gone));
    t.update(|w, _, cx| {
        w.editor().unwrap().update(cx, |e, cx| e.type_text("x", cx));
    });
    t.cx.executor().advance_clock(Duration::from_secs(3));
    t.cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(200));
    t.cx.run_until_parked();
    assert!(
        !t.root.join(one).exists(),
        "the pause-and-save left it deleted"
    );
    assert_eq!(
        t.cx.read(|cx| t.workspace.read(cx).tabs().len()),
        2,
        "its tab stays"
    );
}

#[gpui_kit::test]
fn typst_loop_compile_and_jump_by_words(cx: &mut TestAppContext) {
    if !pdfium() || !has("typst") {
        return;
    }
    let mut t = open(&[("main.typ", MAIN_TYP)], cx);
    assert_eq!(t.compile(), CompileStatus::Succeeded);
    t.wait("the PDF", |w, cx| w.pdf().read(cx).page().is_some());
    assert_eq!(t.pdf_pages(), Some(1));

    // forward: the line's words are found on the page, below the paragraph before them
    t.put_cursor("A function sends");
    let function = t.forward();
    t.clear_pulse();
    t.put_cursor("Sketch the graph");
    t.wait("the first pulse to go", |w, cx| {
        w.pdf().read(cx).pulsing().is_empty()
    });
    let sketch = t.forward();
    assert_eq!((function.page, sketch.page), (0, 0));
    assert!(function.y < sketch.y, "{function:?} {sketch:?}");

    // inverse: the PDF line's words select their place in the source
    t.put_cursor("= Domains");
    let (x, y) = (sketch.x + sketch.width / 2., sketch.y + sketch.height / 2.);
    t.update(|w, window, cx| w.jump_from_pdf(0, x, y, window, cx));
    t.wait("the jump to the source", |w, cx| {
        let editor = w.editor().unwrap();
        !editor.read(cx).selections().primary().is_empty()
    });
    assert_eq!(t.editor().1, 4, "the Sketch line");

    // a Typst error is listed with its line
    t.put_cursor("Sketch the graph");
    t.update(|w, _, cx| {
        w.editor()
            .unwrap()
            .update(cx, |e, cx| e.type_text("#nosuchfunction() ", cx));
    });
    assert_eq!(t.compile(), CompileStatus::Failed);
    t.cx.read(|cx| {
        let w = t.workspace.read(cx);
        let error = &w.diagnostics()[0];
        assert_eq!(error.path.as_deref(), Some(Path::new("main.typ")));
        assert_eq!(error.line, Some(5));
        assert_ne!(w.squiggles(Path::new("main.typ")), []);
    });
}

const THESIS: &str = "\\documentclass{report}\n\\usepackage{amsmath}\n\\newcommand{\\R}{\\mathbb{R}}\n\\begin{document}\n\\include{chapters/one}\n\\include{chapters/two}\n\\end{document}\n";
const CHAPTER_ONE: &str = "\\chapter{One}\\label{ch:one}\nThe square $x^2 + 1$ is never zero.\n\\begin{equation}\n  \\int_0^1 x\\,dx = \\tfrac12\n\\end{equation}\n";
const CHAPTER_TWO: &str = "\\chapter{Two}\nSee Chapter~\\ref{ch:one}.\n";

/// Session 3d: Only the open chapter and Whole document, Recompile from scratch, the compile menu's
/// documents, the Logs filter and the maths and figure previews, with this computer's pdfLaTeX.
#[gpui_kit::test]
fn compile_extras_chapters_scratch_and_previews(cx: &mut TestAppContext) {
    use spectrum_app::workspace::{CompileAsk, LogFilter};
    use spectrum_core::settings::CompileEngine;
    if !pdfium() || !has("pdflatex") {
        return;
    }
    let mut t = open(
        &[
            ("thesis.tex", THESIS),
            ("chapters/one.tex", CHAPTER_ONE),
            ("chapters/two.tex", CHAPTER_TWO),
            ("notes.md", "# Notes\n"),
        ],
        cx,
    );
    t.update(|w, _, cx| w.set_engine(CompileEngine::PdfLatex, cx));
    assert_eq!(t.compile(), CompileStatus::Succeeded);
    assert_eq!(t.pdf_pages(), Some(2));

    // the open chapter alone, named in the PDF pane, then the whole document again
    t.open_file("chapters/two.tex");
    t.update(|w, _, cx| w.set_chapter_only(true, cx));
    assert_eq!(t.compile(), CompileStatus::Succeeded);
    t.cx.read(|cx| {
        let last = t.workspace.read(cx).last_compile().unwrap();
        assert_eq!(last.only.as_deref(), Some("chapters/two"));
    });
    t.update(|w, window, cx| {
        w.compile_with(
            CompileAsk {
                whole: true,
                ..CompileAsk::default()
            },
            window,
            cx,
        );
    });
    t.wait("the whole document", |w, _| !w.is_compiling());
    t.cx.read(|cx| assert!(t.workspace.read(cx).last_compile().unwrap().only.is_none()));

    // from scratch still compiles; the menu lists the documents
    t.update(|w, window, cx| {
        w.compile_with(
            CompileAsk {
                fresh: true,
                ..CompileAsk::default()
            },
            window,
            cx,
        );
    });
    t.wait("the compile from scratch", |w, _| !w.is_compiling());
    t.cx.read(|cx| {
        let last = t.workspace.read(cx).last_compile().unwrap();
        assert_eq!(last.status, CompileStatus::Succeeded);
    });
    t.update(|w, _, cx| w.toggle_compile_menu(cx));
    t.wait("the menu's documents", |w, _| w.menu_info().docs.len() == 2);
    t.update(|w, _, cx| w.toggle_compile_menu(cx));

    t.update(|w, _, cx| w.set_log_filter(LogFilter::Errors, cx));
    t.cx.read(|cx| assert_eq!(t.workspace.read(cx).log_filter(), LogFilter::Errors));

    // the maths at the cursor (turned on in Settings › Editor), with the thesis's preamble, and Preview this figure
    t.cx.update(|_, cx| {
        cx.set_global(spectrum_editor::TypingSettings {
            maths_preview: true,
            ..spectrum_editor::TypingSettings::get(cx)
        });
    });
    t.open_file("chapters/one.tex");
    t.put_cursor("^2 + 1");
    t.wait("the maths preview", |w, _| w.maths_rendered() > 0);
    t.cx.read(|cx| {
        assert_eq!(
            t.workspace.read(cx).maths_pictures(),
            1,
            "drawn, not a note"
        );
    });
    t.put_cursor("\\int_0");
    t.update(|w, _, cx| {
        w.editor()
            .unwrap()
            .update(cx, spectrum_editor::EditorView::preview_figure);
    });
    t.wait("the figure preview", |w, _| w.figure_drawn());
    t.cx.read(|cx| assert_eq!(t.workspace.read(cx).figure_preview(), Some("equation")));
}

/// The Jyutping sheet's In the .tex file (I27): Add to preamble writes the package into the open main file
/// editor, and Wrap selection in \xjyutping* wraps the editor's selection.
#[gpui_kit::test]
fn jyutping_sheet_adds_the_package_and_wraps_the_selection(cx: &mut TestAppContext) {
    use spectrum_app::jyutping_sheet::WrapAsk;
    use spectrum_convert::jyutping::JyutpingMode;
    let mut t = open(&[("main.tex", MAIN_TEX)], cx);
    t.update(WorkspaceView::open_jyutping);
    t.wait("the sheet", |w, _| w.jyutping_sheet().is_some());
    let sheet =
        t.cx.read(|cx| t.workspace.read(cx).jyutping_sheet().cloned())
            .unwrap();
    t.cx.update(|_, cx| {
        sheet.update(cx, |s, cx| {
            s.set_mode(JyutpingMode::Manual, cx);
            s.preamble(false, cx);
        });
    });
    t.cx.run_until_parked();
    let (text, _) = t.editor();
    let package = text
        .find("\\usepackage")
        .expect("the package is in the preamble");
    assert!(text[package..].contains("xjyutping"), "{text}");
    assert!(package < text.find("\\begin{document}").unwrap());

    let at = text.find("every element").unwrap();
    t.update(|w, _, cx| {
        w.editor().unwrap().update(cx, |e, cx| {
            e.set_selections(
                SelectionSet::new(vec![spectrum_editor::Selection::new(at, at + 5)], 0),
                cx,
            );
        });
    });
    t.cx.update(|_, cx| sheet.update(cx, |s, cx| s.wrap(WrapAsk::Star, cx)));
    t.cx.run_until_parked();
    assert!(t.editor().0.contains("\\xjyutping*{every} element"));
    t.cx.read(|cx| {
        assert!(
            t.workspace.read(cx).jyutping_sheet().is_none(),
            "a wrap closes the sheet"
        );
    });
}
#[gpui_kit::test]
fn a_typst_chapters_outline_is_its_whole_documents(cx: &mut TestAppContext) {
    let main = "= Introduction\n#include \"chapters/one.typ\"\n= Conclusion\n";
    let one = "= A worked example\n#figure(image(\"a.png\"), caption: [x])\n";
    let mut t = open(&[("main.typ", main), ("chapters/one.typ", one)], cx);
    t.open_file("chapters/one.typ");
    t.wait("the whole document's outline", |w, _| {
        w.outline().len() == 4
    });
    t.cx.read(|cx| {
        let outline = t.workspace.read(cx).outline();
        let titles: Vec<_> = outline.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Introduction",
                "A worked example",
                "Figure 1: x",
                "Conclusion"
            ]
        );
        // the main file's headings open it; the open chapter's are in the editor showing it
        assert_eq!(outline[0].file.as_deref(), Some(Path::new("main.typ")));
        assert_eq!(outline[1].file, None);
    });
}

#[gpui_kit::test]
fn a_found_reference_opens_its_file_at_its_line(cx: &mut TestAppContext) {
    use spectrum_app::workspace::Usage;
    let mut t = open(&[("main.tex", MAIN_TEX), ("chapters/one.tex", ONE_TEX)], cx);
    t.open_file("main.tex");
    let found = vec![
        Usage {
            rel: "main.tex".into(),
            line: 2,
            column: 0,
            text: "\\section{Functions}".into(),
        },
        Usage {
            rel: "chapters/one.tex".into(),
            line: 3,
            column: 6,
            text: "Sketch the graph on the interval from zero to four.".into(),
        },
    ];
    t.update(|w, _, cx| w.show_usages(found.clone(), cx));
    t.cx.read(|cx| assert_eq!(t.workspace.read(cx).usages().map(<[_]>::len), Some(2)));
    t.update(|w, window, cx| w.go_to_usage(1, window, cx));
    t.wait("the chapter at the reference's line", |w, _| {
        w.open_file() == Some(Path::new("chapters/one.tex"))
    });
    t.wait("the cursor on line 4", |w, cx| {
        let editor = w.editor().unwrap().read(cx);
        let head = editor.selections().primary().head;
        editor
            .document()
            .read(cx)
            .buffer()
            .offset_to_point(head)
            .line
            == 3
    });
    // the list stays for the next place, until Done
    t.update(|w, _, cx| w.close_usages(cx));
    t.cx.read(|cx| assert!(t.workspace.read(cx).usages().is_none()));
}

/// LS7: Compile checks the document and the chapter it pulls in first (the chapter closed, the main
/// file as typed); the sheet lists each mistake, one goes to its line, and nothing compiles.
#[gpui_kit::test]
fn the_syntax_check_lists_mistakes_and_goes_to_one(cx: &mut TestAppContext) {
    let broken = MAIN_TEX.replace("\\section{Functions}", "\\section{Functions");
    let chapter = "\\section{A worked example}\nFind the domain }.\n";
    let mut t = open(&[("main.tex", &broken), ("chapters/one.tex", chapter)], cx);
    t.open_file("main.tex");
    t.update(|w, window, cx| w.compile(false, window, cx));
    t.wait("the syntax check's question", |w, _| {
        w.syntax_question().is_some()
    });
    let found: Vec<(String, usize, String)> = t.cx.read(|cx| {
        let (doc, found) = t.workspace.read(cx).syntax_question().unwrap();
        assert_eq!(doc, Path::new("main.tex"));
        found
            .iter()
            .map(|f| {
                let file = f.file.to_string_lossy().replace('\\', "/");
                (file, f.line, f.message.clone())
            })
            .collect()
    });
    assert_eq!(
        found,
        [
            ("main.tex".into(), 2, "A { that’s never closed".into()),
            (
                "chapters/one.tex".into(),
                1,
                "A } that closes nothing".into()
            ),
        ]
    );
    t.update(|w, window, cx| w.syntax_go(1, window, cx));
    t.wait("the chapter at its line", |w, cx| {
        w.open_file() == Some(Path::new("chapters/one.tex"))
            && w.editor().is_some_and(|e| {
                let e = e.read(cx);
                let buffer = e.document().read(cx).buffer();
                buffer.offset_to_point(e.selections().primary().head).line == 1
            })
    });
    t.cx.read(|cx| {
        let w = t.workspace.read(cx);
        assert!(w.syntax_question().is_none());
        assert!(!w.is_compiling() && w.last_compile().is_none());
    });
}
