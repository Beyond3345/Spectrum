//! mhchem's `\ce{…}` as Typst text (2.8's `chemistryTypst`).

use super::re::{exec, g, opt, re, span, test};
use crate::floats::typst_markup;
use crate::js::trim;

/// mhchem's arrows and signs, each a part of its own between spaces.
fn sign(part: &str) -> Option<&'static str> {
    Some(match part {
        "->" => "→",
        "<-" => "←",
        "<->" => "↔",
        "<=>" | "<=>>" | "<<=>" => "⇌",
        "+" => "+",
        "=" => "=",
        "^" => "↑",
        "v" => "↓",
        _ => return None,
    })
}

fn charge(text: &str) -> String {
    text.replace('-', "−")
}

/// One formula: digits after a letter or a bracket below the line, a charge above it.
fn term(part: &str) -> String {
    let mut out = String::new();
    // a number before the formula counts its molecules: 2H2O
    let mut i =
        exec(re!(r"^(?:\d+(?:/\d+)?|\d*\.\d+)(?=[A-Z(\[])"), part).map_or(0, |m| span(&m).1);
    let mut plain = part[..i].to_owned();
    while i < part.len() {
        let rest = &part[i..];
        let after = test(re!(r"[A-Za-z)\]]$"), &part[..i]);
        let (typst, length) = if let Some(m) = exec(re!(r"^\^(?:\{([^{}]*)\}|(\d*[+-]|\d+))"), rest)
        {
            let raised = opt(&m, 1).unwrap_or_else(|| g(&m, 2));
            (Some(format!("#super[{}]", charge(raised))), span(&m).1)
        } else if let Some(m) = exec(re!(r"^_(?:\{([^{}]*)\}|(\d+))"), rest) {
            let lowered = opt(&m, 1).unwrap_or_else(|| g(&m, 2));
            (Some(format!("#sub[{lowered}]")), span(&m).1)
        } else if let Some(m) = exec(re!(r"^\d+"), rest).filter(|_| after) {
            (Some(format!("#sub[{}]", g(&m, 0))), span(&m).1)
        } else if let Some(m) = exec(re!(r"^[+-]+$"), rest).filter(|_| i > 0) {
            (Some(format!("#super[{}]", charge(g(&m, 0)))), span(&m).1)
        } else {
            let c = rest.chars().next().unwrap_or(' ');
            plain.push(if c == '*' { '·' } else { c });
            (None, c.len_utf8())
        };
        if let Some(typst) = typst {
            out.push_str(&typst_markup(&plain));
            out.push_str(&typst);
            plain.clear();
        }
        i += length;
    }
    out.push_str(&typst_markup(&plain));
    out
}

/// mhchem's `\ce{...}` as Typst text: NO3- as `NO#sub[3]#super[−]`, -> as →; None for one with
/// commands or maths in it.
pub(crate) fn chemistry_typst(formula: &str) -> Option<String> {
    if formula.contains(['\\', '$']) || trim(formula).is_empty() {
        return None;
    }
    let parts: Vec<String> = re!(r"\s+")
        .split(trim(formula))
        .map_while(Result::ok)
        .map(|part| sign(part).map_or_else(|| term(part), str::to_owned))
        .collect();
    Some(parts.join(" "))
}
