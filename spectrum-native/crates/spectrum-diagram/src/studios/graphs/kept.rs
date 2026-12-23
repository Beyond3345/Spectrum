//! A flowchart's hand-written lines beside a change on the canvas: a box typed over by hand is in
//! those lines and not in the drawing, but its name is still taken, and an arrow typed over still
//! needs both its boxes.

use super::model::{id_of, list, next_id};
use crate::draw::annotate::parse::read::Cursor;
use crate::format::{DiagramLanguage, Drawing};
use crate::studio::{Anchor, RawBlock};
use regex::Regex;
use serde_json::{Value, json};

/// An element's lines as they were typed (each without its line break), while they still say what
/// the studio would write.
pub(super) fn typed_as(
    raw: &[RawBlock],
    id: &str,
    own: &[String],
    says: impl Fn(&[&str], &[String]) -> bool,
) -> Option<Vec<String>> {
    raw.iter()
        .filter(|block| matches!(&block.anchor, Anchor::As(k) if k == id))
        .map(|block| block.text.lines().collect::<Vec<_>>())
        .find(|typed| says(typed, own))
        .map(|typed| typed.into_iter().map(str::to_owned).collect())
}

/// Keeps a line of the picture's own that is `own` but for its indent (the blocks' `key`).
pub(super) fn keep_indent(raw: &mut Vec<RawBlock>, key: &str, line: &str, own: &str) {
    if line.trim_end_matches(['\n', '\r']) != own && line.trim() == own.trim() {
        raw.push(RawBlock {
            anchor: Anchor::As(key.to_owned()),
            text: line.to_owned(),
        });
    }
}

/// The line `own` with the indent [`keep_indent`] kept.
pub(super) fn indented(raw: &[RawBlock], key: &str, own: &str) -> String {
    let same = |typed: &[&str], own: &[String]| matches!((typed, own), ([typed], [own]) if typed.trim() == own.trim());
    let mut line = typed_as(raw, key, &[own.to_owned()], same)
        .map_or_else(|| own.to_owned(), |lines| lines.concat());
    line.push('\n');
    line
}

/// The names the lines give nodes: `\node[…] (n2)`, `node (a)`, `\coordinate (p)`; in fletcher
/// `name: <n2>`.
fn names(text: &str, tikz: bool) -> Vec<String> {
    let named = |name: &str| {
        let ok = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ');
        (!name.is_empty() && name.chars().all(ok)).then(|| name.to_owned())
    };
    if !tikz {
        let after = text.split("name:").skip(1);
        return after
            .filter_map(|rest| named(rest.trim_start().strip_prefix('<')?.split('>').next()?))
            .collect();
    }
    let after = ["node", "coordinate"].map(|word| text.split(word).skip(1));
    after
        .into_iter()
        .flatten()
        .filter_map(|rest| {
            let mut c = Cursor(rest.trim_start());
            while !c.0.is_empty() {
                if c.0.starts_with('[') {
                    c.group('[', ']')?;
                } else if c.0.starts_with('(') {
                    // a name, or the place it is `at`
                    if let Some(name) = named(c.group('(', ')')?) {
                        return Some(name);
                    }
                } else if !c.eat("at") {
                    return None;
                }
                c.0 = c.0.trim_start();
            }
            None
        })
        .collect()
}

/// The end of the arrow that starts at `lines[i]`, the line after its last; `None` where the line
/// is no arrow, or not only one.
fn arrow_end(lines: &[&str], i: usize, tikz: bool) -> Option<usize> {
    let starts: &[&str] = if tikz {
        &["\\draw", "\\path"]
    } else {
        &["edge("]
    };
    let first = lines[i].trim_start();
    starts.iter().find(|s| first.starts_with(**s))?;
    let mut text = String::new();
    for (n, line) in lines.iter().enumerate().skip(i) {
        text.push_str(line);
        let code = text.trim_end();
        let ends = if tikz {
            code.ends_with(';')
        } else {
            code.matches('(').count() == code.matches(')').count()
        };
        if ends {
            let one = if tikz {
                code.matches(';').count()
            } else {
                code.matches("edge(").count()
            };
            return (one == 1).then_some(n + 1);
        }
    }
    None
}

/// `text` without its arrows to or from the box `name`.
fn without_arrows(text: &str, name: &str, tikz: bool) -> String {
    let name = regex::escape(name);
    let pattern = if tikz {
        format!(r"\(\s*{name}\s*(?:[.)]|\|-|-\|)|(?:\|-|-\|)\s*{name}\s*[.)]")
    } else {
        format!("<{name}[.>]")
    };
    let Ok(names_it) = Regex::new(&pattern) else {
        return text.to_owned();
    };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < lines.len() {
        let end = arrow_end(&lines, i, tikz).unwrap_or(i + 1);
        let whole = lines[i..end].concat();
        if arrow_end(&lines, i, tikz).is_none() || !names_it.is_match(&whole) {
            out.push_str(&whole);
        }
        i = end;
    }
    out
}

fn box_ids(model: &Value) -> Vec<String> {
    let boxes = model.get("boxes").and_then(Value::as_array);
    let ids = boxes.into_iter().flatten().map(id_of);
    ids.map(str::to_owned).collect()
}

/// After a change: a new box named as one in the lines gets a free name (the pairs returned: the
/// name it had, the name it has), and the lines lose their arrows to a box that has gone.
pub(super) fn settle(
    before: &Drawing,
    after: &mut Drawing,
    raw: &mut Vec<RawBlock>,
) -> Vec<(String, String)> {
    let tikz = after.language() == DiagramLanguage::Tikz;
    let (was, mut now) = (box_ids(before.model()), box_ids(after.model()));
    let kept: Vec<String> = raw
        .iter()
        .filter(|b| !matches!(b.anchor, Anchor::As(_)))
        .flat_map(|b| names(&b.text, tikz))
        .collect();

    let mut renamed = Vec::new();
    let clash = |id: &&String| !was.contains(id) && kept.contains(id);
    let clashing: Vec<String> = now.iter().filter(clash).cloned().collect();
    for old in clashing {
        let new = next_id("n", now.iter().chain(&kept).map(String::as_str));
        now.push(new.clone());
        renamed.push((old, new));
    }
    if !renamed.is_empty() {
        let mut model = after.model().clone();
        for (of, keys) in [("boxes", &["id"][..]), ("links", &["from", "to"])] {
            for item in list(&mut model, of).into_iter().flatten() {
                for key in keys {
                    let new = |id| renamed.iter().find(|(old, _)| old == id);
                    if let Some((_, new)) = item[*key].as_str().and_then(new) {
                        item[*key] = json!(new);
                    }
                }
            }
        }
        after.set_model(model);
    }

    for gone in was
        .iter()
        .filter(|id| !now.contains(id) && !kept.contains(id))
    {
        for block in raw.iter_mut() {
            if matches!(block.anchor, Anchor::In(_)) {
                block.text = without_arrows(&block.text, gone, tikz);
            }
        }
    }
    raw.retain(|block| !block.text.is_empty());
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_wherever_a_node_is_given_one() {
        let text = "\\node[draw, label={[red]north:{a}}] (n2) at (1,2) {Text};\n\
            \\draw (0,0) -- (1,1) node[above] at (3,4) (n-5) {x} coordinate (p);\n\\node {none};\n";
        let mut found = names(text, true);
        found.sort();
        assert_eq!(found, ["n-5", "n2", "p"]);
        assert_eq!(
            names("node((0, 0), [A], name: <n4>, fill: red),", false),
            ["n4"]
        );
    }

    #[test]
    fn only_the_arrows_of_the_box_go() {
        let text = "% to (n2)\n\\draw[red] (n1.east)\n  -- (n2.west);\n\\draw (n1) -- (n20);\n\
            \\draw (n1 |- n2) -- (0,0);\n\\draw (n1) -- (n3); \\draw (n1) -- (n2);\n\\draw (n2) --\n";
        assert_eq!(
            without_arrows(text, "n2", true),
            "% to (n2)\n\\draw (n1) -- (n20);\n\\draw (n1) -- (n3); \\draw (n1) -- (n2);\n\\draw (n2) --\n"
        );
        let text = "  edge(<n1>, <n2>, \"->\"),\n  edge(<n1>, <n21>, \"->\"),\n";
        assert_eq!(
            without_arrows(text, "n2", false),
            "  edge(<n1>, <n21>, \"->\"),\n"
        );
    }
}
