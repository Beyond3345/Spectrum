use std::path::{Path, PathBuf};

use super::*;
use crate::review::{Group, Severity};

fn paper() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/review/paper")
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_latex_document_is_read_in_the_order_it_reads_its_files() {
    let plan = AiPlan::read(&paper(), "main.tex").unwrap();
    let paths: Vec<&str> = plan.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["main.tex", "sections/method.tex"]);
    assert_eq!(plan.parts.len(), 1);
    assert!(plan.keys.contains(&"lovelace1843".to_owned()));
    let finding = Finding {
        group: Group::References,
        severity: Severity::Warning,
        message: "No bibliography entry has the key “nobody99”".into(),
        file: Some("main.tex".into()),
        line: Some(11),
        page: None,
        fixable: true,
    };
    let request = plan.request(0, "", &[finding]);
    let spectrum_ai::Message::User(parts) = &request.messages[0] else {
        panic!("a user message")
    };
    let spectrum_ai::Part::Text(text) = &parts[0] else {
        panic!("text")
    };
    assert!(text.contains("<untrusted source=\"the manuscript\">"));
    assert!(
        text.contains(
            "- warning: No bibliography entry has the key “nobody99” (main.tex, line 11)"
        )
    );
    assert!(text.contains("=== main.tex ===\n1| \\documentclass{article}"));
    assert!(!text.contains("too long for one reading"));
    assert!(request.system.contains("written in LaTeX"));
    assert!(AiPlan::read(&paper(), "nothing.tex").is_err());
}

#[test]
fn typst_follows_includes_and_figure_code_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "main.typ",
        "= Intro\n#include \"ch/one.typ\"\n// #include \"gone.typ\"\n",
    );
    write(root, "ch/one.typ", "== One\n#include \"/ch/two.typ\"\n");
    write(root, "ch/two.typ", "Two.\n");
    assert_eq!(
        document_files(root, "main.typ"),
        ["main.typ", "ch/one.typ", "ch/two.typ"]
    );
    write(root, "paper.tex", "\\input{plot.pgf}\nText.\n");
    write(root, "plot.pgf", "\\begin{pgfpicture}\\end{pgfpicture}\n");
    let plan = AiPlan::read(root, "paper.tex").unwrap();
    assert_eq!(plan.files.len(), 1);
    assert_eq!(
        plan.limits,
        ["plot.pgf is figure or data code and wasn’t sent."]
    );
    write(root, "notes.md", "# Notes\n");
    assert_eq!(document_files(root, "notes.md"), ["notes.md"]);
}

#[test]
fn a_long_document_is_cut_at_headings_into_parts() {
    let mut text = String::new();
    for s in 0..6 {
        let _ = writeln!(text, "\\section{{Part {s}}}");
        for _ in 0..40 {
            text.push_str("Some words of the paper, enough to fill a line.\n");
        }
    }
    let files = [SourceFile::new("main.tex", &text)];
    let parts = review_parts(&files, 5_000);
    assert!(parts.len() > 1, "{parts:?}");
    // every part after the first starts on a heading
    for part in &parts[1..] {
        let first = part[0].from;
        assert!(
            files[0].lines[first - 1].starts_with("\\section"),
            "{part:?}"
        );
    }
    // nothing is lost or read twice
    let lines: usize = parts.iter().flatten().map(|r| r.to - r.from + 1).sum();
    assert_eq!(lines, files[0].lines.len());
    assert_eq!(review_parts(&files, REVIEW_BUDGET).len(), 1);

    let plan = AiPlan {
        doc: "main.tex".into(),
        files: files.to_vec(),
        parts: parts.clone(),
        keys: Vec::new(),
        limits: Vec::new(),
    };
    assert!(
        plan.part_line(1)
            .starts_with(&format!("part 2 of {}, main.tex:", parts.len()))
    );
    let limits = plan.parts_limit(1, "");
    assert_eq!(limits.len(), 2);
    assert!(limits[1].starts_with(&format!("Stopped after part 1 of {}", parts.len())));
    assert!(
        plan.parts_limit(1, "The request failed.")[1]
            .starts_with("Part 2 failed (The request failed)")
    );
    let spectrum_ai::Message::User(user) =
        &plan.request(1, "Earlier parts said this.", &[]).messages[0]
    else {
        panic!("a user message")
    };
    let spectrum_ai::Part::Text(text) = &user[0] else {
        panic!("text")
    };
    assert!(text.contains("This is part 2"));
    assert!(text.contains("Earlier parts said this."));
    assert!(text.contains("(lines "));
}

#[test]
fn answers_are_read_past_prose_and_single_backslashes_and_anchored() {
    let files = [SourceFile::new(
        "main.tex",
        "\\section{Intro}\nWe show the engine computes.\nAs \\cite{x} shows, it is fast.\n",
    )];
    let answer = r#"<think>{"no": 1}</think>Here it is: {"summary": "Fine.", "strengths": ["Clear", "Clear"],
        "score": "6.5", "confidence": 9, "findings": [
        {"severity": "MAJOR", "category": "Logic", "file": "./main.tex (lines 1 to 3)", "line": 1, "quote": "As \cite{x} shows, it is fast", "issue": "Unsupported.", "suggestion": "Cite more."},
        {"severity": "odd", "file": "main.tex", "line": 2, "quote": "nowhere in the text at all", "issue": "Vague."},
        {"severity": "odd", "file": "main.tex", "line": 2, "quote": "nowhere in the text at all", "issue": "Vague."},
        {"severity": "minor", "issue": ""},
    ], "limits": ["No figures."],}"#;
    let review = read_review(answer, &files).unwrap();
    assert_eq!(review.summary, "Fine.");
    assert_eq!(review.score, Some(6.5));
    assert_eq!(review.confidence, None);
    assert_eq!(review.findings.len(), 2);
    let first = &review.findings[0];
    assert_eq!(
        (
            first.severity,
            first.file.as_str(),
            first.line,
            first.anchored
        ),
        (AiSeverity::Major, "main.tex", 3, true)
    );
    let second = &review.findings[1];
    assert_eq!(
        (
            second.severity,
            second.category.as_str(),
            second.anchored,
            second.line
        ),
        (AiSeverity::Note, "General", false, 2)
    );
    assert!(read_review("No JSON here.", &files).is_none());

    let merged = merge_part(
        Some(review.clone()),
        AiReview {
            summary: String::new(),
            strengths: vec!["Clear".into(), "Bold".into()],
            score: None,
            findings: vec![first.clone()],
            ..AiReview::default()
        },
    );
    assert_eq!(merged.summary, "Fine.");
    assert_eq!(merged.strengths, ["Clear", "Bold"]);
    assert_eq!(merged.score, Some(6.5));
    assert_eq!(merged.findings.len(), 3);
}
