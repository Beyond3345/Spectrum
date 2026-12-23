//! A review run's results as Review keeps them (each check its own, set by the run that ran it), their counts and
//! Copy report's Markdown (2.8's `reportText` and `countsLine`). Dismissed rows are left out by their ids.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::ai::{AiReview, AiSeverity};
use super::check::CheckRow;
use super::verify::check_report;
use super::{Finding, Group, PdfPage, Severity, plural};

/// What a run found for one group. `gap`: what it couldn't check and why; `waiting`: what its PDF half is doing
/// while the source half's findings show; `pages`: the PDF's pages, for Accessibility's screen reader view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroupResult {
    pub doc: String,
    pub findings: Vec<Finding>,
    pub gap: Option<String>,
    pub waiting: Option<String>,
    pub pages: Option<Vec<PdfPage>>,
}

/// Verify citations' rows and which `.bib` files it read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verified {
    pub rows: Vec<CheckRow>,
    pub read: String,
}

impl Finding {
    /// What Dismiss remembers it by.
    pub fn id(&self) -> String {
        format!(
            "{:?}|{:?}|{}|{}|{}|{}",
            self.group,
            self.severity,
            self.message,
            self.file.as_deref().unwrap_or(""),
            self.line.map(|l| l.to_string()).unwrap_or_default(),
            self.page.map(|p| p.to_string()).unwrap_or_default()
        )
    }

    /// "main.tex:12", "page 3" or nothing.
    pub fn place(&self) -> String {
        match (&self.file, self.line, self.page) {
            (Some(file), Some(line), _) => format!("{file}:{line}"),
            (Some(file), None, _) => file.clone(),
            (None, _, Some(page)) => format!("page {page}"),
            _ => String::new(),
        }
    }
}

impl Severity {
    /// The word a report and a row give it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::Info => "Note",
        }
    }
}

/// Verify citations' row id: a dismissed row comes back when its entry is found to be worse, and hides no other
/// file's entry of the same key.
pub fn exist_id(row: &CheckRow) -> String {
    format!("exist|{}|{}|{:?}", row.file, row.key, row.status)
}

/// Every check's latest result.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Results {
    pub groups: HashMap<Group, GroupResult>,
    pub exist: Option<Result<Verified, String>>,
    pub ai: Option<Result<AiReview, String>>,
}

impl Results {
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.exist.is_none() && self.ai.is_none()
    }

    fn rows<'a>(&'a self, hidden: &'a HashSet<String>) -> impl Iterator<Item = &'a Finding> + 'a {
        Group::ALL
            .iter()
            .filter_map(|g| self.groups.get(g))
            .flat_map(|r| &r.findings)
            .filter(|f| !hidden.contains(&f.id()))
    }

    fn review(&self) -> Option<&AiReview> {
        self.ai.as_ref().and_then(|r| r.as_ref().ok())
    }

    /// "2 errors · 6 warnings · 3 major · 9 minor" (the AI's counts only once it has reviewed).
    pub fn counts_line(&self, hidden: &HashSet<String>) -> String {
        let count = |s| self.rows(hidden).filter(|f| f.severity == s).count();
        let mut out = vec![
            plural(count(Severity::Error), "error", "errors"),
            plural(count(Severity::Warning), "warning", "warnings"),
        ];
        if let Some(review) = self.review() {
            for s in [AiSeverity::Major, AiSeverity::Minor] {
                let n = review
                    .findings
                    .iter()
                    .filter(|f| f.severity == s && !hidden.contains(&f.id()))
                    .count();
                out.push(format!("{n} {}", s.word()));
            }
        }
        out.join(" · ")
    }

    /// Copy report: the results as Markdown, without what was dismissed. `at`: when the run was, in words.
    pub fn report(&self, doc: &str, at: &str, hidden: &HashSet<String>) -> String {
        let mut out = vec![
            format!("# Review of {doc}"),
            String::new(),
            format!("{at} · {}", self.counts_line(hidden)),
        ];
        for group in Group::ALL {
            let Some(result) = self.groups.get(&group) else {
                continue;
            };
            out.push(String::new());
            out.push(format!("## {}", group.label()));
            if let Some(gap) = &result.gap {
                out.push(String::new());
                out.push(format!("_{gap}_"));
            }
            let list: Vec<&Finding> = result
                .findings
                .iter()
                .filter(|f| !hidden.contains(&f.id()))
                .collect();
            if !list.is_empty() {
                out.push(String::new());
                for f in list {
                    let place = f.place();
                    out.push(if place.is_empty() {
                        format!("- {}: {}", f.severity.word(), f.message)
                    } else {
                        format!("- {}: {} ({place})", f.severity.word(), f.message)
                    });
                }
            } else if result.gap.is_none() {
                out.push(String::new());
                out.push("No problems found.".into());
            }
        }
        if let Some(exist) = &self.exist {
            out.push(String::new());
            out.push("## Verify citations".into());
            out.push(String::new());
            match exist {
                Ok(v) => {
                    if !v.read.is_empty() {
                        out.push(v.read.clone());
                        out.push(String::new());
                    }
                    out.extend(check_report(
                        v.rows.iter().filter(|r| !hidden.contains(&exist_id(r))),
                    ));
                }
                Err(e) => out.push(e.clone()),
            }
        }
        if let Some(ai) = &self.ai {
            out.push(String::new());
            out.push("## AI review".into());
            match ai {
                Err(e) => {
                    out.push(String::new());
                    out.push(e.clone());
                }
                Ok(review) => Self::ai_report(review, hidden, &mut out),
            }
        }
        out.join("\n") + "\n"
    }

    fn ai_report(review: &AiReview, hidden: &HashSet<String>, out: &mut Vec<String>) {
        for severity in AiSeverity::ALL {
            let list: Vec<_> = review
                .findings
                .iter()
                .filter(|f| f.severity == severity && !hidden.contains(&f.id()))
                .collect();
            if list.is_empty() {
                continue;
            }
            out.push(String::new());
            out.push(format!("### {}", severity.heading()));
            out.push(String::new());
            for f in list {
                let mut line = format!("- [{}] {}", f.category, f.issue);
                if f.anchored {
                    let _ = write!(line, " ({}:{})", f.file, f.line);
                }
                if !f.quote.is_empty() {
                    let _ = write!(line, " “{}”", f.quote);
                }
                if !f.suggestion.is_empty() {
                    let _ = write!(line, " Suggestion: {}", f.suggestion);
                }
                out.push(line);
            }
        }
        if !review.summary.is_empty() {
            out.extend([String::new(), "### Summary".into(), String::new()]);
            out.push(review.summary.clone());
        }
        if !review.strengths.is_empty() {
            out.extend([String::new(), "### Strengths".into(), String::new()]);
            out.extend(review.strengths.iter().map(|s| format!("- {s}")));
        }
        let score = score_line(review);
        if !score.is_empty() {
            out.push(String::new());
            out.push(score);
        }
        if !review.limits.is_empty() {
            out.extend([
                String::new(),
                "### Limits of this review".into(),
                String::new(),
            ]);
            out.extend(review.limits.iter().map(|s| format!("- {s}")));
        }
    }
}

/// "Score 6/10 · Confidence 3/5", or what of it there is.
pub fn score_line(review: &AiReview) -> String {
    let n = |v: f64| {
        if v.fract() == 0.0 {
            format!("{v:.0}")
        } else {
            format!("{v:.1}")
        }
    };
    [
        review.score.map(|s| format!("Score {}/10", n(s))),
        review.confidence.map(|c| format!("Confidence {}/5", n(c))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::ai::AiFinding;

    fn finding(severity: Severity, message: &str, line: Option<usize>) -> Finding {
        Finding {
            group: Group::References,
            severity,
            message: message.into(),
            file: line.map(|_| "main.tex".into()),
            line,
            page: None,
            fixable: false,
        }
    }

    #[test]
    fn the_report_leaves_out_dismissed_rows_and_says_what_wasnt_checked() {
        let mut results = Results::default();
        let kept = finding(Severity::Error, "No entry “x”", Some(4));
        let gone = finding(Severity::Warning, "Unused entry “y”", None);
        results.groups.insert(
            Group::References,
            GroupResult {
                doc: "main.tex".into(),
                findings: vec![kept, gone.clone()],
                ..GroupResult::default()
            },
        );
        results.groups.insert(
            Group::Accessibility,
            GroupResult {
                gap: Some("Compile first: most of these checks read the PDF.".into()),
                ..GroupResult::default()
            },
        );
        results
            .groups
            .insert(Group::Privacy, GroupResult::default());
        let point = AiFinding {
            severity: AiSeverity::Major,
            category: "Logic".into(),
            file: "main.tex".into(),
            line: 9,
            quote: "it is fast".into(),
            issue: "Unsupported.".into(),
            suggestion: String::new(),
            anchored: true,
        };
        results.ai = Some(Ok(AiReview {
            summary: "Fine.".into(),
            score: Some(6.0),
            confidence: Some(3.5),
            findings: vec![point],
            ..AiReview::default()
        }));
        let hidden: HashSet<String> = [gone.id()].into();
        assert_eq!(
            results.counts_line(&hidden),
            "1 error · 0 warnings · 1 major · 0 minor"
        );
        let report = results.report("main.tex", "29/11/2026, 10:00", &hidden);
        assert!(report.starts_with("# Review of main.tex\n\n29/11/2026, 10:00 · 1 error"));
        assert!(
            report.contains("## References and assets\n\n- Error: No entry “x” (main.tex:4)\n")
        );
        assert!(!report.contains("Unused entry"));
        assert!(report.contains("## Privacy and blind review\n\nNo problems found."));
        assert!(
            report.contains(
                "## Accessibility\n\n_Compile first: most of these checks read the PDF._\n"
            )
        );
        assert!(report.contains("### Major\n\n- [Logic] Unsupported. (main.tex:9) “it is fast”"));
        assert!(report.contains("Score 6/10 · Confidence 3.5/5"));
    }
}
