//! The project as a model first sees it, in words.

use std::path::Path;

use serde_json::Value;

use super::project::project_map;

const HEADING_DEPTH: [&str; 6] = [
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
];

fn some(mut list: Vec<String>, max: usize) -> Vec<String> {
    if list.len() > max {
        let more = list.len() - max;
        list.truncate(max);
        list.push(format!("… and {more} more"));
    }
    list
}

/// The project as a model first sees it, as text, with the main file found: `('', '')` for a project with no
/// document.
pub fn project_context(root: &Path, named: Option<&str>) -> (String, String) {
    let map = project_map(root, named, "auto");
    let Some(main) = map["mainFile"].as_str() else {
        return (String::new(), String::new());
    };
    let list = |name: &str| map[name].as_array().cloned().unwrap_or_default();
    let text_of = |v: &Value, name: &str| v[name].as_str().unwrap_or_default().to_owned();
    let depth = |h: &Value| match h["level"].as_u64() {
        Some(level) => usize::try_from(level).unwrap_or(1).saturating_sub(1),
        None => HEADING_DEPTH
            .iter()
            .position(|d| Some(*d) == h["level"].as_str())
            .unwrap_or(0),
    };
    let top = list("outline").iter().map(depth).min().unwrap_or(0);
    let at = |x: &Value| {
        format!(
            "{} ({}:{})",
            text_of(x, "key"),
            text_of(x, "file"),
            x["line"]
        )
    };
    let latex = map["language"] == "LaTeX";
    let unresolved: Vec<String> = list("unresolvedCites")
        .iter()
        .map(|c| text_of(c, "key"))
        .collect();
    let cited: Vec<String> = list("citedKeys")
        .iter()
        .filter_map(|k| k.as_str().map(str::to_owned))
        .filter(|k| latex || !unresolved.contains(k))
        .collect();
    let outline: Vec<String> = list("outline")
        .iter()
        .map(|h| {
            let title: String = text_of(h, "title").chars().take(100).collect();
            format!(
                "{}- {} ({}:{})",
                "  ".repeat(depth(h) - top),
                if title.is_empty() {
                    "(untitled)".into()
                } else {
                    title
                },
                text_of(h, "file"),
                h["line"]
            )
        })
        .collect();
    let column = |name: &str, field: &str| -> Vec<String> {
        list(name)
            .iter()
            .map(|v| {
                if field.is_empty() {
                    v.as_str().unwrap_or_default().to_owned()
                } else {
                    text_of(v, field)
                }
            })
            .collect()
    };
    let mut parts = vec![
        format!("Main file: {main} ({})", text_of(&map, "language")),
        format!("Files: {}", some(column("files", "file"), 60).join(", ")),
    ];
    let mut add = |shown: bool, line: String| {
        if shown {
            parts.push(line);
        }
    };
    add(
        !column("bibFiles", "").is_empty(),
        format!("Bibliography: {}", column("bibFiles", "").join(", ")),
    );
    if let Some(front) = map["frontMatter"].as_object() {
        let pairs: Vec<String> = front
            .iter()
            .map(|(k, v)| format!("{k}: {}", v.as_str().unwrap_or_default()))
            .collect();
        add(true, format!("Front matter: {}", pairs.join("; ")));
    }
    add(
        !outline.is_empty(),
        format!("Outline:\n{}", some(outline.clone(), 80).join("\n")),
    );
    add(
        !column("labels", "label").is_empty(),
        format!("Labels: {}", some(column("labels", "label"), 60).join(", ")),
    );
    add(
        !cited.is_empty(),
        format!("Cited keys: {}", some(cited.clone(), 60).join(", ")),
    );
    let heading = if latex {
        "Cited but not in the bibliography"
    } else {
        "@keys that are neither a label nor in the bibliography"
    };
    let lost_cites: Vec<String> = list("unresolvedCites").iter().map(at).collect();
    add(
        !lost_cites.is_empty(),
        format!("{heading}: {}", some(lost_cites.clone(), 20).join(", ")),
    );
    let lost_refs: Vec<String> = list("unresolvedRefs").iter().map(at).collect();
    add(
        !lost_refs.is_empty(),
        format!(
            "Referred to but never defined: {}",
            some(lost_refs.clone(), 20).join(", ")
        ),
    );
    (main.to_owned(), parts.join("\n"))
}
