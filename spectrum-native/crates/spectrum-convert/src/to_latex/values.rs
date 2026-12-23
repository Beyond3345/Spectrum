//! What a table's or a grid's arguments come to where they aren't written out: columns repeated
//! with `(1fr,) * 3` or counted by a name, and cells spread from an array of the document's own.
//! Only what can be read without running Typst; anything else is None, and Typst draws it.

use super::Ctx;
use super::embedded::VALUE_DEPTH;
use super::facts::{Facts, listed};
use crate::typst_read::{Call, Node, SyntaxKind, call_of, find_all, parse_typst, significant};

/// The value a name of the document's own stands for, brackets around it gone.
fn value_of<'a>(node: &'a Node, facts: &'a Facts) -> Option<&'a Node> {
    let mut node = node;
    for _ in 0..VALUE_DEPTH {
        node = match node.kind {
            SyntaxKind::Ident => {
                let def = facts.functions.get(node.text())?;
                def.params.is_none().then_some(&def.body)?
            }
            SyntaxKind::Parenthesized => significant(node).get(1).copied()?,
            _ => return Some(node),
        };
    }
    None
}

fn int_of(node: &Node, facts: &Facts) -> Option<usize> {
    let value = value_of(node, facts)?;
    value
        .is(SyntaxKind::Int)
        .then(|| value.text().parse().ok())
        .flatten()
}

/// An array's items, through names, `+`, `* 3` and `.flatten()`.
fn items(node: &Node, facts: &Facts, depth: usize) -> Option<Vec<Node>> {
    if depth > VALUE_DEPTH {
        return None;
    }
    let node = value_of(node, facts)?;
    let parts = significant(node);
    match node.kind {
        SyntaxKind::Array => {
            let mut out = Vec::new();
            for item in listed(node) {
                match spread_of(item) {
                    Some(inner) => out.extend(items(inner, facts, depth + 1)?),
                    None => out.push(item.clone()),
                }
            }
            Some(out)
        }
        SyntaxKind::Binary => {
            let [left, operator, right] = parts[..] else {
                return None;
            };
            match operator.kind {
                SyntaxKind::Plus => {
                    let mut out = items(left, facts, depth + 1)?;
                    out.extend(items(right, facts, depth + 1)?);
                    Some(out)
                }
                SyntaxKind::Star => {
                    let (array, times) = match int_of(right, facts) {
                        Some(times) => (left, times),
                        None => (right, int_of(left, facts)?),
                    };
                    let one = items(array, facts, depth + 1)?;
                    // no table is wider or longer than this; a typo's isn't worth the memory
                    (one.len().saturating_mul(times) <= 10_000)
                        .then(|| (0..times).flat_map(|_| one.iter().cloned()).collect())
                }
                _ => None,
            }
        }
        SyntaxKind::FuncCall => {
            let callee = parts.first().filter(|c| c.is(SyntaxKind::FieldAccess))?;
            let of = significant(callee);
            if of.last()?.text() != "flatten" || !parts.get(1).is_some_and(|a| listed(a).is_empty())
            {
                return None;
            }
            let mut out = Vec::new();
            for item in items(of.first()?, facts, depth + 1)? {
                if value_of(&item, facts).is_some_and(|v| v.is(SyntaxKind::Array)) {
                    out.extend(flat(&item, facts, depth + 1)?);
                } else {
                    out.push(item);
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// An array's items with those of every array in it.
fn flat(node: &Node, facts: &Facts, depth: usize) -> Option<Vec<Node>> {
    let mut out = Vec::new();
    for item in items(node, facts, depth)? {
        if value_of(&item, facts).is_some_and(|v| v.is(SyntaxKind::Array)) {
            out.extend(flat(&item, facts, depth + 1)?);
        } else {
            out.push(item);
        }
    }
    Some(out)
}

fn spread_of(node: &Node) -> Option<&Node> {
    node.is(SyntaxKind::Spread)
        .then(|| significant(node).last().copied())
        .flatten()
}

/// Each column's width: `columns: 3`, `(1fr, auto)`, `(1fr,) * 3`, a name for one, or one width
/// for a single column. Empty when none is given; None when only Typst can tell, or when there are more than
/// [`crate::MAX_COLUMNS`], which `ctx` then says.
pub(crate) fn columns(node: Option<&Node>, ctx: &mut Ctx) -> Option<Vec<String>> {
    let facts = &ctx.facts;
    let wide = |n: usize| n > crate::MAX_COLUMNS;
    let Some(node) = node else {
        return Some(Vec::new());
    };
    if let Some(count) = int_of(node, facts) {
        if wide(count) {
            ctx.too_big = true;
            return None;
        }
        return Some(vec!["auto".to_owned(); count]);
    }
    if let Some(widths) = items(node, facts, 0) {
        if wide(widths.len()) {
            ctx.too_big = true;
            return None;
        }
        return Some(widths.iter().map(|w| w.text().to_owned()).collect());
    }
    // `(1fr,) * 900000000`
    if !find_all(node, &mut |n, _| int_of(n, facts).is_some_and(wide)).is_empty() {
        ctx.too_big = true;
        return None;
    }
    let one = value_of(node, facts)?;
    matches!(one.kind, SyntaxKind::Auto | SyntaxKind::Numeric).then(|| vec![one.text().to_owned()])
}

/// A table's or a grid's call with the arrays spread into it, and into its header and footer,
/// written out; None when one of them can't be read.
pub(crate) fn written_out(call: &Call<'_>, facts: &Facts) -> Option<Node> {
    if !spreads(call.node) {
        return Some(call.node.clone());
    }
    let text = format!("#{}", write(call.node, facts)?);
    parse_typst(&text).children.into_iter().nth(1)
}

/// Whether the call, or one that is an argument of it, is given a spread.
fn spreads(call: &Node) -> bool {
    call.children.get(1).is_some_and(|args| {
        args.children
            .iter()
            .any(|a| a.is(SyntaxKind::Spread) || (a.is(SyntaxKind::FuncCall) && spreads(a)))
    })
}

fn write(node: &Node, facts: &Facts) -> Option<String> {
    let call = call_of(Some(node))?;
    let mut args = Vec::new();
    for arg in listed(node.children.get(1)?) {
        if let Some(inner) = spread_of(arg) {
            args.extend(items(inner, facts, 0)?.iter().map(|n| n.text().to_owned()));
        } else if arg.is(SyntaxKind::FuncCall) && spreads(arg) {
            args.push(write(arg, facts)?);
        } else if !call.bodies.iter().any(|b| b.start == arg.start) {
            args.push(arg.text().to_owned());
        }
    }
    let bodies: String = call.bodies.iter().map(|b| b.text()).collect();
    let name = node.children.first()?.text();
    Some(format!("{name}({}){bodies}", args.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_latex::prepare_typst;

    fn ctx() -> Ctx {
        let mut ctx = Ctx::default();
        prepare_typst(
            "#let n = 3\n#let w = (1fr, auto)\n#let rows = (([a], [b]), ([c], [d]))\n#let head = ([H],)\n#let me = (..me,)\n#let many = rows.map(r => r.at(0))\n",
            &mut ctx,
            "main.typ",
        );
        ctx
    }

    fn arg(text: &str) -> Node {
        parse_typst(&format!("#f({text})")).children[1].children[1].children[1].clone()
    }

    // convert-b-06
    #[test]
    fn columns_are_counted_through_names_and_repeats() {
        let mut ctx = ctx();
        let mut read = |text: &str| columns(Some(&arg(text)), &mut ctx).map(|w| w.join(" "));
        assert_eq!(read("n").as_deref(), Some("auto auto auto"));
        assert_eq!(read("(1fr,) * 3").as_deref(), Some("1fr 1fr 1fr"));
        assert_eq!(read("n * (1fr,)").as_deref(), Some("1fr 1fr 1fr"));
        assert_eq!(
            read("(auto,) + w * 2").as_deref(),
            Some("auto 1fr auto 1fr auto")
        );
        assert_eq!(read("50%").as_deref(), Some("50%"));
        assert_eq!(read("rows.first().len()"), None);
        assert_eq!(read("me"), None);
        assert!(!ctx.too_big);
        assert_eq!(columns(None, &mut ctx), Some(Vec::new()));
    }

    // B-282
    #[test]
    fn a_table_of_too_many_columns_is_said_to_be_one() {
        for text in [
            "1001",
            "900000000",
            "(1fr,) * 1001",
            "(1fr, auto) * 900000000",
        ] {
            let mut ctx = ctx();
            assert_eq!(columns(Some(&arg(text)), &mut ctx), None);
            assert!(ctx.too_big, "{text}");
        }
        let mut ctx = ctx();
        assert_eq!(columns(Some(&arg("1000")), &mut ctx).unwrap().len(), 1000);
        assert!(!ctx.too_big);
    }

    // convert-b-07
    #[test]
    fn spread_arrays_are_written_out() {
        let facts = ctx().facts;
        let read = |text: &str| {
            let root = parse_typst(text);
            written_out(&call_of(root.children.get(1)).unwrap(), &facts)
                .map(|n| n.text().to_owned())
        };
        assert_eq!(
            read("#table(columns: 2, table.header(..head), ..rows.flatten(), [e])[f]").as_deref(),
            Some("table(columns: 2, table.header([H]), [a], [b], [c], [d], [e])[f]")
        );
        assert_eq!(read("#table([a])").as_deref(), Some("table([a])"));
        assert_eq!(read("#table(..many)"), None);
        assert_eq!(read("#table(..csv(\"a.csv\").flatten())"), None);
    }
}
