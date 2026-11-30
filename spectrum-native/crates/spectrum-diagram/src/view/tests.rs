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
use futures::future::BoxFuture;
use gpui_kit::{Entity, TestAppContext, VisualTestContext};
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
}

impl PreviewCompiler for Stub {
    fn compile(&self, job: PreviewJob) -> BoxFuture<'static, PreviewOutcome> {
        self.jobs.lock().unwrap().push(job);
        let answer = self.answer.lock().unwrap().clone();
        Box::pin(async move { answer })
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
    cx.update(|cx| {
        spectrum_theme::init(cx);
        SpectrumTheme::apply(ThemeMode::Light, ColourStyle::Spectrum, cx);
        spectrum_editor::init(cx);
        super::bind_keys(cx);
    });
    let stub = Arc::new(Stub::default());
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
    let (view, cx) = cx.add_window_view(|window, cx| ComposerView::new(options, file, window, cx));
    cx.run_until_parked();
    (view, stub, cx)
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

    cx.executor().advance_clock(Duration::from_millis(800));
    preview_settled(&view, cx);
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
            view.pick_tool("wire", cx);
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
