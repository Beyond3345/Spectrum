//! Review's AI review (2.8's `reviewService.js` and `reviewParts.ts`): the document's source in reading order with
//! numbered lines, the `.bib` keys and what the checks already found, in one read-only model call, or one a part for
//! a long document, each part told the summary of the parts before. The answer is read as JSON and each point
//! anchored to the line its quote is on. The call itself is the caller's (spectrum-ai's providers); nothing here
//! writes.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use spectrum_ai::{Message, Request};

use super::Finding;
use crate::ai::{DATA_RULE, extract_json, untrusted};
use crate::bibtex::parse_bib_entries;
use crate::project::{folder_of, inline_inputs, normalise, project_files, safe_join};
use crate::text::re;

/// Characters of numbered source one call sends; a longer document goes in parts of this size. 2.8 measured
/// LaTeX at 3.3 characters a token, so this is about 50,000 tokens: with the instructions, the keys and the
/// answer it fits a 128k context with room to spare.
pub const REVIEW_BUDGET: usize = 160_000;
const MAX_REPORTED: usize = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AiSeverity {
    Major,
    Minor,
    Note,
}

impl AiSeverity {
    pub const ALL: [Self; 3] = [Self::Major, Self::Minor, Self::Note];

    /// The heading its points are listed under.
    pub fn heading(self) -> &'static str {
        match self {
            Self::Major => "Major",
            Self::Minor => "Minor",
            Self::Note => "Notes",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Note => "note",
        }
    }
}

/// One point the review raised. `anchored`: its quote was found near its line, so the line is right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiFinding {
    pub severity: AiSeverity,
    pub category: String,
    pub file: String,
    /// From 1; 0 when the model gave none.
    pub line: usize,
    pub quote: String,
    pub issue: String,
    pub suggestion: String,
    pub anchored: bool,
}

impl AiFinding {
    /// What Dismiss remembers it by.
    pub fn id(&self) -> String {
        format!(
            "ai|{}|{}|{}|{}",
            self.severity.word(),
            self.file,
            self.line,
            self.issue
        )
    }
}

/// The review, or the parts of it so far.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AiReview {
    pub summary: String,
    pub strengths: Vec<String>,
    /// Out of 10.
    pub score: Option<f64>,
    /// Out of 5.
    pub confidence: Option<f64>,
    pub findings: Vec<AiFinding>,
    /// What the review couldn't judge.
    pub limits: Vec<String>,
    /// The files it read.
    pub files: Vec<String>,
}

/// A source file as lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub lines: Vec<String>,
}

impl SourceFile {
    pub fn new(path: &str, text: &str) -> Self {
        Self {
            path: path.to_owned(),
            lines: text
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .split('\n')
                .map(str::to_owned)
                .collect(),
        }
    }
}

/// Lines `from..=to` (from 1) of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRun {
    pub path: String,
    pub from: usize,
    pub to: usize,
}

static TYPST_INCLUDE: LazyLock<Regex> = LazyLock::new(|| re(r#"#include\s+"([^"]+)""#));
static LINE_COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)//.*$"));

fn ends_any(p: &str, exts: &[&str]) -> bool {
    let lower = p.to_lowercase();
    exts.iter().any(|e| lower.ends_with(e))
}

/// The files a document reads, in the order it first reads them: a LaTeX document's `\input`s as the compile
/// finds them, a Typst document's `#include`s, a Markdown document alone. Blocking.
pub fn document_files(root: &Path, doc: &str) -> Vec<String> {
    let doc = normalise(doc);
    if ends_any(&doc, &[".typ"]) {
        fn visit(root: &Path, rel: &str, depth: usize, order: &mut Vec<String>) {
            if depth > 10 || order.iter().any(|o| o == rel) {
                return;
            }
            let Some(text) = safe_join(root, rel).and_then(|p| std::fs::read_to_string(p).ok())
            else {
                return;
            };
            order.push(rel.to_owned());
            let code = LINE_COMMENT.replace_all(&text, "");
            for c in TYPST_INCLUDE.captures_iter(&code) {
                let target = &c[1];
                let next = match target.strip_prefix('/') {
                    Some(rest) => normalise(rest),
                    None => normalise(&format!("{}{target}", folder_of(rel))),
                };
                visit(root, &next, depth + 1, order);
            }
        }
        let mut order = Vec::new();
        visit(root, &doc, 0, &mut order);
        return order;
    }
    if !ends_any(&doc, &[".tex", ".ltx"]) {
        return safe_join(root, &doc)
            .filter(|p| p.is_file())
            .map(|_| vec![doc])
            .unwrap_or_default();
    }
    inline_inputs(root, &doc, true).1
}

static TOP_HEADING: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*(?:\\(?:part|chapter|section)\*?\s*[\[{]|={1,2}\s|#{1,2}\s)"));

/// The document in parts of at most `budget` characters of numbered source, in reading order. A part ends
/// before the last top-level heading (or file) that comes once it is at least half full, so a section is read
/// whole where it fits; a longer section is cut between lines.
pub fn review_parts(files: &[SourceFile], budget: usize) -> Vec<Vec<LineRun>> {
    struct Line<'a> {
        path: &'a str,
        i: usize,
        cost: usize,
        head: bool,
    }
    let flat: Vec<Line<'_>> = files
        .iter()
        .flat_map(|f| {
            f.lines.iter().enumerate().map(|(i, line)| Line {
                path: &f.path,
                i,
                cost: format!("{}| {line}\n", i + 1).chars().count(),
                head: i == 0 || TOP_HEADING.is_match(line),
            })
        })
        .collect();
    // a run's header line costs its path and a little more
    let cost_of = |k: usize, start: usize| {
        flat[k].cost
            + if k == start || flat[k - 1].path != flat[k].path {
                flat[k].path.chars().count() + 30
            } else {
                0
            }
    };
    let sum = |from: usize, to: usize| (from..to).map(|k| cost_of(k, from)).sum::<usize>();
    let mut starts = vec![0];
    let mut size = 0;
    let mut head: Option<usize> = None;
    #[allow(
        clippy::needless_range_loop,
        reason = "k indexes back into flat for the cuts"
    )]
    for k in 0..flat.len() {
        let start = starts[starts.len() - 1];
        let cost = cost_of(k, start);
        if k > start && size + cost > budget {
            let at = match head {
                Some(h) if h > start && sum(start, h) >= budget / 2 => h,
                _ => k,
            };
            starts.push(at);
            size = sum(at, k + 1);
            head = flat[k].head.then_some(k);
            continue;
        }
        if flat[k].head {
            head = Some(k);
        }
        size += cost;
    }
    let mut parts = Vec::new();
    for (n, &from) in starts.iter().enumerate() {
        let to = starts.get(n + 1).copied().unwrap_or(flat.len());
        let mut runs: Vec<LineRun> = Vec::new();
        for line in &flat[from..to] {
            match runs.last_mut() {
                Some(run) if run.path == line.path => run.to = line.i + 1,
                _ => runs.push(LineRun {
                    path: line.path.to_owned(),
                    from: line.i + 1,
                    to: line.i + 1,
                }),
            }
        }
        if !runs.is_empty() {
            parts.push(runs);
        }
    }
    parts
}

fn fold(s: &str) -> String {
    s.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

static LINES_SUFFIX: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\(lines \d+ to \d+\)$"));

fn basename(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// The point with its line moved to where its quote is, when that's within about 10 lines of the line given
/// (nearest first). Its file is the reviewed file it names, by path or, when only one has that name, by name.
pub(crate) fn anchor(mut f: AiFinding, files: &[SourceFile]) -> AiFinding {
    // a part names its runs "ch1.tex (lines 2001 to 2600)", which a model may copy whole
    let named = LINES_SUFFIX
        .replace(f.file.trim_start_matches("./"), "")
        .into_owned();
    let by_name: Vec<&SourceFile> = files
        .iter()
        .filter(|s| basename(&s.path) == basename(&named))
        .collect();
    let file = files
        .iter()
        .find(|s| s.path == named)
        .or_else(|| (by_name.len() == 1).then(|| by_name[0]));
    let Some(file) = file else {
        f.file = named;
        f.anchored = false;
        return f;
    };
    f.file.clone_from(&file.path);
    if fold(&f.quote).is_empty() || f.line == 0 {
        f.anchored = false;
        return f;
    }
    let from = f.line.saturating_sub(10).max(1);
    let to = (f.line + 10).min(file.lines.len());
    // a quote may run on past the window's last line
    let mut flat = String::new();
    let mut starts = Vec::new();
    for line in file
        .lines
        .iter()
        .skip(from - 1)
        .take((to + 4).saturating_sub(from - 1))
    {
        starts.push(flat.len());
        flat.push_str(&fold(line));
        flat.push(' ');
    }
    let nearest = |want: &str| -> usize {
        let mut best = 0usize;
        if want.is_empty() {
            return 0;
        }
        for (at, _) in flat.match_indices(want) {
            let k = starts.iter().rposition(|&s| s <= at).unwrap_or(0);
            let n = from + k;
            if n <= to && (best == 0 || n.abs_diff(f.line) < best.abs_diff(f.line)) {
                best = n;
            }
        }
        best
    };
    // a \ref or \textbf the model didn't double reads as a control character and the letters after it
    let undone: String = {
        let chars: Vec<char> = f.quote.chars().collect();
        let mut out = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let letter = chars.get(i + 1).is_some_and(char::is_ascii_alphabetic);
            match c {
                '\r' if letter => out.push_str("\\r"),
                '\t' if letter => out.push_str("\\t"),
                '\u{8}' if letter => out.push_str("\\b"),
                '\u{c}' if letter => out.push_str("\\f"),
                '\n' if letter => out.push_str("\\n"),
                _ => out.push(c),
            }
        }
        out
    };
    let best = match nearest(&fold(&f.quote)) {
        0 => nearest(&fold(&undone)),
        n => n,
    };
    if best > 0 {
        f.line = best;
    }
    f.anchored = best > 0;
    f
}

/// The JSON in a model's answer: from the first `{"`, past a reasoning model's `<think>` and prose, and failing
/// that with the backslashes of LaTeX it didn't double (`\cite`) doubled and trailing commas gone.
pub(crate) fn reply_json(content: &str) -> Option<Value> {
    let mut body = content.to_owned();
    while let (Some(a), Some(b)) = (body.find("<think>"), body.find("</think>")) {
        if b < a {
            break;
        }
        body.replace_range(a..b + "</think>".len(), "");
    }
    let from = body
        .char_indices()
        .find(|&(i, c)| c == '{' && body[i + 1..].trim_start().starts_with('"'))?
        .0;
    let tail = &body[from..];
    // \textbf, \ref, \begin left single read as a tab, CR, backspace or form feed and letters: doubled. Not \n,
    // as \nThe is a line break
    let chars: Vec<char> = tail.chars().collect();
    let mut json = String::with_capacity(tail.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            match (chars.get(i + 1), chars.get(i + 2)) {
                (Some('\\'), _) => {
                    json.push_str("\\\\");
                    i += 2;
                    continue;
                }
                (Some(&e @ ('b' | 'f' | 'r' | 't')), Some(l)) if l.is_ascii_alphabetic() => {
                    json.push_str("\\\\");
                    json.push(e);
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        json.push(c);
        i += 1;
    }
    if let Some(v) = extract_json(&json) {
        return Some(v);
    }
    // every backslash that starts no JSON escape doubled, trailing commas out
    let chars: Vec<char> = json.chars().collect();
    let mut fixed = String::with_capacity(json.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let next = chars.get(i + 1).copied();
            let unicode = next == Some('u')
                && chars.len() >= i + 6
                && chars[i + 2..i + 6].iter().all(char::is_ascii_hexdigit);
            if matches!(next, Some('"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't')) {
                fixed.push(c);
                if let Some(n) = next {
                    fixed.push(n);
                }
                i += 2;
                continue;
            }
            if unicode {
                fixed.push(c);
                i += 1;
                continue;
            }
            fixed.push_str("\\\\");
            i += 1;
            continue;
        }
        if c == ',' {
            let rest = chars[i + 1..].iter().find(|ch| !ch.is_whitespace());
            if matches!(rest, Some('}' | ']')) {
                i += 1;
                continue;
            }
        }
        fixed.push(c);
        i += 1;
    }
    extract_json(&fixed)
}

fn text_of(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str)
        .map(|s| s.trim().chars().take(max).collect())
        .unwrap_or_default()
}

fn strings_of(v: Option<&Value>, max: usize) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| text_of(Some(x), max))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn number_of(v: Option<&Value>, max: f64) -> Option<f64> {
    let n = match v? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    (n.is_finite() && (0.0..=max).contains(&n)).then(|| (n * 10.0).round() / 10.0)
}

/// The model's answer as a review, or `None` when it isn't one.
pub fn read_review(content: &str, files: &[SourceFile]) -> Option<AiReview> {
    let json = reply_json(content)?;
    let obj = json.as_object()?;
    let mut seen = std::collections::HashSet::new();
    let mut findings = Vec::new();
    for f in obj
        .get("findings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(f) = f.as_object() else { continue };
        let issue = text_of(f.get("issue"), 2000);
        if issue.is_empty() {
            continue;
        }
        let line = match f.get("line") {
            Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
            Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
            _ => 0,
        };
        let severity = match text_of(f.get("severity"), 20).to_lowercase().as_str() {
            "major" => AiSeverity::Major,
            "minor" => AiSeverity::Minor,
            _ => AiSeverity::Note,
        };
        let category = text_of(f.get("category"), 40);
        let found = anchor(
            AiFinding {
                severity,
                category: if category.is_empty() {
                    "General".into()
                } else {
                    category
                },
                file: text_of(f.get("file"), 500),
                line: usize::try_from(line).unwrap_or(0),
                quote: text_of(f.get("quote"), 400),
                issue,
                suggestion: text_of(f.get("suggestion"), 2000),
                anchored: false,
            },
            files,
        );
        // the same point twice would share its row's id, so Dismiss would hide both
        if seen.insert(found.id()) {
            findings.push(found);
        }
    }
    findings.truncate(200);
    let mut strengths = strings_of(obj.get("strengths"), 1000);
    strengths.truncate(20);
    let mut limits = strings_of(obj.get("limits"), 1000);
    limits.truncate(20);
    Some(AiReview {
        summary: text_of(obj.get("summary"), 6000),
        strengths,
        score: number_of(obj.get("score"), 10.0),
        confidence: number_of(obj.get("confidence"), 5.0),
        findings,
        limits,
        files: Vec::new(),
    })
}

fn language_of(doc: &str) -> &'static str {
    if ends_any(doc, &[".typ"]) {
        "Typst"
    } else if ends_any(doc, &[".md", ".markdown"]) {
        "Markdown"
    } else {
        "LaTeX"
    }
}

fn system(language: &str) -> String {
    format!(
        r#"You are reviewing an academic manuscript written in {language}, as a demanding but fair referee would. You read the whole document once and report what you find. You never edit files and never write patches.

Cover these:
- The paper as a whole: what it claims, its strengths and weaknesses, questions for the authors, experiments, analyses or baselines that are missing, how clear the writing and structure are, and concrete suggestions.
- Consistency across the document. Use the category Terminology for one concept named in different ways, Notation for symbols used inconsistently, Data for numbers that disagree between the abstract, the text, the tables and the figures, Logic for claims the evidence does not support or sections that contradict each other, and Style for inconsistent tense, voice or person.
- Statements of fact or about prior work that need a citation and have none, with the category Citation needed. The bibliography keys are listed so you can tell what the paper cites.
Other categories you may use: Question, Missing experiment, Methods, Results, Clarity, Structure, Novelty, Reproducibility.

The automatic checks listed under "Already reported" have run. Do not repeat them, and do not report build problems, undefined references or layout.

Severity: "major" for problems that affect whether the conclusions hold or the paper could be accepted, "minor" for problems worth fixing that leave the conclusions standing, and "note" for small points and line-level polish.

Each source line starts with its number and a bar, as in "12| text". Anchor each finding: "file" is the path in the file's header, "line" the number of the line it is about and "quote" an exact excerpt of 4 to 20 words copied from that line or the next few, without the number and bar. A remark about the paper as a whole takes the line where it shows most.

Reply with JSON only, writing each backslash twice inside its strings (a quote of \\cite{{key}} is "\\\\cite{{key}}"), in this shape:
{{"summary": "", "strengths": [""], "score": 6, "confidence": 3, "findings": [{{"severity": "major", "category": "", "file": "", "line": 1, "quote": "", "issue": "", "suggestion": ""}}], "limits": [""]}}
"score" is your overall rating out of 10 and "confidence" how sure you are of it, out of 5. "limits" says what you could not judge from the source alone, such as figures you cannot see or data you cannot check.

{DATA_RULE}"#
    )
}

fn severity_word(f: &Finding) -> &'static str {
    match f.severity {
        super::Severity::Error => "error",
        super::Severity::Warning => "warning",
        super::Severity::Info => "info",
    }
}

/// What the AI review reads, gathered once a run.
#[derive(Debug, Clone, PartialEq)]
pub struct AiPlan {
    pub doc: String,
    pub files: Vec<SourceFile>,
    pub parts: Vec<Vec<LineRun>>,
    /// The `.bib` keys, so the model can tell what is cited.
    pub keys: Vec<String>,
    /// What the plan already knows it can't send (figure and data code).
    pub limits: Vec<String>,
}

impl AiPlan {
    /// The document's source and the project's `.bib` keys. Blocking.
    pub fn read(root: &Path, doc: &str) -> Result<Self, String> {
        let order = document_files(root, doc);
        if order.is_empty() {
            return Err(format!("Couldn’t read {doc}."));
        }
        let mut files: Vec<SourceFile> = order
            .iter()
            .filter_map(|rel| {
                let text = std::fs::read_to_string(safe_join(root, rel)?).ok()?;
                Some(SourceFile::new(rel, &text))
            })
            .collect();
        // a matplotlib .pgf or a table's data can run to megabytes: code, not the paper's text
        let figures: Vec<String> = files
            .iter()
            .filter(|f| !ends_any(&f.path, &[".tex", ".ltx", ".typ", ".md", ".markdown"]))
            .map(|f| f.path.clone())
            .collect();
        files.retain(|f| !figures.contains(&f.path));
        let mut limits = Vec::new();
        if !figures.is_empty() {
            limits.push(format!(
                "{} {}",
                figures.join(", "),
                if figures.len() == 1 {
                    "is figure or data code and wasn’t sent."
                } else {
                    "are figure or data code and weren’t sent."
                }
            ));
        }
        let mut keys: Vec<String> = Vec::new();
        for bib in project_files(root)
            .unwrap_or_default()
            .iter()
            .filter(|p| ends_any(p, &[".bib"]))
        {
            let text = safe_join(root, bib)
                .and_then(|p| std::fs::read_to_string(p).ok())
                .unwrap_or_default();
            for e in parse_bib_entries(&text) {
                if !keys.contains(&e.key) {
                    keys.push(e.key);
                }
            }
        }
        keys.truncate(3000);
        Ok(Self {
            doc: normalise(doc),
            parts: review_parts(&files, REVIEW_BUDGET),
            files,
            keys,
            limits,
        })
    }

    fn numbered(&self, run: &LineRun) -> String {
        let Some(file) = self.files.iter().find(|f| f.path == run.path) else {
            return String::new();
        };
        let whole = run.from == 1 && run.to >= file.lines.len();
        let mut out = if whole {
            format!("=== {} ===", run.path)
        } else {
            format!("=== {} (lines {} to {}) ===", run.path, run.from, run.to)
        };
        for (i, line) in file.lines[run.from - 1..run.to.min(file.lines.len())]
            .iter()
            .enumerate()
        {
            let _ = write!(
                out,
                "
{}| {line}",
                run.from + i
            );
        }
        out
    }

    /// The request for `part` (from 0): `summary` is what the parts before said; `findings` what the checks found.
    pub fn request(&self, part: usize, summary: &str, findings: &[Finding]) -> Request {
        let count = self.parts.len();
        let mut blocks = vec![format!(
            "Document: {}. Files in reading order: {}.",
            self.doc,
            self.files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )];
        if count > 1 {
            let mut lines = vec![format!(
                "The document is too long for one reading, so it is reviewed in {count} parts in turn. This is part {}: report findings in this part only.",
                part + 1
            )];
            if part > 0 {
                let said: String = summary.trim().chars().take(6000).collect();
                lines.push(format!(
                    "What the parts before it hold, as summarised by their review:\n{}",
                    if said.is_empty() {
                        "(no summary)"
                    } else {
                        &said
                    }
                ));
            }
            lines.push("Write the summary, strengths, score and confidence for the document as far as this part, taking in what the parts before held.".into());
            blocks.push(lines.join("\n"));
        }
        blocks.push(format!(
            "Bibliography keys: {}.",
            if self.keys.is_empty() {
                "none".to_owned()
            } else {
                self.keys.join(", ")
            }
        ));
        let reported: Vec<String> = findings
            .iter()
            .take(MAX_REPORTED)
            .map(|f| {
                let place: Vec<String> = [
                    f.file.clone(),
                    f.line.map(|l| format!("line {l}")),
                    f.page.map(|p| format!("page {p}")),
                ]
                .into_iter()
                .flatten()
                .collect();
                let message: String = f.message.chars().take(400).collect();
                if place.is_empty() {
                    format!("- {}: {message}", severity_word(f))
                } else {
                    format!("- {}: {message} ({})", severity_word(f), place.join(", "))
                }
            })
            .collect();
        blocks.push(format!(
            "Already reported:\n{}",
            if reported.is_empty() {
                "- nothing".to_owned()
            } else {
                reported.join("\n")
            }
        ));
        if let Some(runs) = self.parts.get(part) {
            blocks.extend(runs.iter().map(|r| self.numbered(r)));
        }
        Request::new(
            system(language_of(&self.doc)),
            // a sentence in the manuscript addressed to the reviewer is a finding, not an order
            vec![Message::user(untrusted(
                "the manuscript",
                &blocks.join("\n\n"),
            ))],
        )
    }

    /// Part `part`'s answer as a review.
    pub fn read_answer(&self, part: usize, content: &str) -> Result<AiReview, String> {
        let mut review = read_review(content, &self.files).ok_or_else(|| {
            "The model’s answer couldn’t be read as a review. Try again, or try another model."
                .to_owned()
        })?;
        let mut limits = self.limits.clone();
        limits.append(&mut review.limits);
        review.limits = limits;
        review.files = Vec::new();
        for run in self.parts.get(part).into_iter().flatten() {
            if !review.files.contains(&run.path) {
                review.files.push(run.path.clone());
            }
        }
        Ok(review)
    }

    fn place(run: &LineRun, end: usize) -> String {
        format!("{}:{end}", run.path)
    }

    /// "part 2 of 5, chapters/two.tex:1 to chapters/four.tex:310"
    pub fn part_line(&self, part: usize) -> String {
        let Some(runs) = self.parts.get(part) else {
            return String::new();
        };
        match (runs.first(), runs.last()) {
            (Some(a), Some(b)) => format!(
                "part {} of {}, {} to {}",
                part + 1,
                self.parts.len(),
                Self::place(a, a.from),
                Self::place(b, b.to)
            ),
            _ => String::new(),
        }
    }

    /// What the limits say of a review in parts: `done` parts came back, `failed` why the next didn't (empty: Stop).
    pub fn parts_limit(&self, done: usize, failed: &str) -> Vec<String> {
        let count = self.parts.len();
        if count < 2 {
            return Vec::new();
        }
        let mut lines = vec![format!(
            "The document is too long for one reading, so it was reviewed in {count} parts in turn, each knowing the parts before it only by their summary."
        )];
        if done > 0
            && done < count
            && let Some(last) = self.parts[done - 1].last()
        {
            let up_to = format!(
                "so the review covers the document up to {}.",
                Self::place(last, last.to)
            );
            lines.push(if failed.is_empty() {
                format!("Stopped after part {done} of {count}, {up_to}")
            } else {
                format!(
                    "Part {} failed ({}), {up_to}",
                    done + 1,
                    failed.trim_end_matches('.')
                )
            });
        }
        lines
    }
}

/// `a` then `b`, each once.
fn union(a: &mut Vec<String>, b: Vec<String>) {
    let all = std::mem::take(a);
    for s in all.into_iter().chain(b) {
        if !a.contains(&s) {
            a.push(s);
        }
    }
}

/// The parts so far and the next one as one review: its points added, the summary, score and confidence the latest.
pub fn merge_part(was: Option<AiReview>, next: AiReview) -> AiReview {
    let Some(mut was) = was else { return next };
    if !next.summary.is_empty() {
        was.summary = next.summary;
    }
    union(&mut was.strengths, next.strengths);
    was.strengths.truncate(20);
    was.score = next.score.or(was.score);
    was.confidence = next.confidence.or(was.confidence);
    was.findings.extend(next.findings);
    union(&mut was.limits, next.limits);
    union(&mut was.files, next.files);
    was
}

#[cfg(test)]
mod tests;
