use super::*;
use spectrum_checkers::LintSource;
use spectrum_editor::{Document, Edit, SelectionSet, Transaction};
use std::time::Instant;

fn coverage(lang: &str, state: CoverageState) -> Coverage {
    Coverage {
        lang: lang.into(),
        engine: None,
        pieces: 2,
        parts: 3,
        done: 1,
        state,
        message: String::new(),
        fallback: None,
    }
}

#[test]
fn notes_say_what_wasnt_checked_and_why() {
    let mut english = coverage("en-AU", CoverageState::Checked);
    english.fallback = Some((CoverageState::Off, String::new()));
    let notes = coverage_notes(
        &[
            coverage("ko", CoverageState::NoChecker),
            coverage("de", CoverageState::Off),
            coverage("fr", CoverageState::NotDownloaded),
            coverage("es", CoverageState::NotDownloaded),
            coverage("it", CoverageState::Failed),
            english,
        ],
        Locale::EnAu,
    );
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Not checked: 2 paragraphs of Korean, which has no grammar checker.",
            "German needs LanguageTool. Turn it on in Settings › Spelling & grammar.",
            "LanguageTool is not downloaded yet.",
            "Italian: LanguageTool stopped before it finished. 1 of 3 parts checked.",
            "LanguageTool couldn’t check Australian English, so Harper did (LanguageTool is off).",
        ]
    );
    assert_eq!(notes[1].action, Some(NoteAction::OpenSettings));
    assert_eq!(notes[2].action, Some(NoteAction::DownloadLanguageTool));
    // a cancelled check says how far it got, in the UI's words when the note is drawn
    let cancelled = [coverage("it", CoverageState::Cancelled)];
    assert_eq!(
        coverage_notes(&cancelled, Locale::EnAu)[0].text,
        "Italian: Cancelled: 1 of 3 parts checked."
    );
}

#[test]
fn labels_for_kinds_rules_and_fixes() {
    assert_eq!(rule_label("NoOxfordComma"), "No Oxford comma");
    assert_eq!(rule_label("AnA"), "An a");
    assert_eq!(rule_label("UPPERCASE_RULE"), "UPPERCASE_RULE");
    assert_eq!(rule_label("LongSentences"), "Long sentences");
    assert_eq!(kind_label("Capitalization", Locale::EnAu), "Capitalisation");
    assert_eq!(kind_label("WordChoice", Locale::EnAu), "Word choice");
    assert_eq!(kind_label("Agreement", Locale::EnAu), "Agreement");
    assert_eq!(
        fix_label(&Fix::Replace("the".into()), Locale::EnAu),
        "“the”"
    );
    assert_eq!(fix_label(&Fix::Replace(" ".into()), Locale::EnAu), "Remove");
    assert_eq!(
        fix_label(&Fix::InsertAfter(",".into()), Locale::EnAu),
        "Add “,”"
    );
    assert_eq!(kind_label("Capitalization", Locale::ZhTw), "大小寫");
    assert_eq!(
        fix_label(&Fix::InsertAfter(",".into()), Locale::ZhTw),
        "加入「,」"
    );
}

#[test]
fn issues_follow_edits_and_go_when_their_text_does() {
    let lint = |range: Range<usize>| Lint {
        range,
        message: String::new(),
        suggestions: Vec::new(),
        fixable: true,
        source: LintSource::Grammar,
        rule: "R".into(),
        kind: "Grammar".into(),
    };
    let issue = |id, range| Issue {
        id,
        lint: lint(range),
        lang: "en-AU".into(),
        engine: Engine::Harper,
    };
    let mut document = Document::from_text("one two three four");
    let mut issues = vec![issue(0, 4..7), issue(1, 8..13), issue(2, 14..14)];
    // "two" deleted, and text typed before "four"
    let applied = document.apply(
        Transaction::new(vec![Edit::new(4..8, ""), Edit::new(14..14, "big ")]),
        &SelectionSet::default(),
        Instant::now(),
    );
    follow(&mut issues, &applied.changes);
    let text = document.buffer().text();
    assert_eq!(issues.len(), 2);
    assert_eq!(&text[issues[0].lint.range.clone()], "three");
    assert_eq!(issues[1].id, 2);
}
