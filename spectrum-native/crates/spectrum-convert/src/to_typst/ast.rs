//! pandoc's JSON (2.8's `astToTypst`): one file's document with references, citations, maths,
//! headings, inline code and the held pieces written for Typst. Each piece is a Div that comes
//! out between SPXPIECESTART and SPXPIECEEND lines.

use serde_json::{Map, Value, json};
use typst_syntax::is_id_continue;

use super::context::Ctx;
use super::maths::maths;
use super::re::{exec, g, re, test};
use super::state::State;
use crate::js::{json_string, trim};

pub(crate) fn raw(text: &str) -> Value {
    json!({ "t": "RawInline", "c": ["typst", text] })
}

fn raw_block(text: &str) -> Value {
    json!({ "t": "RawBlock", "c": ["typst", text] })
}

/// A node's type, when the value is a node.
fn kind(value: &Value) -> Option<&str> {
    value.as_object()?.get("t")?.as_str()
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// An item of one paragraph, which LaTeX's lists all are, as a tight list item.
fn tight(blocks: &Value) -> Value {
    match items(blocks) {
        [only] if kind(only) == Some("Para") => json!([{ "t": "Plain", "c": only["c"] }]),
        _ => blocks.clone(),
    }
}

/// Whether a node's text would carry on the name of a label straight before it.
fn carries_on(node: &Value) -> bool {
    let text = match kind(node) {
        Some("Str") => node["c"].as_str(),
        Some("RawInline") => node["c"][1].as_str(),
        _ => None,
    };
    text.and_then(|t| t.trim_start_matches(['.', ':']).chars().next())
        .is_some_and(is_id_continue)
}

struct Walker<'a> {
    st: &'a State,
    ctx: &'a mut Ctx,
}

impl Walker<'_> {
    fn walk(&mut self, value: &Value) -> Value {
        let list = match value {
            Value::Array(list) => list,
            Value::Object(object) => {
                let walked: Map<String, Value> = object
                    .iter()
                    .map(|(k, v)| (k.clone(), self.walk(v)))
                    .collect();
                return Value::Object(walked);
            }
            other => return other.clone(),
        };
        let mut out: Vec<Value> = Vec::with_capacity(list.len());
        for item in list {
            if kind(item).is_some() {
                out.extend(self.transform(item));
            } else {
                out.push(self.walk(item));
            }
        }
        // @label straight before a letter or digit of any script would take it into its name
        for i in 0..out.len().saturating_sub(1) {
            let label = out[i]["c"][1].as_str().unwrap_or("");
            if kind(&out[i]) == Some("RawInline")
                && carries_on(&out[i + 1])
                && let Some(last) = exec(re!(r"(?:^| )@([^\s\[]+)$"), label)
            {
                let before = &label[..label.len() - g(&last, 1).len() - 1];
                out[i] = raw(&format!("{before}#ref(<{}>)", g(&last, 1)));
            }
        }
        Value::Array(out)
    }

    fn walked(&mut self, value: &Value) -> Vec<Value> {
        match self.walk(value) {
            Value::Array(list) => list,
            other => vec![other],
        }
    }

    fn transform(&mut self, node: &Value) -> Vec<Value> {
        let c = &node["c"];
        let handled = match kind(node).unwrap_or("") {
            "Math" => Some(maths(
                kind(&c[0]) == Some("DisplayMath"),
                c[1].as_str().unwrap_or(""),
                self.st,
                self.ctx,
            )),
            "Link" => self.reference(node),
            "Cite" => Some(self.citation(node)),
            "Code" => {
                let text = c[1].as_str().unwrap_or("");
                Some(vec![raw(&if text.contains('`') {
                    format!("#raw({})", json_string(text))
                } else {
                    format!("`{text}`")
                })])
            }
            "Header" => Some(self.header(c)),
            "Div" => Some(self.div(c)),
            "Image" => {
                let src = c[2][0].as_str().unwrap_or("");
                Some(vec![match self.ctx.image(self.st, src) {
                    Some(found) => json!({
                        "t": "Image",
                        "c": [c[0], self.walk(&c[1]), [format!("/{found}"), c[2][1]]]
                    }),
                    None => json!({ "t": "Str", "c": format!("[{src}]") }),
                }])
            }
            "BulletList" => {
                let list: Vec<Value> = items(c).iter().map(|i| self.walk(&tight(i))).collect();
                Some(vec![json!({ "t": "BulletList", "c": list })])
            }
            "OrderedList" => {
                let list: Vec<Value> = items(&c[1]).iter().map(|i| self.walk(&tight(i))).collect();
                Some(vec![json!({ "t": "OrderedList", "c": [c[0], list] })])
            }
            "DefinitionList" => {
                let list: Vec<Value> = items(c)
                    .iter()
                    .map(|item| {
                        let term = self.walk(&item[0]);
                        let definitions: Vec<Value> = items(&item[1])
                            .iter()
                            .map(|d| self.walk(&tight(d)))
                            .collect();
                        json!([term, definitions])
                    })
                    .collect();
                Some(vec![json!({ "t": "DefinitionList", "c": list })])
            }
            "RawInline" | "RawBlock" => Some(Vec::new()),
            _ => None,
        };
        handled.unwrap_or_else(|| {
            let mut copy = node.clone();
            if let Some(content) = node.get("c") {
                copy["c"] = self.walk(content);
            }
            vec![copy]
        })
    }

    fn header(&mut self, c: &Value) -> Vec<Value> {
        let level = usize::try_from(c[0].as_u64().unwrap_or(1)).unwrap_or(1);
        let id = c[1][0].as_str().unwrap_or("");
        let mut inlines = Vec::new();
        if strings(&c[1][1]).contains(&"unnumbered") {
            let depth = if level > 1 {
                format!("level: {level}, ")
            } else {
                String::new()
            };
            inlines.push(raw(&format!(
                "#heading({depth}numbering: none, outlined: false)["
            )));
            inlines.extend(self.walked(&c[2]));
            inlines.push(raw("]"));
        } else {
            inlines.push(raw(&format!("{} ", "=".repeat(level))));
            inlines.extend(self.walked(&c[2]));
            if !id.is_empty() && self.ctx.has_label(id) {
                inlines.push(raw(&format!(" <{}>", self.ctx.labels.typst(id))));
            }
        }
        vec![json!({ "t": "Para", "c": inlines })]
    }

    fn div(&mut self, c: &Value) -> Vec<Value> {
        let classes = strings(&c[0][1]);
        let held = classes
            .iter()
            .find_map(|class| exec(re!(r"^spxpiece(\d+)$"), class).map(|m| g(&m, 1).to_owned()));
        let content = self.walked(&c[1]);
        let around = |open: String, close: String| {
            let mut out = vec![raw_block(&open)];
            out.extend(content.clone());
            out.push(raw_block(&close));
            out
        };
        if let Some(n) = held {
            return around(format!("SPXPIECESTART{n}"), format!("SPXPIECEEND{n}"));
        }
        if classes.contains(&"center") {
            return around("#align(center)[".to_owned(), "]".to_owned());
        }
        // an environment pandoc doesn't know keeps its text
        content
    }

    /// A reference link from `\cref`, `\ref`, `\eqref` or `\autoref`: @label, @a and @b, or ?? for
    /// a label the document doesn't have.
    fn reference(&mut self, node: &Value) -> Option<Vec<Value>> {
        let c = &node["c"];
        let attribute = |name: &str| {
            items(&c[0][2])
                .iter()
                .find(|pair| pair[0].as_str() == Some(name))
                .and_then(|pair| pair[1].as_str())
        };
        attribute("reference-type").filter(|kind| !kind.is_empty())?;
        let url = c[2][0].as_str().unwrap_or("");
        let targets =
            attribute("reference").unwrap_or_else(|| url.strip_prefix('#').unwrap_or(url));
        let each: Vec<String> = targets
            .split(',')
            .map(trim)
            .filter(|t| !t.is_empty())
            .map(|t| {
                if self.ctx.has_label(t) {
                    let name = self.ctx.labels.typst(t);
                    // Typst leaves a full stop or colon out of the label at its end
                    if name.ends_with(['.', ':']) {
                        format!("#ref(<{name}>)")
                    } else {
                        format!("@{name}")
                    }
                } else {
                    "??".to_owned()
                }
            })
            .collect();
        Some(vec![raw(&match each.as_slice() {
            [] => "??".to_owned(),
            [only] => only.clone(),
            [first @ .., last] => format!("{} and {last}", first.join(", ")),
        })])
    }

    /// A citation as the house writes it: @key, @key[p.~12], `#cite(<key>, form: "prose")`; a key
    /// not in the .bib as text.
    fn citation(&mut self, node: &Value) -> Vec<Value> {
        let c = &node["c"];
        let command = items(&c[1])
            .iter()
            .find(|x| kind(x) == Some("RawInline"))
            .and_then(|x| x["c"][1].as_str())
            .and_then(|tex| exec(re!(r"^\\([A-Za-z]+\*?)"), tex))
            .map_or("parencite", |m| g(&m, 1));
        let form = if test(
            re!(r"^(?:[tT]extcite|[cC]itet\*?|[cC]itealt\*?|[sS]martcite)$"),
            command,
        ) {
            "prose"
        } else if test(re!(r"^[cC]iteauthor\*?$"), command) {
            "author"
        } else if test(
            re!(r"^(?:citeyear|citeyearpar|citedate|citeurldate)\*?$"),
            command,
        ) {
            "year"
        } else {
            "normal"
        };
        let mut out = Vec::new();
        for (i, cite) in items(&c[0]).iter().enumerate() {
            let key = cite["citationId"].as_str().unwrap_or("");
            if i > 0 {
                out.push(json!({ "t": "Space" }));
            }
            let prefix = items(&cite["citationPrefix"]);
            if !prefix.is_empty() {
                out.extend(prefix.iter().cloned());
                out.push(json!({ "t": "Space" }));
            }
            if !self.ctx.bib_keys.contains(key) {
                self.ctx.note(
                    self.st,
                    key,
                    format!(
                        "The citation of {key} was left as text: no .bib file the document loads has that key."
                    ),
                );
                out.push(json!({ "t": "Str", "c": format!("[{key}]") }));
                continue;
            }
            self.ctx.cites_out.push(key.to_owned());
            let plain = test(re!(r"^[A-Za-z0-9_:.-]+$"), key);
            let target = if plain {
                format!("<{key}>")
            } else {
                format!("label({})", json_string(key))
            };
            let suffix: Vec<Value> = items(&cite["citationSuffix"])
                .iter()
                .enumerate()
                .filter(|(k, x)| !(*k == 0 && kind(x) == Some("Space")))
                .map(|(_, x)| x.clone())
                .collect();
            let (open, close) = match (form, suffix.is_empty()) {
                ("normal", _) if plain => (format!("@{key}"), None),
                ("normal", _) => (format!("#cite({target})"), None),
                (_, true) => (format!("#cite({target}, form: \"{form}\")"), None),
                (_, false) => (
                    format!("#cite({target}, form: \"{form}\", supplement: ["),
                    Some("])"),
                ),
            };
            out.push(raw(&open));
            if !suffix.is_empty() {
                if form == "normal" {
                    out.push(raw("["));
                }
                out.extend(suffix);
                out.push(raw(close.unwrap_or("]")));
            }
        }
        out
    }
}

/// pandoc's JSON for one file, with references, citations, maths, headings, inline code and the
/// held pieces written for Typst.
pub(crate) fn ast_to_typst(doc: &Value, st: &State, ctx: &mut Ctx) -> Value {
    let mut out = doc.clone();
    out["blocks"] = Walker { st, ctx }.walk(&doc["blocks"]);
    out
}
