//! The editor's Jyutping logic (2.8's `editor/jyutping.ts` and the Jyutping sheet): the options the sheet stores,
//! the text a wrap inserts and the package's commands for completion.

use serde_json::Value;

use super::fonts::DEFAULT_FONTS;
use super::js_trim;
use super::options::{JyutpingMode, JyutpingOptions, JyutpingSetting, jyutping_defaults};

/// The sheet's preview text, to start with.
pub const JYUTPING_SAMPLE: &str = "我哋去銀行，行路返屋企。校長喺學校長大。";

/// xjyutping's commands (name, arguments) for completion; the package isn't in TeX Live.
pub const XJYUTPING_COMMANDS: [(&str, &str); 6] = [
    ("xjyutping*", "{}"),
    ("xjyutping", "{}{}"),
    ("setjyutping", "{}{}"),
    ("xjyutpingsetup", "{}"),
    ("disablejyutping", ""),
    ("enablejyutping", ""),
];
pub const XJYUTPING_ENVIRONMENTS: [&str; 1] = ["jyutpingscope"];

/// Only the options that differ from the defaults, text trimmed and an empty one dropped.
pub fn clean_options(options: &JyutpingOptions) -> JyutpingOptions {
    let defaults = jyutping_defaults().as_value();
    let Value::Object(map) = options.as_value() else {
        return JyutpingOptions::default();
    };
    let kept: serde_json::Map<String, Value> = map
        .into_iter()
        .filter_map(|(key, value)| {
            let value = match value {
                Value::String(s) => Value::String(js_trim(&s).to_owned()),
                other => other,
            };
            (value != Value::String(String::new()) && defaults.get(&key) != Some(&value))
                .then_some((key, value))
        })
        .collect();
    serde_json::from_value(Value::Object(kept)).unwrap_or_default()
}

/// The default font for the options' script.
pub fn default_cjk_font(options: &JyutpingOptions) -> &'static str {
    if options.script.as_deref() == Some("simplified") {
        DEFAULT_FONTS.sc
    } else {
        DEFAULT_FONTS.tc
    }
}

/// What the sheet stores: `None` when it's off with no options and the default font (`font_choice` `None`), else
/// the mode, the cleaned options and the font (a typed system font trimmed when `other`; empty is the default).
pub fn stored_setting(
    mode: JyutpingMode,
    options: &JyutpingOptions,
    font_choice: Option<&str>,
    other: bool,
) -> Option<JyutpingSetting> {
    let clean = clean_options(options);
    if mode == JyutpingMode::Off && clean.is_empty() && font_choice.is_none() {
        return None;
    }
    let chosen = font_choice
        .map(|f| if other { js_trim(f) } else { f })
        .filter(|f| !f.is_empty());
    Some(JyutpingSetting {
        mode,
        options: clean,
        cjk_font: Some(chosen.unwrap_or(default_cjk_font(options)).to_owned()),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapKind {
    /// a `jyutpingscope` (an empty one at the cursor is "Insert scope at cursor")
    Scope,
    /// `\xjyutping*{…}`
    Star,
}

/// A wrap's change: replace `from..to` (byte offsets) with `insert`, then put the cursor at `cursor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrap {
    pub from: usize,
    pub to: usize,
    pub insert: String,
    pub cursor: usize,
}

/// The selection `from..to` in a jyutpingscope, `\begin` and `\end` on lines of their own (the selection's own line
/// breaks at either end kept outside), or in `\xjyutping*{…}`; the cursor goes inside when it was empty.
pub fn jyutping_wrap(doc: &str, from: usize, to: usize, kind: WrapKind) -> Wrap {
    let text = doc.get(from..to).unwrap_or("");
    if kind == WrapKind::Star {
        let cursor = from + if text.is_empty() { 12 } else { text.len() + 13 };
        return Wrap {
            from,
            to,
            insert: format!("\\xjyutping*{{{text}}}"),
            cursor,
        };
    }
    let body = text.trim_matches('\n');
    let start = from + (text.len() - text.trim_start_matches('\n').len());
    // a selection of line breaks only leaves them as they are
    let end = (to - (text.len() - text.trim_end_matches('\n').len())).max(start);
    let b = doc.as_bytes();
    let before = if start > 0 && b[start - 1] != b'\n' {
        "\n"
    } else {
        ""
    };
    let after = if end < b.len() && b[end] != b'\n' {
        "\n"
    } else {
        ""
    };
    let open = "\\begin{jyutpingscope}\n";
    let insert = format!("{before}{open}{body}\n\\end{{jyutpingscope}}{after}");
    let cursor = start
        + if body.is_empty() {
            before.len() + open.len()
        } else {
            insert.len() - after.len()
        };
    Wrap {
        from: start,
        to: end,
        insert,
        cursor,
    }
}

/// The engine line the sheet shows: xjyutping needs XeLaTeX or LuaLaTeX from a TeX installation.
pub fn jyutping_engine_line(engine: &str) -> &'static str {
    match engine {
        "lualatex" => "Compiles with LuaLaTeX",
        "xelatex" => "Compiles with XeLaTeX",
        _ => {
            "Compiles with XeLaTeX, which needs a TeX installation: the built-in Tectonic is too old for xjyutping"
        }
    }
}
