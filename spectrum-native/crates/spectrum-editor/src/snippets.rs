//! The user's own snippets (Settings › Snippets), as 2.8's `userSnippets.ts` keeps them: a name,
//! a trigger typed then Tab, the kinds of file they work in and a body with VS Code tab stops
//! (`${1:placeholder}`, `${1}`, `${0}` for where the cursor ends). Pure: no GPUI.

use std::ops::Range;

use serde_json::Value;

use crate::Language;

pub const SNIPPET_NAME_MAX: usize = 80;
pub const SNIPPET_BODY_MAX: usize = 10_000;
const SNIPPETS_MAX: usize = 300;
const TRIGGER_MAX: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserSnippet {
    pub id: String,
    pub name: String,
    /// Letters, digits and `_`; empty when it has none (it is then only in the Insert menu).
    pub trigger: String,
    /// The kinds of file it works in: LaTeX, Typst, Markdown.
    pub kinds: Vec<Language>,
    pub body: String,
}

/// A snippet's body laid out at a line's indent: the text, and each tab stop's ranges (offsets
/// into the text) in the order Tab visits them, `${0}` last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expansion {
    pub text: String,
    pub fields: Vec<Vec<Range<usize>>>,
}

const KINDS: [(&str, Language); 3] = [
    ("latex", Language::Latex),
    ("typst", Language::Typst),
    ("markdown", Language::Markdown),
];

fn is_trigger(trigger: &str) -> bool {
    !trigger.is_empty()
        && trigger.len() <= TRIGGER_MAX
        && trigger
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn starter(id: &str, name: &str, trigger: &str, kinds: &[Language], body: &str) -> UserSnippet {
    UserSnippet {
        id: id.into(),
        name: name.into(),
        trigger: trigger.into(),
        kinds: kinds.to_vec(),
        body: body.into(),
    }
}

/// The starters, seeded once: a list the user emptied stays empty.
pub fn default_snippets() -> Vec<UserSnippet> {
    use Language::{Latex, Markdown, Typst};
    vec![
        starter(
            "starter-theorem",
            "Theorem and proof",
            "thm",
            &[Latex],
            "\\begin{theorem}\n    ${1:Statement}\n\\end{theorem}\n\\begin{proof}\n    ${0}\n\\end{proof}",
        ),
        starter(
            "starter-cases",
            "Cases",
            "cases",
            &[Latex, Markdown],
            "\\begin{cases}\n    ${1:a} & \\text{if } ${2:x > 0} \\\\\n    ${3:b} & \\text{otherwise}\n\\end{cases}${0}",
        ),
        starter(
            "starter-subfigures",
            "Two figures side by side",
            "twofig",
            &[Latex],
            "\\begin{figure}[htbp]\n    \\centering\n    \\begin{subfigure}{0.48\\linewidth}\n        \\includegraphics[width=\\linewidth]{${1:figures/left}}\n        \\caption{${2:Left}}\n    \\end{subfigure}\\hfill\n    \\begin{subfigure}{0.48\\linewidth}\n        \\includegraphics[width=\\linewidth]{${3:figures/right}}\n        \\caption{${4:Right}}\n    \\end{subfigure}\n    \\caption{${5:Caption}}\n    \\label{fig:${6:name}}\n\\end{figure}",
        ),
        starter(
            "starter-typst-figure",
            "Figure",
            "fig",
            &[Typst],
            "#figure(\n    image(\"${1:figures/name.png}\", width: ${2:80%}),\n    caption: [${3:Caption}],\n) <fig:${4:name}>",
        ),
        starter(
            "starter-markdown-figure",
            "Figure",
            "fig",
            &[Markdown],
            "![${1:Caption}](${2:figures/name.png}){#fig:${3:name}}",
        ),
    ]
}

/// Snippets as stored in settings, checked as 2.8 checked them: each needs an id of its own, a
/// name, at least one kind Spectrum knows and a body; a trigger that isn't a word is dropped (the
/// snippet stays). Anything but a list is the starters.
pub fn clean_snippets(value: &Value) -> Vec<UserSnippet> {
    let Some(items) = value.as_array() else {
        return default_snippets();
    };
    let mut ids = Vec::new();
    items
        .iter()
        .take(SNIPPETS_MAX)
        .filter_map(|item| {
            let field = |key: &str| item.get(key).and_then(Value::as_str);
            let (id, name, body) = (field("id")?, field("name")?, field("body")?);
            if id.is_empty() || ids.iter().any(|i| i == id) || name.trim().is_empty() {
                return None;
            }
            if body.is_empty() {
                return None;
            }
            let given = item.get("kinds").and_then(Value::as_array);
            let kinds: Vec<Language> = KINDS
                .iter()
                .filter(|(key, _)| given.is_some_and(|k| k.iter().any(|v| v == key)))
                .map(|(_, language)| *language)
                .collect();
            if kinds.is_empty() {
                return None;
            }
            ids.push(id.to_owned());
            let trigger = field("trigger").filter(|t| is_trigger(t)).unwrap_or("");
            Some(UserSnippet {
                id: id.to_owned(),
                name: name.chars().take(SNIPPET_NAME_MAX).collect(),
                trigger: trigger.to_owned(),
                kinds,
                body: body.chars().take(SNIPPET_BODY_MAX).collect(),
            })
        })
        .collect()
}

/// Why a body can't be a snippet: a placeholder that holds a brace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetError(pub String);

/// `${n:placeholder}` or `${n}` at the start of `s`: (length, number, placeholder).
fn field_at(s: &str) -> Option<(usize, u32, &str)> {
    let rest = s.strip_prefix("${")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let number = rest[..digits].parse().ok()?;
    let rest = &rest[digits..];
    if rest.starts_with('}') {
        return Some((3 + digits, number, ""));
    }
    let inner = rest.strip_prefix(':')?;
    let end = inner.find(['{', '}'])?;
    (inner.as_bytes()[end] == b'}').then(|| (3 + digits + 1 + end, number, &inner[..end]))
}

/// Lays a body out at `indent` (put before every line after the first). Only the braced forms
/// are tab stops, so a `$1` in maths stays text; the same number twice is one field, filled with
/// the first one's placeholder in both places. Every other brace is the text's own.
pub fn expand(body: &str, indent: &str) -> Result<Expansion, SnippetError> {
    let mut text = String::with_capacity(body.len());
    // (number, placeholder, ranges)
    let mut fields: Vec<(u32, String, Vec<Range<usize>>)> = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let rest = &body[i..];
        if let Some((len, number, placeholder)) = field_at(rest) {
            if !fields.iter().any(|f| f.0 == number) {
                fields.push((number, placeholder.to_owned(), Vec::new()));
            }
            if let Some(field) = fields.iter_mut().find(|f| f.0 == number) {
                let start = text.len();
                text.push_str(&field.1);
                field.2.push(start..text.len());
            }
            i += len;
            continue;
        }
        if rest.starts_with("${")
            && rest[2..].bytes().take_while(u8::is_ascii_digit).count() > 0
            && rest[2..]
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .starts_with(':')
        {
            let shown: String = rest.chars().take(30).collect();
            return Err(SnippetError(format!(
                "A placeholder can’t hold {{ or }}: {shown}…"
            )));
        }
        let c = rest.chars().next().unwrap_or_default();
        text.push(c);
        if c == '\n' {
            text.push_str(indent);
        }
        i += c.len_utf8();
    }
    // Tab visits 1, 2, … and ends at 0
    fields.sort_by_key(|f| if f.0 == 0 { u32::MAX } else { f.0 });
    Ok(Expansion {
        text,
        fields: fields.into_iter().map(|f| f.2).collect(),
    })
}

/// The snippet for this kind of file whose trigger ends `before` (the line up to the cursor) as
/// a word of its own: not `\thm`, not `xthm`.
pub fn trigger_before<'a>(
    before: &str,
    language: Language,
    snippets: &'a [UserSnippet],
) -> Option<&'a UserSnippet> {
    let len = before
        .bytes()
        .rev()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    let word = &before[before.len() - len..];
    if !is_trigger(word) || before[..before.len() - len].ends_with('\\') {
        return None;
    }
    snippets
        .iter()
        .find(|s| s.trigger == word && s.kinds.contains(&language) && expand(&s.body, "").is_ok())
}

#[cfg(test)]
// a list of one range is what these compare against
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn loading_checks_each_snippet() {
        assert_eq!(clean_snippets(&Value::Null), default_snippets());
        assert_eq!(clean_snippets(&json!("x")), default_snippets());
        assert_eq!(clean_snippets(&json!([])), Vec::new());
        let one =
            json!({ "id": "a", "name": "A", "trigger": "aa", "kinds": ["latex"], "body": "x" });
        let mut again = one.clone();
        again["name"] = json!("again");
        let loaded = clean_snippets(&json!([one, again]));
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "A");
        let mut kinds = one.clone();
        kinds["kinds"] = json!(["latex", "word", "typst"]);
        assert_eq!(
            clean_snippets(&json!([kinds]))[0].kinds,
            [Language::Latex, Language::Typst]
        );
        kinds["kinds"] = json!(["word"]);
        assert_eq!(clean_snippets(&json!([kinds])), Vec::new());
        let mut trigger = one.clone();
        trigger["trigger"] = json!("two words");
        assert_eq!(clean_snippets(&json!([trigger]))[0].trigger, "");
        let mut long = one;
        long["body"] = json!("x".repeat(20_000));
        assert_eq!(clean_snippets(&json!([long]))[0].body.len(), 10_000);
        assert_eq!(clean_snippets(&json!([null, 3, { "id": "b" }])), Vec::new());
        for s in default_snippets() {
            assert!(expand(&s.body, "").is_ok(), "{} parses", s.name);
        }
    }

    #[test]
    fn bodies_become_text_and_tab_stops() {
        let e = expand("\\frac{${1:a}}{${2}}${0}", "").unwrap();
        assert_eq!(e.text, "\\frac{a}{}");
        assert_eq!(e.fields, [vec![6..7], vec![9..9], vec![10..10]]);
        assert_eq!(expand("$x$ costs $1", "").unwrap().text, "$x$ costs $1");
        assert_eq!(expand("${}^{14}C", "").unwrap().text, "${}^{14}C");
        let e = expand("${1:n} and ${1}", "").unwrap();
        assert_eq!(e.text, "n and n");
        assert_eq!(e.fields, [vec![0..1, 6..7]]);
        assert!(expand("${1:\\textbf{x}}", "").is_err());
        let e = expand(
            "\\begin{theorem}\n    ${1:Statement}\n\\end{theorem}${0}",
            "  ",
        )
        .unwrap();
        assert_eq!(
            e.text,
            "\\begin{theorem}\n      Statement\n  \\end{theorem}"
        );
        assert_eq!(&e.text[e.fields[0][0].clone()], "Statement");
        assert_eq!(e.fields[1], [e.text.len()..e.text.len()]);
    }

    #[test]
    fn triggers_are_words_of_their_own() {
        let list = clean_snippets(&json!([
            { "id": "1", "name": "Theorem", "trigger": "thm", "kinds": ["latex"], "body": "x" },
            { "id": "2", "name": "Fig", "trigger": "fig", "kinds": ["typst"], "body": "#figure(${1})" },
        ]));
        let id = |before, language| trigger_before(before, language, &list).map(|s| s.id.as_str());
        assert_eq!(id("Here thm", Language::Latex), Some("1"));
        assert_eq!(id("thm", Language::Latex), Some("1"));
        assert_eq!(id("\\thm", Language::Latex), None);
        assert_eq!(id("xthm", Language::Latex), None);
        assert_eq!(id("fig", Language::Latex), None);
        assert_eq!(id("fig", Language::Typst), Some("2"));
    }
}
