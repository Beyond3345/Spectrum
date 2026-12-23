//! What a studio plugs into the composer's frame (sessions 9c–9e build the five; `studios::graphs`
//! is the worked example). A studio is pure: it turns a drawing's model into code and back, into a
//! [`Scene`] for the canvas, and answers the canvas's gestures and the inspector's fields. The
//! frame owns everything else: the window, the file and its last line, Draw ↔ Code, undo, the
//! canvas (pan, zoom, grid, snapping, selection, minimap), the palette and inspector panels, the
//! preview, export, Insert and Delete.
//!
//! Rules every studio keeps:
//! - A drawing's model stays 2.8's JSON for its mode, so 2.8 files open and 2.8 still reads ours.
//! - `to_code` of an untouched 2.8 model writes 2.8's text; the frame never saves a file that
//!   wasn't changed, so differences only show after an edit.
//! - Every name and letter written into a figure is an inspector field ([`FieldKind::Text`]) with
//!   the course notes' default; every typed value is a [`FieldKind::Value`] (siunitx by default).

use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::scene::{Gesture, GridSpec, Scene};
use serde_json::{Map, Value};
use spectrum_core::settings::AppSettings;
use spectrum_theme::ToolbarSlot;
use std::sync::Arc;

/// The five studios 3.0.0 keeps (Blueprint 9), which 2.8's nine modes open in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StudioId {
    Circuits,
    Structures,
    Maths,
    Plots,
    Graphs,
}

impl StudioId {
    pub const ALL: [Self; 5] = [
        Self::Circuits,
        Self::Structures,
        Self::Maths,
        Self::Plots,
        Self::Graphs,
    ];

    /// Its name in the UI's language.
    pub fn name(self) -> &'static str {
        use spectrum_ui::i18n::diagram::Key;
        crate::i18n::t(match self {
            Self::Circuits => Key::StudioCircuits,
            Self::Structures => Key::StudioStructures,
            Self::Maths => Key::StudioMaths,
            Self::Plots => Key::StudioPlots,
            Self::Graphs => Key::StudioGraphs,
        })
    }

    /// Its calm hue: the plan's chips (Blueprints 9A–9E) are these toolbar pastels.
    pub const fn slot(self) -> ToolbarSlot {
        match self {
            Self::Circuits => ToolbarSlot::Jyutping,
            Self::Structures => ToolbarSlot::Insights,
            Self::Maths => ToolbarSlot::Grammar,
            Self::Plots => ToolbarSlot::Assistant,
            Self::Graphs => ToolbarSlot::Tools,
        }
    }

    /// The studio a 2.8 mode's drawings open in (`mode`: [`Drawing::mode`]; the Form mode's presets
    /// go where the plan sends each).
    pub fn for_mode(mode: &str, model: &Value) -> Option<Self> {
        Some(match mode {
            "circuitikz" => Self::Circuits,
            "structures" => Self::Structures,
            "vectors" | "tikz-cd" => Self::Maths,
            "pgfplots" => Self::Plots,
            // every Typst drawing has fletcher's mode: a circuit's model (Zap) is told by its parts
            "fletcher" if model.get("elements").is_some_and(Value::is_array) => Self::Circuits,
            "tikz" | "fletcher" | "mermaid" => Self::Graphs,
            "form" => match model.get("preset").and_then(Value::as_str)? {
                "mohr" | "gate" | "manometer" | "tank" | "floating" => Self::Structures,
                "conic" | "transformation" | "venn" => Self::Maths,
                // 2.8's development-only Form test
                _ => Self::Graphs,
            },
            _ => return None,
        })
    }
}

/// The defaults in Settings › Diagram composer that a new drawing copies into its style, so
/// changing one never redraws a figure.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposerDefaults {
    /// `tension` or `positive`.
    pub moments: String,
    /// `down`, `clockwise-above` or `up`.
    pub mohr_shear: String,
    /// Values as siunitx's `\qty` and units as `\unit` (on unless switched off).
    pub si_units: bool,
    /// A structure's force diagrams: `{axial, shear, moment}` → `{on, fill, opacity}`; null for 2.8's.
    pub diagrams: Value,
    /// `bold`, `vec`, `arrow` or `vv`.
    pub vector_notation: String,
}

impl ComposerDefaults {
    pub fn from_settings(settings: &AppSettings) -> Self {
        Self {
            moments: word(&settings.composer_moments),
            mohr_shear: word(&settings.composer_mohr_shear),
            si_units: settings.composer_si_units,
            diagrams: settings.composer_diagrams.clone(),
            vector_notation: word(&settings.composer_vector_notation),
        }
    }
}

impl Default for ComposerDefaults {
    fn default() -> Self {
        Self::from_settings(&AppSettings::default())
    }
}

/// A settings choice as the word 2.8's settings file keeps.
fn word<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// What a writer needs besides the drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeContext {
    /// The project's Typst version (a fletcher import line follows it); empty for the built-in.
    pub typst_version: String,
}

/// Where a block of hand-written lines goes back when the drawing is written again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Before `\begin{document}` (the frame's, for TikZ).
    Preamble,
    /// After `\end{document}` or the picture (the frame's).
    End,
    /// The studio's own place: an element's id it follows, `""` for the start of the picture, or
    /// any key the studio's `parse` and `to_code` agree on.
    In(String),
    /// The lines of the element with this id as they were typed, spacing and all, where the canvas
    /// draws them: written in place of the studio's own while they still say the same.
    As(String),
}

/// Lines a studio's `parse` didn't read, kept verbatim (N21): whole lines with their line breaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawBlock {
    pub anchor: Anchor,
    pub text: String,
}

/// How many lines the blocks keep that the canvas doesn't draw, for the note that says so.
pub fn raw_lines(raw: &[RawBlock]) -> usize {
    raw.iter()
        .filter(|b| !matches!(b.anchor, Anchor::As(_)))
        .map(|b| b.text.lines().count())
        .sum()
}

/// Code read back onto the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub model: Value,
    /// The style the code implies, when it says (a circuit's preset); `None` keeps the drawing's.
    pub style: Option<Map<String, Value>>,
    pub raw: Vec<RawBlock>,
}

/// Code a studio can't read as it stands (an unclosed brace while typing): the canvas keeps its
/// last scene and the frame shows a quiet badge.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ParseError {
    /// 1-based line in the text given to `parse`, when known.
    pub line: Option<usize>,
    pub message: String,
}

impl ParseError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            line: None,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn at(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StudioError {
    /// The model has something this studio doesn't draw (yet): the file opens as code.
    #[error("{0}")]
    Unsupported(String),
    /// The model isn't the shape its mode saves.
    #[error("The drawing's data can't be read: {0}")]
    Model(String),
}

/// A tool on the palette's switch (Blueprint 9's `Select | Wire (W)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub id: String,
    pub label: String,
    /// The shortcut's id in Settings › Diagram composer's tool keys (`diagramWire`, `diagramMember`,
    /// `diagramTruss`, `diagramPoint`, `diagramVector`), answered over the drawing only.
    pub key: Option<&'static str>,
    pub kind: ToolKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    /// Click and drag to select and move.
    Select,
    /// Drag from one item to another: [`Gesture::Connect`].
    Connect,
    /// Click to place: [`Gesture::Place`].
    Place,
    /// Drag from one point to another: [`Gesture::Draw`]; a click alone is a [`Gesture::Place`].
    Draw,
    /// Click point after point, finished with a double-click or Return: [`Gesture::Draw`] with
    /// every point.
    Trace,
}

/// TeX a studio's canvas wants drawn before it can show a drawing as its PDF will: a circuit's
/// symbols in the drawing's style, one page each. The frame compiles it once with the preview's
/// compiler, reads each page's outlines and keeps them (`view/sheets.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// Names the sheet in the cache: the same key is the same TeX.
    pub key: String,
    /// A whole document.
    pub tex: String,
}

/// One page of a [`Sheet`] as TeX drew it: its size and outlines in PDF points from the page's
/// top-left corner, y down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnPage {
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<crate::scene::Shape>,
}

/// A compiled [`Sheet`]: its pages, and the log (what the TeX wrote with `\typeout`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnSheet {
    pub pages: Vec<DrawnPage>,
    pub log: String,
}

/// A part on the palette: a click picks its tool, a click on the canvas places it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The tool id a [`Gesture::Place`] carries.
    pub tool: String,
    pub label: String,
    /// A small drawing of it in a 40 × 16 box; empty shows the label alone.
    pub glyph: Vec<crate::scene::Shape>,
    /// What "Find a part…" also finds it by.
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaletteGroup {
    pub label: String,
    pub parts: Vec<Part>,
}

/// Something to do to the selection: a button in the inspector, and a key over the canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    pub label: String,
    /// A plain key that runs it while the pointer is over the drawing (`r`); upper case is with
    /// Shift (`R`).
    pub key: Option<&'static str>,
}

/// One row of the inspector or the Style menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub id: String,
    pub label: String,
    pub kind: FieldKind,
    pub value: FieldValue,
    /// The fold it sits in ("Voltage, current and more"); `None`: always shown.
    pub fold: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// A name, letter or label, written as typed.
    Text,
    /// A value with its unit: the frame writes what is typed (`10 kΩ`) as siunitx's
    /// `\qty{10}{\kilo\ohm}` unless the drawing's "Write units with siunitx" is off, and passes
    /// siunitx typed in through verbatim.
    Value,
    Number,
    /// One of these, as `(value, label)`.
    Choice(Vec<(String, String)>),
    Toggle,
    /// Text of several lines, taken as it is typed.
    Lines,
    /// A colour: these swatches as `(value, label)`, or any other, picked or typed as `#rrggbb`,
    /// an xcolor name or a mix (`blue!15`).
    Colour(Vec<(String, String)>),
    /// One of the project's data files. The frame lists them.
    File,
    /// A column of a data file, by its name or its number; `optional`: it can be none.
    Column {
        file: String,
        optional: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Text(String),
    Number(f64),
    On(bool),
}

impl FieldValue {
    pub fn text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Number(n) => crate::format::js_number(*n),
            Self::On(on) => on.to_string(),
        }
    }
}

/// The fold of the Style a studio lists a drawing's symbol sets under (a toggle each): the
/// palette then ends with "Symbol sets…", which opens it.
pub const SETS_FOLD: &str = "Symbol sets";

/// What the inspector says about a field besides its label.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldHint {
    /// A line under the field; empty: none.
    pub note: String,
    /// What an empty box says ("Auto").
    pub placeholder: &'static str,
}

/// What's selected, for the inspector panel: Blueprint 9's `SELECTED: RESISTOR` and its rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspector {
    /// "Resistor", "Decision": shown upper-case after `SELECTED:`.
    pub title: String,
    pub fields: Vec<Field>,
}

/// One of the five studios. Every method is pure and cheap enough to call per edit.
pub trait Studio: Send + Sync {
    fn id(&self) -> StudioId;

    /// The header's sub-tabs after the chip (Blueprint 9B's "Beams & Trusses | Mohr's Circle |
    /// Fluid Statics"); fewer than two shows none. The frame keeps which is chosen and passes it to
    /// [`Studio::tools`] and [`Studio::palette`].
    fn tabs(&self) -> Vec<&'static str> {
        Vec::new()
    }

    /// The sub-tab a drawing opens on.
    fn tab_of(&self, _drawing: &Drawing) -> usize {
        0
    }

    /// What the header chip says after the studio's name: "CircuiTikZ", "TikZ", "fletcher".
    fn output(&self, drawing: &Drawing) -> &'static str;

    /// Whether this studio draws the drawing as it stands. `false` and the file opens as code with
    /// its last line kept, as 2.8 opened a drawing from a newer build.
    fn draws(&self, drawing: &Drawing) -> bool;

    /// An empty drawing's model for a 2.8 mode this studio takes (`None`: not one of its modes).
    fn empty_model(&self, mode: &str) -> Option<Value>;

    /// A new drawing's style from Settings' defaults.
    fn new_style(
        &self,
        _defaults: &ComposerDefaults,
        _mode: &str,
        _model: &Value,
    ) -> Map<String, Value> {
        Map::new()
    }

    /// The lowest file version (1 to 5) that keeps everything in the drawing: 2.8's rules for the
    /// mode (`fileFormat.ts`). The frame adds the rules that aren't a mode's (sets, siunitx).
    fn version(&self, _drawing: &Drawing) -> u8 {
        1
    }

    /// The drawing as code. `raw`: what `parse` kept, to go back at its anchors
    /// ([`Anchor::In`] only; the frame writes the others).
    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        context: &CodeContext,
    ) -> Result<DiagramCode, StudioError>;

    /// Hand-written lines are kept as the difference from the picture the drawing writes by itself
    /// (`studios::kit::handwork`), so the frame moves them onto the new picture when the drawing
    /// changes. `false` for a studio whose raw blocks follow its own anchors.
    fn keeps_differences(&self) -> bool {
        false
    }

    /// For a studio whose raw blocks follow its own anchors: `after` and the lines kept beside it
    /// put in order after a change (a name the lines already use, a line that names what has
    /// gone). Returns the ids it had to change, the old and the new.
    fn settle(
        &self,
        _before: &Drawing,
        _after: &mut Drawing,
        _raw: &mut Vec<RawBlock>,
    ) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Code back onto the canvas. `picture` is the standalone document's body for TikZ (between
    /// `\begin{document}` and `\end{document}`) and the whole text for Typst and Mermaid.
    /// `current`: the drawing shown now, for what code doesn't say (a text box's size).
    /// Lines it doesn't read come back as raw blocks; `Err` is for code that can't be read at all.
    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError>;

    /// For a file with no drawing: the mode whose code this looks like (`\begin{circuitikz}`), which
    /// the frame then makes a drawing of with `parse`.
    fn recognises(&self, _picture: &str, _language: DiagramLanguage) -> Option<&'static str> {
        None
    }

    /// The sheets this drawing's canvas wants that it hasn't asked for yet. A studio that asks
    /// keeps what comes back ([`Studio::sheet_drawn`]) and draws with it from then on.
    fn sheets(&self, _drawing: &Drawing) -> Vec<Sheet> {
        Vec::new()
    }

    /// A sheet came back: drawn, or why TeX couldn't draw it (user copy). The frame then asks
    /// for the scene again.
    fn sheet_drawn(&self, _key: &str, _sheet: Result<&DrawnSheet, &str>) {}

    /// Why a symbol this drawing has couldn't be drawn (user copy).
    fn sheets_failed(&self, _drawing: &Drawing) -> Option<String> {
        None
    }

    /// The user asked to try again: what couldn't be drawn is in [`Studio::sheets`] once more.
    fn retry_sheets(&self) {}

    /// The data files this drawing's canvas draws from, as paths from the project's root. The
    /// frame reads each, and again whenever it compiles.
    fn data_files(&self, _drawing: &Drawing) -> Vec<String> {
        Vec::new()
    }

    /// A data file was read, or why it wasn't (user copy). The frame then asks for the scene again.
    fn data_file_read(&self, _file: &str, _text: Result<String, String>) {}

    /// The canvas's grid for this drawing.
    fn grid(&self, _drawing: &Drawing) -> GridSpec {
        GridSpec::default()
    }

    /// What the canvas draws.
    fn scene(&self, drawing: &Drawing) -> Scene;

    /// A line about the drawing as it stands, at the inspector's foot (Blueprint 9B's "Live
    /// Solver", with the reactions, or why a structure can't be solved).
    fn status(&self, _drawing: &Drawing) -> Option<String> {
        None
    }

    fn tools(&self, tab: usize) -> Vec<Tool>;

    fn palette(&self, drawing: &Drawing, tab: usize) -> Vec<PaletteGroup>;

    /// How a palette part's tool is used, when it isn't a click to place (an Annotate line is
    /// dragged out: [`ToolKind::Draw`]).
    fn tool_kind(&self, _tool: &str) -> Option<ToolKind> {
        None
    }

    /// The parts of the drawing as `(id, name)`, for the menu at the top of the inspector: where a
    /// part is picked that is hard to click, or that draws nothing yet. The first is shown with
    /// nothing selected. Empty: no menu.
    fn items(&self, _drawing: &Drawing) -> Vec<(String, String)> {
        Vec::new()
    }

    /// What can be done to the selection besides its fields: Turn, Flip. The inspector shows them
    /// as buttons and the canvas answers their keys.
    fn commands(&self, _drawing: &Drawing, _selection: &[String]) -> Vec<Command> {
        Vec::new()
    }

    /// Runs a command and gives the ids to select next (`None`: nothing changed).
    fn run(
        &self,
        _drawing: &mut Drawing,
        _selection: &[String],
        _command: &str,
    ) -> Option<Vec<String>> {
        None
    }

    /// Applies a gesture to the drawing and gives the ids to select next (`None`: nothing changed).
    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>>;

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector>;

    /// The note under a field and what its empty box says. An empty `selection` is the Style.
    fn hint(&self, _drawing: &Drawing, _selection: &[String], _field: &str) -> FieldHint {
        FieldHint::default()
    }

    /// Whether the selection's fold opens by itself; `None`: when something in it isn't empty.
    fn opens_fold(&self, _drawing: &Drawing, _selection: &[String]) -> Option<bool> {
        None
    }

    /// A field of the inspector changed. `false`: the value isn't one the field takes.
    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool;

    /// The header's Style menu (the drawing's own conventions); empty hides the button.
    /// The symbol sets the drawing has parts from, which its Symbol sets rows can't take away.
    fn sets_in_use(&self, _drawing: &Drawing) -> Vec<String> {
        Vec::new()
    }

    fn style_fields(&self, _drawing: &Drawing) -> Vec<Field> {
        Vec::new()
    }

    fn set_style(&self, _drawing: &mut Drawing, _field: &str, _value: &FieldValue) -> bool {
        false
    }

    /// Settings changed (and once when the composer opens): a studio that follows any of them
    /// (the university styles switched off, symbols from other packages) keeps what it needs.
    fn use_settings(&self, _settings: &AppSettings) {}

    /// What Copy keeps of these items.
    fn copy(&self, _drawing: &Drawing, _ids: &[String]) -> Option<Value> {
        None
    }

    /// Copied items put back as new ones: their ids, selected next.
    fn paste(&self, _drawing: &mut Drawing, _clip: &Value) -> Vec<String> {
        Vec::new()
    }

    /// The drawing without these items, and without anything left hanging on them.
    fn remove(&self, _drawing: &mut Drawing, _ids: &[String]) -> bool {
        false
    }
}

/// The studios this build has.
#[derive(Clone, Default)]
pub struct Studios(Vec<Arc<dyn Studio>>);

impl Studios {
    pub fn new(studios: Vec<Arc<dyn Studio>>) -> Self {
        Self(studios)
    }

    pub fn get(&self, id: StudioId) -> Option<Arc<dyn Studio>> {
        self.0.iter().find(|s| s.id() == id).cloned()
    }

    /// Settings for every studio that follows them.
    pub fn use_settings(&self, settings: &AppSettings) {
        for studio in &self.0 {
            studio.use_settings(settings);
        }
    }

    /// The studio that draws this drawing: its mode's parent studio (N18), when it is built and
    /// takes the model as it is.
    pub fn for_drawing(&self, drawing: &Drawing) -> Option<Arc<dyn Studio>> {
        let studio = self.get(StudioId::for_mode(drawing.mode(), drawing.model())?)?;
        studio.draws(drawing).then_some(studio)
    }

    /// For code with no drawing: the first studio that knows it, and the 2.8 mode it reads it as.
    pub fn recognise(
        &self,
        picture: &str,
        language: DiagramLanguage,
    ) -> Option<(Arc<dyn Studio>, &'static str)> {
        self.0
            .iter()
            .find_map(|s| Some((s.clone(), s.recognises(picture, language)?)))
    }
}

/// The version the frame's own rules ask for (2.8's `fileFormat.ts`): 2 with symbol sets, 3 with
/// siunitx, a physics document or the sets added after the 2.0 release candidate.
pub fn frame_version(drawing: &Drawing) -> u8 {
    let style = drawing.style();
    let on = |key: &str| style.get(key) == Some(&Value::Bool(true));
    let sets = drawing.sets();
    if on("siUnits") || on("physics") || sets.iter().any(|s| s == "spx-flow" || s == "spx-geom") {
        3
    } else if sets.is_empty() {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_legacy_mode_has_a_parent_studio() {
        let none = json!({});
        for (mode, studio) in [
            ("circuitikz", StudioId::Circuits),
            ("structures", StudioId::Structures),
            ("vectors", StudioId::Maths),
            ("tikz-cd", StudioId::Maths),
            ("pgfplots", StudioId::Plots),
            ("tikz", StudioId::Graphs),
            ("fletcher", StudioId::Graphs),
            ("mermaid", StudioId::Graphs),
        ] {
            assert_eq!(StudioId::for_mode(mode, &none), Some(studio), "{mode}");
        }
        for (preset, studio) in [
            ("mohr", StudioId::Structures),
            ("gate", StudioId::Structures),
            ("manometer", StudioId::Structures),
            ("tank", StudioId::Structures),
            ("floating", StudioId::Structures),
            ("conic", StudioId::Maths),
            ("transformation", StudioId::Maths),
            ("venn", StudioId::Maths),
            ("test", StudioId::Graphs),
        ] {
            let model = json!({ "preset": preset, "values": {} });
            assert_eq!(StudioId::for_mode("form", &model), Some(studio), "{preset}");
        }
        assert_eq!(StudioId::for_mode("form", &none), None);
        assert_eq!(StudioId::for_mode("unknown", &none), None);
    }

    #[test]
    fn settings_defaults_are_2_8s_words() {
        let d = ComposerDefaults::default();
        assert_eq!(
            (
                d.moments.as_str(),
                d.mohr_shear.as_str(),
                d.vector_notation.as_str(),
                d.si_units
            ),
            ("tension", "down", "bold", true)
        );
    }

    #[test]
    fn the_frames_version_rules() {
        let drawing = |style: Value, sets: &[&str]| {
            let mut d = Drawing::new(
                DiagramLanguage::Tikz,
                Some("circuitikz"),
                style.as_object().cloned().unwrap_or_default(),
                json!({}),
                &[],
            );
            d.set_sets(&sets.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
            d
        };
        assert_eq!(frame_version(&drawing(json!({}), &[])), 1);
        assert_eq!(frame_version(&drawing(json!({}), &["spx-mech"])), 2);
        assert_eq!(frame_version(&drawing(json!({ "siUnits": true }), &[])), 3);
        assert_eq!(frame_version(&drawing(json!({ "siUnits": false }), &[])), 1);
        assert_eq!(frame_version(&drawing(json!({ "physics": true }), &[])), 3);
        assert_eq!(frame_version(&drawing(json!({}), &["spx-geom"])), 3);
    }
}
