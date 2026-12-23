//! One open diagram: its code, its drawing and how the two follow each other (N21). No GPUI here.
//!
//! The file's text above its last line is the truth. A change on the canvas writes the code again
//! (the drawing's own text, with any hand-written lines put back where they were); a change in the
//! code is read back onto the canvas when it parses, and otherwise the canvas waits on its last
//! scene. Nothing is written unless something here changed, so a file that is opened and closed
//! stays byte for byte as it was.

use crate::format::{
    DiagramCode, DiagramLanguage, Drawing, diagram_file_text, drawn_text, js_json,
    read_diagram_file, tikz_document, unix,
};
use crate::scene::{Gesture, Scene};
use crate::studio::{
    Anchor, CodeContext, FieldKind, FieldValue, ParseError, RawBlock, Studio, Studios,
    frame_version, raw_lines,
};
use crate::studios::kit::handwork::{carried, picture_of};
use crate::units::UnitWriter;
use serde_json::{Value, json};
use spectrum_editor::LineEnding;
use std::sync::Arc;

/// The composer's two views of a diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Draw,
    Code,
}

/// How a file opened, for the banner under the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    /// As its drawing left it.
    Drawn,
    /// Its text isn't what the drawing wrote: it opens in Code.
    Edited,
    /// A file with no drawing, or one that can't be read: code only.
    Code,
    /// Its drawing is one this build has no studio for (yet): code, its last line kept.
    NoStudio,
}

const UNDO_STEPS: usize = 200;

/// An undo step: the drawing's style and model, and the hand-written lines kept with them (a
/// part whose line was changed by hand is in those lines, not in the drawing).
type Step = (String, Vec<RawBlock>);

#[derive(Default)]
struct History {
    past: Vec<Step>,
    future: Vec<Step>,
    now: Step,
}

pub struct Session {
    language: DiagramLanguage,
    studios: Studios,
    context: CodeContext,
    studio: Option<Arc<dyn Studio>>,
    drawing: Option<Drawing>,
    raw: Vec<RawBlock>,
    code: String,
    /// The last line kept as it is under the code when nothing here draws it (with its line
    /// break); empty when there is none.
    tail: String,
    /// The code isn't what the drawing alone writes: typed, or with lines kept from a hand edit.
    hand: bool,
    paused: Option<ParseError>,
    /// Code typed that [`Session::reparse`] hasn't read yet: the drawing is the one before it.
    stale: bool,
    changed: bool,
    /// The file as it was opened, until it changes or is saved: one from before a version rule
    /// (2.0's siunitx) or a writer's change (labels kept clear) is written back as it was.
    as_opened: Option<String>,
    opened: Opened,
    /// The file's own line break. Here the text has `\n` only, so a file checked out with CRLF
    /// reads and draws like any other; it is written back with its own.
    ending: LineEnding,
    history: History,
}

fn snapshot(drawing: &Drawing) -> String {
    js_json(&json!({ "style": drawing.style(), "model": drawing.model() }))
}

/// A standalone TikZ document's parts: its preamble lines, the picture between
/// `\begin{document}` and `\end{document}`, and anything after.
fn split_standalone(code: &str) -> Option<(Vec<&str>, &str, &str)> {
    let mut at = 0;
    let (mut begin, mut end) = (None, None);
    for line in code.split_inclusive('\n') {
        match line.trim() {
            "\\begin{document}" if begin.is_none() => begin = Some((at, at + line.len())),
            "\\end{document}" if begin.is_some() => end = Some((at, at + line.len())),
            _ => {}
        }
        at += line.len();
    }
    let ((begin, picture), (end, after)) = (begin?, end?);
    Some((
        code[..begin].split_inclusive('\n').collect(),
        &code[picture..end],
        &code[after..],
    ))
}

fn raw_text(raw: &[RawBlock], anchor: &Anchor) -> String {
    raw.iter()
        .filter(|b| &b.anchor == anchor)
        .map(|b| b.text.as_str())
        .collect()
}

impl Session {
    /// A diagram file's text opened. `language`: by the file's extension.
    pub fn open(
        text: &str,
        language: DiagramLanguage,
        studios: &Studios,
        context: CodeContext,
    ) -> Self {
        // Git for Windows checks a file out with CRLF line ends: still the text the drawing wrote
        let read = read_diagram_file(&unix(text));
        let mut session = Self {
            language,
            studios: studios.clone(),
            context,
            studio: None,
            drawing: None,
            raw: Vec::new(),
            code: read.code,
            tail: String::new(),
            hand: false,
            paused: None,
            stale: false,
            changed: false,
            as_opened: Some(text.to_owned()),
            opened: Opened::Code,
            ending: LineEnding::detect(text),
            history: History::default(),
        };
        let mark = read.mark.map(|m| format!("{m}\n")).unwrap_or_default();
        let studio = read.drawing.as_ref().and_then(|d| studios.for_drawing(d));
        let mut rewritten = false;
        if let (Some(drawing), Some(studio)) = (&read.drawing, studio) {
            session.studio = Some(studio);
            session.drawing = Some(drawing.clone());
            session.opened = if read.edited {
                session.hand = true;
                session.reparse();
                Opened::Edited
            } else {
                // drawn by an older build whose writing has changed since (a circuit from before
                // every style key was written): the code is written again as this build draws it
                // and the file saved once more, as 2.8 did on opening (its needsSave)
                if let Some(drawn) = session.drawn(&[])
                    && drawn != session.code
                {
                    session.code = drawn;
                    rewritten = true;
                }
                Opened::Drawn
            };
        } else {
            session.tail = mark;
            if read.drawing.is_some() {
                session.opened = Opened::NoStudio;
            } else if session.tail.is_empty() {
                // code from elsewhere that a studio knows goes onto its canvas
                session.adopt();
            }
        }
        session.changed = rewritten;
        session.history.now = session.step_now().unwrap_or_default();
        session
    }

    pub fn language(&self) -> DiagramLanguage {
        self.language
    }

    pub fn opened(&self) -> Opened {
        self.opened
    }

    pub fn studio(&self) -> Option<&Arc<dyn Studio>> {
        self.studio.as_ref()
    }

    pub fn drawing(&self) -> Option<&Drawing> {
        self.drawing.as_ref()
    }

    /// The Code tab's text: the file above its last line.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The tab a file opens on: Code for one edited by hand or with nothing to draw.
    pub fn first_tab(&self) -> Tab {
        if self.studio.is_some() && !self.hand && self.paused.is_none() {
            Tab::Draw
        } else {
            Tab::Code
        }
    }

    /// There is a canvas for this diagram.
    pub fn drawable(&self) -> bool {
        self.studio.is_some() && self.drawing.is_some()
    }

    /// The canvas can be changed: there is one, and the code reads back onto it.
    pub fn can_draw(&self) -> bool {
        self.drawable() && self.paused.is_none()
    }

    /// The code isn't what the drawing alone writes.
    pub fn edited_by_hand(&self) -> bool {
        self.hand
    }

    /// Why the canvas is waiting on its last scene.
    pub fn paused(&self) -> Option<&ParseError> {
        self.paused.as_ref()
    }

    /// Lines of the code the canvas doesn't draw, kept as they are.
    pub fn raw_lines(&self) -> usize {
        raw_lines(&self.raw)
    }

    pub fn is_changed(&self) -> bool {
        self.changed
    }

    pub fn mark_saved(&mut self) {
        self.changed = false;
        self.as_opened = None;
    }

    pub fn scene(&self) -> Scene {
        match (&self.studio, &self.drawing) {
            (Some(studio), Some(drawing)) => studio.scene(drawing),
            _ => Scene::default(),
        }
    }

    fn compose(&self, code: &DiagramCode, raw: &[RawBlock]) -> String {
        match self.language {
            DiagramLanguage::Tikz => format!(
                "{}{}",
                tikz_document(code, &raw_text(raw, &Anchor::Preamble)),
                raw_text(raw, &Anchor::End)
            ),
            language => drawn_text(language, code),
        }
    }

    /// The text the drawing writes, with these hand-written lines put back.
    fn drawn(&self, raw: &[RawBlock]) -> Option<String> {
        let (studio, drawing) = (self.studio.as_ref()?, self.drawing.as_ref()?);
        let code = studio.to_code(drawing, raw, &self.context).ok()?;
        Some(self.compose(&code, raw))
    }

    /// The whole file as it is now: the code, then the drawing's last line.
    pub fn file_text(&self) -> String {
        if let Some(text) = self.as_opened.as_ref().filter(|_| !self.changed) {
            return text.clone();
        }
        match self.ending {
            LineEnding::Lf => self.written(),
            LineEnding::CrLf => self.written().replace('\n', "\r\n"),
        }
    }

    fn written(&self) -> String {
        let with_tail = || {
            if !self.tail.is_empty() && !self.code.ends_with('\n') {
                format!("{}\n{}", self.code, self.tail)
            } else {
                format!("{}{}", self.code, self.tail)
            }
        };
        let (Some(studio), Some(drawing)) = (&self.studio, &self.drawing) else {
            return with_tail();
        };
        let Some(drawn) = self.drawn(&[]) else {
            return with_tail();
        };
        let version = frame_version(drawing).max(studio.version(drawing));
        let edited = (self.code != drawn).then_some(self.code.as_str());
        diagram_file_text(&drawing.kept(version), &drawn, edited)
    }

    /// The packages and TikZ libraries the document this goes into has to load.
    pub fn loads(&self) -> (Vec<String>, Vec<String>) {
        match self.language {
            DiagramLanguage::Tikz => crate::format::loads_of(&self.code),
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// Writes the code again from the drawing, keeping the hand-written lines.
    fn rewrite(&mut self) {
        if let Some(code) = self.drawn(&self.raw) {
            self.hand = !self.raw.is_empty() && self.drawn(&[]).as_ref() != Some(&code);
            self.code = code;
            self.paused = None;
        }
        self.changed = true;
    }

    /// Before the drawing becomes `next`: lines kept as the difference from the picture it writes
    /// by itself are moved onto the picture `next` writes, so a line changed by hand follows the
    /// drawing's line and isn't written beside it.
    fn carry(&mut self, studio: &dyn Studio, next: &Drawing) {
        let kept = |block: &RawBlock| matches!(block.anchor, Anchor::In(_));
        if !studio.keeps_differences() || !self.raw.iter().any(kept) {
            return;
        }
        // ponytail: the picture is written three times a change while hand edits are kept; keep
        // the last own picture beside `raw` if a drag over a large structure ever stutters
        let own = |drawing: &Drawing| {
            let code = studio.to_code(drawing, &[], &self.context).ok()?;
            Some(picture_of(&code.body))
        };
        if let (Some(before), Some(after)) = (self.drawing.as_ref().and_then(own), own(next)) {
            self.raw = carried(&before, &after, &self.raw);
        }
    }

    /// A change to the drawing from the canvas, the inspector or a menu: `change` says whether it
    /// changed anything. Refused while the code doesn't read back.
    fn edit<R>(
        &mut self,
        change: impl FnOnce(&dyn Studio, &mut Drawing) -> Option<R>,
    ) -> Option<R> {
        self.edit_and_settle(change).map(|(done, _)| done)
    }

    /// [`Session::edit`] for a change that says what to select next.
    fn edit_ids(
        &mut self,
        change: impl FnOnce(&dyn Studio, &mut Drawing) -> Option<Vec<String>>,
    ) -> Option<Vec<String>> {
        let (mut ids, renamed) = self.edit_and_settle(change)?;
        for id in &mut ids {
            if let Some((_, new)) = renamed.iter().find(|(old, _)| old == id) {
                id.clone_from(new);
            }
        }
        Some(ids)
    }

    /// The change made, with the ids [`Studio::settle`] had to give new names.
    fn edit_and_settle<R>(
        &mut self,
        change: impl FnOnce(&dyn Studio, &mut Drawing) -> Option<R>,
    ) -> Option<(R, Vec<(String, String)>)> {
        self.read_typed();
        if !self.can_draw() {
            return None;
        }
        let studio = self.studio.clone()?;
        let mut drawing = self.drawing.clone()?;
        let done = change(studio.as_ref(), &mut drawing)?;
        self.carry(studio.as_ref(), &drawing);
        let renamed = match &self.drawing {
            Some(before) if !self.raw.is_empty() => {
                studio.settle(before, &mut drawing, &mut self.raw)
            }
            _ => Vec::new(),
        };
        self.drawing = Some(drawing);
        self.rewrite();
        Some((done, renamed))
    }

    /// A canvas gesture; the ids to select next.
    pub fn gesture(&mut self, gesture: &Gesture) -> Option<Vec<String>> {
        self.edit_ids(|studio, drawing| studio.gesture(drawing, gesture))
    }

    /// Runs one of the studio's commands on the selection (Turn, Flip): the ids to select next.
    pub fn run(&mut self, selection: &[String], command: &str) -> Option<Vec<String>> {
        self.edit_ids(|studio, drawing| studio.run(drawing, selection, command))
    }

    /// An inspector field set. A typed value goes in as siunitx unless the drawing has it off.
    pub fn set_field(&mut self, selection: &[String], field: &str, value: &FieldValue) -> bool {
        self.edit(|studio, drawing| {
            let kind = studio
                .inspector(drawing, selection)?
                .fields
                .into_iter()
                .find(|f| f.id == field)?
                .kind;
            let value = written_value(&kind, value, drawing);
            studio
                .set_field(drawing, selection, field, &value)
                .then_some(())
        })
        .is_some()
    }

    pub fn set_style(&mut self, field: &str, value: &FieldValue) -> bool {
        self.edit(|studio, drawing| studio.set_style(drawing, field, value).then_some(()))
            .is_some()
    }

    pub fn copy(&mut self, ids: &[String]) -> Option<Value> {
        self.read_typed();
        if ids.is_empty() || !self.can_draw() {
            return None;
        }
        self.studio.as_ref()?.copy(self.drawing.as_ref()?, ids)
    }

    /// Copied items put back as new ones: their ids.
    pub fn paste(&mut self, clip: &Value) -> Vec<String> {
        self.edit_ids(|studio, drawing| {
            Some(studio.paste(drawing, clip)).filter(|ids| !ids.is_empty())
        })
        .unwrap_or_default()
    }

    pub fn remove(&mut self, ids: &[String]) -> bool {
        !ids.is_empty()
            && self
                .edit(|studio, drawing| studio.remove(drawing, ids).then_some(()))
                .is_some()
    }

    /// Text typed or pasted in the Code tab. Call [`Session::reparse`] once the typing rests.
    pub fn type_code(&mut self, text: &str) {
        let text = unix(text);
        if text == self.code {
            return;
        }
        self.code = text.into_owned();
        self.hand = true;
        self.changed = true;
        self.stale = true;
    }

    /// Before the canvas changes or copies anything: code typed a moment ago is read first, as
    /// its own undo step, so the drawing's next writing of the code has it. Code that doesn't
    /// read back pauses the canvas, and stays as typed.
    fn read_typed(&mut self) {
        if self.stale {
            self.commit();
            self.reparse();
            self.commit();
        }
    }

    /// Reads the code back onto the canvas. `true` when the scene may have changed.
    pub fn reparse(&mut self) -> bool {
        self.stale = false;
        let (Some(studio), Some(current)) = (self.studio.clone(), self.drawing.clone()) else {
            return self.tail.is_empty() && self.adopt();
        };
        let read = self.read_code(studio.as_ref(), Some(&current));
        match read {
            Ok((drawing, raw)) => {
                self.hand = self
                    .studio
                    .as_ref()
                    .and_then(|s| s.to_code(&drawing, &[], &self.context).ok())
                    .is_none_or(|code| self.compose(&code, &[]) != self.code);
                self.drawing = Some(drawing);
                self.raw = raw;
                self.paused = None;
                true
            }
            Err(error) => {
                self.paused = Some(error);
                false
            }
        }
    }

    /// The code as a drawing and the lines it keeps aside, through `studio`.
    fn read_code(
        &self,
        studio: &dyn Studio,
        current: Option<&Drawing>,
    ) -> Result<(Drawing, Vec<RawBlock>), ParseError> {
        let (preamble, picture, after) = match self.language {
            DiagramLanguage::Tikz => split_standalone(&self.code).ok_or_else(|| {
                ParseError::new(crate::i18n::t(
                    spectrum_ui::i18n::diagram::Key::NeedsDocumentLines,
                ))
            })?,
            _ => (Vec::new(), self.code.as_str(), ""),
        };
        let parsed = studio.parse(picture, self.language, current)?;
        let mut drawing = if let Some(current) = current {
            current.clone()
        } else {
            let mode = studio.recognises(picture, self.language).ok_or_else(|| {
                ParseError::new(crate::i18n::t(
                    spectrum_ui::i18n::diagram::Key::NotThisStudio,
                ))
            })?;
            let pkg = (self.language == DiagramLanguage::Tikz).then_some(mode);
            Drawing::new(self.language, pkg, serde_json::Map::new(), Value::Null, &[])
        };
        drawing.set_model(parsed.model);
        if let Some(style) = parsed.style {
            drawing.set_style(style);
        }
        let mut raw = parsed.raw;
        // preamble lines the drawing wouldn't write itself are the user's
        let written = studio
            .to_code(&drawing, &raw, &self.context)
            .map(|code| tikz_document(&code, ""))
            .unwrap_or_default();
        let own: String = preamble
            .iter()
            .filter(|line| {
                !written
                    .lines()
                    .any(|w| w == line.trim_end_matches(['\n', '\r']))
            })
            .copied()
            .collect();
        if !own.is_empty() {
            raw.push(RawBlock {
                anchor: Anchor::Preamble,
                text: own,
            });
        }
        if !after.is_empty() {
            raw.push(RawBlock {
                anchor: Anchor::End,
                text: after.to_owned(),
            });
        }
        Ok((drawing, raw))
    }

    /// For a file with no drawing: a studio that knows its code takes it onto its canvas.
    fn adopt(&mut self) -> bool {
        let picture = match self.language {
            DiagramLanguage::Tikz => match split_standalone(&self.code) {
                Some((_, picture, _)) => picture,
                None => return false,
            },
            _ => self.code.as_str(),
        };
        let Some((studio, _)) = self.studios.recognise(picture, self.language) else {
            return false;
        };
        let Ok((drawing, raw)) = self.read_code(studio.as_ref(), None) else {
            return false;
        };
        if !studio.draws(&drawing) {
            return false;
        }
        self.hand = self.compose_pure(studio.as_ref(), &drawing) != Some(self.code.clone());
        self.studio = Some(studio);
        self.drawing = Some(drawing);
        self.raw = raw;
        self.history.now = self.step_now().unwrap_or_default();
        true
    }

    fn compose_pure(&self, studio: &dyn Studio, drawing: &Drawing) -> Option<String> {
        let code = studio.to_code(drawing, &[], &self.context).ok()?;
        Some(self.compose(&code, &[]))
    }

    /// Redraw from the canvas: the code as the drawing alone writes it, hand-written lines gone
    /// (Undo brings them back as they were last read).
    pub fn redraw(&mut self) {
        self.read_typed();
        if !self.drawable() {
            return;
        }
        self.commit();
        self.raw.clear();
        self.rewrite();
    }

    // ─── undo: snapshots of the drawing, taken once a change has rested ───

    fn step_now(&self) -> Option<Step> {
        Some((snapshot(self.drawing.as_ref()?), self.raw.clone()))
    }

    /// Keeps the drawing as an undo step if it changed since the last one. The view calls this
    /// 400 ms after the last change, as 2.8 did, so a drag is one step.
    pub fn commit(&mut self) {
        let Some(now) = self.step_now() else {
            return;
        };
        if now == self.history.now {
            return;
        }
        let was = std::mem::replace(&mut self.history.now, now);
        self.history.past.push(was);
        if self.history.past.len() > UNDO_STEPS {
            self.history.past.remove(0);
        }
        self.history.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        self.can_draw()
            && (!self.history.past.is_empty()
                || self.step_now().is_some_and(|s| s != self.history.now))
    }

    pub fn can_redo(&self) -> bool {
        self.can_draw() && !self.history.future.is_empty()
    }

    fn step(&mut self, back: bool) -> bool {
        self.read_typed();
        if !self.can_draw() {
            return false;
        }
        self.commit();
        let history = &mut self.history;
        let (from, onto) = if back {
            (&mut history.past, &mut history.future)
        } else {
            (&mut history.future, &mut history.past)
        };
        let Some(to) = from.pop() else {
            return false;
        };
        onto.push(std::mem::replace(&mut history.now, to.clone()));
        let (to, raw) = to;
        let Ok(Value::Object(mut kept)) = serde_json::from_str::<Value>(&to) else {
            return false;
        };
        self.raw = raw;
        if let Some(drawing) = &mut self.drawing {
            if let Some(Value::Object(style)) = kept.remove("style") {
                drawing.set_style(style);
            }
            if let Some(model) = kept.remove("model") {
                drawing.set_model(model);
            }
        }
        self.rewrite();
        true
    }

    pub fn undo(&mut self) -> bool {
        self.step(true)
    }

    pub fn redo(&mut self) -> bool {
        self.step(false)
    }
}

/// What a field's typed value is written as: a [`FieldKind::Value`] such as `10 kΩ` becomes
/// `\qty{10}{\kilo\ohm}` (N19) unless the drawing's "Write units with siunitx" is off; siunitx
/// typed in, and anything that isn't a number with a unit, stays as typed.
pub fn written_value(kind: &FieldKind, value: &FieldValue, drawing: &Drawing) -> FieldValue {
    let (FieldKind::Value, FieldValue::Text(typed)) = (kind, value) else {
        return value.clone();
    };
    let on = |key: &str| drawing.style().get(key) == Some(&Value::Bool(true));
    UnitWriter::new(on("siUnits"), on("physics"))
        .typed(typed)
        .map_or_else(|| value.clone(), FieldValue::Text)
}

#[cfg(test)]
mod tests;
