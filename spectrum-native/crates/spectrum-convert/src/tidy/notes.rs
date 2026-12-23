//! What a tidying run says it did: its line in the Convert sheet, and its section of `conversion/notes.md`
//! and the conversion record.

use std::fmt::Write as _;
use std::path::Path;

use super::{MAX_REGIONS, TidiedRegion, Tidy, TidyResult};
use crate::ConvertError;
use crate::regions::kind_name;

impl Tidy {
    /// What the run did, in a line (2.8's `tidyLine`).
    pub fn summary(&self) -> String {
        let done = self
            .regions
            .iter()
            .filter(|r| r.result == TidyResult::Replaced)
            .count();
        let asked = self.regions.len();
        let mut line = format!(
            "The AI model tidied {done} of {asked} flagged part{}",
            if asked == 1 { "" } else { "s" }
        );
        if asked > done {
            let _ = write!(
                line,
                "; {} stay as converted, with a TODO comment",
                asked - done
            );
        }
        if self.left > 0 {
            let _ = write!(line, ", and {} more were left for another time", self.left);
        }
        line.push('.');
        if let Some(error) = &self.error {
            let _ = write!(line, " It stopped: {error}");
        }
        line
    }
}

/// The AI tidying's section of `conversion/notes.md`, and its outcome in the conversion record.
pub(super) fn write_notes(
    root: &Path,
    model: &str,
    tidy: &Tidy,
    undone: bool,
    changed: &[&str],
) -> Result<(), ConvertError> {
    let answers = |n: usize| format!("{n} answer{}", if n == 1 { "" } else { "s" });
    let line = |o: &TidiedRegion| {
        let what = match o.result {
            TidyResult::Replaced => {
                format!("tidied after {}, for your review.", answers(o.answers))
            }
            TidyResult::Skipped => "the model answered SKIP, so it is as converted.".into(),
            TidyResult::Kept => format!(
                "kept as converted{}{}",
                if o.answers > 0 {
                    format!(" after {}", answers(o.answers))
                } else {
                    String::new()
                },
                o.fault
                    .as_ref()
                    .map_or_else(|| ".".to_owned(), |f| format!(". {f}"))
            ),
        };
        format!("- {} ({}, {}): {what}", o.id, kind_name(&o.kind), o.file)
    };
    let mut lines = vec![
        String::new(),
        "## AI tidying".into(),
        String::new(),
        format!(
            "The AI model ({model}) was asked to tidy {} of the flagged regions, one at a time. Spectrum checked every answer (its form, words, labels, references, citations, maths and settings, and that the document still compiles) before offering it. Spectrum shows the edits for review after converting: one you accept is written after the checkpoint “Before AI tidying”, and one you reject leaves the region as converted.",
            tidy.regions.len()
        ),
        String::new(),
    ];
    lines.extend(tidy.regions.iter().map(line));
    if undone {
        lines.extend([String::new(), "With every edit in, the document no longer passed the checks it passed when converted, so none of them is offered.".into()]);
    }
    for file in changed {
        lines.extend([String::new(), format!("{file} was changed while the AI model was working, so Spectrum wrote nothing into it: its regions left as converted have no TODO comment.")]);
    }
    if let Some(error) = &tidy.error {
        lines.extend([String::new(), format!("The run stopped: {error}")]);
    }
    if tidy.left > 0 {
        lines.extend([
            String::new(),
            format!(
                "{} flagged region{} left as converted: a run tidies at most {MAX_REGIONS} regions and stops at its token limit.",
                tidy.left,
                if tidy.left == 1 { " was" } else { "s were" }
            ),
        ]);
    }
    lines.push(String::new());
    let notes = root.join("conversion").join("notes.md");
    let mut text = std::fs::read_to_string(&notes).unwrap_or_default();
    text.push_str(&lines.join("\n"));
    std::fs::create_dir_all(root.join("conversion"))
        .and_then(|()| std::fs::write(&notes, text))
        .map_err(|e| ConvertError::io("Writing conversion/notes.md", e))?;
    let record = root.join(".spectrum").join("conversion.json");
    if let Some(serde_json::Value::Object(mut map)) = std::fs::read_to_string(&record)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        map.insert(
            "tidy".into(),
            serde_json::json!({ "model": model, "regions": tidy.regions, "left": tidy.left }),
        );
        let text =
            serde_json::to_string_pretty(&serde_json::Value::Object(map)).unwrap_or_default();
        std::fs::write(&record, text + "\n")
            .map_err(|e| ConvertError::io("Writing the conversion record", e))?;
    }
    Ok(())
}
