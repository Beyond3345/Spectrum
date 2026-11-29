//! The commands pandoc doesn't know (2.8's `unknownCommands` and what `latexToTypst` did with
//! them): one that holds prose keeps its words, the others are dropped and noted.

use serde_json::Value;

use crate::service::Note;
use crate::service::common::line_of;
use crate::service::unknown::{arguments_at, command_text, text_args};
use crate::to_typst::re::{exec, g, js, opt, re, replace, replace_first, rewrite, span};
use crate::to_typst::{Ctx, State, mark_latex_input};

/// What pandoc keeps as raw TeX when asked to, but reads itself otherwise.
const PANDOC_READS: [&str; 19] = [
    "ref",
    "cref",
    "Cref",
    "eqref",
    "autoref",
    "pageref",
    "vref",
    "Vref",
    "nameref",
    "labelcref",
    "crefrange",
    "Crefrange",
    "cpageref",
    "label",
    "mbox",
    "hbox",
    "bgroup",
    "egroup",
    "begin{spxpiece}",
];

/// The commands pandoc's raw TeX reading shows it doesn't know, from its JSON: each name (or
/// `begin{name}`) with its raw texts, in the order found.
pub(super) fn unknown_commands(doc: &Value) -> Vec<(String, Vec<String>)> {
    fn visit(value: &Value, found: &mut Vec<(String, Vec<String>)>) {
        let object = match value {
            Value::Array(list) => return list.iter().for_each(|item| visit(item, found)),
            Value::Object(object) => object,
            _ => return,
        };
        let kind = object.get("t").and_then(Value::as_str);
        if kind == Some("Cite") {
            return;
        }
        if matches!(kind, Some("RawInline" | "RawBlock")) && value["c"][0].as_str() == Some("latex")
        {
            let raw = value["c"][1].as_str().unwrap_or("");
            let key =
                exec(re!(r"^\\(?:begin\{([^}]+)\}|([A-Za-z@]+))"), raw).map(|name| {
                    match opt(&name, 1) {
                        Some(env) => format!(
                            "begin{{{}}}",
                            replace_first(re!(r"\d+$"), env, |_| String::new())
                        ),
                        None => g(&name, 2).to_owned(),
                    }
                });
            if let Some(key) = key.filter(|k| !k.is_empty() && !PANDOC_READS.contains(&k.as_str()))
            {
                match found.iter_mut().find(|(name, _)| *name == key) {
                    Some(slot) => slot.1.push(raw.to_owned()),
                    None => found.push((key, vec![raw.to_owned()])),
                }
            }
            return;
        }
        object.values().for_each(|item| visit(item, found));
    }
    let mut found = Vec::new();
    visit(&doc["blocks"], &mut found);
    found
}

/// pandoc's input with what it doesn't know made readable: each unknown environment and command
/// marked as a region, an environment's arguments that aren't text gone, and a command with text
/// swapped for that text, as a group of its own. Each is noted.
pub(super) fn keep_unknown(
    input: &str,
    detected: &[(String, Vec<String>)],
    src: &str,
    st: &mut State,
    ctx: &mut Ctx,
) -> String {
    let mut input = mark_latex_input(input, detected, st, ctx);
    for (name, texts) in detected {
        if let Some(env) = name
            .strip_prefix("begin{")
            .and_then(|n| n.strip_suffix('}'))
        {
            // its arguments that aren't text go, which pandoc would print:
            // \begin{adjustwidth}{1cm}{1cm}
            let begin = js(&format!(r"\\begin\s*\{{{}\d*\}}", fancy_regex::escape(env)));
            input = rewrite(&input, &begin, |m, t| {
                let args = arguments_at(t, span(m).1);
                let last = args.last()?;
                let mut kept = g(m, 0).to_owned();
                for arg in text_args(&args) {
                    kept.push('{');
                    kept.push_str(&arg.arg);
                    kept.push('}');
                }
                Some((kept, last.end))
            });
            ctx.notes.push(Note::new(
                src,
                None,
                format!(
                    "The environment {env} is not one Spectrum knows; its text was kept as plain paragraphs."
                ),
            ));
            continue;
        }
        // one with text keeps it, as a group of its own: \raisebox{1pt}{Up} is {Up},
        // \cvitem{Languages}{English} {Languages English}
        let mut prose = false;
        let mut seen: Vec<&String> = Vec::new();
        for raw in texts {
            if seen.contains(&raw) {
                continue;
            }
            seen.push(raw);
            let Some(text) = command_text(raw).filter(|_| input.contains(raw.as_str())) else {
                continue;
            };
            // a space from the word before, which a margin note's text would run into
            let uses = js(&format!(r"([\p{{L}}\p{{N}}]?){}", fancy_regex::escape(raw)));
            input = replace(&uses, &input, |m| {
                let before = g(m, 1);
                let space = if before.is_empty() { "" } else { " " };
                format!("{before}{space}{{{text}}}")
            });
            prose = true;
        }
        if !ctx.unknown_text.contains(name) {
            ctx.unknown_text.push(name.clone());
        }
        ctx.notes.push(Note::new(
            src,
            line_of(&st.source, &format!("\\{name}")),
            format!(
                "\\{name} is not a command Spectrum knows{}",
                if prose {
                    ", so only its text was kept."
                } else {
                    ", so it was left out."
                }
            ),
        ));
    }
    input
}
