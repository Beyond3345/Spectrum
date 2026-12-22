//! The panel with a scripted model (no network): rows per document, statuses and Dismiss, the AI review in
//! parts with Stop keeping the parts done, and results kept for the project.
#![allow(clippy::unwrap_used, reason = "test helpers")]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use spectrum_ai::{AssistantMessage, StopReason, StreamEvent};
use spectrum_references::review::{Finding, Group, GroupResult, Severity};
use spectrum_theme::{ColourStyle, ThemeMode};

use super::{Check, ReviewPanel, Tone, checks_for};
use spectrum_i18n::Locale;

type Calls = Rc<RefCell<Vec<UnboundedSender<StreamEvent>>>>;

fn panel(
    cx: &mut TestAppContext,
    root: std::path::PathBuf,
) -> (Entity<ReviewPanel>, Calls, &mut VisualTestContext) {
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let calls: Calls = Rc::default();
    let sink = calls.clone();
    let (panel, cx) = cx.add_window_view(|_, cx| {
        let mut p = ReviewPanel::new(
            root,
            Rc::new(move |_, _| {
                let (tx, rx) = futures::channel::mpsc::unbounded();
                sink.borrow_mut().push(tx);
                rx.boxed()
            }),
            cx,
        );
        p.doc = Some("main.tex".into());
        p.ai_ready = true;
        p
    });
    (panel, calls, cx)
}

fn answer(calls: &Calls, call: usize, text: &str) {
    let calls = calls.borrow();
    calls[call]
        .unbounded_send(StreamEvent::TextDelta(text.into()))
        .unwrap();
    calls[call]
        .unbounded_send(StreamEvent::Stop {
            reason: StopReason::EndTurn,
            message: AssistantMessage {
                text: String::new(),
                tool_calls: Vec::new(),
                replay: None,
            },
        })
        .unwrap();
}

fn finding(severity: Severity, message: &str) -> Finding {
    Finding {
        group: Group::References,
        severity,
        message: message.into(),
        file: Some("main.tex".into()),
        line: Some(3),
        page: None,
        fixable: true,
    }
}

#[test]
fn typst_and_markdown_show_their_subsets() {
    assert_eq!(checks_for("main.tex").len(), 7);
    let typst = checks_for("paper.typ");
    assert!(!typst.contains(&Check::Group(Group::Accessibility)));
    assert!(!typst.contains(&Check::Group(Group::Submission)));
    assert!(typst.contains(&Check::Verify) && typst.contains(&Check::Ai));
    assert_eq!(checks_for("notes.md"), typst);
    assert_eq!(
        Check::Group(Group::References).tags("paper.typ", false, Locale::EnAu)[0],
        "@ref and #cite"
    );
    assert_eq!(
        Check::Group(Group::Privacy).tags("notes.md", false, Locale::EnAu)[1],
        "TODO notes"
    );
    assert!(
        Check::Group(Group::Accessibility)
            .tags("main.tex", true, Locale::EnAu)
            .contains(&"PDF tags and alt text")
    );
}

#[gpui_kit::test]
fn statuses_count_what_isnt_dismissed_and_gaps_arent_a_pass(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (panel, _, cx) = panel(cx, dir.path().to_path_buf());
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.run(
                vec![
                    Check::Group(Group::References),
                    Check::Group(Group::Accessibility),
                ],
                cx,
            );
            assert!(p.running(Check::Group(Group::References)));
            let error = finding(Severity::Error, "No entry “x”");
            let result = GroupResult {
                doc: "main.tex".into(),
                findings: vec![error.clone(), finding(Severity::Warning, "Unused “y”")],
                ..GroupResult::default()
            };
            p.set_group(Group::References, result, true, cx);
            p.set_group(
                Group::Accessibility,
                GroupResult {
                    gap: Some("Compile first: most of these checks read the PDF.".into()),
                    ..GroupResult::default()
                },
                true,
                cx,
            );
            assert!(!p.is_running());
            assert_eq!(
                p.group_status(Group::References, Locale::EnAu),
                Some(("1 error · 1 warning".into(), Tone::Fail))
            );
            assert_eq!(
                p.group_status(Group::Accessibility, Locale::EnAu),
                Some(("Not checked".into(), Tone::Quiet))
            );
            p.dismiss(error.id(), cx);
            assert_eq!(
                p.group_status(Group::References, Locale::EnAu),
                Some(("1 warning".into(), Tone::Warn))
            );
            p.ran("main.tex".into(), cx);
            p.note_change(cx);
            assert!(p.last_run().unwrap().changed);
        });
    });
    // kept for the project: a new panel on the same folder shows them
    let root = dir.path().to_path_buf();
    let again = cx.update(|_, cx| {
        let source: crate::assistant::Source = Rc::new(|_, _| futures::stream::empty().boxed());
        cx.new(|cx| ReviewPanel::new(root, source, cx))
    });
    cx.update(|_, cx| {
        let p = again.read(cx);
        assert_eq!(p.dismissed().len(), 1);
        assert!(p.results().groups.contains_key(&Group::References));
    });
    cx.update(|_, cx| again.update(cx, ReviewPanel::reset));
    cx.update(|_, cx| assert!(again.read(cx).results().is_empty()));
}

#[gpui_kit::test]
fn the_ai_review_reads_a_long_document_in_parts_and_stop_keeps_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut tex = String::from("\\documentclass{article}\n\\begin{document}\n");
    for s in 0..60 {
        let _ = writeln!(tex, r"\section{{Part {s}}}");
        for _ in 0..60 {
            tex.push_str(
                "A line of the paper that says something about the engine and its results.\n",
            );
        }
    }
    tex.push_str("\\end{document}\n");
    std::fs::write(dir.path().join("main.tex"), &tex).unwrap();
    let (panel, calls, cx) = panel(cx, dir.path().to_path_buf());
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.running.insert(Check::Ai);
            p.start_ai(Vec::new(), cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(calls.borrow().len(), 1);
    answer(
        &calls,
        0,
        r#"{"summary": "Part one reads well.", "strengths": ["Clear"], "score": 6, "confidence": 3,
            "findings": [{"severity": "major", "category": "Logic", "file": "main.tex", "line": 4,
            "quote": "A line of the paper that says something", "issue": "Unsupported.", "suggestion": ""}],
            "limits": []}"#,
    );
    cx.run_until_parked();
    assert_eq!(calls.borrow().len(), 2, "the second part was asked for");
    let step = cx.read(|cx| panel.read(cx).step(Check::Ai).map(str::to_owned));
    assert!(step.unwrap().starts_with("AI review, part 2 of"));
    cx.update(|_, cx| panel.update(cx, ReviewPanel::stop));
    cx.run_until_parked();
    cx.read(|cx| {
        let p = panel.read(cx);
        assert!(!p.is_running());
        let review = p.results().ai.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(review.summary, "Part one reads well.");
        assert_eq!(review.findings.len(), 1);
        assert!(review.findings[0].anchored);
        assert!(
            review.limits[1].starts_with("Stopped after part 1 of"),
            "{:?}",
            review.limits
        );
    });
}

#[gpui_kit::test]
fn an_answer_that_isnt_a_review_says_so(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.tex"), "Short.\n").unwrap();
    let (panel, calls, cx) = panel(cx, dir.path().to_path_buf());
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.running.insert(Check::Ai);
            p.start_ai(Vec::new(), cx);
        });
    });
    cx.run_until_parked();
    answer(&calls, 0, "I can't review this.");
    cx.run_until_parked();
    cx.read(|cx| {
        let p = panel.read(cx);
        let error = p.results().ai.as_ref().unwrap().as_ref().unwrap_err();
        assert!(error.starts_with("The model’s answer couldn’t be read as a review"));
        assert_eq!(
            p.status(Check::Ai, Locale::EnAu),
            Some(("Failed".into(), Tone::Fail))
        );
    });
}

/// panels-09: the document changed while its citations were looked up.
#[gpui_kit::test]
fn verify_ends_when_another_document_is_shown(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    crate::runtime::init().unwrap();
    let dir = tempfile::tempdir().unwrap();
    // no citations, so nothing is asked of the network
    std::fs::write(
        dir.path().join("main.tex"),
        "\\begin{document}\\end{document}",
    )
    .unwrap();
    let (panel, _, cx) = panel(cx, dir.path().to_path_buf());
    panel.update(cx, |p, cx| {
        p.run(vec![Check::Verify], cx);
        p.start_verify(cx);
        p.set_doc(Some("other.tex".into()), cx);
    });
    for _ in 0..200 {
        cx.run_until_parked();
        if !cx.read(|cx| panel.read(cx).running(Check::Verify)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (running, kept) = cx.read(|cx| {
        let p = panel.read(cx);
        (p.running(Check::Verify), p.results().exist.is_some())
    });
    assert!(!running, "Verify citations says Running… for good");
    assert!(!kept, "main.tex's results shown for other.tex");
}
