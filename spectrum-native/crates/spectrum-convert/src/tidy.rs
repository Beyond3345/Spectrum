//! The optional AI tidying of a converted project (2.8's `convertTidy.js`, the conversion design's section 9,
//! made for weak models): one flagged region per request, the `spectrum-convert-tidy` skill's checklist and
//! the region's rule card as the system message, an answer of exactly one `<<<REPLACE rN … >>>` block or
//! `SKIP rN`, and Spectrum's own checks on every answer. The model never sees or rewrites anything outside its
//! region.
//!
//! Unlike 2.8, nothing the model wrote reaches the project here: each answer is compiled in a copy, and the
//! edits that pass come back as [`FileChange`]s for the user to review (the Convert sheet's "Review the AI's
//! edits…"), each accepted or rejected before it is written. What Spectrum writes itself, a TODO comment
//! above a region left as converted and the notes, goes into the project straight away.

mod checks;
mod formats;
mod notes;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Serialize;
use spectrum_core::notice_text;
use spectrum_core::notices::convert::Key as K;

use crate::js::regex;
use crate::regions::{MARKER, kind_name};
use crate::service::compile::compile_scratch;
use crate::service::project::copy_tree;
use crate::{Checks, Conversion, ConvertError, ConvertOptions, Region, Target};

/// A run tidies at most this many regions.
pub const MAX_REGIONS: usize = 20;
/// Answers asked for a region before it is left as converted.
pub const MAX_ANSWERS: usize = 3;
/// A run's tokens, counted as characters / 4 (Settings has no limit of its own, as in 2.8).
pub const TOKEN_LIMIT: usize = 150_000;
/// A region is a short task: two minutes, not the ten an agent's turn may take.
const REGION_TIMEOUT: Duration = Duration::from_secs(120);

/// One model call: the system and user messages in, the whole answer out, or the provider's words.
pub type AskFuture = Pin<Box<dyn Future<Output = Result<String, String>> + Send>>;
pub type Ask = dyn Fn(String, String) -> AskFuture + Send + Sync;

/// The skill's checklist and rule cards (`## Checklist before you answer`, `### kind (direction)` under
/// `## Rule cards`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TidySkill {
    pub checklist: String,
    pub cards: BTreeMap<String, String>,
}

impl TidySkill {
    /// From the skill's `SKILL.md` (front matter and all).
    pub fn parse(text: &str) -> Self {
        let text = text.replace("\r\n", "\n");
        let body = text
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n").map(|(_, body)| body))
            .unwrap_or(&text);
        let section = |title: &str| -> String {
            let head = format!("## {title}");
            let mut lines = body.lines().skip_while(|l| l.trim_end() != head);
            lines.next();
            lines
                .take_while(|l| !l.starts_with("## "))
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_owned()
        };
        let mut cards = BTreeMap::new();
        let mut current: Option<(String, Vec<&str>)> = None;
        let rule_cards = section("Rule cards");
        for line in rule_cards.lines() {
            if let Some(name) = line.strip_prefix("### ") {
                if let Some((name, lines)) = current.take() {
                    cards.insert(name, lines.join("\n").trim().to_owned());
                }
                current = Some((name.trim().to_owned(), Vec::new()));
            } else if let Some((_, lines)) = &mut current {
                lines.push(line);
            }
        }
        if let Some((name, lines)) = current {
            cards.insert(name, lines.join("\n").trim().to_owned());
        }
        Self {
            checklist: section("Checklist before you answer"),
            cards,
        }
    }

    /// The system message for a region: the checklist and the one rule card for its kind and direction,
    /// or `None` when there's no card for it.
    pub fn system_message(&self, kind: &str, to: Target) -> Option<String> {
        let direction = match to {
            Target::Typst => "LaTeX to Typst",
            Target::Latex => "Typst to LaTeX",
        };
        let card = self
            .cards
            .get(&format!("{kind} ({direction})"))
            .or_else(|| self.cards.get(&format!("{kind} (both directions)")))?;
        Some(format!(
            "## Checklist before you answer\n\n{}\n\n## Rule card: {kind}\n\n{card}",
            self.checklist
        ))
    }
}

fn names(to: Target) -> (&'static str, &'static str) {
    match to {
        Target::Typst => ("LaTeX", "Typst"),
        Target::Latex => ("Typst", "LaTeX"),
    }
}

/// The user message of the design's section 9.7, with the last answer's fault at the top on a retry.
pub fn user_message(region: &Region, converted: &str, to: Target, fault: Option<&str>) -> String {
    let (from, target) = names(to);
    let id = &region.id;
    let mut lines = Vec::new();
    if let Some(fault) = fault {
        lines.push(format!("Your last answer was not used: {fault} Try again."));
        lines.push(String::new());
    }
    lines.extend([
        format!(
            "Region {id}, kind {}. Rewrite the CONVERTED text so it matches the ORIGINAL’s layout,",
            region.kind
        ),
        "following the rule card. Keep every word, label, reference and citation exactly.".into(),
        String::new(),
        format!("ORIGINAL ({from}):"),
        region.original.clone(),
        String::new(),
        format!("CONVERTED ({target}), the only text you may change:"),
        converted.to_owned(),
        String::new(),
        "Answer with exactly one block:".into(),
        format!("<<<REPLACE {id}"),
        "the new text".into(),
        ">>>".into(),
        format!("or the line: SKIP {id}"),
    ]);
    lines.join("\n")
}

/// Check 1, the form of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Skip,
    Text(String),
    /// What was wrong, one sentence for the model.
    Fault(String),
}

static SKIP: LazyLock<Regex> = LazyLock::new(|| regex(r"^SKIP\s+(\S+)$"));
static BLOCK: LazyLock<Regex> =
    LazyLock::new(|| regex(r"<<<REPLACE[ \t]+(\S+)[ \t]*\n([\s\S]*?)\n?>>>"));

/// Reads an answer for region `id`.
pub fn read_answer(answer: &str, id: &str) -> Answer {
    let text = answer.trim();
    if let Some(skip) = SKIP.captures(text) {
        return if &skip[1] == id {
            Answer::Skip
        } else {
            Answer::Fault(format!("The answer must be for {id}, not {}.", &skip[1]))
        };
    }
    let blocks: Vec<regex::Captures<'_>> = BLOCK.captures_iter(text).collect();
    let [block] = blocks.as_slice() else {
        return Answer::Fault(format!(
            "Answer with exactly one <<<REPLACE {id} ... >>> block, or SKIP {id}. You gave {}.",
            blocks.len()
        ));
    };
    if &block[1] != id {
        return Answer::Fault(format!("The block must be for {id}, not {}.", &block[1]));
    }
    if &block[0] != text {
        return Answer::Fault(
            "Answer with the block alone, with nothing before or after it.".into(),
        );
    }
    if MARKER.is_match(&block[2]) {
        return Answer::Fault("Leave out the spectrum:region marker lines.".into());
    }
    Answer::Text(block[2].trim_end().to_owned())
}

/// Checks 2 to 6 of a replacement (`after`) for a region's converted text (`before`), whose source is
/// `original`: the words and numbers (Chinese, Japanese and Thai character by character), labels, references
/// and citations, maths, pictures, web addresses, code, settings, formatting and length, a table's cells in
/// order, and nothing newly hidden. The fault, one sentence for the model, or `None`.
pub fn check_replacement(
    before: &str,
    after: &str,
    to: Target,
    original: &str,
    kind: Option<&str>,
) -> Option<String> {
    checks::check_replacement(before, after, to == Target::Latex, original, kind)
}

/// A region in its file: its marker lines and its text without their indent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionAt {
    pub start: usize,
    pub end: usize,
    pub indent: String,
    pub text: String,
}

fn marker_line(line: &str, id: &str, start: bool) -> bool {
    let rest = line.trim_start();
    let Some(rest) = rest
        .strip_prefix("//")
        .or_else(|| rest.strip_prefix('%'))
        .and_then(|r| r.strip_prefix(" spectrum:region "))
        .and_then(|r| r.strip_prefix(id))
    else {
        return false;
    };
    let rest = rest.trim_end();
    if start {
        rest.strip_prefix(" start kind=").is_some_and(|k| {
            !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
        })
    } else {
        rest == " end"
    }
}

/// The region `id` in `text`, or `None` when its markers aren't there.
pub fn region_at(text: &str, id: &str) -> Option<RegionAt> {
    let lines: Vec<&str> = text.split('\n').collect();
    let start = lines.iter().position(|l| marker_line(l, id, true))?;
    let end = start
        + 1
        + lines[start + 1..]
            .iter()
            .position(|l| marker_line(l, id, false))?;
    let indent: String = lines[start]
        .chars()
        .take_while(|c| c.is_whitespace())
        .collect();
    let text = lines[start + 1..end]
        .iter()
        .map(|l| {
            l.strip_prefix(indent.as_str())
                .unwrap_or_else(|| l.trim_start())
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(RegionAt {
        start,
        end,
        indent,
        text,
    })
}

/// `text` with the lines between the region's markers replaced by `body`, at the markers' indent.
pub fn replace_region(text: &str, at: &RegionAt, body: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = lines[..=at.start].iter().map(|l| (*l).to_owned()).collect();
    out.extend(body.split('\n').map(|l| {
        if l.is_empty() {
            String::new()
        } else {
            format!("{}{l}", at.indent)
        }
    }));
    out.extend(lines[at.end..].iter().map(|l| (*l).to_owned()));
    out.join("\n")
}

/// `text` with a comment line above the region's start marker.
fn comment_above(text: &str, at: &RegionAt, comment: &str) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    lines.insert(at.start, format!("{}{comment}", at.indent));
    lines.join("\n")
}

static LOG_ERROR: LazyLock<Regex> = LazyLock::new(|| regex(r"(?m)^(?:! |error: )(.*)$"));

/// The errors of a compile of `dir`: its diagnostics' first lines, else LaTeX's `!` lines.
async fn compile_errors(dir: &Path, main: &str, options: &ConvertOptions) -> Vec<String> {
    let result = compile_scratch(options, dir, main, options.engine, &[]).await;
    let mut errors: Vec<String> = result
        .diagnostics
        .iter()
        .filter(|(severity, ..)| severity == "error")
        .map(|(_, message, ..)| message.lines().next().unwrap_or_default().to_owned())
        .collect();
    if errors.is_empty() {
        errors = LOG_ERROR
            .captures_iter(&result.log)
            .map(|c| c[1].trim().to_owned())
            .collect();
    }
    if !result.ok && errors.is_empty() {
        errors.push(
            result
                .error
                .unwrap_or_else(|| "No PDF was produced.".into()),
        );
    }
    errors
}

/// Check 8: the checks with every edit in came out worse than the conversion's.
pub fn worse(before: &Checks, after: &Checks) -> bool {
    (before.ok && !after.ok) || (before.compiles && !after.compiles)
}

/// What became of a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TidyResult {
    /// The model's text passed every check and waits for review.
    Replaced,
    /// The model answered SKIP.
    Skipped,
    /// Left as converted: no answer passed.
    Kept,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TidiedRegion {
    pub id: String,
    pub kind: String,
    pub file: String,
    pub result: TidyResult,
    pub answers: usize,
    pub fault: Option<String>,
}

/// A file's AI edits, for review: the project's text and the text with the edits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub file: String,
    pub original: String,
    pub proposed: String,
}

/// What a tidying run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tidy {
    pub regions: Vec<TidiedRegion>,
    /// Regions not asked about (the run's limits).
    pub left: usize,
    pub changes: Vec<FileChange>,
    /// Why the run stopped early.
    pub error: Option<String>,
}

/// What a run tidies, and with what.
pub struct TidyRequest<'a> {
    /// The new project, only read until the run ends.
    pub root: &'a Path,
    pub main_file: &'a str,
    pub regions: &'a [Region],
    pub to: Target,
    pub options: &'a ConvertOptions,
    pub skill: &'a TidySkill,
    /// The model's name, for the notes.
    pub model: &'a str,
    pub token_limit: usize,
    /// The conversion, whose checks run again with every edit in (check 8); `None` leaves that out.
    pub conversion: Option<&'a Conversion>,
}

fn read(dir: &Path, rel: &str) -> Result<String, ConvertError> {
    std::fs::read_to_string(dir.join(rel)).map_err(|e| ConvertError::read(rel, e))
}

fn write(dir: &Path, rel: &str, text: &str) -> Result<(), ConvertError> {
    spectrum_core::write_atomic(&dir.join(rel), text.as_bytes())
        .map_err(|e| ConvertError::write(rel, std::io::Error::other(e.words())))
}

/// A run's state between its regions.
struct Run<'a, 'r> {
    request: &'a TidyRequest<'r>,
    ask: &'a Ask,
    scratch: &'a Path,
    /// The copy's compile errors now.
    errors: Vec<String>,
    tokens: usize,
    /// Why the run stopped.
    error: Option<String>,
}

impl Run<'_, '_> {
    /// Asks for one region, at most [`MAX_ANSWERS`] times: what became of it, and its file with the edit in
    /// when an answer passed.
    async fn region(
        &mut self,
        region: &Region,
        text: &str,
    ) -> Result<(TidiedRegion, Option<String>), ConvertError> {
        let TidyRequest {
            main_file,
            to,
            options,
            skill,
            token_limit,
            ..
        } = *self.request;
        let mut outcome = TidiedRegion {
            id: region.id.clone(),
            kind: region.kind.clone(),
            file: region.file.clone(),
            result: TidyResult::Kept,
            answers: 0,
            fault: None,
        };
        let at = region_at(text, &region.id);
        let (Some(at), Some(system)) = (at.clone(), skill.system_message(&region.kind, to)) else {
            outcome.fault = Some(if at.is_some() {
                "There is no rule card for this kind of region.".into()
            } else {
                "Its markers are no longer in the file.".into()
            });
            return Ok((outcome, None));
        };
        while outcome.answers < MAX_ANSWERS && self.tokens < token_limit {
            let user = user_message(region, &at.text, to, outcome.fault.as_deref());
            let size = system.chars().count() + user.chars().count();
            let asked = (self.ask)(system.clone(), user);
            let reply = match tokio::time::timeout(REGION_TIMEOUT, asked).await {
                Ok(Ok(reply)) => reply,
                Ok(Err(why)) => {
                    self.error = Some(why);
                    break;
                }
                Err(_) => {
                    self.error = Some(notice_text(K::ModelTooSlow).into());
                    break;
                }
            };
            outcome.answers += 1;
            self.tokens += (size + reply.chars().count()).div_ceil(4);
            let body = match read_answer(&reply, &region.id) {
                Answer::Skip => {
                    outcome.result = TidyResult::Skipped;
                    outcome.fault = None;
                    break;
                }
                Answer::Fault(fault) => {
                    outcome.fault = Some(fault);
                    continue;
                }
                Answer::Text(body) => body,
            };
            outcome.fault =
                check_replacement(&at.text, &body, to, &region.original, Some(&region.kind));
            if outcome.fault.is_some() {
                continue;
            }
            // check 7, in the copy: no error that was not there before
            let next = replace_region(text, &at, &body);
            write(self.scratch, &region.file, &next)?;
            let now = compile_errors(self.scratch, main_file, options).await;
            let mut left = self.errors.clone();
            let added = now
                .iter()
                .find(|e| match left.iter().position(|l| l == *e) {
                    Some(i) => {
                        left.remove(i);
                        false
                    }
                    None => true,
                });
            if let Some(added) = added {
                outcome.fault = Some(format!("It does not compile: {added}"));
                write(self.scratch, &region.file, text)?;
                continue;
            }
            self.errors = now;
            outcome.result = TidyResult::Replaced;
            outcome.fault = None;
            return Ok((outcome, Some(next)));
        }
        Ok((outcome, None))
    }
}

/// Tidies the regions of a converted project, in order, at most [`MAX_REGIONS`] and the token limit: each
/// answer is checked, then compiled in a copy of the project, and kept only when no new error comes of it.
/// With a conversion, its checks run again after the last region, and when they come out worse every edit
/// is dropped. A region left as converted gets a TODO comment above it, and `conversion/notes.md` a section
/// on the run, both written into the project; the model's edits come back in `changes`, for review.
pub async fn tidy_regions(
    request: &TidyRequest<'_>,
    ask: &Ask,
    on_step: &(dyn Fn(&str) + Send + Sync),
) -> Result<Tidy, ConvertError> {
    let TidyRequest {
        root,
        main_file,
        regions,
        to,
        options,
        ..
    } = *request;
    let scratch = tempfile::Builder::new()
        .prefix("spectrum-tidy-")
        .tempdir()
        .map_err(ConvertError::work_folder)?;
    copy_tree(root, scratch.path())
        .map_err(|e| ConvertError::io(notice_text(K::CouldntCopy), e))?;
    // each file as the project has it, and with the edits so far
    let mut originals: BTreeMap<String, String> = BTreeMap::new();
    for r in regions {
        if !originals.contains_key(&r.file) {
            originals.insert(r.file.clone(), read(root, &r.file)?);
        }
    }
    let mut texts = originals.clone();
    // as read, to tell at the end whether a file was changed meanwhile
    let read_at_start = originals.clone();

    let count = regions.len().min(MAX_REGIONS);
    let mut outcomes: Vec<TidiedRegion> = Vec::new();
    let mut run = Run {
        request,
        ask,
        scratch: scratch.path(),
        errors: compile_errors(scratch.path(), main_file, options).await,
        tokens: 0,
        error: None,
    };
    for region in &regions[..count] {
        if run.error.is_some() || run.tokens >= request.token_limit {
            break;
        }
        on_step(&format!(
            "Tidying ({} of {count} regions)",
            outcomes.len() + 1
        ));
        let text = texts.get(&region.file).cloned().unwrap_or_default();
        let (outcome, next) = run.region(region, &text).await?;
        if let Some(next) = next {
            texts.insert(region.file.clone(), next);
        }
        outcomes.push(outcome);
    }
    let error = run.error;

    // check 8: the whole document again; worse than the conversion was, and nothing the model wrote is kept
    let mut undone = false;
    if let Some(conversion) = request.conversion
        && outcomes.iter().any(|o| o.result == TidyResult::Replaced)
    {
        let after = conversion.recheck(scratch.path(), options).await;
        if worse(&conversion.checks, &after) {
            undone = true;
            texts.clone_from(&originals);
            for o in &mut outcomes {
                if o.result == TidyResult::Replaced {
                    o.result = TidyResult::Kept;
                    o.fault = Some("With every edit in, the document no longer passed Spectrum’s checks, so none was kept.".into());
                }
            }
        }
    }
    // the converter's text stays, with a TODO comment above it unless it has one: in the project and in
    // what goes for review alike
    let comment = if to == Target::Typst { "//" } else { "%" };
    for o in outcomes.iter().filter(|o| o.result != TidyResult::Replaced) {
        let why = if o.result == TidyResult::Skipped {
            "the AI model left it as converted"
        } else {
            "the AI model’s answers were not used"
        };
        let line = format!(
            "{comment} TODO(spectrum): check this {} by hand; {why}.",
            kind_name(&o.kind)
        );
        for map in [&mut originals, &mut texts] {
            if let Some(text) = map.get_mut(&o.file)
                && let Some(at) = region_at(text, &o.id)
                && !at.text.contains("TODO(spectrum)")
            {
                *text = comment_above(text, &at, &line);
            }
        }
    }
    // only a file that got a TODO comment is written, and only if it is still as it was read: the new
    // project is in the library already, and text typed into it while the model worked stays
    let mut changed = Vec::new();
    for (rel, text) in &originals {
        if read_at_start.get(rel) == Some(text) {
            continue;
        }
        if read_at_start.get(rel) == Some(&read(root, rel)?) {
            write(root, rel, text)?;
        } else {
            changed.push(rel.as_str());
        }
    }

    let tidy = Tidy {
        left: regions.len() - outcomes.len(),
        changes: originals
            .iter()
            .filter_map(|(file, original)| {
                let proposed = texts.get(file)?;
                (proposed != original).then(|| FileChange {
                    file: file.clone(),
                    original: original.clone(),
                    proposed: proposed.clone(),
                })
            })
            .collect(),
        regions: outcomes,
        error,
    };
    notes::write_notes(root, request.model, &tidy, undone, &changed)?;
    Ok(tidy)
}
