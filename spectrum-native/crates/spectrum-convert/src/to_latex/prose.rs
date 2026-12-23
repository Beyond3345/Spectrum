//! A Typst file's prose for the word check.

use super::constructs::titled;
use super::facts::{Facts, Package, imported_names, is_statement, package_of};
use crate::typst_read::{Node, SyntaxKind, call_of, find_all, parse_typst, string_of};

/// The spans to leave out under node: rules and definitions, comments, raw text, the title
/// block, pseudocode and a package's drawings.
fn cuts(node: &Node, facts: &Facts, cut: &mut Vec<(usize, usize)>) {
    let kids = &node.children;
    let mut k = 0;
    while k < kids.len() {
        let n = &kids[k];
        let hashed = kids.get(k + 1).filter(|_| n.is(SyntaxKind::Hash));
        let drop = hashed.is_some_and(|h| is_statement(h.kind))
            || matches!(
                n.kind,
                SyntaxKind::LineComment | SyntaxKind::BlockComment | SyntaxKind::Raw
            )
            || call_of(Some(hashed.unwrap_or(n))).is_some_and(|call| {
                let name = call.name.as_deref();
                (name == Some("align") && titled(std::slice::from_ref(call.node)))
                    || (name == Some("figure")
                        && string_of(call.named("kind")).as_deref() == Some("algorithm"))
                    || package_of(name, facts).is_some()
            });
        if drop {
            cut.push((n.start, hashed.unwrap_or(n).end));
            k += 1 + usize::from(hashed.is_some());
        } else {
            cuts(n, facts, cut);
            k += 1;
        }
    }
}

/// The pseudocode of a Typst file's figures, which [`typst_prose`] leaves out: each figure's.
pub(crate) fn typst_algorithms(text: &str) -> Vec<String> {
    let root = parse_typst(text);
    find_all(&root, &mut |n, _| n.is(SyntaxKind::FuncCall))
        .into_iter()
        .filter_map(|n| call_of(Some(n)))
        .filter(|c| {
            c.name.as_deref() == Some("figure")
                && string_of(c.named("kind")).as_deref() == Some("algorithm")
        })
        .filter_map(|c| Some(typst_prose(&format!("#[#{}]", c.positional(0)?.text()))))
        .collect()
}

/// A Typst file's prose for the word check: without its rules and definitions, comments, raw
/// text, title block, pseudocode and the drawings a package makes, whose words the LaTeX keeps in
/// its preamble, in algorithmic or in a picture, which the check leaves out there too.
pub(crate) fn typst_prose(text: &str) -> String {
    let root = parse_typst(text);
    let packages = find_all(&root, &mut |n, _| n.is(SyntaxKind::ModuleImport))
        .into_iter()
        .filter_map(|n| {
            let from = string_of(n.children.iter().find(|c| c.is(SyntaxKind::Str)))?;
            let names = if from.starts_with('@') {
                imported_names(n, &from)
            } else {
                Vec::new()
            };
            Some(Package {
                from,
                text: String::new(),
                names,
            })
        })
        .collect();
    let facts = Facts {
        packages,
        ..Facts::default()
    };
    let mut cut = Vec::new();
    cuts(&root, &facts, &mut cut);
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end) in cut {
        out.push_str(&text[last..start]);
        out.extend(
            text[start..end]
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' }),
        );
        last = end;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_comments_code_the_title_block_and_drawings_are_left_out() {
        let text = "#import \"@preview/cetz:0.3.1\": canvas\n#set text(size: 11pt)\n#align(center)[#title() \\ Ann]\nKept words // not these\n#canvas({ draw() }) and `raw` stay #strong[bold].\n#figure(kind: \"algorithm\", [+ step])";
        let prose = typst_prose(text);
        assert_eq!(prose.matches('\n').count(), text.matches('\n').count());
        let words: Vec<&str> = prose.split_whitespace().collect();
        assert_eq!(words, ["Kept", "words", "and", "stay", "#strong[bold]."]);
    }
}
