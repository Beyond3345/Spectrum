//! The two panels beside the canvas (Blueprint 9): the studio's palette on the left (the tool
//! switch, Find a part…, the parts by group) and the inspector on the right (`SELECTED: …` and its
//! rows, or the drawing's own style when nothing is selected).

use super::canvas::{CanvasColours, paint_glyph};
use super::widgets::{alpha, heading, tag, tag_button};
use super::{ComposerView, Editor, FieldInput};
use crate::draw::sets::{Names, set_status};
use crate::i18n::{t, tf};
use crate::studio::{Field, FieldKind, FieldValue, Inspector, Part, SETS_FOLD, StudioId};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    canvas, div, prelude::*, px,
};
use spectrum_editor::keymap;
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::i18n::diagram::Key;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, SpectrumIcon, choice_menu, toggle};

const PALETTE_WIDTH: f32 = 208.;
const INSPECTOR_WIDTH: f32 = 196.;
const MAC: bool = cfg!(target_os = "macos");

impl Editor {
    /// What the inspector shows: the selection's fields, or with nothing selected the drawing's
    /// own style.
    pub(super) fn inspected(&self) -> Option<Inspector> {
        let (studio, drawing) = (self.session.studio()?, self.session.drawing()?);
        if self.selection.is_empty() {
            let fields = studio.style_fields(drawing);
            return (!fields.is_empty()).then(|| Inspector {
                title: String::new(),
                fields,
            });
        }
        studio.inspector(drawing, &self.selection)
    }

    /// Takes the values typed into the inspector that Return or leaving the box hasn't taken
    /// yet, for what the boxes were made for. `true` when the drawing changed.
    pub(super) fn take_typed(&mut self) -> bool {
        let mut changed = false;
        for at in 0..self.fields.len() {
            let Some(text) = self.fields[at].typed.take() else {
                continue;
            };
            let (id, value) = (self.fields[at].id.clone(), FieldValue::Text(text));
            changed |= if self.fields_of.is_empty() {
                self.session.set_style(&id, &value)
            } else {
                self.session.set_field(&self.fields_of, &id, &value)
            };
        }
        changed
    }
}

/// A fold is as the user left it, else open when something in it is set.
pub(super) fn fold_open(editor: &Editor, fold: &str, fields: &[Field]) -> bool {
    editor.folds.get(fold).copied().unwrap_or_else(|| {
        fields.iter().filter(|f| f.fold == Some(fold)).any(|f| {
            matches!((&f.kind, &f.value), (FieldKind::Text | FieldKind::Value | FieldKind::Choice(_), FieldValue::Text(t)) if !t.is_empty())
        })
    })
}

fn typed(kind: &FieldKind) -> bool {
    matches!(kind, FieldKind::Text | FieldKind::Value | FieldKind::Number)
}

impl ComposerView {
    /// Makes the inspector's text boxes for what is selected now. They are made again only when
    /// the selection or its fields change, so typing is never interrupted by its own effect.
    pub(super) fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let inspected = editor.inspected();
        let fields: Vec<&Field> = inspected
            .iter()
            .flat_map(|i| &i.fields)
            .filter(|f| typed(&f.kind))
            .collect();
        let key = format!(
            "{}\n{}",
            editor.selection.join(","),
            fields
                .iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
        if key == editor.fields_for {
            return;
        }
        // a click on the canvas moves the selection before the box hears it lost the focus:
        // what was typed in the old boxes is taken before they go
        if editor.fields.iter().any(|f| f.typed.is_some()) {
            self.take_typed(window, cx);
            return self.sync_fields(window, cx);
        }
        let mut inputs = Vec::new();
        let mut subscriptions = Vec::new();
        for field in fields {
            let value = field.value.text();
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            let (id, kind) = (field.id.clone(), field.kind.clone());
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                move |this, input, event: &InputEvent, window, cx| {
                    let text = input.read(cx).value().to_string();
                    let value = match (&kind, event) {
                        // a name follows every keystroke
                        (FieldKind::Text, InputEvent::Change) => FieldValue::Text(text),
                        (FieldKind::Number, InputEvent::Change) => match text.trim().parse::<f64>()
                        {
                            Ok(number) => FieldValue::Number(number),
                            Err(_) => return,
                        },
                        // a value is taken when it is finished, so "10 k" isn't read half typed
                        (FieldKind::Value, InputEvent::PressEnter { .. } | InputEvent::Blur) => {
                            FieldValue::Text(text)
                        }
                        // until then it waits for whatever reads the drawing first (a save)
                        (FieldKind::Value, InputEvent::Change) => {
                            let fields = this.editor_mut().map(|e| e.fields.iter_mut());
                            if let Some(field) = fields.and_then(|mut f| f.find(|f| f.id == id)) {
                                field.typed = Some(text);
                            }
                            return;
                        }
                        _ => return,
                    };
                    this.field_typed(&id, &value, window, cx);
                },
            ));
            inputs.push(FieldInput {
                id: field.id.clone(),
                input,
                typed: None,
            });
        }
        if let Some(editor) = self.editor_mut() {
            editor.fields = inputs;
            editor.fields_of.clone_from(&editor.selection);
            editor.fields_for = key;
            editor.field_subscriptions = subscriptions;
        }
    }

    /// Before anything reads the drawing: a value still being typed in the inspector is in it.
    pub(super) fn take_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor_mut().is_some_and(Editor::take_typed) {
            self.changed(window, cx);
        }
    }

    fn field_typed(
        &mut self,
        field: &str,
        value: &FieldValue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if let Some(taken) = editor.fields.iter_mut().find(|f| f.id == field) {
            taken.typed = None;
        }
        if editor.selection.is_empty() {
            self.set_style(field, value, window, cx);
        } else {
            self.set_field(field, value, window, cx);
        }
        // a value shows as it was written: 10 kΩ becomes \qty{10}{\kilo\ohm}
        let Some(editor) = self.editor() else {
            return;
        };
        let written = editor
            .inspected()
            .and_then(|i| i.fields.into_iter().find(|f| f.id == field))
            .filter(|f| f.kind == FieldKind::Value)
            .map(|f| f.value.text());
        let input = editor
            .fields
            .iter()
            .find(|f| f.id == field)
            .map(|f| f.input.clone());
        if let (Some(written), Some(input)) = (written, input)
            && input.read(cx).value().as_ref() != written
        {
            input.update(cx, |state, cx| state.set_value(written, window, cx));
        }
    }

    /// A tile of the palette: the part's small drawing over its name.
    fn part_tile(
        part: &Part,
        chosen: bool,
        colours: CanvasColours,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let glyph = part.glyph.clone();
        let tool = part.tool.clone();
        let hue = colours.hue;
        let drawing = (!glyph.is_empty()).then(|| {
            canvas(
                |_, _, _| {},
                move |bounds, (), window, cx| paint_glyph(bounds, &glyph, colours, window, cx),
            )
            .w(px(40.))
            .h(px(16.))
        });
        div()
            .id(SharedString::from(format!("part-{}", part.tool)))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.))
            .px(px(4.))
            .py(px(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(if chosen { hue } else { theme.border })
            .bg(if chosen {
                alpha(hue, 0.1)
            } else {
                theme.bg_panel
            })
            .cursor_pointer()
            .hover(|s| s.border_color(hue))
            .text_size(px(10.5))
            .text_color(theme.text_secondary)
            .children(drawing)
            .child(
                div()
                    .w_full()
                    .text_center()
                    .truncate()
                    .child(part.label.clone()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.pick_tool(&tool, cx)))
            .into_any_element()
    }

    /// The tool switch: Select | Connect (W).
    fn tool_switch(
        &self,
        editor: &Editor,
        tools: Vec<crate::studio::Tool>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .gap(px(3.))
            .p(px(2.))
            .rounded(px(7.))
            .bg(theme.bg_subtle)
            .children(tools.into_iter().map(|tool| {
                let on = tool.id == editor.tool;
                let key = tool.key.map(|id| {
                    keymap::format_shortcut(
                        &keymap::shortcut_key(&self.prefs.shortcuts, id, MAC),
                        MAC,
                    )
                });
                let label = match key.filter(|k| !k.is_empty()) {
                    Some(key) => format!("{} ({key})", tool.label),
                    None => tool.label.clone(),
                };
                let id = tool.id.clone();
                div()
                    .id(SharedString::from(format!("tool-{}", tool.id)))
                    .flex_1()
                    .min_w_0()
                    .py(px(3.))
                    .rounded(px(5.))
                    .text_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme.bg_panel))
                    .text_color(if on { theme.text } else { theme.text_secondary })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_tool(&id, cx)))
            }))
    }

    pub(super) fn palette(
        &self,
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let panel = div()
            .id("composer-palette")
            .w(px(PALETTE_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(9.))
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.bg_app);
        let (Some(studio), Some(drawing)) = (editor.session.studio(), editor.session.drawing())
        else {
            return panel;
        };
        let slot = studio.id().slot();
        let hue = theme.toolbar(slot).text;
        // glyphs are drawn in the panel's own colours, whatever the canvas's
        let colours = CanvasColours::new(theme, theme.is_dark(), slot, cx);
        let editable = editor.session.can_draw();

        let switch = self.tool_switch(editor, studio.tools(editor.studio_tab), theme, cx);

        let groups = studio.palette(drawing, editor.studio_tab);
        let query = editor.find.read(cx).value().trim().to_lowercase();
        // the switch and the search stay put; the parts scroll between them and Symbol sets…
        let panel = panel.child(switch).child(
            div()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .text_size(px(11.5))
                .child(Input::new(&editor.find).appearance(false)),
        );
        let mut parts = div()
            .id("composer-palette-parts")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.));
        for group in groups {
            let shown: Vec<&Part> = group
                .parts
                .iter()
                .filter(|p| {
                    query.is_empty()
                        || p.label.to_lowercase().contains(&query)
                        || p.aliases.iter().any(|a| a.to_lowercase().contains(&query))
                })
                .collect();
            if shown.is_empty() {
                continue;
            }
            let tiles: Vec<AnyElement> = shown
                .into_iter()
                .map(|part| {
                    Self::part_tile(
                        part,
                        editable && part.tool == editor.tool,
                        colours,
                        theme,
                        cx,
                    )
                })
                .collect();
            parts = parts.child(heading(hue, group.label.clone())).child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap(px(5.))
                    .when(!editable, |d| d.opacity(0.45))
                    .children(tiles),
            );
        }
        if !editable {
            parts = parts.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(t(Key::CodeReadsBack)),
            );
        }
        // the drawing's symbol sets are in its Style: the plan's "Symbol sets…" opens them
        let has_sets = studio
            .style_fields(drawing)
            .iter()
            .any(|f| f.fold == Some(SETS_FOLD));
        let panel = panel.child(parts);
        if editable && has_sets {
            return panel.child(
                tag_button(
                    theme,
                    "symbol-sets",
                    t(Key::SymbolSetsButton),
                    false,
                    cx.listener(|this, _, _, cx| this.show_fold(SETS_FOLD, cx)),
                )
                .w_full()
                .text_center(),
            );
        }
        panel
    }

    /// Shows the drawing's Style with one of its folds open.
    pub(super) fn show_fold(&mut self, fold: &str, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.selection.clear();
            editor.folds.insert(fold.to_owned(), true);
            editor.fields_for.clear();
        }
        cx.notify();
    }

    /// A fold's heading: a click opens or closes it.
    fn fold_row(
        fold: &'static str,
        open: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(SharedString::from(format!("fold-{fold}")))
            .flex()
            .items_center()
            .gap(px(5.))
            .pt(px(4.))
            .border_t_1()
            .border_color(theme.border)
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_secondary)
            .cursor_pointer()
            .child(if open { "▾" } else { "▸" })
            .child(div().flex_1().min_w_0().child(if fold == SETS_FOLD {
                t(Key::SymbolSetsFold)
            } else {
                fold
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(editor) = this.editor_mut() {
                    editor.folds.insert(fold.to_owned(), !open);
                }
                cx.notify();
            }))
            .into_any_element()
    }

    /// What can be done to the selection, as buttons: the studio's commands (each with its key),
    /// then Delete.
    fn command_row(editor: &Editor, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let commands = editor
            .session
            .studio()
            .zip(editor.session.drawing())
            .map(|(studio, drawing)| studio.commands(drawing, &editor.selection))
            .unwrap_or_default();
        let buttons = commands.into_iter().map(|command| {
            // an upper-case key is with Shift
            let label = match command.key {
                Some(key) if key.chars().any(char::is_uppercase) => {
                    format!("{} (⇧{key})", command.label)
                }
                Some(key) => format!("{} ({})", command.label, key.to_uppercase()),
                None => command.label.clone(),
            };
            let id = command.id.clone();
            tag_button(
                theme,
                SharedString::from(format!("command-{}", command.id)),
                label,
                false,
                cx.listener(move |this, _, window, cx| this.run_command(&id, window, cx)),
            )
        });
        div()
            .flex()
            .flex_wrap()
            .gap(px(5.))
            .children(buttons)
            .child(tag_button(
                theme,
                "command-delete",
                t(Key::Delete),
                false,
                cx.listener(|this, _, window, cx| this.remove(window, cx)),
            ))
            .into_any_element()
    }

    fn field_row(
        editor: &Editor,
        field: &Field,
        project: Option<&(Names, Names)>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = div()
            .max_w_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_color(theme.text_tertiary)
            .child(tf(Key::FieldLabel, &[("label", &field.label)]))
            // the plan's "Value (siunitx)": what's typed goes in as \qty
            .when(field.kind == FieldKind::Value, |d| {
                d.child(tag(theme, "siunitx", false))
            });
        let id = field.id.clone();
        let control: AnyElement = match &field.kind {
            FieldKind::Text | FieldKind::Value | FieldKind::Number => {
                let Some(input) = editor.fields.iter().find(|f| f.id == field.id) else {
                    return div().into_any_element();
                };
                div()
                    .w_full()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.bg_code_border)
                    .bg(theme.bg_code)
                    .font_family(editor_font_family())
                    .text_size(px(11.5))
                    .child(Input::new(&input.input).appearance(false))
                    .into_any_element()
            }
            FieldKind::Choice(options) => {
                let labels: Vec<SharedString> =
                    options.iter().map(|(_, l)| l.clone().into()).collect();
                let values: Vec<String> = options.iter().map(|(v, _)| v.clone()).collect();
                let chosen = values.iter().position(|v| *v == field.value.text());
                let view = cx.entity().downgrade();
                div()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_panel)
                    .child(choice_menu(
                        SharedString::from(format!("field-{id}")),
                        theme,
                        labels,
                        chosen,
                        move |ix, window, cx| {
                            let Some(value) = values.get(ix).cloned() else {
                                return;
                            };
                            let id = id.clone();
                            let _ = view.update(cx, |this, cx| {
                                this.field_typed(&id, &FieldValue::Text(value), window, cx);
                            });
                        },
                    ))
                    .into_any_element()
            }
            FieldKind::Toggle => {
                let on = field.value == FieldValue::On(true);
                let view = cx.entity().downgrade();
                toggle(
                    SharedString::from(format!("field-{id}")),
                    on,
                    field.label.clone(),
                    move |on, window, cx| {
                        let id = id.clone();
                        let on = *on;
                        let _ = view.update(cx, |this, cx| {
                            this.field_typed(&id, &FieldValue::On(on), window, cx);
                        });
                    },
                )
                .into_any_element()
            }
        };
        let row = div().flex().gap(px(6.)).text_size(px(11.5));
        // a choice too long to sit beside its label goes under it, so nothing leaves the panel
        let chosen = match &field.kind {
            FieldKind::Choice(options) => options
                .iter()
                .find(|(value, _)| *value == field.value.text())
                .map_or(0, |(_, label)| label.chars().count()),
            _ => 0,
        };
        let beside = match field.kind {
            FieldKind::Toggle => true,
            FieldKind::Choice(_) => field.label.chars().count() + chosen <= 22,
            _ => false,
        };
        let row = if beside {
            row.flex_wrap()
                .items_center()
                .justify_between()
                .child(label)
                .child(control)
                .into_any_element()
        } else {
            row.flex_col()
                .gap(px(3.))
                .child(label)
                .child(div().flex().max_w_full().overflow_hidden().child(control))
                .into_any_element()
        };
        // a Symbol sets row says what it adds and whether that clashes with the preamble (DC24)
        match field.id.strip_prefix("set:") {
            Some(set) => div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(row)
                .child(Self::set_note(editor, set, project, theme))
                .into_any_element(),
            None => row,
        }
    }

    /// A Symbol sets row's note under it: what the set adds and its state, then a clash's reason.
    fn set_note(
        editor: &Editor,
        set: &str,
        project: Option<&(Names, Names)>,
        theme: &SpectrumTheme,
    ) -> Div {
        let in_use = editor
            .session
            .studio()
            .zip(editor.session.drawing())
            .is_some_and(|(s, d)| s.sets_in_use(d).iter().any(|u| u == set));
        let (note, clash) = set_status(set, in_use, project.map(|(p, l)| (p, l)));
        let hint = |text: String, error: bool| {
            div()
                .text_size(px(10.5))
                .text_color(if error {
                    theme.red
                } else {
                    theme.text_tertiary
                })
                .child(text)
        };
        let error = clash.as_ref().is_some_and(|c| !c.fixed);
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(hint(note, error))
            .children(clash.map(|c| hint(c.message.to_owned(), !c.fixed)))
    }

    pub(super) fn inspector(
        editor: &Editor,
        project: Option<&(Names, Names)>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let studio = editor.session.studio().map(|s| s.id());
        let hue = theme
            .toolbar(studio.unwrap_or(StudioId::Graphs).slot())
            .text;
        let mut panel = div()
            .id("composer-inspector")
            .w(px(INSPECTOR_WIDTH))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .border_l_1()
            .border_color(theme.border)
            .bg(theme.bg_app);
        // a plot's data can come from a table in the project's documents (DC43)
        if editor
            .session
            .studio()
            .is_some_and(|s| s.id() == StudioId::Plots)
        {
            panel = panel.child(
                PillButton::secondary("import-table", t(Key::ImportTable))
                    .icon(SpectrumIcon::Table)
                    .disabled(!editor.session.can_draw())
                    .on_click(cx.listener(|this, _, _, cx| this.open_import_table(cx))),
            );
        }
        match editor.inspected() {
            Some(inspector) => {
                let title = if editor.selection.is_empty() {
                    t(Key::DrawingStyle).to_owned()
                } else {
                    tf(
                        Key::SelectedHeading,
                        &[("name", &inspector.title.to_uppercase())],
                    )
                };
                panel = panel.child(heading(hue, title));
                if editor.session.can_draw() {
                    let mut last_fold = None;
                    for field in &inspector.fields {
                        let open = field
                            .fold
                            .is_none_or(|fold| fold_open(editor, fold, &inspector.fields));
                        if let Some(fold) = field.fold.filter(|_| field.fold != last_fold) {
                            panel = panel.child(Self::fold_row(fold, open, theme, cx));
                        }
                        last_fold = field.fold;
                        if open {
                            panel = panel.child(Self::field_row(editor, field, project, theme, cx));
                        }
                    }
                    if !editor.selection.is_empty() {
                        panel = panel.child(Self::command_row(editor, theme, cx));
                    }
                }
            }
            None => {
                panel = panel.child(heading(hue, t(Key::NothingSelected))).child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_tertiary)
                        .child(t(Key::ClickAPart)),
                );
            }
        }
        // what the code has that the canvas doesn't draw, kept verbatim
        let raw = editor.session.raw_lines();
        if raw > 0 {
            panel = panel.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary)
                    .child(if raw == 1 {
                        t(Key::RawLinePreserved).to_owned()
                    } else {
                        tf(Key::RawLinesPreserved, &[("n", &raw)])
                    }),
            );
        }
        let shown = editor.session.studio().zip(editor.session.drawing());
        if let Some(status) = shown.as_ref().and_then(|(s, d)| s.status(d)) {
            panel = panel.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary)
                    .child(status),
            );
        }
        let output = shown.map_or("", |(s, d)| s.output(d));
        panel.child(
            div()
                .mt_auto()
                .pt(px(6.))
                .border_t_1()
                .border_color(theme.border)
                .text_size(px(10.5))
                .text_color(theme.text_tertiary)
                .child(tf(Key::Output, &[("output", &output)])),
        )
    }
}
