//! A local agent's form (ACP elicitation, 2.8's `AgentQuestion`): a field for each of its schema's properties
//! (a tick for a yes/no, choices to pick for an enum, words otherwise), or its questions, or one answer; a link
//! to continue at for a URL form. Submit sends `{ action: "accept", content }`; Decline and Cancel as before.

use std::collections::{BTreeMap, HashMap};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px,
};
use serde_json::{Map, Value, json};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{tr, tr_fill};

use super::local::Waiting;
use super::panel::AgentPanel;
use super::view::{Tone, button};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    /// A tick: yes or no.
    Bool,
    /// One of these, or (when `open`) the user's own words.
    Choice {
        values: Vec<String>,
        open: bool,
    },
    /// Any of these: a tick for each, under [`pick`]'s key.
    Many(Vec<String>),
    Number {
        whole: bool,
    },
}

/// What goes back for a field left empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blank {
    /// Empty words: a question's answer.
    Sent,
    /// Nothing: a field the form can do without.
    LeftOut,
    /// It must be filled in first.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub hint: Option<String>,
    pub kind: FieldKind,
    pub blank: Blank,
}

/// The tick for one of a pick-several field's values.
fn pick(key: &str, value: &str) -> String {
    format!("{key}\n{value}")
}

/// The values a schema lists, as `enum` or as constants with titles.
fn listed(schema: &Value) -> Vec<String> {
    ["enum", "oneOf", "anyOf"]
        .iter()
        .find_map(|k| schema[*k].as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| {
            v.as_str()
                .or_else(|| v["const"].as_str())
                .map(str::to_owned)
        })
        .collect()
}

/// The form's fields, in the order the agent gave them.
pub fn fields(params: &Value) -> Vec<Field> {
    if let Some(props) = params["requestedSchema"]["properties"].as_object()
        && !props.is_empty()
    {
        let required = params["requestedSchema"]["required"].as_array();
        return props
            .iter()
            .map(|(key, schema)| {
                let choices = listed(schema);
                let several = listed(&schema["items"]);
                Field {
                    key: key.clone(),
                    label: schema["title"].as_str().unwrap_or(key).to_owned(),
                    hint: schema["description"].as_str().map(str::to_owned),
                    kind: if schema["type"] == "boolean" {
                        FieldKind::Bool
                    } else if schema["type"] == "array" && !several.is_empty() {
                        FieldKind::Many(several)
                    } else if schema["type"] == "integer" || schema["type"] == "number" {
                        FieldKind::Number {
                            whole: schema["type"] == "integer",
                        }
                    } else if choices.is_empty() {
                        FieldKind::Text
                    } else {
                        FieldKind::Choice {
                            values: choices,
                            open: schema["enum"].is_null(),
                        }
                    },
                    blank: if required.is_some_and(|r| r.iter().any(|k| k == key)) {
                        Blank::Refused
                    } else {
                        Blank::LeftOut
                    },
                }
            })
            .collect();
    }
    let questions = params["questions"].as_array().cloned().unwrap_or_else(|| {
        vec![json!({ "id": "answer", "question": params["question"].as_str().unwrap_or_default() })]
    });
    questions
        .iter()
        .enumerate()
        .map(|(i, q)| Field {
            key: q["id"]
                .as_str()
                .map_or_else(|| i.to_string(), str::to_owned),
            label: ["question", "text", "header"]
                .iter()
                .find_map(|k| q[*k].as_str())
                // "": the form says "Your answer"
                .unwrap_or_default()
                .to_owned(),
            hint: None,
            kind: FieldKind::Text,
            blank: Blank::Sent,
        })
        .collect()
}

/// `words` as the number they are, whole when it has to be.
fn number(words: &str, whole: bool) -> Option<Value> {
    if let Ok(n) = words.parse::<i64>() {
        return Some(json!(n));
    }
    let n = words.parse::<f64>().ok().filter(|n| n.is_finite())?;
    (!whole).then(|| json!(n))
}

/// Why `f` can't be sent as it is filled in; `None` when it can.
pub fn trouble(
    f: &Field,
    text: &HashMap<String, String>,
    ticks: &BTreeMap<String, bool>,
) -> Option<T> {
    let words = text.get(&f.key).map_or("", String::as_str);
    let empty = match &f.kind {
        FieldKind::Bool => return None,
        FieldKind::Many(values) => !values
            .iter()
            .any(|v| ticks.get(&pick(&f.key, v)).copied().unwrap_or(false)),
        _ => words.is_empty(),
    };
    if empty {
        return (f.blank == Blank::Refused).then_some(T::FieldRequired);
    }
    match &f.kind {
        FieldKind::Number { whole } if number(words, *whole).is_none() => Some(if *whole {
            T::FieldWholeNumber
        } else {
            T::FieldNumber
        }),
        FieldKind::Choice {
            values,
            open: false,
        } if !values.iter().any(|v| v == words) => Some(T::FieldOneOf),
        _ => None,
    }
}

/// Submit's answer: each field's words, number, picks or tick, for fields with no [`trouble`].
pub fn accept(
    fields: &[Field],
    text: &HashMap<String, String>,
    ticks: &BTreeMap<String, bool>,
) -> Value {
    let mut content = Map::new();
    for f in fields {
        let words = text.get(&f.key).map_or("", String::as_str);
        let value = match &f.kind {
            FieldKind::Bool => json!(ticks.get(&f.key).copied().unwrap_or(false)),
            FieldKind::Many(values) => {
                let picked: Vec<&String> = values
                    .iter()
                    .filter(|v| ticks.get(&pick(&f.key, v)).copied().unwrap_or(false))
                    .collect();
                if picked.is_empty() && f.blank != Blank::Sent {
                    continue;
                }
                json!(picked)
            }
            _ if words.is_empty() && f.blank != Blank::Sent => continue,
            FieldKind::Number { whole } => number(words, *whole).unwrap_or_else(|| json!(words)),
            _ => json!(words),
        };
        content.insert(f.key.clone(), value);
    }
    json!({ "action": "accept", "content": content })
}

/// The inputs of the forms waiting, by request id and field.
#[derive(Default)]
pub struct Forms {
    inputs: HashMap<(String, String), Entity<InputState>>,
    ticks: BTreeMap<String, BTreeMap<String, bool>>,
}

impl AgentPanel {
    /// Makes the inputs of the forms that wait (when drawn, as they need the window).
    pub(super) fn local_form_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for w in self.local.waiting.iter().filter(|w| w.kind == "question") {
            for f in fields(&w.params) {
                if matches!(f.kind, FieldKind::Bool | FieldKind::Many(_)) {
                    continue;
                }
                let key = (w.id.clone(), f.key.clone());
                if let std::collections::hash_map::Entry::Vacant(slot) =
                    self.local.forms.inputs.entry(key)
                {
                    let input = cx.new(|cx| {
                        let hint = match f.kind {
                            FieldKind::Choice { open: true, .. } => tr(cx, T::ChooseOrType),
                            FieldKind::Choice { .. } => tr(cx, spectrum_ui::i18n::ui::Key::Choose),
                            _ => "",
                        };
                        InputState::new(window, cx).placeholder(hint)
                    });
                    // Submit waits for the fields
                    cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify())
                        .detach();
                    slot.insert(input);
                }
            }
        }
        let waiting: Vec<&str> = self.local.waiting.iter().map(|w| w.id.as_str()).collect();
        self.local
            .forms
            .inputs
            .retain(|(id, _), _| waiting.contains(&id.as_str()));
    }

    /// What is typed in a form's fields.
    fn local_form_text(&self, w: &Waiting, fields: &[Field], cx: &App) -> HashMap<String, String> {
        fields
            .iter()
            .filter_map(|f| {
                let input = self
                    .local
                    .forms
                    .inputs
                    .get(&(w.id.clone(), f.key.clone()))?;
                Some((f.key.clone(), input.read(cx).value().trim().to_owned()))
            })
            .collect()
    }

    fn local_submit(&mut self, w: &Waiting, cx: &mut Context<Self>) {
        let fields = fields(&w.params);
        let text = self.local_form_text(w, &fields, cx);
        let ticks = self.local.forms.ticks.get(&w.id).cloned();
        let ticks = ticks.unwrap_or_default();
        if w.params["mode"] != "url" && fields.iter().any(|f| trouble(f, &text, &ticks).is_some()) {
            return;
        }
        self.local.forms.ticks.remove(&w.id);
        let answer = accept(&fields, &text, &ticks);
        self.local_answer(w, &answer, cx);
    }

    /// A form's fields and its Submit, Decline and Cancel.
    #[allow(
        clippy::too_many_lines,
        reason = "each kind of field and the three answers"
    )]
    pub(super) fn local_form(
        &self,
        w: &Waiting,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = &w.params;
        let url = (p["mode"] == "url").then(|| p["url"].as_str().unwrap_or_default().to_owned());
        let mut body = div().flex().flex_col().gap(px(6.));
        let mut held = false;
        if let Some(url) = &url {
            let open = url.clone();
            body = body.child(
                div()
                    .id(SharedString::from(format!("agent-form-url-{}", w.id)))
                    .text_size(px(11.5))
                    .text_color(theme.text_secondary)
                    .child(tr_fill(cx, T::ContinueAtUrl, &[("url", url)]))
                    .when(url.starts_with("https://"), |d| {
                        d.cursor_pointer()
                            .text_color(theme.accent)
                            .on_click(move |_, _, cx| cx.open_url(&open))
                    }),
            );
        } else {
            let fields = fields(p);
            let text = self.local_form_text(w, &fields, cx);
            let none = BTreeMap::new();
            let ticks = self.local.forms.ticks.get(&w.id).unwrap_or(&none);
            for f in fields {
                let trouble = trouble(&f, &text, ticks);
                held |= trouble.is_some();
                let mut row = div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .text_size(px(11.5))
                    .child(div().text_color(theme.text).child(if f.label.is_empty() {
                        tr(cx, T::YourAnswer).to_owned()
                    } else {
                        f.label.clone()
                    }))
                    .children(f.hint.clone().map(|h| {
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_tertiary)
                            .child(h)
                    }))
                    .children(trouble.map(|why| {
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_tertiary)
                            .child(tr(cx, why))
                    }));
                match &f.kind {
                    FieldKind::Bool => {
                        let on = ticks.get(&f.key).copied().unwrap_or(false);
                        let name = format!("agent-form-{}-{}", w.id, f.key);
                        let label = tr(cx, if on { T::Yes } else { T::No }).to_owned();
                        row = row.child(tick(name, label, on, &w.id, f.key.clone(), theme, cx));
                    }
                    FieldKind::Many(values) => {
                        row = row.child(div().flex().flex_wrap().gap(px(4.)).children(
                            values.iter().enumerate().map(|(i, v)| {
                                let key = pick(&f.key, v);
                                let on = ticks.get(&key).copied().unwrap_or(false);
                                let name = format!("agent-form-{}-{}-{i}", w.id, f.key);
                                tick(name, v.clone(), on, &w.id, key, theme, cx)
                            }),
                        ));
                    }
                    kind => {
                        if let Some(input) =
                            self.local.forms.inputs.get(&(w.id.clone(), f.key.clone()))
                        {
                            row = row.child(Input::new(input));
                            if let FieldKind::Choice { values, .. } = kind {
                                let mut chips = div().flex().flex_wrap().gap(px(4.));
                                for (i, v) in values.iter().enumerate() {
                                    let (input, value) = (input.clone(), v.clone());
                                    chips = chips.child(
                                        super::composer::chip(
                                            format!("agent-form-{}-{}-{i}", w.id, f.key),
                                            false,
                                            theme,
                                        )
                                        .child(v.clone())
                                        .on_click(
                                            cx.listener(move |_, _, window, cx| {
                                                input.update(cx, |i, cx| {
                                                    i.set_value(value.clone(), window, cx);
                                                });
                                            }),
                                        ),
                                    );
                                }
                                row = row.child(chips);
                            }
                        }
                    }
                }
                body = body.child(row);
            }
        }
        let (w1, w2, w3) = (w.clone(), w.clone(), w.clone());
        body.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .child(
                    button(
                        SharedString::from(format!("agent-form-submit-{}", w.id)),
                        tr(
                            cx,
                            if url.is_some() {
                                T::ContinuedOnWebsite
                            } else {
                                T::Submit
                            },
                        ),
                        Tone::Apply,
                        theme,
                    )
                    .when(held, |d| d.opacity(0.5).cursor_default())
                    .on_click(cx.listener(move |this, _, _, cx| this.local_submit(&w1, cx))),
                )
                .child(
                    button(
                        SharedString::from(format!("agent-form-decline-{}", w.id)),
                        tr(cx, T::Decline),
                        Tone::Plain,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.local_answer(&w2, &json!({ "action": "decline" }), cx);
                    })),
                )
                .child(
                    button(
                        SharedString::from(format!("agent-form-cancel-{}", w.id)),
                        tr(cx, spectrum_ui::i18n::ui::Key::Cancel),
                        Tone::Plain,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.local_answer(&w3, &json!({ "action": "cancel" }), cx);
                    })),
                ),
        )
        .into_any_element()
    }
}

/// A chip that turns the form's tick `key` on and off.
fn tick(
    name: String,
    label: String,
    on: bool,
    form: &str,
    key: String,
    theme: &SpectrumTheme,
    cx: &Context<AgentPanel>,
) -> impl IntoElement + use<> {
    let form = form.to_owned();
    super::composer::chip(name, on, theme)
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            let ticks = this.local.forms.ticks.entry(form.clone()).or_default();
            let on = ticks.entry(key.clone()).or_default();
            *on = !*on;
            cx.notify();
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forms_fields_and_its_answer() {
        let params = json!({
            "message": "Details",
            "requestedSchema": { "properties": {
                "name": { "type": "string", "title": "Name", "description": "Yours" },
                "agree": { "type": "boolean" },
                "size": { "type": "string", "enum": ["S", "M"] }
            }}
        });
        let f = fields(&params);
        assert_eq!(f.len(), 3);
        let by = |k: &str| {
            f.iter()
                .find(|x| x.key == k)
                .cloned()
                .unwrap_or_else(|| panic!("{k}"))
        };
        assert_eq!(by("name").label, "Name");
        assert_eq!(by("agree").kind, FieldKind::Bool);
        assert_eq!(
            by("size").kind,
            FieldKind::Choice {
                values: vec!["S".into(), "M".into()],
                open: false
            }
        );
        let text = HashMap::from([
            ("name".to_owned(), "Ada".to_owned()),
            ("size".to_owned(), "M".to_owned()),
        ]);
        let ticks = BTreeMap::from([("agree".to_owned(), true)]);
        assert_eq!(
            accept(&f, &text, &ticks),
            json!({ "action": "accept", "content": { "name": "Ada", "agree": true, "size": "M" } })
        );
        // questions, or one answer
        assert_eq!(fields(&json!({ "question": "Why?" }))[0].label, "Why?");
        assert_eq!(
            fields(&json!({ "questions": [{ "id": "q1", "text": "A?" }] }))[0].key,
            "q1"
        );
    }

    /// panels-30
    #[test]
    fn a_strict_form_gets_the_types_it_asked_for() {
        let f = fields(&json!({ "requestedSchema": {
            "properties": {
                "pages": { "type": "integer" },
                "width": { "type": "number" },
                "langs": { "type": "array", "items": { "enum": ["en", "zh", "fr"] } },
                "note": { "type": "string" },
                "size": { "type": "string", "enum": ["S", "M"] }
            },
            "required": ["pages", "langs"]
        }}));
        let why = |key: &str, words: &str| {
            let f = f.iter().find(|f| f.key == key).unwrap();
            let text = HashMap::from([(key.to_owned(), words.to_owned())]);
            trouble(f, &text, &BTreeMap::new())
        };
        assert_eq!(why("pages", ""), Some(T::FieldRequired));
        assert_eq!(why("pages", "2.5"), Some(T::FieldWholeNumber));
        assert_eq!(why("width", "wide"), Some(T::FieldNumber));
        assert_eq!(why("langs", ""), Some(T::FieldRequired));
        assert_eq!(why("size", "XL"), Some(T::FieldOneOf));
        assert_eq!((why("width", ""), why("note", "")), (None, None));

        let text = HashMap::from([
            ("pages".to_owned(), "12".to_owned()),
            ("width".to_owned(), "2.5".to_owned()),
        ]);
        let ticks = BTreeMap::from([(pick("langs", "en"), true), (pick("langs", "fr"), true)]);
        assert!(f.iter().all(|f| trouble(f, &text, &ticks).is_none()));
        assert_eq!(
            accept(&f, &text, &ticks)["content"],
            json!({ "pages": 12, "width": 2.5, "langs": ["en", "fr"] })
        );
    }
}
