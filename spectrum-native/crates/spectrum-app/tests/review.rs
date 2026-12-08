//! Tools › Review in the workspace (no network, no engine needed): the source checks run off the UI thread and
//! show their findings with their places, a Typst document runs its subset, a row jumps to its line, and Fix with
//! AI hands the finding to the Assistant.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use futures::StreamExt as _;
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use spectrum_ai::{ModelRole, Request};
use spectrum_app::review::{Check, ReviewEvent, ReviewPanel};
use spectrum_app::shell::ShellView;
use spectrum_app::workspace::WorkspaceView;
use spectrum_core::AppPaths;
use spectrum_references::review::{Group, Severity};
use spectrum_theme::{ColourStyle, ThemeMode, ToolsTab};

const MAIN: &str = "\\documentclass{article}\n\\begin{document}\nAs \\cite{nobody99} shows.\n% TODO: tighten this\n\\end{document}\n";

type Asked = Rc<RefCell<Vec<(ModelRole, Request)>>>;

fn open<'a>(
    cx: &'a mut TestAppContext,
    files: &[(&str, &str)],
) -> (
    &'a mut VisualTestContext,
    Entity<WorkspaceView>,
    Asked,
    tempfile::TempDir,
) {
    let dir = tempfile::tempdir().unwrap();
    cx.executor().allow_parking();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root: PathBuf = base.join("paper");
    for (rel, text) in files {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let data = base.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let paths = AppPaths::new(data.clone(), data.join("logs"), base.join("Spectrum"));
    cx.update(|cx| spectrum_app::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| ShellView::new(paths, window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.update(|window, cx| shell.update(cx, |s, cx| s.open_project(root, window, cx)));
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    let asked: Asked = Rc::default();
    let sink = asked.clone();
    cx.update(|_, cx| {
        workspace.update(cx, |w, _| {
            w.set_assistant_source(Rc::new(move |role, request| {
                sink.borrow_mut().push((role, request));
                futures::stream::empty().boxed()
            }));
        });
    });
    wait(cx);
    (cx, workspace, asked, dir)
}

fn wait(cx: &mut VisualTestContext) {
    for _ in 0..30 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn review(cx: &mut VisualTestContext, workspace: &Entity<WorkspaceView>) -> Entity<ReviewPanel> {
    cx.update(|window, cx| {
        workspace.update(cx, |w, cx| w.set_tools_tab(ToolsTab::Review, window, cx));
    });
    wait(cx);
    cx.read(|cx| workspace.read(cx).review_panel().cloned())
        .unwrap()
}

#[gpui_kit::test]
fn the_source_checks_find_what_is_wrong_and_hand_it_on(cx: &mut TestAppContext) {
    let (cx, workspace, asked, _dir) = open(
        cx,
        &[
            ("main.tex", MAIN),
            ("refs.bib", "@book{knuth84, title={The TeXbook}}\n"),
        ],
    );
    let panel = review(cx, &workspace);
    assert_eq!(
        cx.read(|cx| panel.read(cx).doc().map(str::to_owned)),
        Some("main.tex".into())
    );
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.run(
                vec![
                    Check::Group(Group::References),
                    Check::Group(Group::Privacy),
                ],
                cx,
            );
        });
    });
    wait(cx);
    let (missing, todo) = cx.read(|cx| {
        let p = panel.read(cx);
        assert!(!p.is_running());
        let refs = &p.results().groups[&Group::References];
        let missing = refs
            .findings
            .iter()
            .find(|f| f.message.contains("nobody99"))
            .cloned()
            .unwrap();
        let privacy = &p.results().groups[&Group::Privacy];
        let todo = privacy
            .findings
            .iter()
            .find(|f| f.message.contains("TODO"))
            .cloned();
        assert!(p.last_run().is_some());
        (missing, todo)
    });
    assert_eq!(
        (missing.file.as_deref(), missing.line),
        (Some("main.tex"), Some(3))
    );
    assert!(matches!(
        missing.severity,
        Severity::Warning | Severity::Error
    ));
    assert!(todo.is_some(), "the TODO note is found");

    // a row's place opens its file at the line
    cx.update(|_, cx| {
        panel.update(cx, |_, cx| {
            cx.emit(ReviewEvent::Jump {
                file: "main.tex".into(),
                line: 3,
            });
        });
    });
    wait(cx);
    assert_eq!(
        cx.read(|cx| workspace.read(cx).open_file().map(Path::to_path_buf)),
        Some(PathBuf::from("main.tex"))
    );

    // Fix with AI goes to the Assistant with the finding
    cx.update(|_, cx| {
        panel.update(cx, |_, cx| {
            cx.emit(ReviewEvent::Fix {
                prompt: format!(
                    "Review’s References and assets check found this: {}",
                    missing.message
                ),
                file: Some("main.tex".into()),
                line: Some(3),
            });
        });
    });
    wait(cx);
    assert!(cx.read(|cx| workspace.read(cx).assistant_open()));
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, ModelRole::Main);
}

#[gpui_kit::test]
fn a_typst_document_runs_its_subset(cx: &mut TestAppContext) {
    let (cx, workspace, _, _dir) = open(
        cx,
        &[
            (
                "main.typ",
                "= Intro\nAs @nobody shows.\n#bibliography(\"refs.bib\")\n",
            ),
            ("refs.bib", "@book{knuth84, title={The TeXbook}}\n"),
        ],
    );
    let panel = review(cx, &workspace);
    let runs = cx.read(|cx| panel.read(cx).run_all_checks());
    assert!(!runs.contains(&Check::Group(Group::Accessibility)));
    assert!(!runs.contains(&Check::Group(Group::Submission)));
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| p.run(vec![Check::Group(Group::References)], cx));
    });
    wait(cx);
    cx.read(|cx| {
        let p = panel.read(cx);
        let refs = &p.results().groups[&Group::References];
        assert!(
            refs.findings.iter().any(|f| f.message.contains("nobody")),
            "{:?}",
            refs.findings
        );
    });
}
