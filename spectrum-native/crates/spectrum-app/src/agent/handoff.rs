//! Handing work to the agent from elsewhere in the window (2.8's `handoff.ts`): a page of the PDF, notes,
//! to-dos and Review findings come as a task for the message box, with where each points and the source
//! lines there, so nothing has to be typed again. The user reads it, adds to it and sends it.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::BuildHasher;

/// Two lines either side of the line, each cut short.
const AROUND: usize = 2;
const MAX_ITEMS: usize = 20;

/// One item for the agent: its kind ("Note", "To-do", "Review finding"), its words and where it points.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Located {
    pub kind: String,
    pub text: String,
    /// A project file and its line (from 1).
    pub file: Option<String>,
    pub line: Option<usize>,
    /// A PDF document's source and its page (from 1).
    pub doc: Option<String>,
    pub page: Option<usize>,
}

fn name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The PDF a document builds: `chapter.tex` → `chapter.pdf`.
pub fn pdf_name(doc: &str) -> String {
    let name = name_of(doc);
    match name.rsplit_once('.') {
        Some((stem, ext))
            if ["tex", "ltx", "typ", "md", "markdown"].contains(&ext.to_lowercase().as_str()) =>
        {
            format!("{stem}.pdf")
        }
        _ => name.to_owned(),
    }
}

/// The lines around `line` (from 1) of a file, numbered as the editor numbers them, fenced.
pub fn excerpt(text: &str, line: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if line < 1 || line > lines.len() {
        return String::new();
    }
    let from = line.saturating_sub(AROUND).max(1);
    let to = (line + AROUND).min(lines.len());
    let mut out = vec!["```".to_owned()];
    for (i, l) in lines[from - 1..to].iter().enumerate() {
        let shown = if l.chars().count() > 200 {
            format!("{}…", l.chars().take(199).collect::<String>())
        } else {
            (*l).to_owned()
        };
        out.push(format!("{}| {shown}", from + i));
    }
    out.push("```".into());
    out.join("\n")
}

/// Items as one request: each numbered (one alone is not), with its file and line or PDF page, and the
/// source lines there. `sources`: each file's text, for those it has.
pub fn located_prompt<S: BuildHasher>(
    items: &[Located],
    sources: &HashMap<String, String, S>,
) -> String {
    let shown = &items[..items.len().min(MAX_ITEMS)];
    let one = shown.len() == 1;
    let mut parts = vec![if one {
        "Work on this item.".to_owned()
    } else {
        format!(
            "Work on these {} items, in order. Start each part of your answer with the item’s number.",
            shown.len()
        )
    }];
    for (i, item) in shown.iter().enumerate() {
        let mut wheres = Vec::new();
        if let (Some(doc), Some(page)) = (&item.doc, item.page) {
            wheres.push(format!("page {page} of {}", pdf_name(doc)));
        }
        if let (Some(file), Some(line)) = (&item.file, item.line) {
            wheres.push(format!("{file}, line {line}"));
        }
        let mut part = format!(
            "{}{}{}: {}",
            if one {
                String::new()
            } else {
                format!("{}. ", i + 1)
            },
            item.kind,
            if wheres.is_empty() {
                String::new()
            } else {
                format!(" on {}", wheres.join(", from "))
            },
            item.text.trim()
        );
        if let (Some(file), Some(line)) = (&item.file, item.line)
            && let Some(text) = sources.get(file)
        {
            let lines = excerpt(text, line);
            if !lines.is_empty() {
                part.push('\n');
                part.push_str(&lines);
            }
        }
        parts.push(part);
    }
    if items.len() > shown.len() {
        parts.push(format!(
            "({} more are left for another request.)",
            items.len() - shown.len()
        ));
    }
    parts.join("\n\n")
}

/// Send page to agent: the words that go with the page's picture, and the source line of the spot.
pub fn page_prompt(doc: &str, page: usize, spot: Option<(&str, usize, &str)>) -> String {
    let mut out = format!("Look at page {page} of {}, in the picture.", pdf_name(doc));
    if let Some((file, line, text)) = spot {
        let _ = write!(out, " The spot I clicked comes from {file}, line {line}:");
        let lines = excerpt(text, line);
        if !lines.is_empty() {
            out.push('\n');
            out.push_str(&lines);
        }
    }
    out.push_str("\n\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_carry_their_place_and_lines() {
        let text = (1..=10)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            excerpt(&text, 1),
            "```\n1| line 1\n2| line 2\n3| line 3\n```"
        );
        assert_eq!(excerpt(&text, 11), "");
        let one = Located {
            kind: "Review finding".into(),
            text: " Undefined reference ".into(),
            file: Some("main.tex".into()),
            line: Some(5),
            ..Located::default()
        };
        let sources = HashMap::from([("main.tex".to_owned(), text.clone())]);
        let prompt = located_prompt(std::slice::from_ref(&one), &sources);
        assert!(prompt.starts_with(
            "Work on this item.\n\nReview finding on main.tex, line 5: Undefined reference\n```\n3| line 3"
        ));
        let note = Located {
            kind: "Note".into(),
            text: "Too wide".into(),
            doc: Some("chapters/a.tex".into()),
            page: Some(2),
            ..Located::default()
        };
        let many = located_prompt(&[one, note], &sources);
        assert!(many.contains("2. Note on page 2 of a.pdf: Too wide"));
        assert!(many.starts_with("Work on these 2 items"));
        assert_eq!(pdf_name("thesis.typ"), "thesis.pdf");
        assert!(page_prompt("main.tex", 3, Some(("main.tex", 2, &text))).contains("line 2:\n```"));
    }
}
