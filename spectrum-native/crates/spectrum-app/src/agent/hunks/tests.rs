//! 2.8's `reviewHunks.check.ts`, ported.
#![allow(clippy::option_option, reason = "a line kept, changed or removed")]

use super::*;

fn doc(n: usize, edit: impl Fn(usize) -> Option<Option<&'static str>>, eol: &str) -> String {
    (1..=n)
        .map(|i| match edit(i) {
            Some(None) => String::new(),
            Some(Some(line)) => format!("{line}{eol}"),
            None => format!("line {i}{eol}"),
        })
        .collect()
}

fn apply(r: &Review, picked: &[usize]) -> (String, Settled) {
    let done = settle(
        r,
        &Choice {
            apply: picked.to_vec(),
            ..Choice::default()
        },
    );
    (
        done.content.clone().unwrap_or_else(|| r.mine.concat()),
        done,
    )
}

const TEX: &str = "\\section{Intro}\nWe show that the gain is large.\n\n\\section{Method}\nAs shown in \\citep{Lee2021}, the error is one that\ndecreases in a manner that is monotonic.\n\n\\section{Results}\nThe results are good.\n";
const TEX_NEW: &str = "\\section{Intro}\nWe show that the gain is substantial.\n\n\\section{Method}\nAs shown in \\parencite{Lee2021}, the error $e_k$ decreases monotonically.\n\n\\section{Results}\nThe results are good.\nThey hold on all three sets.\n";

#[test]
fn a_change_splits_into_its_parts() {
    let r = review(TEX, TEX, TEX_NEW);
    let spans: Vec<_> = r
        .hunks
        .iter()
        .map(|h| (h.start, h.end, h.lines.len()))
        .collect();
    assert_eq!(spans, [(1, 2, 1), (4, 6, 1), (9, 9, 1)]);
    let places: Vec<_> = r.hunks.iter().map(place).collect();
    assert_eq!(places, ["Line 2", "Lines 5 to 6", "After line 9"]);
    assert_eq!(target(&r), TEX_NEW);
    assert_eq!(apply(&r, &[]).0, TEX);
    assert_eq!(settle(&r, &Choice::default()).content, None);
    assert_eq!(
        sections("sections/method.tex", &r),
        ["Intro", "Method", "Results"]
    );
    assert_eq!(sections("refs.bib", &r), ["", "", ""]);
    assert_eq!(count(&r.hunks), (3, 3));
}

#[test]
fn what_is_left_stays_reviewable() {
    let r = review(TEX, TEX, TEX_NEW);
    let (text, one) = apply(&r, &[1]);
    assert_eq!(one.original, text);
    assert_eq!(one.proposed, TEX_NEW);
    let rest = review(&one.original, &text, &one.proposed);
    let places: Vec<_> = rest.hunks.iter().map(place).collect();
    assert_eq!(places, ["Line 2", "After line 8"]);
    assert_eq!(apply(&rest, &[0, 1]).0, TEX_NEW);

    let no = settle(
        &r,
        &Choice {
            reject: vec![0],
            ..Choice::default()
        },
    );
    assert_eq!((no.content, no.original.as_str()), (None, TEX));
    assert_eq!(review(&no.original, TEX, &no.proposed).hunks.len(), 2);
}

#[test]
fn an_edited_change_is_written_with_its_line_ends() {
    let r = review(TEX, TEX, TEX_NEW);
    assert_eq!(
        edit_text(&r.hunks[1].lines),
        "As shown in \\parencite{Lee2021}, the error $e_k$ decreases monotonically."
    );
    let typed = edited_lines(
        &r,
        &r.hunks[1],
        "As \\textcite{Lee2021} show,\nthe error falls.",
    );
    assert_eq!(
        typed,
        ["As \\textcite{Lee2021} show,\n", "the error falls.\n"]
    );
    let edited = settle(
        &r,
        &Choice {
            apply: vec![1],
            lines: HashMap::from([(1, typed)]),
            ..Choice::default()
        },
    );
    let content = edited.content.unwrap_or_default();
    assert!(content.contains("As \\textcite{Lee2021} show,\nthe error falls.\n"));
    assert_eq!(
        review(&edited.original, &content, &edited.proposed)
            .hunks
            .len(),
        2
    );
}

#[test]
fn every_subset_of_a_long_files_changes_completes() {
    let long = doc(3000, |_| None, "\n");
    let changed = doc(
        3000,
        |i| {
            if i % 60 == 0 {
                Some(Some(Box::leak(format!("changed {i}").into_boxed_str())))
            } else if i % 250 == 0 {
                Some(None)
            } else {
                None
            }
        },
        "\n",
    );
    let big = review(&long, &long, &changed);
    for round in 0..6 {
        let picked: Vec<usize> = (0..big.hunks.len())
            .filter(|i| (i + round) % 3 == 0)
            .collect();
        let (text, done) = apply(&big, &picked);
        let left = review(&done.original, &text, &done.proposed);
        assert_eq!(left.hunks.len(), big.hunks.len() - picked.len());
        let all: Vec<usize> = (0..left.hunks.len()).collect();
        assert_eq!(apply(&left, &all).0, changed, "round {round}");
    }
}

#[test]
fn cjk_typst_and_markdown_headings() {
    let typ = "= 引言\n本文提出一種新方法。\n\n== 方法\n我們使用 $x^2$ 來估計。\n結果見 @fig:a。\n";
    let new = typ
        .replace("新方法", "新的方法")
        .replace("$x^2$", "$x^2 + 1$");
    let t = review(typ, typ, &new);
    assert_eq!(t.hunks.len(), 2);
    assert_eq!(apply(&t, &[1]).0, typ.replace("$x^2$", "$x^2 + 1$"));
    assert_eq!(sections("main.typ", &t), ["引言", "方法"]);
    let md = "# Title\n\nSome *text* here.\n\n## 結果 ##\n\n- one\n- two\n";
    let m = review(
        md,
        md,
        &md.replace("*text*", "**text**")
            .replace("- two\n", "- two\n- three\n"),
    );
    assert_eq!(sections("notes.md", &m), ["Title", "結果"]);
}

#[test]
fn new_deleted_and_last_lines() {
    let created = review("", "", "a\nb\n");
    assert_eq!(created.hunks.len(), 1);
    assert_eq!((created.hunks[0].start, created.hunks[0].end), (0, 0));
    assert_eq!(apply(&created, &[0]).0, "a\nb\n");
    let deleted = review("a\nb\n", "a\nb\n", "");
    assert_eq!(apply(&deleted, &[0]).0, "");

    let no_end = review("a\nx\nb", "a\nx\nb", "A\nx\nb\nc\n");
    let places: Vec<_> = no_end.hunks.iter().map(place).collect();
    assert_eq!(places, ["Line 1", "Line 3"]);
    assert_eq!(apply(&no_end, &[0]).0, "A\nx\nb");
    assert_eq!(apply(&no_end, &[1]).0, "a\nx\nb\nc\n");
    let cut = review("a\nb\n", "a\nb\n", "a\nb");
    assert_eq!(edited_lines(&cut, &cut.hunks[0], "B"), ["B"]);
    let gone = review("a\nb\nc\n", "a\nb\nc\n", "a\nc\n");
    assert_eq!(edited_lines(&gone, &gone.hunks[0], "kept"), ["kept\n"]);
}

#[test]
fn line_endings_are_a_change_of_their_own() {
    let crlf = doc(6, |_| None, "\r\n");
    let lf_new = doc(
        6,
        |i| match i {
            2 => Some(Some("two")),
            5 => Some(Some("five")),
            _ => None,
        },
        "\n",
    );
    let e = review(&crlf, &crlf, &lf_new);
    assert_eq!((e.hunks.len(), e.eol), (2, Some((Eol::CrLf, Eol::Lf))));
    assert_eq!(
        apply(&e, &[0]).0,
        doc(6, |i| (i == 2).then_some(Some("two")), "\r\n")
    );
    let all = settle(
        &e,
        &Choice {
            apply: vec![0, 1],
            eol: Some(true),
            ..Choice::default()
        },
    );
    assert_eq!(all.content.as_deref(), Some(lf_new.as_str()));
    let kept = settle(
        &e,
        &Choice {
            eol: Some(false),
            ..Choice::default()
        },
    );
    assert_eq!(kept.content, None);
    let again = review(&kept.original, &crlf, &kept.proposed);
    assert_eq!((again.eol, again.hunks.len()), (None, 2));
    let mixed = review("a\r\nb\nc\n", "a\r\nb\nc\n", "a\nb\nC\n");
    assert_eq!((mixed.eol, mixed.hunks.len()), (None, 2));
    assert_eq!(apply(&mixed, &[1]).0, "a\r\nb\nC\n");
}

fn agents(i: usize) -> Option<Option<&'static str>> {
    match i {
        3 => Some(Some("agent 3")),
        10 => Some(Some("agent 10")),
        18 => Some(Some("agent 18")),
        _ => None,
    }
}

#[test]
fn the_users_edits_elsewhere_are_kept() {
    let base = doc(20, |_| None, "\n");
    let theirs = doc(20, agents, "\n");
    let elsewhere = doc(
        20,
        |i| match i {
            1 => Some(Some("line 1\nmine, added")),
            14 => Some(None),
            _ => None,
        },
        "\n",
    );
    let moved = review(&base, &elsewhere, &theirs);
    let seen: Vec<_> = moved
        .hunks
        .iter()
        .map(|h| (place(h), h.base.is_some()))
        .collect();
    assert_eq!(
        seen,
        [
            ("Line 4".to_owned(), false),
            ("Line 11".to_owned(), false),
            ("Line 18".to_owned(), false)
        ]
    );
    assert_eq!(
        apply(&moved, &[1]).0,
        elsewhere.replace("line 10\n", "agent 10\n")
    );
    let next = review(
        &base,
        &doc(20, |i| (i == 4).then_some(Some("mine 4")), "\n"),
        &theirs,
    );
    assert!(next.hunks.iter().all(|h| h.base.is_none()));
}

#[test]
fn an_overlap_offers_four_ways_on() {
    let base = doc(20, |_| None, "\n");
    let theirs = doc(20, agents, "\n");
    let mine = doc(20, |i| (i == 10).then_some(Some("mine 10")), "\n");
    let r = review(&base, &mine, &theirs);
    let marked: Vec<_> = r.hunks.iter().map(|h| h.base.is_some()).collect();
    assert_eq!(marked, [false, true, false]);
    let clash = &r.hunks[1];
    assert_eq!(r.mine[clash.start..clash.end], ["mine 10\n"]);
    assert_eq!(clash.lines, ["agent 10\n"]);
    assert_eq!(clash.base.as_deref(), Some(&["line 10\n".to_owned()][..]));

    // Use the agent's
    assert_eq!(apply(&r, &[1]).0, mine.replace("mine 10", "agent 10"));
    // Keep mine: nothing written, the overlap closed
    let keep = settle(
        &r,
        &Choice {
            reject: vec![1],
            ..Choice::default()
        },
    );
    assert_eq!(keep.content, None);
    let left = review(&keep.original, &mine, &keep.proposed);
    assert!(left.hunks.iter().all(|h| h.base.is_none()));
    assert_eq!(left.hunks.len(), 2);
    // Take both: the user's lines first
    let both_lines = both(&r, clash);
    let taken = settle(
        &r,
        &Choice {
            apply: vec![1],
            lines: HashMap::from([(1, both_lines)]),
            ..Choice::default()
        },
    );
    let content = taken.content.clone().unwrap_or_default();
    assert_eq!(to_lines(&content)[9..11], ["mine 10\n", "agent 10\n"]);
    assert_eq!(
        review(&taken.original, &content, &taken.proposed)
            .hunks
            .len(),
        2
    );
    // Edit starts from both versions, the user's first
    assert_eq!(edit_text(&both(&r, clash)), "mine 10\nagent 10");

    // another change applied first: still an overlap, the user's line untouched
    let (text, first) = apply(&r, &[0]);
    let still = review(&first.original, &text, &first.proposed);
    let marked: Vec<_> = still.hunks.iter().map(|h| h.base.is_some()).collect();
    assert_eq!(marked, [true, false]);
    assert_eq!(to_lines(&text)[9], "mine 10\n");
}

#[test]
fn an_overlap_is_no_wider_than_the_lines_both_changed() {
    let base = doc(20, |_| None, "\n");
    let theirs = doc(20, agents, "\n");
    let mine = doc(
        20,
        |i| match i {
            10 => Some(Some("mine 10")),
            11 => Some(Some("mine 11")),
            _ => None,
        },
        "\n",
    );
    let two = review(&base, &mine, &theirs);
    assert_eq!(place(&two.hunks[1]), "Line 10");
    let all: Vec<usize> = (0..two.hunks.len()).collect();
    assert_eq!(
        to_lines(&apply(&two, &all).0)[9..11],
        ["agent 10\n", "mine 11\n"]
    );
}

#[test]
fn one_checkpoint_per_sitting() {
    let mut sitting = Sitting::default();
    assert!(sitting.due(false));
    sitting.saved();
    assert!(!sitting.due(false));
    assert!(sitting.due(true));
}

#[test]
fn target_applies_line_ending_changes() {
    let crlf = doc(4, |_| None, "\r\n");
    let lf = doc(4, |i| (i == 2).then_some(Some("two")), "\n");
    let r = review(&crlf, &crlf, &lf);
    assert_eq!(target(&r), lf);

    let eol_only = review(&crlf, &crlf, &doc(4, |_| None, "\n"));
    assert_eq!(target(&eol_only), doc(4, |_| None, "\n"));
}

#[test]
fn take_both_separates_last_line_without_trailing_newline() {
    let r = review("a\nbase", "a\nmine", "a\ntheirs");
    assert_eq!(r.hunks.len(), 1);
    let combined = both(&r, &r.hunks[0]);
    assert_eq!(combined, ["mine\n", "theirs"]);
    let settled = settle(
        &r,
        &Choice {
            apply: vec![0],
            lines: HashMap::from([(0, combined)]),
            ..Choice::default()
        },
    );
    assert_eq!(settled.content.as_deref(), Some("a\nmine\ntheirs"));
}
