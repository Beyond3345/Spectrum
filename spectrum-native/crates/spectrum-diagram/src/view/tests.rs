//! The composer's view with a stub compiler (no engine): a 2.8 file opens and previews without
//! being written, typing in Code saves and compiles once it rests, a preview that failed says so,
//! a hand-edited file opens in Code, and the gallery makes a new diagram's file.
#![allow(clippy::unwrap_used, reason = "test helpers")]

use super::{ComposerEvent, ComposerOptions, ComposerView};
use crate::format::tests::fixtures;
use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::preview::{
    PreviewCompiler, PreviewError, PreviewJob, PreviewOutcome, PreviewStatus, SheetOutcome,
};
use crate::scene::{Gesture, Scene};
use crate::session::Tab;
use crate::studio::{
    CodeContext, DrawnSheet, FieldValue, Inspector, PaletteGroup, ParseError, Parsed, RawBlock,
    Sheet, Studio, StudioError, StudioId, Studios, Tool,
};
use crate::studios::plots::model::{PlotModel, Source};
use futures::future::BoxFuture;
use gpui_kit::{
    AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, WindowOptions,
};
use serde_json::Value;
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Answers every compile with what the test set, and keeps the jobs it was given.
#[derive(Default)]
struct Stub {
    jobs: Mutex<Vec<PreviewJob>>,
    answer: Mutex<PreviewOutcome>,
    mermaid_jobs: Mutex<Vec<(String, Value)>>,
    mermaid_answer: Mutex<Option<Result<String, String>>>,
}

impl PreviewCompiler for Stub {
    fn compile(&self, job: PreviewJob) -> BoxFuture<'static, PreviewOutcome> {
        self.jobs.lock().unwrap().push(job);
        let answer = self.answer.lock().unwrap().clone();
        Box::pin(async move { answer })
    }

    fn render_mermaid(
        &self,
        source: String,
        config: Value,
    ) -> Option<BoxFuture<'static, Result<String, String>>> {
        self.mermaid_jobs.lock().unwrap().push((source, config));
        let answer = self.mermaid_answer.lock().unwrap().clone()?;
        Some(Box::pin(async move { answer }))
    }

    fn draw_sheet(&self, _: Sheet) -> BoxFuture<'static, SheetOutcome> {
        Box::pin(async {
            SheetOutcome {
                failure: Some("No TeX in this test.".into()),
                ..SheetOutcome::default()
            }
        })
    }
}

fn flowchart() -> String {
    fixtures()
        .into_iter()
        .find(|(p, _)| p == "figures/diagram-1.tex")
        .map(|(_, text)| text)
        .unwrap()
}

fn composer<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    file: Option<&str>,
) -> (Entity<ComposerView>, Arc<Stub>, &'a mut VisualTestContext) {
    composer_with(cx, root, file, crate::studios::built_in())
}

fn composer_with<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    file: Option<&str>,
    studios: Studios,
) -> (Entity<ComposerView>, Arc<Stub>, &'a mut VisualTestContext) {
    let stub = Arc::new(Stub::default());
    let (view, cx) = composer_with_stub(cx, root, file, studios, &stub);
    (view, stub, cx)
}

fn composer_with_stub<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    file: Option<&str>,
    studios: Studios,
    stub: &Arc<Stub>,
) -> (Entity<ComposerView>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        spectrum_theme::init(cx);
        SpectrumTheme::apply(ThemeMode::Light, ColourStyle::Spectrum, cx);
        spectrum_editor::init(cx);
        super::bind_keys(cx);
    });
    let options = ComposerOptions {
        root: root.to_path_buf(),
        settings_file: None,
        studios,
        compiler: stub.clone(),
        typst_version: String::new(),
        typst_document: false,
        typst_built_in: true,
    };
    let file = file.map(str::to_owned);
    let opened = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| ComposerView::new(options, file, window, cx))
        })
    });
    let (window, view) = cx.foreground_executor().block_test(opened).unwrap();
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    (view, cx)
}

/// Runs what is ready until the preview has its answer. A compile that made a PDF has its page
/// drawn before it shows, and where PDFium is installed (`cargo xtask fetch-pdfium`) that is asked
/// of PDFium's own thread: the test's executor neither waits for that thread nor, unless parking
/// is allowed, lets it wake a task. Without this the test passed or failed by whether PDFium was
/// there.
fn preview_settled(view: &Entity<ComposerView>, cx: &mut VisualTestContext) {
    cx.executor().allow_parking();
    for _ in 0..1000 {
        cx.run_until_parked();
        let compiling = cx.update(|_, cx| {
            view.read(cx)
                .editor()
                .is_some_and(|e| e.preview.status == PreviewStatus::Compiling)
        });
        if !compiling {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the preview was still compiling after five seconds");
}

/// Typing stops long enough for the preview to compile. The spinner redraws while the clock moves, so
/// PDFium's thread can answer before it gets there: parking is allowed first.
fn typing_rests(view: &Entity<ComposerView>, cx: &mut VisualTestContext) {
    cx.executor().allow_parking();
    cx.executor().advance_clock(Duration::from_millis(800));
    preview_settled(view, cx);
}

#[gpui_kit::test]
fn a_2_8_file_opens_on_the_canvas_and_previews_without_being_written(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let text = flowchart();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    let file = dir.path().join("diagrams/flow.tex");
    std::fs::write(&file, &text).unwrap();
    let written = std::fs::metadata(&file).unwrap().modified().unwrap();

    let (view, stub, cx) = composer(cx, dir.path(), Some("diagrams/flow.tex"));
    cx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.tab(), Some(Tab::Draw));
        assert_eq!(view.title(), "flow.tex");
        assert!(!view.session().unwrap().is_changed());
        // the stub made no PDF
        assert_eq!(
            view.preview_state(),
            Some((Some("Couldn’t compile".into()), false))
        );
    });
    // compiled once, as the file is; nothing saved, so not a byte of it changed
    let jobs = stub.jobs.lock().unwrap().clone();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].rel, "diagrams/flow.tex");
    assert_eq!(jobs[0].root, dir.path());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        written
    );
}

#[gpui_kit::test]
fn typing_in_code_saves_and_compiles_once_it_rests(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    let file = dir.path().join("diagrams/flow.tex");
    std::fs::write(&file, flowchart()).unwrap();
    let (view, stub, cx) = composer(cx, dir.path(), Some("diagrams/flow.tex"));
    *stub.answer.lock().unwrap() = PreviewOutcome {
        pdf: Some(dir.path().join("diagrams/flow.pdf")),
        errors: vec![PreviewError {
            line: Some(3),
            message: "Undefined control sequence".into(),
        }],
        ..PreviewOutcome::default()
    };

    let saved = Arc::new(Mutex::new(Vec::new()));
    let _heard = cx.update(|_, cx| {
        let saved = saved.clone();
        cx.subscribe(&view, move |_, event: &ComposerEvent, _| {
            if let ComposerEvent::Saved(rel) = event {
                saved.lock().unwrap().push(rel.clone());
            }
        })
    });
    cx.update(|window, cx| {
        view.update(cx, |v, cx| v.set_tab(Tab::Code, window, cx));
        let code = view.read(cx).editor().unwrap().code_view.clone();
        code.update(cx, |c, cx| c.type_text("% a note\n", cx));
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let view = view.read(cx);
        let session = view.session().unwrap();
        assert!(session.is_changed() && session.edited_by_hand());
        assert!(session.code().starts_with("% a note\n"));
    });
    assert_eq!(stub.jobs.lock().unwrap().len(), 1, "not until typing rests");

    typing_rests(&view, cx);
    assert_eq!(stub.jobs.lock().unwrap().len(), 2);
    assert_eq!(*saved.lock().unwrap(), ["diagrams/flow.tex"]);
    let on_disk = std::fs::read_to_string(&file).unwrap();
    cx.update(|_, cx| {
        let view = view.read(cx);
        let session = view.session().unwrap();
        assert!(!session.is_changed());
        assert_eq!(session.file_text(), on_disk);
        assert!(on_disk.starts_with("% a note\n"));
        // TeX carried on past an error: a PDF, and the error said
        assert_eq!(
            view.preview_state(),
            Some((Some("Compiled with an error".into()), true))
        );
    });
}

#[gpui_kit::test]
fn a_hand_edited_file_opens_in_code_with_the_note(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    // the body changed outside the composer: the last line's hash no longer matches it
    let text = flowchart().replacen("\\begin{tikzpicture}", "\\begin{tikzpicture}% mine", 1);
    assert_ne!(text, flowchart());
    std::fs::write(dir.path().join("diagrams/flow.tex"), &text).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("diagrams/flow.tex"));
    cx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.tab(), Some(Tab::Code));
        assert!(view.editor().unwrap().edited_note);
        assert_eq!(view.session().unwrap().file_text(), text);
    });
}

#[gpui_kit::test]
fn the_gallery_makes_the_chosen_starters_file_and_opens_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, stub, cx) = composer(cx, dir.path(), None);
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).title(), "Draw a diagram");
        assert_eq!(view.read(cx).file(), None);
    });
    // Enter makes the starter the gallery opens on, under the free name it offers
    cx.update(|window, cx| view.update(cx, |v, cx| v.create(window, cx)));
    cx.run_until_parked();
    let rel = cx
        .update(|_, cx| view.read(cx).file().map(str::to_owned))
        .unwrap();
    assert!(rel.starts_with("diagrams/"), "{rel}");
    let text = std::fs::read_to_string(dir.path().join(&rel)).unwrap();
    assert!(crate::has_drawing(&text));
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).session().unwrap().file_text(), text);
    });
    assert!(stub.jobs.lock().unwrap().len() <= 1);
}

/// Each sheet heard back: its key, and its pages or why not.
type Heard = Vec<(String, Result<usize, String>)>;

/// A built-in studio that asks for one sheet, once, and keeps what it hears back.
struct Asking {
    studio: Arc<dyn Studio>,
    asked: Mutex<bool>,
    heard: Arc<Mutex<Heard>>,
}

impl Studio for Asking {
    fn id(&self) -> StudioId {
        self.studio.id()
    }
    fn output(&self, drawing: &Drawing) -> &'static str {
        self.studio.output(drawing)
    }
    fn draws(&self, drawing: &Drawing) -> bool {
        self.studio.draws(drawing)
    }
    fn empty_model(&self, mode: &str) -> Option<Value> {
        self.studio.empty_model(mode)
    }
    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        context: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        self.studio.to_code(drawing, raw, context)
    }
    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        self.studio.parse(picture, language, current)
    }
    fn sheets(&self, _: &Drawing) -> Vec<Sheet> {
        if std::mem::replace(&mut *self.asked.lock().unwrap(), true) {
            return Vec::new();
        }
        vec![Sheet {
            key: "sheet".into(),
            tex: "\\documentclass{standalone}".into(),
        }]
    }
    fn sheet_drawn(&self, key: &str, sheet: Result<&DrawnSheet, &str>) {
        let sheet = sheet.map(|s| s.pages.len()).map_err(str::to_owned);
        self.heard.lock().unwrap().push((key.to_owned(), sheet));
    }
    fn scene(&self, drawing: &Drawing) -> Scene {
        self.studio.scene(drawing)
    }
    fn tools(&self, tab: usize) -> Vec<Tool> {
        self.studio.tools(tab)
    }
    fn palette(&self, drawing: &Drawing, tab: usize) -> Vec<PaletteGroup> {
        self.studio.palette(drawing, tab)
    }
    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        self.studio.gesture(drawing, gesture)
    }
    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        self.studio.inspector(drawing, selection)
    }
    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool {
        self.studio.set_field(drawing, selection, field, value)
    }
}

#[gpui_kit::test]
fn a_sheet_the_studio_asks_for_comes_back_once_with_the_compilers_reason(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    std::fs::write(dir.path().join("diagrams/flow.tex"), flowchart()).unwrap();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let built_in = crate::studios::built_in();
    let studios = Studios::new(
        StudioId::ALL
            .iter()
            .filter_map(|&id| built_in.get(id))
            .map(|studio| {
                Arc::new(Asking {
                    studio,
                    asked: Mutex::new(false),
                    heard: heard.clone(),
                }) as Arc<dyn Studio>
            })
            .collect(),
    );
    let (view, _, cx) = composer_with(cx, dir.path(), Some("diagrams/flow.tex"), studios);
    // the drawing changes: nothing new asked for, nothing more heard
    cx.update(|window, cx| view.update(cx, |v, cx| v.changed(window, cx)));
    cx.run_until_parked();
    assert_eq!(
        *heard.lock().unwrap(),
        [("sheet".to_owned(), Err("No TeX in this test.".to_owned()))]
    );
}

#[gpui_kit::test]
fn a_circuit_opens_on_the_canvas_with_its_folds_commands_and_symbol_sets(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    let text = crate::catalogue::starter("common-emitter")
        .and_then(crate::catalogue::Starter::file_text)
        .unwrap();
    let file = dir.path().join("diagrams/amplifier.tex");
    std::fs::write(&file, text).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("diagrams/amplifier.tex"));
    let resistor = cx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.tab(), Some(Tab::Draw));
        let editor = view.editor().unwrap();
        let (studio, drawing) = (
            editor.session.studio().unwrap(),
            editor.session.drawing().unwrap(),
        );
        assert_eq!(studio.id(), StudioId::Circuits);
        editor
            .scene
            .items
            .iter()
            .map(|item| vec![item.id.clone()])
            .find(|id| {
                studio
                    .inspector(drawing, id)
                    .is_some_and(|i| i.title == "Resistor")
            })
            .unwrap()
    });
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.select(&resistor, cx);
            let editor = view.editor().unwrap();
            let fields = editor.inspected().unwrap().fields;
            let fold = "Voltage, current and more";
            // closed until something in it is set, or the user opens it
            assert!(!super::panels::fold_open(editor, fold, &fields));
            view.set_field("voltage", &FieldValue::Text("v_C".into()), window, cx);
            let editor = view.editor().unwrap();
            let fields = editor.inspected().unwrap().fields;
            assert!(super::panels::fold_open(editor, fold, &fields));
            // Turn, by its button or its key
            let before = editor.session.code().to_owned();
            view.run_command("turn", window, cx);
            let editor = view.editor().unwrap();
            assert_ne!(editor.session.code(), before);
            assert_eq!(editor.selection, resistor);
            // a drag's end with nothing to settle changes nothing
            let before = editor.session.code().to_owned();
            view.run_command("settle", window, cx);
            assert_eq!(view.editor().unwrap().session.code(), before);
            // Symbol sets… shows the drawing's Style with the sets open
            view.show_fold(crate::studio::SETS_FOLD, cx);
            let editor = view.editor().unwrap();
            assert_eq!(editor.selection.len(), 0);
            let fields = editor.inspected().unwrap().fields;
            assert!(super::panels::fold_open(
                editor,
                crate::studio::SETS_FOLD,
                &fields
            ));
            assert!(fields.iter().any(|f| f.id == "set:circuitikz-logic"));
        });
    });
    // the wire tool stays for the next wire; the file is saved with what changed
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.pick_tool("wire", window, cx);
            let editor = view.editor_mut().unwrap();
            editor.trace = vec![
                crate::scene::Pt::new(60., 0.),
                crate::scene::Pt::new(68., 0.),
            ];
            view.finish_trace(window, cx);
            assert_eq!(view.editor().unwrap().tool, "wire");
        });
    });
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("\\draw (15,0) -- (17,0);"), "{saved}");
    assert!(
        saved.contains("v={$v_C$}") || saved.contains("v_={$v_C$}"),
        "{saved}"
    );
}

/// The resistor ladder open on the canvas, with its first two resistors' ids.
fn ladder<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
) -> (Entity<ComposerView>, Vec<String>, &'a mut VisualTestContext) {
    std::fs::create_dir_all(root.join("diagrams")).unwrap();
    let text = crate::catalogue::starter("rc-ladder")
        .and_then(crate::catalogue::Starter::file_text)
        .unwrap();
    std::fs::write(root.join("diagrams/ladder.tex"), text).unwrap();
    let (view, _, cx) = composer(cx, root, Some("diagrams/ladder.tex"));
    (view, vec!["t4".into(), "t6".into()], cx)
}

/// diagram-a-02: the audit of 3.1.
#[gpui_kit::test]
fn a_value_typed_in_the_inspector_is_kept_when_the_canvas_is_clicked(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, resistors, cx) = ladder(cx, dir.path());
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&resistors[..1], cx)));
    cx.run_until_parked();
    let (input, at) = cx.update(|_, cx| {
        let editor = view.read(cx).editor().unwrap();
        let input = editor
            .fields
            .iter()
            .find(|f| f.id == "value")
            .unwrap()
            .input
            .clone();
        // the middle of the other resistor, on the screen
        let other = editor.scene.item(&resistors[1]).unwrap().bounds;
        let grid = editor.grid();
        let (x, y) = editor.view.to_screen(&grid, other.centre());
        let at = editor.pane.origin + gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        (input, at)
    });
    cx.update(|window, cx| {
        input.read(cx).focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("10 kΩ");
    cx.read(|cx| assert_eq!(input.read(cx).value().as_ref(), "10 kΩ", "typed"));
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let editor = view.read(cx).editor().unwrap();
        assert_ne!(
            editor.selection,
            resistors[..1],
            "the click moved the selection"
        );
        assert!(
            editor.session.code().contains("\\qty{10}{\\kilo\\ohm}"),
            "the value typed is gone:\n{}",
            editor.session.code()
        );
    });
}

/// The first resistor picked and a value typed into its box, Return not pressed.
fn typing_a_value(
    view: &Entity<ComposerView>,
    resistor: &[String],
    value: &str,
    cx: &mut VisualTestContext,
) {
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(resistor, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let editor = view.read(cx).editor().unwrap();
        let field = editor.fields.iter().find(|f| f.id == "value").unwrap();
        field.input.read(cx).focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input(value);
}

/// diagram-a-02: Save, and closing the window, don't leave the box.
#[gpui_kit::test]
fn a_value_typed_in_the_inspector_is_saved_without_return(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("diagrams/ladder.tex");
    let (view, resistors, cx) = ladder(cx, dir.path());
    typing_a_value(&view, &resistors[..1], "10", cx);
    let saving = cx.update(|window, cx| view.update(cx, |v, cx| v.save(false, window, cx)));
    cx.run_until_parked();
    assert!(cx.foreground_executor().block_test(saving));
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("a={$10$}"), "{saved}");

    // typed on, then the window closes
    cx.simulate_input(" kΩ");
    cx.update(|_, cx| view.update(cx, |v, _| v.flush()));
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("\\qty{10}{\\kilo\\ohm}"), "{saved}");
    // the value is the picked resistor's alone
    assert_eq!(saved.matches(", a={").count(), 1, "{saved}");
}

/// The texts of the copies kept beside the ladder.
fn kept_copies(root: &Path) -> Vec<String> {
    std::fs::read_dir(root.join("diagrams"))
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains("conflicted copy")
        })
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
        .collect()
}

/// patterns-04: the copy's name is another file's already.
#[gpui_kit::test]
fn a_diagram_closed_after_its_file_changed_is_kept_though_the_copys_name_is_taken(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("diagrams/ladder.tex");
    let (view, resistors, cx) = ladder(cx, dir.path());
    typing_a_value(&view, &resistors[..1], "10", cx);
    std::fs::write(&file, "changed outside").unwrap();
    // the names this second and the next ones would give
    let now = chrono::Local::now();
    for later in 0..4 {
        let when = (now + chrono::Duration::seconds(later)).format("%Y-%m-%d %H%M%S");
        let taken = crate::files::conflict_copy("diagrams/ladder.tex", &when.to_string());
        std::fs::write(dir.path().join(taken), "someone else's").unwrap();
    }
    cx.update(|_, cx| view.update(cx, |v, _| v.flush()));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "changed outside");
    let mine = |text: &String| text.contains("a={$10$}");
    let copies = kept_copies(dir.path());
    assert_eq!(copies.iter().filter(|c| mine(c)).count(), 1, "{copies:?}");
    assert_eq!(copies.len(), 5, "none of the others was written over");

    // closing goes through it more than once (quit, then the window): still one copy
    std::thread::sleep(Duration::from_millis(1100));
    cx.update(|_, cx| view.update(cx, |v, _| v.flush()));
    let copies = kept_copies(dir.path());
    assert_eq!(copies.iter().filter(|c| mine(c)).count(), 1, "{copies:?}");
}

/// patterns-04: neither the file nor a copy can be written.
#[cfg(unix)]
#[gpui_kit::test]
fn a_diagram_that_cannot_be_kept_says_so_and_stays_open(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("diagrams");
    let (view, resistors, cx) = ladder(cx, dir.path());
    typing_a_value(&view, &resistors[..1], "10", cx);
    std::fs::write(folder.join("ladder.tex"), "changed outside").unwrap();
    let allow =
        |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o555);
    let failed = cx.update(|_, cx| view.update(cx, |v, _| v.flush()));
    let closes = cx.update(|window, cx| view.update(cx, |v, cx| v.flush_or_say(window, cx)));
    allow(0o755);
    let (file, why) = failed.expect("the app's quit hears of it");
    assert_eq!(file, folder.join("ladder.tex"));
    assert_ne!(why, "");
    assert!(!closes, "the window stays");
    let said = cx.update(|_, cx| cx.global::<spectrum_ui::LastNotice>().0.title.clone());
    assert_eq!(said, "Couldn’t save ladder.tex");
    // the banner offers the ways out, and the drawing is still here to save
    cx.update(|_, cx| {
        let editor = view.read(cx).editor().unwrap();
        assert_eq!(editor.disk, super::Disk::ChangedOutside);
        assert!(editor.session.is_changed());
    });
    // once it can be written, closing keeps it
    assert!(cx.update(|window, cx| view.update(cx, |v, cx| v.flush_or_say(window, cx))));
    assert_eq!(kept_copies(dir.path()).len(), 1);
}

/// B-333: the window that can't save or keep its drawing asks, and closes only when told to.
#[cfg(unix)]
#[gpui_kit::test]
fn a_diagram_that_cannot_be_kept_closes_only_when_told_to(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("diagrams");
    let (view, resistors, cx) = ladder(cx, dir.path());
    typing_a_value(&view, &resistors[..1], "10", cx);
    std::fs::write(folder.join("ladder.tex"), "changed outside").unwrap();
    let allow =
        |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    let windows = cx.windows().len();
    allow(0o555);
    let closes = cx.update(|window, cx| view.update(cx, |v, cx| v.close_or_ask(window, cx)));
    let asked = cx.pending_prompt();
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    let stayed = cx.windows().len();
    let changed = cx.update(|_, cx| view.read(cx).editor().unwrap().session.is_changed());
    // the close button again, and this time the other answer
    let closes_again = cx.update(|window, cx| view.update(cx, |v, cx| v.close_or_ask(window, cx)));
    allow(0o755);
    cx.simulate_prompt_answer("Close without saving");
    cx.run_until_parked();
    assert!(!closes && !closes_again, "it closed without asking");
    let (title, detail) = asked.expect("a question");
    assert_eq!(title, "Couldn’t save ladder.tex");
    assert!(
        detail.ends_with("your changes since the last save are lost."),
        "{detail}"
    );
    assert_eq!(stayed, windows, "Cancel closed it");
    assert!(changed, "Cancel dropped the drawing");
    assert_eq!(cx.windows().len(), windows - 1, "the window is still open");
    // and nothing was written on the way out, though by now it could be
    assert_eq!(kept_copies(dir.path()).len(), 0);
    let on_disk = std::fs::read_to_string(folder.join("ladder.tex")).unwrap();
    assert_eq!(on_disk, "changed outside");
}

/// diagram-a-03: the audit of 3.1.
#[gpui_kit::test]
fn undoing_a_canvas_change_keeps_what_was_typed_in_code_before_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = ladder(cx, dir.path());
    let rests = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_secs(2));
        preview_settled(&view, cx);
    };
    cx.executor().allow_parking();
    cx.update(|window, cx| {
        view.update(cx, |v, cx| v.set_tab(Tab::Code, window, cx));
        let code = view.read(cx).editor().unwrap().code_view.clone();
        code.update(cx, |c, cx| {
            let at = c.document().read(cx).buffer().text().find("R_1$").unwrap() + 2;
            c.set_selections(
                spectrum_editor::SelectionSet::new(
                    vec![spectrum_editor::Selection::new(at, at + 1)],
                    0,
                ),
                cx,
            );
            c.type_text("9", cx);
        });
    });
    rests(cx);
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.set_tab(Tab::Draw, window, cx);
            let session = &mut v.editor_mut().unwrap().session;
            assert!(session.code().contains("{$R_9$}") && session.can_draw());
            session
                .gesture(&Gesture::Move {
                    ids: vec!["t2".into()],
                    dx: 1.,
                    dy: 0.,
                })
                .unwrap();
            v.changed(window, cx);
        });
    });
    rests(cx);
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.step(true, window, cx);
            assert!(
                v.session().unwrap().code().contains("{$R_9$}"),
                "the typing was undone with the move"
            );
        });
    });
}

const MERMAID_SOURCE: &str = "flowchart LR\n  A --> B\n";
const MERMAID_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5">
    <rect width="10" height="5" fill="red"/>
</svg>"#;

fn mermaid_composer<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    answer: Result<String, String>,
) -> (Entity<ComposerView>, Arc<Stub>, &'a mut VisualTestContext) {
    let rel = "figures/flow.mmd";
    std::fs::create_dir(root.join("figures")).unwrap();
    std::fs::write(root.join(rel), MERMAID_SOURCE).unwrap();
    let stub = Arc::new(Stub {
        mermaid_answer: Mutex::new(Some(answer)),
        ..Stub::default()
    });
    let (view, cx) = composer_with_stub(cx, root, Some(rel), crate::studios::built_in(), &stub);
    preview_settled(&view, cx);
    (view, stub, cx)
}

#[gpui_kit::test]
fn mermaid_compiles_on_open_and_refreshes_from_saved_edits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, stub, cx) = mermaid_composer(cx, dir.path(), Ok(MERMAID_SVG.into()));
    cx.update(|_, cx| {
        let editor = view.read(cx).editor().unwrap();
        assert!(editor.preview.exportable(&editor.on_disk));
        assert!(editor.preview.page.is_some());
    });
    assert_eq!(stub.mermaid_jobs.lock().unwrap()[0].0, MERMAID_SOURCE);
    assert_eq!(
        stub.mermaid_jobs.lock().unwrap()[0].1["securityLevel"],
        "strict"
    );
    assert!(
        stub.jobs.lock().unwrap().is_empty(),
        "the TeX compiler is unused"
    );

    cx.update(|_, cx| {
        let code = view.read(cx).editor().unwrap().code_view.clone();
        code.update(cx, |code, cx| code.type_text("%% added\n", cx));
    });
    cx.run_until_parked();
    assert_eq!(stub.mermaid_jobs.lock().unwrap().len(), 1);
    typing_rests(&view, cx);
    let jobs = stub.mermaid_jobs.lock().unwrap();
    assert_eq!(jobs.len(), 2);
    assert!(jobs[1].0.contains("%% added"));
    let saved = std::fs::read_to_string(dir.path().join("figures/flow.mmd")).unwrap();
    assert!(saved.contains("%% added"));
    cx.update(|_, cx| {
        let editor = view.read(cx).editor().unwrap();
        assert!(editor.preview.exportable(&saved));
    });
    assert!(!dir.path().join("figures/flow.pdf").exists());
}

#[gpui_kit::test]
fn mermaid_exports_both_formats_and_inserts_the_sibling_pdf(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = mermaid_composer(cx, dir.path(), Ok(MERMAID_SVG.into()));
    for (png, ext) in [(false, "pdf"), (true, "png")] {
        let target = dir.path().join(format!("export.{ext}"));
        cx.update(|window, cx| view.update(cx, |view, cx| view.export(png, window, cx)));
        cx.simulate_new_path_selection(|_| Some(target.clone()));
        cx.run_until_parked();
        let bytes = std::fs::read(target).unwrap();
        if png {
            assert_eq!(
                crate::studios::graphs::mermaid::png_size(&bytes).unwrap(),
                (30, 15)
            );
        } else {
            assert!(bytes.starts_with(b"%PDF-1.7"));
        }
    }

    let inserted = Arc::new(Mutex::new(Vec::new()));
    let _heard = cx.update(|_, cx| {
        let inserted = inserted.clone();
        cx.subscribe(&view, move |_, event: &ComposerEvent, _| {
            if let ComposerEvent::Insert { rel, language } = event {
                inserted.lock().unwrap().push((rel.clone(), *language));
            }
        })
    });
    cx.update(|window, cx| view.update(cx, |view, cx| view.insert(window, cx)));
    cx.run_until_parked();
    assert_eq!(
        *inserted.lock().unwrap(),
        [("figures/flow.pdf".into(), DiagramLanguage::Mermaid)]
    );
    assert_eq!(
        std::fs::read(dir.path().join("figures/flow.pdf")).unwrap(),
        std::fs::read(dir.path().join("export.pdf")).unwrap()
    );

    // PNG remains insertable if generating the PDF failed.
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            let picture = view.editor_mut().unwrap().preview.mermaid.as_mut().unwrap();
            Arc::get_mut(picture).unwrap().pdf =
                Err(crate::studios::graphs::mermaid::ExportError::Scale);
            view.insert(window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(
        inserted.lock().unwrap()[1],
        ("figures/flow.png".into(), DiagramLanguage::Mermaid)
    );
    assert_eq!(
        std::fs::read(dir.path().join("figures/flow.png")).unwrap(),
        std::fs::read(dir.path().join("export.png")).unwrap()
    );
}

#[gpui_kit::test]
fn a_failed_mermaid_render_explains_why_and_disables_stale_output(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, stub, cx) = mermaid_composer(cx, dir.path(), Ok(MERMAID_SVG.into()));
    let error = "Mermaid couldn’t parse line 2.";
    *stub.mermaid_answer.lock().unwrap() = Some(Err(error.into()));
    cx.update(|window, cx| view.update(cx, |view, cx| view.compile(window, cx)));
    preview_settled(&view, cx);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            let editor = view.editor().unwrap();
            assert_eq!(editor.preview.status, PreviewStatus::Failed);
            assert!(editor.preview.page.is_some(), "keep the previous image");
            assert!(!editor.preview.exportable(&editor.on_disk));
            assert_eq!(super::saving::render_notice(editor, false).detail, error);
            view.insert(window, cx);
            view.export(false, window, cx);
        });
    });
    cx.run_until_parked();
    assert!(!dir.path().join("figures/flow.pdf").exists());
}

/// Types into the inspector's box for `field` and leaves with Return.
fn type_in(view: &Entity<ComposerView>, field: &str, text: &str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let editor = view.read(cx).editor().unwrap();
        let field = editor.fields.iter().find(|f| f.id == field).unwrap();
        let input = field.input.clone();
        input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus_handle(cx).focus(window, cx);
        });
    });
    cx.run_until_parked();
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn code_of(view: &Entity<ComposerView>, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| view.read(cx).session().unwrap().code().to_owned())
}

/// B-101, B-326: a series added, made another kind and coloured in the inspector.
#[gpui_kit::test]
fn a_plot_is_built_in_the_inspector(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    std::fs::write(dir.path().join("load.csv"), "t;v\n0,5;1\n1,5;3\n").unwrap();
    let text = crate::catalogue::starter("plot")
        .and_then(crate::catalogue::Starter::file_text)
        .unwrap();
    std::fs::write(dir.path().join("diagrams/p.tex"), text).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("diagrams/p.tex"));
    // each step rests, so it is one of its own for Undo
    let rests = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
    };
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            assert_eq!(v.editor().unwrap().selection, [""; 0]);
            v.run_command("add-series", window, cx);
            assert_eq!(v.editor().unwrap().selection, ["s2"]);
        });
    });
    cx.run_until_parked();
    // a formula half typed draws nothing, and its boxes stay
    type_in(&view, "expr", "sin(", cx);
    cx.read(|cx| assert_eq!(view.read(cx).editor().unwrap().selection, ["s2"]));
    type_in(&view, "expr", "sin(x)", cx);
    rests(cx);
    let plain = code_of(&view, cx);
    assert!(plain.contains("{sin(x)}"), "{plain}");

    // the colour is under the fold
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            let editor = v.editor_mut().unwrap();
            let fields = editor.inspected().unwrap().fields;
            let fold = fields.iter().find(|f| f.id == "colour").unwrap().fold;
            assert!(!super::panels::fold_open(editor, fold.unwrap(), &fields));
            editor.folds.insert(fold.unwrap().to_owned(), true);
            cx.notify();
        });
    });
    // a colour is typed in any of its forms; what isn't one is refused with a note
    type_in(&view, "colour", "1F4E9C", cx);
    let code = code_of(&view, cx);
    assert!(code.contains("red,31;green,78;blue,156"), "{code}");
    cx.read(|cx| {
        let editor = view.read(cx).editor().unwrap();
        let colour = editor.fields.iter().find(|f| f.id == "colour").unwrap();
        assert_eq!(colour.input.read(cx).value().as_ref(), "#1f4e9c");
        let well = editor.wells[0].1.read(cx).value();
        assert_eq!(well.map(super::widgets::hex).as_deref(), Some("#1f4e9c"));
    });
    rests(cx);
    let coloured = code_of(&view, cx);
    type_in(&view, "colour", "blu", cx);
    assert_eq!(code_of(&view, cx), coloured);
    let refused = |view: &Entity<ComposerView>, cx: &VisualTestContext| {
        cx.read(|cx| {
            let fields = &view.read(cx).editor().unwrap().fields;
            fields.iter().any(|f| f.refused.is_some())
        })
    };
    assert!(refused(&view, cx));
    // one picked in the well: the box says it, and it is one step to undo
    let well = cx.read(|cx| view.read(cx).editor().unwrap().wells[0].1.clone());
    cx.update(|window, cx| {
        let teal = gpui_kit::rgb(0x0000_8080).into();
        well.update(cx, |well, cx| well.select_color(teal, window, cx));
    });
    cx.run_until_parked();
    assert!(code_of(&view, cx).contains("red,0;green,128;blue,128"));
    assert!(!refused(&view, cx));
    cx.read(|cx| {
        let editor = view.read(cx).editor().unwrap();
        let colour = editor.fields.iter().find(|f| f.id == "colour").unwrap();
        assert_eq!(colour.input.read(cx).value().as_ref(), "#008080");
    });
    rests(cx);
    cx.update(|window, cx| view.update(cx, |v, cx| v.step(true, window, cx)));
    assert_eq!(code_of(&view, cx), coloured);
    cx.update(|window, cx| view.update(cx, |v, cx| v.step(true, window, cx)));
    assert_eq!(code_of(&view, cx), plain);

    // another kind brings its own boxes; a data file is found, and split as it is written
    let pick = |id: &str, value: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            view.update(cx, |v, cx| {
                let fields = v.editor().unwrap().inspected().unwrap().fields;
                let field = fields.iter().find(|f| f.id == id).unwrap();
                v.option_picked(field, value.to_owned(), window, cx);
            });
        });
        cx.run_until_parked();
    };
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&["s2".into()], cx)));
    cx.run_until_parked();
    pick("kind", "points", cx);
    cx.read(|cx| assert_eq!(view.read(cx).editor().unwrap().areas.len(), 1));
    pick("kind", "data", cx);
    let files = cx.read(|cx| view.read(cx).editor().unwrap().data.clone().unwrap());
    assert_eq!(files[0].path, "load.csv");
    assert_eq!(files[0].columns, ["t", "v"]);
    pick("file", "load.csv", cx);
    pick("x", "t", cx);
    pick("y", "v", cx);
    let code = code_of(&view, cx);
    assert!(code.contains("x={t}, y={v}, col sep=semicolon"), "{code}");
}

/// B-327: Import table… in a group of plots, from the menu to the undo.
#[gpui_kit::test]
fn a_table_is_imported_into_the_selected_panel(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    std::fs::write(
        dir.path().join("sales.md"),
        "| Year | Sales |\n| --- | --- |\n| 2021 | 10 |\n| 2022 | 14 |\n",
    )
    .unwrap();
    let group = serde_json::json!({
        "language": "tikz", "pkg": "pgfplots", "version": 5, "style": {},
        "model": { "series": [], "panels": [
            { "series": [{ "id": "s1", "expr": "x" }] },
            { "series": [{ "id": "s1", "expr": "x^3" }] },
        ] },
    });
    let group = Drawing::from_json(&group.to_string()).unwrap();
    let text = crate::format::diagram_file_text(&group, "", None);
    std::fs::write(dir.path().join("diagrams/g.tex"), text).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("diagrams/g.tex"));
    let import = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.update(cx, ComposerView::open_import_table));
        // the project's tables are looked for off the UI thread
        cx.run_until_parked();
        cx.update(|window, cx| view.update(cx, |v, cx| v.apply_import(window, cx)));
        cx.run_until_parked();
        cx.read(|cx| assert!(view.read(cx).import.is_none(), "the sheet is still open"));
    };
    let series = |cx: &mut VisualTestContext| -> [Vec<Source>; 3] {
        let model = cx.read(|cx| {
            let session = view.read(cx).session().unwrap();
            session.drawing().unwrap().model().clone()
        });
        let model: PlotModel = serde_json::from_value(model).unwrap();
        [&model.panels[0], &model.panels[1], &model]
            .map(|plot| plot.series.iter().map(|s| s.source).collect())
    };
    let [first, second, around] = series(cx);
    assert_eq!((first.len(), second.len()), (1, 1));
    // with the second panel's curve selected, in the second panel
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&["p1-s1".into()], cx)));
    import(cx);
    let points = |mut before: Vec<Source>| {
        before.push(Source::Points);
        before
    };
    assert_eq!(
        series(cx),
        [first.clone(), points(second.clone()), around.clone()]
    );
    assert!(code_of(&view, cx).contains("(2021,10) (2022,14)"));
    // one undo takes it all back
    cx.update(|window, cx| view.update(cx, |v, cx| v.step(true, window, cx)));
    assert_eq!(series(cx), [first.clone(), second.clone(), around.clone()]);
    // with nothing selected, in the first
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&[], cx)));
    import(cx);
    assert_eq!(series(cx), [points(first), second, around]);
}

/// Each click in the plot form is an undo step, however fast they follow one another.
#[gpui_kit::test]
fn quick_clicks_in_the_inspector_are_steps_of_their_own(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    std::fs::write(dir.path().join("load.csv"), "t;v\n0,5;1\n1,5;3\n").unwrap();
    let text = crate::catalogue::starter("plot")
        .and_then(crate::catalogue::Starter::file_text)
        .unwrap();
    std::fs::write(dir.path().join("diagrams/p.tex"), text).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("diagrams/p.tex"));
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&["s1".into()], cx)));
    cx.run_until_parked();
    let start = code_of(&view, cx);
    let mut codes = vec![start];
    for (id, value) in [
        ("line", "dashed"),
        ("line", "dotted"),
        ("kind", "data"),
        // sets how the file is split with it
        ("file", "load.csv"),
        ("x", "t"),
        ("y", "v"),
    ] {
        cx.update(|window, cx| {
            view.update(cx, |v, cx| {
                let fields = v.editor().unwrap().inspected().unwrap().fields;
                let field = fields.iter().find(|f| f.id == id).unwrap();
                v.option_picked(field, value.to_owned(), window, cx);
            });
        });
        // the boxes and the list of files, but no time for a rest
        cx.run_until_parked();
        codes.push(code_of(&view, cx));
    }
    codes.dedup();
    for before in codes.iter().rev().skip(1) {
        cx.update(|window, cx| view.update(cx, |v, cx| v.step(true, window, cx)));
        assert_eq!(code_of(&view, cx), *before);
    }
}

/// B-326: a flowchart's fill takes any colour, for several boxes at once.
#[gpui_kit::test]
fn a_flowcharts_colour_is_typed_in_the_inspector(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
    std::fs::write(dir.path().join("diagrams/f.tex"), flowchart()).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("diagrams/f.tex"));
    let boxes: Vec<String> = cx.read(|cx| {
        let editor = view.read(cx).editor().unwrap();
        let ids = editor.scene.items.iter().filter(|i| !i.line);
        ids.take(2).map(|i| i.id.clone()).collect()
    });
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&boxes[..1], cx)));
    type_in(&view, "fill", "Teal!20", cx);
    assert_eq!(code_of(&view, cx).matches("fill=teal!20").count(), 1);
    // two that differ: an empty box left alone clears neither
    cx.update(|_, cx| view.update(cx, |v, cx| v.select(&boxes, cx)));
    type_in(&view, "fill", "", cx);
    assert_eq!(code_of(&view, cx).matches("fill=teal!20").count(), 1);
    type_in(&view, "fill", "#abc", cx);
    let code = code_of(&view, cx);
    assert_eq!(
        code.matches("red,170;green,187;blue,204").count(),
        2,
        "{code}"
    );
}

/// A starter of the gallery open on the canvas.
fn starter<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    name: &str,
) -> (Entity<ComposerView>, &'a mut VisualTestContext) {
    let text = crate::catalogue::starter(name)
        .and_then(crate::catalogue::Starter::file_text)
        .unwrap();
    std::fs::write(root.join("starter.tex"), text).unwrap();
    let (view, _, cx) = composer(cx, root, Some("starter.tex"));
    (view, cx)
}

#[gpui_kit::test]
fn a_long_choice_keeps_its_chevron_and_a_long_command_stays_in_the_panel(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = starter(cx, dir.path(), "gate");
    let long = "Hinge at the top edge (A), stop at the bottom (B)";
    let panel = cx.debug_bounds("composer-inspector").unwrap();
    let chevron = cx.debug_bounds("chevron-field-hinge").expect(long);
    assert!(chevron.right() < panel.right(), "{chevron:?} in {panel:?}");
    drop(view);

    let (view, cx) = starter(cx, dir.path(), "vector-projections");
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let editor = view.editor().unwrap();
            let all: Vec<String> = editor.scene.items.iter().map(|i| i.id.clone()).collect();
            view.select(&all, cx);
        });
    });
    cx.run_until_parked();
    let panel = cx.debug_bounds("composer-inspector").unwrap();
    let button = cx.debug_bounds("command-mirror:x").unwrap();
    assert!(button.right() < panel.right(), "{button:?} in {panel:?}");
}

/// Every text on the canvas.
fn drawn_texts(view: &Entity<ComposerView>, cx: &mut VisualTestContext) -> Vec<String> {
    use crate::scene::Shape;
    cx.update(|_, cx| {
        let items = &view.read(cx).editor().unwrap().scene.items;
        let shapes = items.iter().flat_map(|item| &item.shapes);
        let texts = shapes.filter_map(|shape| match shape {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
        texts.collect()
    })
}

#[gpui_kit::test]
fn a_series_from_a_file_is_drawn_or_the_canvas_says_why_not(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("load.csv"), "time,load\n0,5\n1,6\n7,2\n").unwrap();
    let (view, cx) = starter(cx, dir.path(), "plot");
    let id = cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.run_command("add-series", window, cx);
            view.set_field("kind", &FieldValue::Text("data".into()), window, cx);
            view.editor().unwrap().selection[0].clone()
        })
    });
    cx.run_until_parked();
    let none = "No data file chosen".to_owned();
    assert!(drawn_texts(&view, cx).contains(&none));
    let set = |field: &'static str, value: &'static str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.set_field(field, &FieldValue::Text(value.into()), window, cx);
            });
        });
        cx.run_until_parked();
    };
    set("file", "load.csv", cx);
    set("x", "time", cx);
    set("y", "load", cx);
    let texts = drawn_texts(&view, cx);
    // the axis reaches the file's last x
    assert!(texts.contains(&"7".to_owned()), "{texts:?}");
    assert!(!texts.contains(&none), "{texts:?}");
    let drawn = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let items = &view.read(cx).editor().unwrap().scene.items;
            items.iter().any(|item| item.id == id && item.line)
        })
    };
    assert!(drawn(cx));
    // the code still reads the file
    assert!(code_of(&view, cx).contains("load.csv"));
    // gone from the project, it says so at the next compile
    std::fs::remove_file(dir.path().join("load.csv")).unwrap();
    cx.update(|window, cx| view.update(cx, |view, cx| view.compile(window, cx)));
    cx.run_until_parked();
    let texts = drawn_texts(&view, cx);
    let gone = "load.csv isn’t in the project, so it isn’t drawn here";
    assert!(texts.iter().any(|t| t == gone), "{texts:?}");
    assert!(!drawn(cx));
}

#[gpui_kit::test]
fn a_click_on_a_curve_of_a_group_shows_its_fields_and_its_axes_change_the_code(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let group = serde_json::json!({
        "language": "tikz", "pkg": "pgfplots", "version": 5, "style": {},
        "model": { "series": [], "panels": [
            { "series": [{ "id": "s1", "expr": "x" }] },
            { "series": [{ "id": "s1", "expr": "x^3" }] },
        ] },
    });
    let group = Drawing::from_json(&group.to_string()).unwrap();
    let text = crate::format::diagram_file_text(&group, "", None);
    std::fs::write(dir.path().join("g.tex"), text).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("g.tex"));
    let curve = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let editor = view.editor().unwrap();
            let curve = editor.scene.items.iter().find(|item| item.line).unwrap();
            let id = curve.id.clone();
            view.select(std::slice::from_ref(&id), cx);
            id
        })
    });
    let fields = cx.update(|_, cx| view.read(cx).editor().unwrap().inspected().unwrap().fields);
    assert!(fields.iter().any(|f| f.id == "expr"), "{curve}");
    for (id, field, value) in [("p0-axis", "title", "Mine"), ("p0-axis", "xmin", "-7")] {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.select(&[id.into()], cx);
                view.set_field(field, &FieldValue::Text(value.into()), window, cx);
            });
        });
        assert!(code_of(&view, cx).contains(value), "{field}");
    }
}

#[gpui_kit::test]
fn a_symbol_tex_cannot_draw_says_why_and_is_tried_again_when_asked(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = starter(cx, dir.path(), "common-emitter");
    let failed = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let session = &view.read(cx).editor().unwrap().session;
            let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
            studio.sheets_failed(drawing)
        })
    };
    assert_eq!(failed(cx).as_deref(), Some("No TeX in this test."));
    // the banner's button asks again
    let at = cx.debug_bounds("retry-symbols").unwrap().center();
    cx.simulate_click(at, gpui_kit::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(failed(cx).as_deref(), Some("No TeX in this test."));
    // nothing is asked for until then, so a change doesn't compile them all again
    let asked = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let session = &view.read(cx).editor().unwrap().session;
            let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
            studio.sheets(drawing).len()
        })
    };
    assert_eq!(asked(cx), 0);
    cx.update(|_, cx| {
        let session = &view.read(cx).editor().unwrap().session;
        session.studio().unwrap().retry_sheets();
    });
    assert!(asked(cx) > 0);
}

#[gpui_kit::test]
fn import_table_lists_the_document_as_it_is_when_the_sheet_opens(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = starter(cx, dir.path(), "plot");
    let text = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let open = text.clone();
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            view.set_open_document(move |_| Some(("notes.md".into(), open.borrow().clone())));
        });
    });
    // typed after the composer opened
    *text.borrow_mut() = "| Year | Sales |\n| --- | --- |\n| 2021 | 10 |\n".into();
    cx.update(|_, cx| view.update(cx, ComposerView::open_import_table));
    cx.run_until_parked();
    cx.update(|window, cx| view.update(cx, |view, cx| view.apply_import(window, cx)));
    cx.run_until_parked();
    assert!(code_of(&view, cx).contains("2021"));
}

#[gpui_kit::test]
fn the_canvas_is_used_from_the_keyboard_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("flow.tex"), flowchart()).unwrap();
    let (view, _, cx) = composer(cx, dir.path(), Some("flow.tex"));
    let state = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let editor = view.read(cx).editor().unwrap();
            let on = editor.canvas_focus.is_focused(window);
            (editor.selection.clone(), editor.scene.items.clone(), on)
        })
    };
    // the drawing has the keys as it opens, with the pointer nowhere near it
    let (selection, items, on) = state(cx);
    assert!(on && selection.is_empty());
    cx.simulate_keystrokes("tab");
    assert_eq!(state(cx).0, [items[0].id.clone()]);
    cx.simulate_keystrokes("tab");
    assert_eq!(state(cx).0, [items[1].id.clone()]);
    cx.simulate_keystrokes("shift-tab right");
    let moved = state(cx).1;
    assert!(moved[0].bounds.x > items[0].bounds.x, "an arrow nudges it");
    // past the last item the key leaves the drawing
    for _ in 0..items.len() {
        cx.simulate_keystrokes("tab");
    }
    let (selection, _, on) = state(cx);
    assert!(!on && selection.is_empty());
    // Return on a part of the palette, then on the drawing, places it
    cx.update(|window, cx| {
        let canvas = view.read(cx).editor().unwrap().canvas_focus.clone();
        canvas.focus(window, cx);
        window.focus_prev(cx);
    });
    cx.simulate_keystrokes("enter");
    // a button answers as the key comes up
    cx.simulate_event(gpui_kit::KeyUpEvent {
        keystroke: gpui_kit::Keystroke::parse("enter").unwrap(),
    });
    let tool = cx.read(|cx| view.read(cx).editor().unwrap().tool.clone());
    assert!(tool != "select" && state(cx).2, "{tool}");
    assert_eq!(state(cx).1.len(), items.len());
    cx.simulate_keystrokes("enter");
    assert_eq!(state(cx).1.len(), items.len() + 1);
}

#[gpui_kit::test]
fn a_save_asked_for_during_another_waits_and_takes_what_is_new(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("diagrams/ladder.tex");
    let (view, resistors, cx) = ladder(cx, dir.path());
    let second = cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.select(&resistors[..1], cx);
            view.run_command("turn", window, cx);
            // nobody waits for this one
            drop(view.save(false, window, cx));
            view.select(&resistors[1..], cx);
            view.run_command("turn", window, cx);
            view.save(false, window, cx)
        })
    });
    cx.run_until_parked();
    assert!(cx.foreground_executor().block_test(second));
    let session = cx.read(|cx| {
        let session = view.read(cx).session().unwrap();
        (session.file_text(), session.is_changed())
    });
    assert_eq!(session, (std::fs::read_to_string(&file).unwrap(), false));
}

#[gpui_kit::test]
fn a_drawing_without_parts_has_no_parts_column(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_view, cx) = starter(cx, dir.path(), "gate");
    assert!(cx.debug_bounds("composer-inspector").is_some());
    assert!(cx.debug_bounds("composer-palette").is_none());
}

#[gpui_kit::test]
fn a_drawing_still_fitted_stays_so_when_its_pane_changes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = starter(cx, dir.path(), "gate");
    let zoom = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.read(|cx| view.read(cx).editor().unwrap().view.zoom)
    };
    let was = zoom(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(700.), gpui_kit::px(420.)));
    assert!(zoom(cx) < was);
    // a view of the user's own stays theirs
    cx.update(|_, cx| view.update(cx, |view, cx| view.zoom_by(1.5, cx)));
    let own = zoom(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(760.)));
    assert!((zoom(cx) - own).abs() < 1e-6);
}
