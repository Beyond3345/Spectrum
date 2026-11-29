//! The panes' lists: editor colours, languages, your dictionary, snippets, personas and the
//! Research panel's pinned sources.

use super::SettingsView;
use super::catalogue::Field;
use super::rows::text_area;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px, rgba,
};
use serde_json::{Value, json};
use spectrum_core::UserNotice;
use spectrum_editor::{Language, clean_snippets, default_snippets};
use spectrum_theme::{EditorTheme, SpectrumTheme};
use spectrum_ui::input::Input;
use spectrum_ui::{PillButton, Segmented, Tone, choice_menu, field_box, setting_row, toggle};
use std::rc::Rc;

/// The languages Spectrum checks (the dialects of its English dictionaries), with their names.
pub(crate) const LANGUAGES: &[(&str, &str)] = &[
    ("en-AU", "Australian English"),
    ("en-GB", "British English"),
    ("en-US", "American English"),
    ("en-CA", "Canadian English"),
    ("en-IN", "Indian English"),
];

fn language_name(tag: &str) -> String {
    LANGUAGES
        .iter()
        .find(|(t, _)| *t == tag)
        .map_or_else(|| tag.to_owned(), |(_, n)| (*n).to_owned())
}

const KIND_NAMES: [(Language, &str, &str); 3] = [
    (Language::Latex, "latex", "LaTeX"),
    (Language::Typst, "typst", "Typst"),
    (Language::Markdown, "markdown", "Markdown"),
];

/// A snippet as `settings.json` keeps it (2.8's shape).
pub(crate) fn snippet_value(s: &spectrum_editor::UserSnippet) -> Value {
    let kinds: Vec<&str> = KIND_NAMES
        .iter()
        .filter(|(l, _, _)| s.kinds.contains(l))
        .map(|(_, key, _)| *key)
        .collect();
    json!({ "id": s.id, "name": s.name, "trigger": s.trigger, "kinds": kinds, "body": s.body })
}

/// 2.8's four starter personas (`personas.ts`), seeded while the list was never set.
pub(crate) fn starter_personas() -> Value {
    json!([
        { "id": "research-writer", "name": "Research writer", "colour": "blue", "prompt": "Help write the academic prose in this project, in clear and formal Australian English. Keep the author’s argument and voice, and give each paragraph one point to make. Back claims with entries from the project’s bibliography and never make up a reference: when a source is missing, say so and suggest what to search for. Leave the document’s markup, labels and citation keys as they are." },
        { "id": "document-editor", "name": "Document editor", "colour": "green", "prompt": "Work as a careful copy editor. Fix spelling, grammar, punctuation and consistency in Australian English, and tighten wordy sentences, but leave the meaning, the structure and the author’s voice alone. Make the smallest change that fixes each problem, and don’t touch maths, labels or citation keys. Finish with a short list of what you changed and anything you weren’t sure about." },
        { "id": "critical-reviewer", "name": "Critical reviewer", "colour": "orange", "prompt": "Read the manuscript as a demanding but fair referee. Look for claims the evidence doesn’t support, gaps in the method, statistics that don’t add up, missing comparisons and unclear writing. Sort what you find into major and minor points, point to the section or line for each, and suggest how to fix it. Say what the paper does well too. Don’t change any files unless you’re asked to." },
        { "id": "draw-a-figure", "name": "Draw a figure", "colour": "purple", "prompt": "Help make the figures for this document. In a LaTeX project use TikZ, pgfplots or circuitikz, with each figure in its own file under diagrams/ that compiles on its own. Match the document’s fonts, use colours that people with colour blindness can tell apart, label axes with their units and size each figure for the column it sits in. Give every figure a caption and a label, refer to it in the text, and compile to check the result before you finish." }
    ])
}

/// The personas as kept, the starters while the list was never set.
pub(crate) fn personas(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items.clone(),
        _ => starter_personas().as_array().cloned().unwrap_or_default(),
    }
}

fn new_id(prefix: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!("{prefix}-{now:x}")
}

const TAG_COLOURS: [&str; 7] = ["blue", "green", "orange", "red", "yellow", "purple", "teal"];

fn tag_colour(theme: &SpectrumTheme, name: &str) -> gpui_kit::Hsla {
    match name {
        "green" => theme.green,
        "orange" => theme.orange,
        "red" => theme.red,
        "yellow" => theme.amber,
        "purple" => theme.purple,
        "teal" => theme.teal,
        _ => theme.accent,
    }
}

fn list_row(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(7.))
        .px(px(8.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(12.))
}

impl SettingsView {
    pub(super) fn colours_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dark = self.state.dark_colours;
        let mode = if dark { "dark" } else { "light" };
        let theme_id = if dark {
            &self.settings.editor_theme_dark
        } else {
            &self.settings.editor_theme_light
        };
        let base = EditorTheme::for_mode(theme_id, dark).colours;
        let own = if dark {
            self.settings.editor_colours.dark.clone()
        } else {
            self.settings.editor_colours.light.clone()
        };
        let mut out = div().child(setting_row(
            theme,
            field.label,
            field.help,
            found,
            div()
                .flex()
                .gap(px(6.))
                .child(
                    Segmented::new("colours-mode")
                        .item("Light")
                        .item("Dark")
                        .selected(usize::from(dark))
                        .on_select(cx.listener(|this, ix: &usize, _, cx| {
                            this.state.dark_colours = *ix == 1;
                            this.forget_fields("colour-");
                            cx.notify();
                        })),
                )
                .child(
                    PillButton::secondary("colours-reset", "Reset colours")
                        .disabled(own.is_empty())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change(
                                move |s| {
                                    if dark {
                                        s.editor_colours.dark.clear();
                                    } else {
                                        s.editor_colours.light.clear();
                                    }
                                },
                                cx,
                            );
                            this.forget_fields("colour-");
                        })),
                ),
        ));
        for (ix, (key, label)) in EditorTheme::ROLES.iter().enumerate() {
            let key: &'static str = key;
            let theirs = base.get(ix).copied().unwrap_or_default();
            let mine = own.get(key).cloned().unwrap_or_default();
            let shown = spectrum_theme::parse_hex(&mine).unwrap_or(theirs);
            let commit = Rc::new(
                move |v: &mut SettingsView,
                      text: String,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
                    let text = text.trim().to_owned();
                    if !text.is_empty() && spectrum_theme::parse_hex(&text).is_none() {
                        Self::say(
                            window,
                            cx,
                            &UserNotice::new("That isn’t a colour", "Type it as #rrggbb."),
                            Tone::Error,
                        );
                        return;
                    }
                    v.change(
                        move |s| {
                            let map = if dark {
                                &mut s.editor_colours.dark
                            } else {
                                &mut s.editor_colours.light
                            };
                            if text.is_empty() {
                                map.remove(key);
                            } else {
                                map.insert(key.to_owned(), text.clone());
                            }
                        },
                        cx,
                    );
                },
            );
            let placeholder = format!("#{:06x}", theirs >> 8);
            let input = self.input(
                format!("colour-{mode}-{key}"),
                &mine,
                &placeholder,
                false,
                commit,
                window,
                cx,
            );
            out = out.child(setting_row(
                theme,
                *label,
                "",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(18.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(theme.border_strong)
                            .bg(rgba(shown)),
                    )
                    .child(field_box(theme, 110.).child(Input::new(&input).appearance(false))),
            ));
        }
        out.into_any_element()
    }

    pub(super) fn languages_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let languages = self.settings.languages.clone();
        let missing: Vec<(&str, &str)> = LANGUAGES
            .iter()
            .copied()
            .filter(|(t, _)| !languages.iter().any(|l| l == t))
            .collect();
        let tags: Vec<String> = missing.iter().map(|(t, _)| (*t).to_owned()).collect();
        let this = cx.entity().downgrade();
        let mut out = div().child(setting_row(
            theme,
            field.label,
            field.help,
            found,
            spectrum_ui::pick_menu(
                "language-add",
                theme,
                "Add a language",
                missing
                    .iter()
                    .map(|(_, n)| SharedString::from(*n))
                    .collect(),
                None,
                move |ix, _, cx: &mut App| {
                    if let Some(tag) = tags.get(ix).cloned() {
                        let _ = this.update(cx, |v, cx| {
                            v.change(move |s| s.languages.push(tag.clone()), cx);
                        });
                    }
                },
            ),
        ));
        for (ix, tag) in languages.iter().enumerate() {
            let tag_owned = tag.clone();
            let first = ix == 0;
            out = out.child(
                list_row(theme)
                    .child(div().flex_1().child(language_name(tag)))
                    .child(div().text_color(theme.text_tertiary).child(if first {
                        "Fallback"
                    } else {
                        ""
                    }))
                    .when(!first, |d| {
                        let tag = tag_owned.clone();
                        d.child(
                            PillButton::secondary(
                                SharedString::from(format!("language-first-{ix}")),
                                "Make first",
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let tag = tag.clone();
                                    this.change(
                                        move |s| {
                                            s.languages.retain(|l| *l != tag);
                                            s.languages.insert(0, tag.clone());
                                        },
                                        cx,
                                    );
                                },
                            )),
                        )
                    })
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("language-remove-{ix}")),
                            "Remove",
                        )
                        .disabled(languages.len() == 1)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let tag = tag_owned.clone();
                            this.change(move |s| s.languages.retain(|l| *l != tag), cx);
                        })),
                    ),
            );
        }
        out.into_any_element()
    }

    pub(super) fn load_dictionary(&mut self, cx: &mut Context<Self>) {
        let file = crate::workspace::user_dictionary(&self.paths.data_dir);
        cx.spawn(async move |this, cx| {
            let words = cx
                .background_spawn(async move { crate::workspace::read_words(&file) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.dictionary = Some(words);
                cx.notify();
            });
        })
        .detach();
    }

    fn edit_dictionary(
        &mut self,
        word: String,
        add: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = crate::workspace::user_dictionary(&self.paths.data_dir);
        cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_spawn(async move {
                    if add {
                        crate::workspace::add_word(&file, &word)
                    } else {
                        crate::workspace::remove_word(&file, &word)
                    }
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(err) = done {
                    Self::say(
                        window,
                        cx,
                        &UserNotice::new("Couldn’t change your dictionary", err.to_string()),
                        Tone::Error,
                    );
                }
                this.forget_fields("dictionary-");
                this.load_dictionary(cx);
            });
        })
        .detach();
    }

    pub(super) fn dictionary_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, window: &mut Window, cx: &mut Context<Self>| {
                if !text.trim().is_empty() {
                    v.edit_dictionary(text, true, window, cx);
                }
            },
        );
        let input = self.input("dictionary-add", "", "Add word", false, commit, window, cx);
        let words = self.state.dictionary.clone().unwrap_or_default();
        let mut chips = div().flex().flex_wrap().gap(px(6.)).px(px(8.)).py(px(6.));
        for (ix, word) in words.iter().enumerate() {
            let w = word.clone();
            chips = chips.child(
                div()
                    .id(SharedString::from(format!("word-{ix}")))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded_full()
                    .bg(theme.bg_subtle)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(12.))
                    .child(word.clone())
                    .child(div().text_color(theme.text_tertiary).child("×"))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_dictionary(w.clone(), false, window, cx);
                    })),
            );
        }
        let help = if words.is_empty() {
            field.help.to_owned()
        } else {
            format!("{} · click a word to remove it", field.help)
        };
        div()
            .child(setting_row(
                theme,
                field.label,
                help,
                found,
                field_box(theme, 180.).child(Input::new(&input).appearance(false)),
            ))
            .child(chips)
            .into_any_element()
    }

    fn snippets(&self) -> Vec<spectrum_editor::UserSnippet> {
        clean_snippets(&self.settings.snippets)
    }

    fn save_snippets(&mut self, list: &[spectrum_editor::UserSnippet], cx: &mut Context<Self>) {
        let value = Value::Array(list.iter().map(snippet_value).collect());
        self.change(move |s| s.snippets = value.clone(), cx);
    }

    fn open_snippet(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.state.snippet = Some(ix);
        self.state.draft_kinds = self
            .snippets()
            .get(ix)
            .map_or_else(|| vec![Language::Latex], |s| s.kinds.clone());
        self.forget_fields("snippet-");
        cx.notify();
    }

    fn save_snippet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.state.snippet else { return };
        let mut list = self.snippets();
        let name = self.typed("snippet-name", cx).trim().to_owned();
        let body = self.typed("snippet-body", cx);
        if name.is_empty() || body.is_empty() || self.state.draft_kinds.is_empty() {
            Self::say(
                window,
                cx,
                &UserNotice::new("A snippet needs a name, a body and a kind of file", ""),
                Tone::Error,
            );
            return;
        }
        let snippet = spectrum_editor::UserSnippet {
            id: list
                .get(ix)
                .map_or_else(|| new_id("snippet"), |s| s.id.clone()),
            name,
            trigger: self.typed("snippet-trigger", cx).trim().to_owned(),
            kinds: self.state.draft_kinds.clone(),
            body,
        };
        match list.get_mut(ix) {
            Some(slot) => *slot = snippet,
            None => list.push(snippet),
        }
        self.save_snippets(&list, cx);
        self.state.snippet = None;
    }

    pub(super) fn snippets_section(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = self.snippets();
        let mut out = div().child(setting_row(
            theme,
            "Snippets",
            "Type a trigger then Tab, or pick one from Insert",
            false,
            div()
                .flex()
                .gap(px(6.))
                .child(
                    PillButton::secondary("snippets-reset", "Reset to defaults").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.save_snippets(&default_snippets(), cx);
                            this.state.snippet = None;
                        }),
                    ),
                )
                .child(
                    PillButton::primary("snippets-new", "Create snippet").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.open_snippet(usize::MAX, cx);
                        },
                    )),
                ),
        ));
        let editing = self.state.snippet;
        for (ix, snippet) in list.iter().enumerate() {
            let kinds = KIND_NAMES
                .iter()
                .filter(|(l, _, _)| snippet.kinds.contains(l))
                .map(|(_, _, n)| *n)
                .collect::<Vec<_>>()
                .join(", ");
            out = out.child(
                list_row(theme)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .line_clamp(2)
                            .child(snippet.name.clone()),
                    )
                    .child(
                        div()
                            .font_family(spectrum_theme::editor_font_family())
                            .text_color(theme.text_secondary)
                            .child(if snippet.trigger.is_empty() {
                                "—".to_owned()
                            } else {
                                snippet.trigger.clone()
                            }),
                    )
                    .child(
                        div()
                            .w(px(150.))
                            .text_color(theme.text_tertiary)
                            .line_clamp(2)
                            .child(kinds),
                    )
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("snippet-edit-{ix}")),
                            "Edit",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.open_snippet(ix, cx))),
                    )
                    .child(
                        PillButton::danger(
                            SharedString::from(format!("snippet-delete-{ix}")),
                            "Delete",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut list = this.snippets();
                            if ix < list.len() {
                                list.remove(ix);
                            }
                            this.save_snippets(&list, cx);
                            this.state.snippet = None;
                        })),
                    ),
            );
            if editing == Some(ix) {
                out = out.child(self.snippet_form(Some(snippet), theme, window, cx));
            }
        }
        if editing == Some(usize::MAX) {
            out = out.child(self.snippet_form(None, theme, window, cx));
        }
        out.into_any_element()
    }

    fn snippet_form(
        &mut self,
        snippet: Option<&spectrum_editor::UserSnippet>,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nothing: super::Commit = Rc::new(|_, _, _, _| {});
        let name = self.input(
            "snippet-name",
            snippet.map_or("", |s| s.name.as_str()),
            "Name",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let trigger = self.input(
            "snippet-trigger",
            snippet.map_or("", |s| s.trigger.as_str()),
            "Letters and digits",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let body = self.textarea(
            "snippet-body",
            snippet.map_or("", |s| s.body.as_str()),
            "\\begin{figure}… with ${1:fields}",
            nothing,
            window,
            cx,
        );
        let kinds = KIND_NAMES.iter().map(|(language, _, label)| {
            let language = *language;
            let on = self.state.draft_kinds.contains(&language);
            let this = cx.entity().downgrade();
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .child(*label)
                .child(toggle(
                    SharedString::from(format!("snippet-kind-{label}")),
                    on,
                    *label,
                    move |on, _, cx: &mut App| {
                        let on = *on;
                        let _ = this.update(cx, |v, cx| {
                            v.state.draft_kinds.retain(|l| *l != language);
                            if on {
                                v.state.draft_kinds.push(language);
                            }
                            cx.notify();
                        });
                    },
                ))
        });
        div()
            .m(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(field_box(theme, 220.).child(Input::new(&name).appearance(false)))
                    .child(field_box(theme, 140.).child(Input::new(&trigger).appearance(false))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child("Works in"),
                    )
                    .children(kinds),
            )
            .child(text_area(theme, &body))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(6.))
                    .child(
                        PillButton::secondary("snippet-cancel", "Cancel").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.snippet = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(PillButton::primary("snippet-save", "Save").on_click(
                        cx.listener(|this, _, window, cx| this.save_snippet(window, cx)),
                    )),
            )
            .into_any_element()
    }

    fn open_persona(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.state.persona = Some(ix);
        self.state.draft_colour = personas(&self.settings.personas)
            .get(ix)
            .and_then(|p| p.get("colour").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_else(|| "blue".into());
        self.forget_fields("persona-");
        cx.notify();
    }

    fn save_persona(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.state.persona else { return };
        let mut list = personas(&self.settings.personas);
        let name = self.typed("persona-name", cx).trim().to_owned();
        let prompt = self.typed("persona-prompt", cx);
        if name.is_empty() {
            Self::say(
                window,
                cx,
                &UserNotice::new("A persona needs a name", ""),
                Tone::Error,
            );
            return;
        }
        let id = list
            .get(ix)
            .and_then(|p| p.get("id").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_else(|| new_id("persona"));
        let persona =
            json!({ "id": id, "name": name, "colour": self.state.draft_colour, "prompt": prompt });
        match list.get_mut(ix) {
            Some(slot) => *slot = persona,
            None => list.push(persona),
        }
        self.change(move |s| s.personas = Value::Array(list.clone()), cx);
        self.state.persona = None;
    }

    pub(super) fn personas_section(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = personas(&self.settings.personas);
        let mut out = div().child(setting_row(
            theme,
            "Personas",
            "Picked per chat; each tells the assistant and the agent how to work",
            false,
            div()
                .flex()
                .gap(px(6.))
                .child(
                    PillButton::secondary("personas-reset", "Reset to defaults").on_click(
                        cx.listener(|this, _, _, cx| {
                            // the starters back as they were, first, then the user's own (2.8's resetPersonas)
                            let starters = personas(&Value::Null);
                            let own: Vec<Value> = personas(&this.settings.personas)
                                .into_iter()
                                .filter(|p| !starters.iter().any(|s| s.get("id") == p.get("id")))
                                .collect();
                            let all: Vec<Value> = starters.into_iter().chain(own).collect();
                            this.change(move |s| s.personas = Value::Array(all.clone()), cx);
                            this.state.persona = None;
                        }),
                    ),
                )
                .child(
                    PillButton::primary("personas-new", "Create persona").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.open_persona(usize::MAX, cx);
                        },
                    )),
                ),
        ));
        let editing = self.state.persona;
        for (ix, persona) in list.iter().enumerate() {
            let text = |k: &str| {
                persona
                    .get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            out = out.child(
                list_row(theme)
                    .child(spectrum_ui::dot(tag_colour(theme, &text("colour")), 8.))
                    .child(
                        div()
                            .w(px(150.))
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .line_clamp(2)
                            .child(text("name")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(theme.text_tertiary)
                            .line_clamp(2)
                            .child(text("prompt")),
                    )
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("persona-edit-{ix}")),
                            "Edit",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.open_persona(ix, cx))),
                    )
                    .child(
                        PillButton::danger(
                            SharedString::from(format!("persona-delete-{ix}")),
                            "Delete",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut list = personas(&this.settings.personas);
                            if ix < list.len() {
                                list.remove(ix);
                            }
                            this.change(move |s| s.personas = Value::Array(list.clone()), cx);
                            this.state.persona = None;
                        })),
                    ),
            );
            if editing == Some(ix) {
                out = out.child(self.persona_form(Some(persona), theme, window, cx));
            }
        }
        if editing == Some(usize::MAX) {
            out = out.child(self.persona_form(None, theme, window, cx));
        }
        out.into_any_element()
    }

    fn persona_form(
        &mut self,
        persona: Option<&Value>,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = |k: &str| {
            persona
                .and_then(|p| p.get(k))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let nothing: super::Commit = Rc::new(|_, _, _, _| {});
        let name = self.input(
            "persona-name",
            &text("name"),
            "Name",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let prompt = self.textarea(
            "persona-prompt",
            &text("prompt"),
            "Instructions",
            nothing,
            window,
            cx,
        );
        let colours: Vec<SharedString> = TAG_COLOURS
            .iter()
            .map(|c| {
                let mut name = (*c).to_owned();
                if let Some(first) = name.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                SharedString::from(name)
            })
            .collect();
        let selected = TAG_COLOURS
            .iter()
            .position(|c| *c == self.state.draft_colour);
        let this = cx.entity().downgrade();
        div()
            .m(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(field_box(theme, 220.).child(Input::new(&name).appearance(false)))
                    .child(spectrum_ui::dot(
                        tag_colour(theme, &self.state.draft_colour),
                        10.,
                    ))
                    .child(choice_menu(
                        "persona-colour",
                        theme,
                        colours,
                        selected,
                        move |ix, _, cx: &mut App| {
                            let _ = this.update(cx, |v, cx| {
                                TAG_COLOURS
                                    .get(ix)
                                    .copied()
                                    .unwrap_or("blue")
                                    .clone_into(&mut v.state.draft_colour);
                                cx.notify();
                            });
                        },
                    )),
            )
            .child(text_area(theme, &prompt))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(6.))
                    .child(
                        PillButton::secondary("persona-cancel", "Cancel").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.persona = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(PillButton::primary("persona-save", "Save").on_click(
                        cx.listener(|this, _, window, cx| this.save_persona(window, cx)),
                    )),
            )
            .into_any_element()
    }

    pub(super) fn pinned_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use spectrum_references::research::sources::{all_sources, pinned_sources};
        let pinned = pinned_sources(&self.settings);
        let mut chips = div().flex().flex_wrap().gap(px(6.)).px(px(8.)).py(px(6.));
        for (ix, source) in all_sources().iter().enumerate() {
            let id = source.id().to_owned();
            let on = pinned.contains(&id);
            chips = chips.child(
                div()
                    .id(SharedString::from(format!("source-{ix}")))
                    .px(px(10.))
                    .py(px(3.))
                    .rounded_full()
                    .border_1()
                    .border_color(if on { theme.accent } else { theme.border })
                    .bg(if on {
                        theme.accent_soft
                    } else {
                        theme.bg_panel
                    })
                    .text_size(px(12.))
                    .text_color(if on { theme.text } else { theme.text_secondary })
                    .cursor_pointer()
                    .child(if on {
                        format!("✓ {}", source.name())
                    } else {
                        source.name().to_owned()
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut next = pinned_sources(&this.settings);
                        if next.contains(&id) {
                            next.retain(|s| *s != id);
                        } else {
                            next.push(id.clone());
                        }
                        let value = Value::from(next);
                        this.change(
                            move |s| {
                                s.extra
                                    .insert("researchPinnedSources".into(), value.clone());
                            },
                            cx,
                        );
                    })),
            );
        }
        div()
            .child(setting_row(theme, field.label, field.help, found, div()))
            .child(chips)
            .into_any_element()
    }
}
