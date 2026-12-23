//! The two panels beside the canvas (Blueprint 9): the studio's palette on the left (the tool
//! switch, Find a part…, the parts by group) and the inspector on the right (`SELECTED: …` and its
//! rows, or the drawing's own style when nothing is selected).

use super::canvas::{CanvasColours, paint_glyph};
use super::import_table::{DataFile, data_files};
use super::widgets::{alpha, heading, hex, tag, tag_button};
use super::{ComposerView, Editor, FieldInput};
use crate::draw::sets::{Names, set_status};
use crate::i18n::{t, tf};
use crate::scene::Paint;
use crate::studio::{Field, FieldKind, FieldValue, Inspector, Part, SETS_FOLD, StudioId};
use crate::studios::kit::{colour_paint, typed_colour};
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, Hsla, IntoElement, MouseButton, ParentElement,
    SharedString, Styled, Subscription, Window, canvas, div, prelude::*, px,
};
use spectrum_editor::keymap;
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use spectrum_ui::i18n::diagram::Key;
use spectrum_ui::input::{Input, InputEvent, InputState, Sizable as _, Textarea, TextareaState};
use spectrum_ui::{IconLabel as _, PillButton, SpectrumIcon, choice_menu, toggle};

const PALETTE_WIDTH: f32 = 208.;
const INSPECTOR_WIDTH: f32 = 196.;
/// Two ends of a range, or two sides, on one row.
const PAIRS: [(&str, &str); 6] = [
    ("from", "to"),
    ("at", "to"),
    ("yFrom", "yTo"),
    ("xmin", "xmax"),
    ("ymin", "ymax"),
    ("width", "height"),
];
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
    let shown = editor.session.studio().zip(editor.session.drawing());
    let by_itself = || shown.and_then(|(s, d)| s.opens_fold(d, &editor.selection));
    editor.folds.get(fold).copied().or_else(by_itself).unwrap_or_else(|| {
        fields.iter().filter(|f| f.fold == Some(fold)).any(|f| {
            matches!((&f.kind, &f.value), (FieldKind::Text | FieldKind::Value | FieldKind::Choice(_) | FieldKind::Colour(_), FieldValue::Text(t)) if !t.is_empty())
        })
    })
}

fn typed(kind: &FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Text
            | FieldKind::Value
            | FieldKind::Number
            | FieldKind::Lines
            | FieldKind::Colour(_)
            | FieldKind::File
    )
}

/// Picked from a menu.
fn options_shown(kind: &FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Choice(_) | FieldKind::Colour(_) | FieldKind::File | FieldKind::Column { .. }
    )
}

/// A data file with no header names its columns by their place.
fn column_name(column: &str) -> String {
    match column.parse::<usize>() {
        Ok(n) => tf(Key::ColumnN, &[("n", &(n + 1))]),
        Err(_) => column.to_owned(),
    }
}

/// What a colour's box and well hold: nothing where several items differ.
fn colour_text(field: &Field) -> String {
    typed_colour(&field.value.text()).unwrap_or_default()
}

fn colour_of(value: &str) -> Option<Hsla> {
    match (value.is_empty(), colour_paint(value)) {
        (false, Paint::Rgb(r, g, b)) => {
            let [r, g, b] = [r, g, b].map(u32::from);
            Some(gpui_kit::rgb((r << 16) | (g << 8) | b).into())
        }
        _ => None,
    }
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
        let mut areas = Vec::new();
        let mut wells = Vec::new();
        let mut subscriptions = Vec::new();
        let data = fields.iter().any(|f| f.kind == FieldKind::File);
        let shown = editor.session.studio().zip(editor.session.drawing());
        let hints: Vec<&'static str> = fields
            .iter()
            .map(|f| shown.map_or("", |(s, d)| s.hint(d, &editor.selection, &f.id).placeholder))
            .collect();
        for (field, placeholder) in fields.into_iter().zip(hints) {
            let id = field.id.clone();
            let mut value = field.value.text();
            let mut placeholder = placeholder;
            match &field.kind {
                FieldKind::File => continue,
                FieldKind::Lines => {
                    let (area, heard) = Self::area(&id, value, window, cx);
                    subscriptions.push(heard);
                    areas.push((id, area));
                    continue;
                }
                FieldKind::Colour(_) => {
                    value = colour_text(field);
                    placeholder = "blue!15";
                    let (well, heard) = Self::well(&id, &value, window, cx);
                    subscriptions.push(heard);
                    wells.push((id.clone(), well));
                }
                _ => {}
            }
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
            });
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
                        (
                            FieldKind::Colour(_),
                            InputEvent::PressEnter { .. } | InputEvent::Blur,
                        ) => {
                            this.colour_typed(&id, &text, window, cx);
                            return;
                        }
                        (FieldKind::Colour(_), InputEvent::Change) => {
                            if let Some(field) = this.boxed(&id) {
                                field.typed = typed_colour(&text);
                                // leaving the box says it changed, as it was
                                field.refused = field.refused.take().filter(|r| *r == text);
                            }
                            return;
                        }
                        // until then it waits for whatever reads the drawing first (a save)
                        (FieldKind::Value, InputEvent::Change) => {
                            if let Some(field) = this.boxed(&id) {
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
                refused: None,
            });
        }
        if data {
            self.look_for_data(cx);
        }
        if let Some(editor) = self.editor_mut() {
            editor.fields = inputs;
            editor.areas = areas;
            editor.wells = wells;
            editor.fields_of.clone_from(&editor.selection);
            editor.fields_for = key;
            editor.field_subscriptions = subscriptions;
        }
    }

    fn boxed(&mut self, id: &str) -> Option<&mut FieldInput> {
        let fields = &mut self.editor_mut()?.fields;
        fields.iter_mut().find(|f| f.id == id)
    }

    /// A box of several lines for a field, and what hears it.
    fn area(
        id: &str,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<TextareaState>, Subscription) {
        let area = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .default_value(value)
        });
        let at = id.to_owned();
        let heard = cx.subscribe_in(
            &area,
            window,
            move |this, area, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = FieldValue::Text(area.read(cx).value().to_string());
                    this.field_typed(&at, &text, window, cx);
                }
            },
        );
        (area, heard)
    }

    /// A colour's well, the kit's own picker, and what hears it.
    fn well(
        id: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<ColorPickerState>, Subscription) {
        let well = cx.new(|cx| {
            let state = ColorPickerState::new(window, cx);
            match colour_of(value) {
                Some(colour) => state.default_value(colour),
                None => state,
            }
        });
        let at = id.to_owned();
        let heard = cx.subscribe_in(
            &well,
            window,
            move |this, _, event: &ColorPickerEvent, window, cx| {
                // a line has no see-through colours here: xcolor mixes with white
                let ColorPickerEvent::Change(colour) = event;
                let text = colour.map(hex).unwrap_or_default();
                this.field_typed(&at, &FieldValue::Text(text), window, cx);
            },
        );
        (well, heard)
    }

    /// Before anything reads the drawing: a value still being typed in the inspector is in it.
    pub(super) fn take_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor_mut().is_some_and(Editor::take_typed) {
            self.changed(window, cx);
        }
    }

    /// Lists the project's data files, off the UI thread.
    fn look_for_data(&mut self, cx: &mut Context<Self>) {
        let root = self.options.root.clone();
        let looking = cx.background_spawn(async move { data_files(&root) });
        let task = cx.spawn(async move |this, cx| {
            let files = looking.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(editor) = this.editor_mut() {
                    editor.data = Some(files);
                }
                cx.notify();
            });
        });
        if let Some(editor) = self.editor_mut() {
            editor.data_task = Some(task);
        }
    }

    /// A colour's box was left: what is typed is taken, or refused with a note under it.
    fn colour_typed(&mut self, id: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let was = editor.inspected();
        let was = was.and_then(|i| i.fields.into_iter().find(|f| f.id == id));
        let colour = typed_colour(text);
        if let Some(field) = editor.fields.iter_mut().find(|f| f.id == id) {
            field.refused = colour.is_none().then(|| text.to_owned());
        }
        match (colour, was) {
            // the box is empty where several items differ: leaving it must not clear them
            (Some(colour), Some(was)) if colour != colour_text(&was) => {
                self.field_typed(id, &FieldValue::Text(colour), window, cx);
            }
            _ => cx.notify(),
        }
    }

    /// Sets a field, then has every other box say what its own holds now (another kind of series
    /// brings its formula, a swatch its colour).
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
            taken.refused = None;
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
        let now = editor.inspected().map_or_else(Vec::new, |i| i.fields);
        for f in now {
            let colour = matches!(f.kind, FieldKind::Colour(_));
            if f.id == field && !(colour || f.kind == FieldKind::Value) {
                continue;
            }
            let holds = if colour {
                colour_text(&f)
            } else {
                f.value.text()
            };
            let Some(editor) = self.editor() else {
                return;
            };
            let boxed = editor.fields.iter().find(|b| b.id == f.id);
            let boxed = boxed.filter(|b| b.typed.is_none()).map(|b| b.input.clone());
            let area = editor.areas.iter().find(|(id, _)| *id == f.id);
            let area = area.map(|(_, area)| area.clone());
            let well = editor.wells.iter().find(|(id, _)| *id == f.id);
            let well = well.map(|(_, well)| well.clone());
            if let Some(input) = boxed.filter(|i| i.read(cx).value().as_ref() != holds) {
                input.update(cx, |state, cx| state.set_value(holds.clone(), window, cx));
            }
            if let Some(area) = area.filter(|a| a.read(cx).value().as_ref() != holds) {
                area.update(cx, |state, cx| state.set_value(holds.clone(), window, cx));
            }
            if let Some((well, colour)) = well.zip(colour_of(&holds))
                && well.read(cx).value().map(hex) != Some(hex(colour))
            {
                well.update(cx, |state, cx| state.set_value(colour, window, cx));
            }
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
        let focus = theme.accent;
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
            .tab_index(0)
            .aria_button(part.label.clone())
            .focus_visible(move |s| s.border_color(focus))
            .cursor_pointer()
            .hover(|s| s.border_color(hue))
            .text_size(px(10.5))
            .text_color(theme.text_secondary)
            .children(drawing)
            .child(
                div()
                    .w_full()
                    .text_center()
                    // what tells two parts apart is often the end of the name
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(part.label.clone()),
            )
            .tooltip(spectrum_ui::tip(part.label.clone()))
            .on_click(cx.listener(move |this, _, window, cx| this.pick_tool(&tool, window, cx)))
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
        let focus = theme.accent;
        // more than three side by side have no room for their names
        let columns = u16::try_from(tools.len().clamp(1, 3)).unwrap_or(1);
        div()
            .grid()
            .grid_cols(columns)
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
                    .min_w_0()
                    .py(px(2.))
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .tab_index(0)
                    .aria_button(label.clone())
                    .aria_selected(on)
                    .focus_visible(move |s| s.border_color(focus))
                    .rounded(px(5.))
                    .text_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme.bg_panel))
                    .text_color(if on { theme.text } else { theme.text_secondary })
                    .child(label)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.pick_tool(&id, window, cx)),
                    )
            }))
    }

    /// The parts column: none where the tab has no parts and no tools (a gate, a Mohr's circle).
    pub(super) fn palette(
        &self,
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = div()
            .id("composer-palette")
            .debug_selector(|| "composer-palette".into())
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
        let (studio, drawing) = (editor.session.studio()?, editor.session.drawing()?);
        let tools = studio.tools(editor.studio_tab);
        let groups = studio.palette(drawing, editor.studio_tab);
        if tools.is_empty() && groups.is_empty() {
            return None;
        }
        let slot = studio.id().slot();
        let hue = theme.toolbar(slot).text;
        // glyphs are drawn in the panel's own colours, whatever the canvas's
        let colours = CanvasColours::new(theme, theme.is_dark(), slot, cx);
        let editable = editor.session.can_draw();

        let switch = (!tools.is_empty()).then(|| self.tool_switch(editor, tools, theme, cx));

        let query = editor.find.read(cx).value().trim().to_lowercase();
        // the switch and the search stay put; the parts scroll between them and Symbol sets…
        // a plot has no parts to find
        let find = (!groups.is_empty()).then(|| {
            div()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .text_size(px(11.5))
                .child(Input::new(&editor.find).appearance(false))
        });
        let panel = panel.children(switch).children(find);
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
            let panel = panel.child(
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
            return Some(panel.into_any_element());
        }
        Some(panel.into_any_element())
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
        let focus = theme.accent;
        div()
            .id(SharedString::from(format!("fold-{fold}")))
            .tab_index(0)
            .role(gpui_kit::Role::Button)
            .aria_expanded(open)
            .focus_visible(move |s| s.border_color(focus))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .flex()
            // the arrow stays with the first line of a heading of two
            .items_start()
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
                SharedString::from(format!("command-{id}")),
                label,
                false,
                cx.listener(move |this, _, window, cx| {
                    this.rest();
                    this.run_command(&id, window, cx);
                }),
            )
            // a long one takes a second line
            .max_w_full()
        });
        // a plot's axes are picked for their fields, and can't go
        let shown = editor.session.studio().zip(editor.session.drawing());
        let goes = shown.is_some_and(|(studio, drawing)| {
            studio.items(drawing).is_empty()
                || studio.remove(&mut drawing.clone(), &editor.selection)
        });
        let delete = tag_button(
            theme,
            "command-delete",
            t(Key::Delete),
            false,
            cx.listener(|this, _, window, cx| this.remove(window, cx)),
        );
        div()
            .flex()
            .flex_wrap()
            .gap(px(5.))
            .children(buttons)
            .children((goes && !editor.selection.is_empty()).then_some(delete))
            .into_any_element()
    }

    /// The drawing's parts in a menu, for one that is hard to click or draws nothing yet, over what
    /// can be added to it.
    fn items_menu(
        editor: &Editor,
        items: Vec<(String, String)>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (ids, names): (Vec<String>, Vec<String>) = items.into_iter().unzip();
        let chosen = match editor.selection.as_slice() {
            [] => Some(0),
            [id] => ids.iter().position(|i| i == id),
            _ => None,
        };
        let view = cx.entity().downgrade();
        let menu = choice_menu(
            "inspector-items",
            theme,
            names.into_iter().map(SharedString::from).collect(),
            chosen,
            move |ix, window, cx| {
                let picked: Vec<String> = ids
                    .get(ix)
                    .filter(|id| !id.is_empty())
                    .cloned()
                    .into_iter()
                    .collect();
                let _ = view.update(cx, |this, cx| {
                    this.take_typed(window, cx);
                    this.select(&picked, cx);
                });
            },
        );
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(Self::menu_box(theme, menu))
            .child(Self::command_row(editor, theme, cx))
            .into_any_element()
    }

    fn menu_box(theme: &SpectrumTheme, menu: impl IntoElement) -> Div {
        div()
            .max_w_full()
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .child(menu)
    }

    /// A field's box, in the code's own type.
    fn text_box(theme: &SpectrumTheme, input: impl IntoElement) -> Div {
        div()
            .w_full()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.bg_code_border)
            .bg(theme.bg_code)
            .font_family(editor_font_family())
            .text_size(px(11.5))
            .child(input)
    }

    /// A small line under a field.
    fn note(theme: &SpectrumTheme, text: String, error: bool) -> Div {
        div()
            .text_size(px(10.5))
            .text_color(if error {
                theme.red_text()
            } else {
                theme.text_tertiary
            })
            .child(text)
    }

    /// The menu a field picks from: its options and the one it has. A data file and its columns
    /// are the project's.
    fn options_of(editor: &Editor, field: &Field) -> Option<Vec<(String, String)>> {
        let known = editor.data.as_deref().unwrap_or_default();
        let mut options: Vec<(String, String)> = match &field.kind {
            FieldKind::Choice(options) | FieldKind::Colour(options) => {
                return Some(options.clone());
            }
            FieldKind::File => known
                .iter()
                .map(|f| (f.path.clone(), f.path.clone()))
                .collect(),
            FieldKind::Column { file, optional } => {
                let none = optional.then(|| (String::new(), t(Key::NoColumn).to_owned()));
                let columns = known.iter().find(|f| f.path == *file);
                let columns = columns.map_or(&[][..], |f| f.columns.as_slice());
                let named = columns.iter().map(|c| (c.clone(), column_name(c)));
                none.into_iter().chain(named).collect()
            }
            _ => return None,
        };
        // one that has gone from the project still says what it was
        let value = field.value.text();
        if !value.is_empty() && !options.iter().any(|(v, _)| *v == value) {
            options.push((value.clone(), value));
        }
        Some(options)
    }

    /// What is under a field: what the studio says of it, and what the frame knows about it.
    fn notes(editor: &Editor, field: &Field, theme: &SpectrumTheme) -> Vec<Div> {
        let shown = editor.session.studio().zip(editor.session.drawing());
        let hint = shown.map(|(s, d)| s.hint(d, &editor.selection, &field.id).note);
        let mut notes: Vec<Div> = hint
            .filter(|note| !note.is_empty())
            .map(|note| Self::note(theme, note, false))
            .into_iter()
            .collect();
        let boxed = editor.fields.iter().find(|f| f.id == field.id);
        if boxed.is_some_and(|f| f.refused.is_some()) {
            notes.push(Self::note(theme, t(Key::NotAColour).into(), true));
        }
        if let (FieldKind::File, Some(files)) = (&field.kind, &editor.data) {
            let path = field.value.text();
            let chosen = files.iter().find(|f: &&DataFile| f.path == path);
            if files.is_empty() {
                notes.push(Self::note(theme, t(Key::NoDataFiles).into(), false));
            } else if chosen.is_some_and(|f| f.columns.is_empty()) {
                notes.push(Self::note(theme, t(Key::NoColumns).into(), true));
            }
        }
        notes
    }

    /// What was changed so far is an undo step of its own, before a click that makes another: typing
    /// rests for a moment first, a click doesn't.
    pub(super) fn rest(&mut self) {
        if let Some(editor) = self.editor_mut() {
            editor.session.commit();
        }
    }

    /// An option picked in a field's menu. A .csv split by semicolons has its separator set with it.
    pub(super) fn option_picked(
        &mut self,
        field: &Field,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rest();
        let data = self.editor().and_then(|e| e.data.as_ref());
        let split = field.kind == FieldKind::File
            && data.is_some_and(|d| d.iter().any(|f| f.path == value && f.semicolons));
        self.field_typed(&field.id, &FieldValue::Text(value), window, cx);
        if split {
            let semicolon = FieldValue::Text("semicolon".into());
            self.field_typed("sep", &semicolon, window, cx);
        }
    }

    fn field_label(field: &Field, theme: &SpectrumTheme) -> Div {
        div()
            .max_w_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_color(theme.text_tertiary)
            // in a box of its own, the words wrap when the row is short
            .child(div().min_w_0().child(if field.label.ends_with('=') {
                field.label.clone()
            } else {
                tf(Key::FieldLabel, &[("label", &field.label)])
            }))
            // the plan's "Value (siunitx)": what's typed goes in as \qty
            .when(field.kind == FieldKind::Value, |d| {
                d.child(tag(theme, "siunitx", false))
            })
    }

    /// The switch of a field that is on or off.
    fn switch(field: &Field, cx: &mut Context<Self>) -> AnyElement {
        let id = field.id.clone();
        let view = cx.entity().downgrade();
        toggle(
            SharedString::from(format!("field-{id}")),
            field.value == FieldValue::On(true),
            field.label.clone(),
            move |on, window, cx| {
                let on = *on;
                let _ = view.update(cx, |this, cx| {
                    this.rest();
                    this.field_typed(&id, &FieldValue::On(on), window, cx);
                });
            },
        )
        .into_any_element()
    }

    fn field_row(
        editor: &Editor,
        field: &Field,
        project: Option<&(Names, Names)>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = Self::field_label(field, theme);
        let id = field.id.clone();
        let options = Self::options_of(editor, field);
        let chosen = options.as_ref().and_then(|options| {
            let value = field.value.text();
            options.iter().position(|(v, _)| *v == value)
        });
        // a choice too long to sit beside its label goes under it, so nothing leaves the panel
        let named = options.as_ref().zip(chosen).map(|(o, ix)| &o[ix].1);
        let length = named.map_or(0, |name| name.chars().count());
        let menu = options.map(|options| {
            let (values, labels): (Vec<String>, Vec<String>) = options.into_iter().unzip();
            let view = cx.entity().downgrade();
            let field = field.clone();
            let menu = choice_menu(
                SharedString::from(format!("field-{id}")),
                theme,
                labels.into_iter().map(SharedString::from).collect(),
                chosen,
                move |ix, window, cx| {
                    let Some(value) = values.get(ix).cloned() else {
                        return;
                    };
                    let _ = view.update(cx, |this, cx| {
                        this.option_picked(&field, value, window, cx);
                    });
                },
            );
            Self::menu_box(theme, menu).into_any_element()
        });
        let boxed = editor.fields.iter().find(|f| f.id == field.id);
        let boxed = boxed.map(|f| Self::text_box(theme, Input::new(&f.input).appearance(false)));
        let mut under = None;
        let control: AnyElement = match &field.kind {
            FieldKind::Text | FieldKind::Value | FieldKind::Number => {
                boxed.unwrap_or_else(div).into_any_element()
            }
            FieldKind::Lines => {
                let Some((_, area)) = editor.areas.iter().find(|(id, _)| *id == field.id) else {
                    return div().into_any_element();
                };
                Self::text_box(theme, Textarea::new(area).appearance(false)).into_any_element()
            }
            FieldKind::Choice(_)
            | FieldKind::File
            | FieldKind::Column { .. }
            | FieldKind::Colour(_) => {
                let well = editor.wells.iter().find(|(id, _)| *id == field.id);
                under = well.zip(boxed).map(|((_, well), input)| {
                    let well = ColorPicker::new(well)
                        .small()
                        .accessibility_label(t(Key::AnyColour));
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(well)
                        .child(input.flex_1().min_w_0())
                });
                menu.unwrap_or_else(|| div().into_any_element())
            }
            FieldKind::Toggle => Self::switch(field, cx),
        };
        let row = div().flex().gap(px(6.)).text_size(px(11.5));
        let beside = options_shown(&field.kind) && field.label.chars().count() + length <= 22;
        let row = if field.kind == FieldKind::Toggle {
            // a long label takes a second line, and the switches stay under one another
            row.items_center()
                .justify_between()
                .child(label.min_w_0())
                .child(div().flex_none().child(control))
                .into_any_element()
        } else if beside {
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
        let notes = Self::notes(editor, field, theme);
        let row = if under.is_some() || !notes.is_empty() {
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(row)
                .children(under)
                .children(notes)
                .into_any_element()
        } else {
            row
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
        let hint = |text: String, error: bool| Self::note(theme, text, error);
        let error = clash.as_ref().is_some_and(|c| !c.fixed);
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(hint(note, error))
            .children(clash.map(|c| hint(c.message.to_owned(), !c.fixed)))
    }

    /// The fields one under another, each fold under its line, the two ends of a range side by side.
    fn rows(
        editor: &Editor,
        all: &[Field],
        project: Option<&(Names, Names)>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        let mut last_fold = None;
        let mut fields = all.iter().peekable();
        while let Some(field) = fields.next() {
            let open = field.fold.is_none_or(|fold| fold_open(editor, fold, all));
            if let Some(fold) = field.fold.filter(|_| field.fold != last_fold) {
                rows.push(Self::fold_row(fold, open, theme, cx).into_any_element());
            }
            last_fold = field.fold;
            if !open {
                continue;
            }
            let row = Self::field_row(editor, field, project, theme, cx);
            let ends = |next: &&Field| PAIRS.contains(&(field.id.as_str(), next.id.as_str()));
            rows.push(match fields.next_if(ends) {
                Some(other) => {
                    let other = Self::field_row(editor, other, project, theme, cx);
                    let half = |row| div().flex_1().min_w_0().child(row);
                    div()
                        .flex()
                        .items_end()
                        .gap(px(6.))
                        .child(half(row))
                        .child(half(other))
                        .into_any_element()
                }
                None => row,
            });
        }
        rows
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
            .debug_selector(|| "composer-inspector".into())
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
        let items = editor
            .session
            .studio()
            .zip(editor.session.drawing())
            .filter(|_| editor.session.can_draw())
            .map_or_else(Vec::new, |(studio, drawing)| studio.items(drawing));
        let listed = !items.is_empty();
        if listed {
            panel = panel.child(Self::items_menu(editor, items, theme, cx));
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
                    panel =
                        panel.children(Self::rows(editor, &inspector.fields, project, theme, cx));
                    if !listed && !editor.selection.is_empty() {
                        panel = panel.child(Self::command_row(editor, theme, cx));
                    }
                }
            }
            None => {
                panel = panel.child(heading(hue, t(Key::NothingSelected))).child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_tertiary)
                        .child(t(if editor.has_parts() {
                            Key::ClickAPart
                        } else {
                            Key::ClickAPartHere
                        })),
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
