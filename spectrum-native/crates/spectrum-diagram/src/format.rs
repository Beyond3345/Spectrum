//! The diagram file format, 2.8's verbatim (`apps/frontend/src/diagram/fileFormat.ts`).
//!
//! One file per diagram: `diagrams/<name>.tex` (a standalone TikZ document), `.typ` or `.mmd`. Its
//! last line keeps the drawing after a comment mark TeX, Typst and Mermaid skip (`%`, `//`, `%%`):
//!
//! ```text
//! % spectrum-diagram v1 <base64 of the drawing as JSON> <sha256 of the text it writes, 16 hex digits>
//! ```
//!
//! The text above that line matching the hash means it is as the drawing left it; otherwise it was
//! edited by hand. Nothing here rewrites a file by itself: [`read_diagram_file`] splits one, and
//! [`with_last_line`] puts one together when the composer has something new to save.

use base64::Engine as _;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use serde::Serialize as _;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::Path;

/// Where the composer saves new diagrams. Those made before 2.1 are in `figures/`.
pub const DIAGRAM_FOLDER: &str = "diagrams";

/// What a diagram file is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagramLanguage {
    Tikz,
    Typst,
    Mermaid,
}

impl DiagramLanguage {
    /// The name the drawing's JSON keeps.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Tikz => "tikz",
            Self::Typst => "typst",
            Self::Mermaid => "mermaid",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "tikz" => Some(Self::Tikz),
            "typst" => Some(Self::Typst),
            "mermaid" => Some(Self::Mermaid),
            _ => None,
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::Tikz => "tex",
            Self::Typst => "typ",
            Self::Mermaid => "mmd",
        }
    }

    /// The comment mark its last line starts with.
    pub const fn mark(self) -> &'static str {
        match self {
            Self::Tikz => "%",
            Self::Typst => "//",
            Self::Mermaid => "%%",
        }
    }

    /// The gallery cards' badge.
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Tikz => "TikZ",
            Self::Typst => "Typst",
            Self::Mermaid => "Mermaid",
        }
    }

    /// By the file's extension, as 2.8 told them apart: `.mmd`, `.typ`, anything else TikZ.
    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("mmd") => Self::Mermaid,
            Some("typ") => Self::Typst,
            _ => Self::Tikz,
        }
    }
}

/// What a studio's writer gives: the picture, and what the document around it has to load.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiagramCode {
    pub body: String,
    pub packages: Vec<String>,
    pub libraries: Vec<String>,
}

/// The drawing a diagram file keeps on its last line (2.8's `DiagramFile`): `language`, `pkg` for
/// TikZ, `style`, `model`, `sets` and `version`, with its keys in the order they were read, so
/// writing an untouched drawing gives back the same line.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing(Map<String, Value>);

impl Drawing {
    /// A new drawing, its keys in the order 2.8 saves one.
    pub fn new(
        language: DiagramLanguage,
        pkg: Option<&str>,
        style: Map<String, Value>,
        model: Value,
        sets: &[String],
    ) -> Self {
        let mut map = Map::new();
        map.insert("language".into(), language.id().into());
        if let Some(pkg) = pkg {
            map.insert("pkg".into(), pkg.into());
        }
        map.insert("style".into(), Value::Object(style));
        map.insert("model".into(), model);
        map.insert("version".into(), 1.into());
        let mut drawing = Self(map);
        drawing.set_sets(sets);
        drawing
    }

    /// The drawing in a last line's JSON; `None` when it isn't one 2.8 would read.
    pub fn from_json(json: &str) -> Option<Self> {
        let Value::Object(map) = serde_json::from_str(json).ok()? else {
            return None;
        };
        let version = map.get("version")?.as_f64()?;
        let sets_ok = match map.get("sets") {
            None => true,
            Some(Value::Array(sets)) => sets.iter().all(Value::is_string),
            Some(_) => false,
        };
        let ok = [1., 2., 3., 4., 5.].contains(&version)
            && sets_ok
            && map
                .get("language")
                .and_then(Value::as_str)
                .is_some_and(|l| DiagramLanguage::from_id(l).is_some())
            && map.get("style").is_some_and(Value::is_object)
            && map.get("model").is_some_and(Value::is_object);
        ok.then_some(Self(map))
    }

    /// As 2.8's `JSON.stringify` writes it.
    pub fn to_json(&self) -> String {
        js_json(&Value::Object(self.0.clone()))
    }

    pub fn language(&self) -> DiagramLanguage {
        self.0
            .get("language")
            .and_then(Value::as_str)
            .and_then(DiagramLanguage::from_id)
            .unwrap_or(DiagramLanguage::Tikz)
    }

    /// The TikZ package (2.8's mode) a TikZ drawing is for.
    pub fn pkg(&self) -> Option<&str> {
        self.0.get("pkg").and_then(Value::as_str)
    }

    /// 2.8's mode id: `mermaid`, `fletcher` for Typst, else the TikZ package.
    pub fn mode(&self) -> &str {
        match self.language() {
            DiagramLanguage::Mermaid => "mermaid",
            DiagramLanguage::Typst => "fletcher",
            DiagramLanguage::Tikz => self.pkg().unwrap_or(""),
        }
    }

    pub fn style(&self) -> &Map<String, Value> {
        static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
        self.0
            .get("style")
            .and_then(Value::as_object)
            .unwrap_or(&EMPTY)
    }

    pub fn set_style(&mut self, style: Map<String, Value>) {
        self.0.insert("style".into(), Value::Object(style));
    }

    pub fn model(&self) -> &Value {
        self.0.get("model").unwrap_or(&Value::Null)
    }

    pub fn set_model(&mut self, model: Value) {
        self.0.insert("model".into(), model);
    }

    /// The symbol sets the drawing has besides its studio's own.
    pub fn sets(&self) -> Vec<String> {
        self.0
            .get("sets")
            .and_then(Value::as_array)
            .map(|sets| {
                sets.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// No sets: no `sets` key, as before sets. Otherwise last, where 2.8's writer leaves it.
    pub fn set_sets(&mut self, sets: &[String]) {
        self.0.shift_remove("sets");
        if !sets.is_empty() {
            self.0.insert("sets".into(), sets.into());
        }
    }

    /// 1 to 5: what the oldest build that keeps everything in the drawing reads (see 2.8's notes
    /// in `fileFormat.ts`; each studio says which its drawing needs).
    pub fn version(&self) -> u8 {
        self.0
            .get("version")
            .and_then(Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(1)
    }

    /// The drawing as its last line keeps it: `version` in place, `sets` last or gone.
    #[must_use]
    pub fn kept(&self, version: u8) -> Self {
        let mut kept = self.clone();
        let sets = kept.sets();
        kept.set_sets(&sets);
        kept.0.insert("version".into(), version.into());
        kept
    }
}

/// A diagram file read back.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagramText {
    /// The text without the drawing's line (all of it when there is none).
    pub code: String,
    /// The drawing kept there; `None` when there is none or it can't be read.
    pub drawing: Option<Drawing>,
    /// The text is no longer what the drawing wrote.
    pub edited: bool,
    /// The drawing's line itself, without its line break.
    pub mark: Option<String>,
}

const MARK_WORDS: &str = " spectrum-diagram v1 ";

/// JavaScript's line terminators, which its `^` and `$` stop at.
const fn line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// 2.8's `MARK_LINE` at `line` (the text from a line's start): the ends of the whole match, of the
/// base64 and of the hash, as byte offsets into `line`.
fn mark_at(line: &str) -> Option<(usize, std::ops::Range<usize>, std::ops::Range<usize>)> {
    let rest = ["%%", "%", "//"]
        .iter()
        .find_map(|m| line.strip_prefix(m)?.strip_prefix(MARK_WORDS))?;
    let from = line.len() - rest.len();
    let b64 = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
        .count();
    let after = rest.get(b64..)?.strip_prefix(' ')?;
    let hash = after.get(..16)?;
    if b64 == 0
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let hash_from = from + b64 + 1;
    let tail = &after[16..];
    let blanks = tail
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    let mut end = hash_from + 16 + blanks;
    let mut next = tail[blanks..].chars();
    match next.next() {
        None => {}
        // `\r?$`: the return belongs to the match when the line ends after it
        Some('\r') if next.next().is_none_or(line_end) => end += 1,
        Some(c) if line_end(c) => {}
        Some(_) => return None,
    }
    Some((end, from..from + b64, hash_from..hash_from + 16))
}

/// The file has a drawing to open (the file tree's Edit diagram).
pub fn has_drawing(text: &str) -> bool {
    last_mark(text).is_some()
}

fn last_mark(text: &str) -> Option<(usize, usize, &str, &str)> {
    let mut found = None;
    let mut start = 0;
    loop {
        if let Some((end, b64, hash)) = mark_at(&text[start..]) {
            let line = &text[start..];
            found = Some((start, start + end, &line[b64], &line[hash]));
        }
        match text[start..].char_indices().find(|(_, c)| line_end(*c)) {
            Some((at, c)) => start += at + c.len_utf8(),
            None => return found,
        }
    }
}

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Splits a diagram file into its text and the drawing on its last line. The line is found
/// wherever it is, so text added below it (a merge, a hand edit) reads as an edit rather than
/// losing the drawing.
pub fn read_diagram_file(text: &str) -> DiagramText {
    let Some((start, end, b64, hash)) = last_mark(text) else {
        return DiagramText {
            code: text.to_owned(),
            drawing: None,
            edited: false,
            mark: None,
        };
    };
    let after = &text[end..];
    let code = format!(
        "{}{}",
        &text[..start],
        after.strip_prefix('\n').unwrap_or(after)
    );
    // a damaged line: the file opens as code
    let drawing = BASE64
        .decode(b64)
        .ok()
        .and_then(|bytes| Drawing::from_json(&String::from_utf8_lossy(&bytes)));
    DiagramText {
        edited: hash_of(&code) != hash,
        code,
        drawing,
        mark: Some(text[start..end].to_owned()),
    }
}

/// Text with `\n` line breaks, as the composer keeps it and the Code tab's editor shows it.
pub(crate) fn unix(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n").into()
    } else {
        text.into()
    }
}

/// The first 16 hex digits of the text's SHA-256.
pub fn hash_of(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut hex = String::with_capacity(16);
    for byte in &digest[..8] {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// JavaScript's `trimEnd`.
pub(crate) fn js_trim_end(text: &str) -> &str {
    text.trim_end_matches(|c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    })
}

/// The packages and TikZ libraries a standalone file loads, for the document it goes into (2.8's
/// `loadsOf`): `\usepackage` and `\usetikzlibrary` lines that aren't commented out.
pub fn loads_of(text: &str) -> (Vec<String>, Vec<String>) {
    let names = |command: &str| -> Vec<String> {
        let mut out = Vec::new();
        for line in text.lines() {
            let line = line.split('%').next().unwrap_or("");
            let Some(at) = line.find(command) else {
                continue;
            };
            let mut rest = &line[at + command.len()..];
            if command == "\\usepackage" && rest.starts_with('[') {
                rest = rest.find(']').map_or("", |end| &rest[end + 1..]);
            }
            let Some(list) = rest.strip_prefix('{').and_then(|r| r.split('}').next()) else {
                continue;
            };
            out.extend(
                list.split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned),
            );
        }
        out
    };
    (names("\\usepackage"), names("\\usetikzlibrary"))
}

/// Where a preamble's `\documentclass[…]{…}` ends, the line it is on included; 0 when it has none.
/// Whatever stands above the class (`\PassOptionsToPackage`, a comment) goes with it.
fn after_class(preamble: &str) -> usize {
    let (mut at, mut class) = (0, None);
    for line in preamble.split_inclusive('\n') {
        if class.is_none() && line.trim_start().starts_with("\\documentclass") {
            class = Some(at);
        }
        at += line.len();
        if let Some(start) = class {
            let command = &preamble[start..at];
            let count = |c: char| command.matches(c).count();
            // its options may be on lines of their own
            if count('{') > 0 && count('{') == count('}') && count('[') == count(']') {
                return at;
            }
        }
    }
    class.map_or(0, |_| preamble.len())
}

/// The standalone document a TikZ diagram compiles as, and `\includestandalone` takes the picture
/// from. `preamble` is whole lines kept from a hand edit, written before `\begin{document}`: a
/// class, package or library it loads itself isn't loaded twice, and its class stays first.
pub fn tikz_document(code: &DiagramCode, preamble: &str) -> String {
    let (own_packages, own_libraries) = loads_of(preamble);
    let (class, preamble) = preamble.split_at(after_class(preamble));
    let mut out = String::new();
    if class.is_empty() {
        // crop the whole picture; standalone's tikz option would miss wrappers such as circuitikz
        out.push_str("\\documentclass[border=2pt]{standalone}\n");
    } else {
        out.push_str(class);
        if !class.ends_with('\n') {
            out.push('\n');
        }
    }
    for name in code.packages.iter().filter(|n| !own_packages.contains(n)) {
        let _ = writeln!(out, "\\usepackage{{{name}}}");
    }
    let libraries: Vec<&str> = code
        .libraries
        .iter()
        .filter(|l| !own_libraries.contains(l))
        .map(String::as_str)
        .collect();
    if !libraries.is_empty() {
        let _ = writeln!(out, "\\usetikzlibrary{{{}}}", libraries.join(","));
    }
    out.push_str(preamble);
    if !preamble.is_empty() && !preamble.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("\\begin{document}\n");
    out.push_str(js_trim_end(&code.body));
    out.push_str("\n\\end{document}\n");
    out
}

/// The text a drawing writes, above the last line.
pub fn drawn_text(language: DiagramLanguage, code: &DiagramCode) -> String {
    match language {
        DiagramLanguage::Tikz => tikz_document(code, ""),
        DiagramLanguage::Typst | DiagramLanguage::Mermaid => {
            format!("{}\n", js_trim_end(&code.body))
        }
    }
}

/// `above`, then the drawing's last line with the hash of the text it draws (`drawn`). Give the
/// drawing as [`Drawing::kept`] makes it.
pub fn with_last_line(drawing: &Drawing, above: &str, drawn: &str) -> String {
    format!(
        "{above}{} spectrum-diagram v1 {} {}\n",
        drawing.language().mark(),
        base64::engine::general_purpose::STANDARD.encode(drawing.to_json()),
        hash_of(drawn)
    )
}

/// The whole file: the drawing's text, or `edited` (the Code tab's text, kept as code) in its
/// place, then the last line. The hash is always of the drawing's text, so an edited file reads
/// back as edited.
pub fn diagram_file_text(drawing: &Drawing, drawn: &str, edited: Option<&str>) -> String {
    match edited {
        None => with_last_line(drawing, drawn, drawn),
        Some(text) if text.ends_with('\n') => with_last_line(drawing, text, drawn),
        Some(text) => with_last_line(drawing, &format!("{text}\n"), drawn),
    }
}

/// `\qty` before a brace, which the physics package takes over from siunitx.
fn qty_as_si(text: &str) -> Option<String> {
    text.contains("\\qty{")
        .then(|| text.replace("\\qty{", "\\SI{"))
}

/// A TikZ diagram file for a document that loads physics, whose `\qty` takes the place of
/// siunitx's: its values as siunitx's `\SI`, and its drawing told so (`style.physics`), so the
/// composer goes on writing `\SI`. `None` when it has no `\qty`. `version` is the studio's answer
/// for the changed drawing.
pub fn for_physics(text: &str, version: impl FnOnce(&Drawing) -> u8) -> Option<String> {
    let fixed = qty_as_si(text)?;
    let read = read_diagram_file(text);
    // code, or edited by hand: only the text changes (the last line has no backslash)
    let Some(mut drawing) = read.drawing.filter(|_| !read.edited) else {
        return Some(fixed);
    };
    let drawn = qty_as_si(&read.code).unwrap_or(read.code);
    let mut style = drawing.style().clone();
    style.insert("physics".into(), true.into());
    drawing.set_style(style);
    let version = version(&drawing);
    Some(with_last_line(&drawing.kept(version), &drawn, &drawn))
}

/// JavaScript's `Math.round`: halves go up.
pub(crate) fn js_round(value: f64) -> f64 {
    if (value.fract().abs() - 0.5).abs() < f64::EPSILON {
        (value + 0.5).floor()
    } else {
        value.round()
    }
}

/// A number as JavaScript prints it: no `.0`, exponents from 1e21 and below 1e-6.
pub(crate) fn js_number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    if (1e-6..1e21).contains(&value.abs()) {
        return format!("{value}");
    }
    let text = format!("{value:e}");
    match text.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => text,
    }
}

struct JsNumbers;

impl serde_json::ser::Formatter for JsNumbers {
    fn write_f64<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        value: f64,
    ) -> std::io::Result<()> {
        writer.write_all(js_number(value).as_bytes())
    }
}

/// `JSON.stringify(value)`: serde's compact form with JavaScript's numbers.
pub fn js_json(value: &Value) -> String {
    let mut out = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, JsNumbers);
    // writing into a Vec can't fail, and a Value's keys are strings
    if value.serialize(&mut serializer).is_err() {
        return String::new();
    }
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests;
