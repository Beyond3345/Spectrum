//! A local agent's form (ACP elicitation, 2.8's `AgentQuestion`): a field for each of its schema's properties
//! (a tick for a yes/no, choices to pick for an enum, words otherwise), or its questions, or one answer; a link
//! to continue at for a URL form. Submit sends `{ action: "accept", content }`; Decline and Cancel as before.

use std::collections::{BTreeMap, HashMap};

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use serde_json::{Map, Value, json};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::{Input, InputState};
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub hint: Option<String>,
    pub kind: FieldKind,
}

/// The form's fields, in the order the agent gave them.
pub fn fields(params: &Value) -> Vec<Field> {
    if let Some(props) = params["requestedSchema"]["properties"].as_object()
        && !props.is_empty()
    {
        return props
            .iter()
            .map(|(key, schema)| {
                let choices: Vec<String> = schema["enum"]
                    .as_array()
                    .or_else(|| schema["oneOf"].as_array())
                    .or_else(|| schema["anyOf"].as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|v| {
                        v.as_str()
                            .or_else(|| v["const"].as_str())
                            .map(str::to_owned)
                    })
                    .collect();
                Field {
                    key: key.clone(),
                    label: schema["title"].as_str().unwrap_or(key).to_owned(),
                    hint: schema["description"].as_str().map(str::to_owned),
                    kind: if schema["type"] == "boolean" {
                        FieldKind::Bool
                    } else if choices.is_empty() {
                        FieldKind::Text
                    } else {
                        FieldKind::Choice {
                            values: choices,
                            open: schema["enum"].is_null(),
                        }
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
        })
        .collect()
}

/// Submit's answer: each field's words, or its tick.
pub fn accept(
    fields: &[Field],
    text: &HashMap<String, String>,
    ticks: &BTreeMap<String, bool>,
) -> Value {
    let mut content = Map::new();
    for f in fields {
        let value = match f.kind {
            FieldKind::Bool => json!(ticks.get(&f.key).copied().unwrap_or(false)),
            _ => json!(text.get(&f.key).cloned().unwrap_or_default()),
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
                if f.kind == FieldKind::Bool {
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

    fn local_submit(&mut self, w: &Waiting, cx: &mut Context<Self>) {
        let fields = fields(&w.params);
        let text: HashMap<String, String> = fields
            .iter()
            .filter_map(|f| {
                let input = self
                    .local
                    .forms
                    .inputs
                    .get(&(w.id.clone(), f.key.clone()))?;
                Some((f.key.clone(), input.read(cx).value().trim().to_owned()))
            })
            .collect();
        let ticks = self.local.forms.ticks.remove(&w.id).unwrap_or_default();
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
            for f in fields(p) {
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
                    }));
                match &f.kind {
                    FieldKind::Bool => {
                        let on = self
                            .local
                            .forms
                            .ticks
                            .get(&w.id)
                            .and_then(|t| t.get(&f.key))
                            .copied()
                            .unwrap_or(false);
                        let (id, key) = (w.id.clone(), f.key.clone());
                        row = row.child(
                            super::composer::chip(
                                format!("agent-form-{}-{}", w.id, f.key),
                                on,
                                theme,
                            )
                            .child(tr(cx, if on { T::Yes } else { T::No }))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let t = this.local.forms.ticks.entry(id.clone()).or_default();
                                    let now = !t.get(&key).copied().unwrap_or(false);
                                    t.insert(key.clone(), now);
                                    cx.notify();
                                },
                            )),
                        );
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
}
