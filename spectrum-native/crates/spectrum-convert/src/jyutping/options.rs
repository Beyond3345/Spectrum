//! The package's options and the project's Jyutping setting as 2.8 stores them (`.spectrum/settings.json`'s
//! `jyutping: { mode, options, cjkFont }`), and the checks that keep anything that could run TeX of its own out.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::fonts::BUNDLED_FONTS;
use super::{re, utf16_len};

/// The most text the preamble check takes: a document's text, as the editor sends it (2.8's `MAX_TEXT`).
pub const MAX_TEXT: usize = 5 * 1024 * 1024;

/// The engines xjyutping compiles with (`auto` is XeLaTeX).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JyutpingEngine {
    #[default]
    Auto,
    Xelatex,
    Lualatex,
}

impl JyutpingEngine {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "xelatex" => Some(Self::Xelatex),
            "lualatex" => Some(Self::Lualatex),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Xelatex => "xelatex",
            Self::Lualatex => "lualatex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JyutpingMode {
    Off,
    /// added to a copy of the document each time it compiles
    Auto,
    /// written into the preamble by the editor
    Manual,
}

/// `lazy`: `false`, `true` or `"all"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Value", into = "Value")]
pub enum Lazy {
    Off,
    On,
    All,
}

impl TryFrom<Value> for Lazy {
    type Error = String;
    fn try_from(value: Value) -> Result<Self, String> {
        match value {
            Value::Bool(false) => Ok(Self::Off),
            Value::Bool(true) => Ok(Self::On),
            Value::String(s) if s == "all" => Ok(Self::All),
            _ => Err("lazy must be false, true or \"all\"".to_owned()),
        }
    }
}

impl From<Lazy> for Value {
    fn from(lazy: Lazy) -> Self {
        match lazy {
            Lazy::Off => Value::Bool(false),
            Lazy::On => Value::Bool(true),
            Lazy::All => Value::String("all".to_owned()),
        }
    }
}

/// The package's options; an absent one is the package's default. Text options hold TeX, so check a hand-made
/// set with [`options_problem`] (`package_options` leaves out any that fail it).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct JyutpingOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vsep: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hsep: Option<String>,
    /// `auto`, `natural` or a length
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiple: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fancy: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lazy: Option<Lazy>,
    /// `auto`, `simplified` or `traditional`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linebreak: Option<bool>,
    /// `justify`, `left`, `centre` or `right`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug: Option<bool>,
}

impl JyutpingOptions {
    /// As 2.8 holds them: a JSON object of the options that are set.
    pub fn as_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The project's setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JyutpingSetting {
    pub mode: JyutpingMode,
    #[serde(default)]
    pub options: JyutpingOptions,
    /// `''` (the default), `bundled:<id>` or a system font's family name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cjk_font: Option<String>,
}

impl JyutpingSetting {
    /// The setting from its stored JSON, or what's wrong with it ([`jyutping_problem`]).
    pub fn from_value(value: &Value) -> Result<Self, String> {
        if let Some(problem) = jyutping_problem(value) {
            return Err(problem);
        }
        serde_json::from_value(value.clone()).map_err(|e| e.to_string())
    }

    pub fn cjk_font(&self) -> &str {
        self.cjk_font.as_deref().unwrap_or("")
    }
}

// in the order they're written
const KEYS: [&str; 13] = [
    "ratio",
    "vsep",
    "hsep",
    "width",
    "font",
    "format",
    "multiple",
    "fancy",
    "lazy",
    "script",
    "linebreak",
    "align",
    "debug",
];

/// The package's own defaults, which are never written.
pub fn jyutping_defaults() -> JyutpingOptions {
    let s = |v: &str| Some(v.to_owned());
    JyutpingOptions {
        ratio: s("0.45"),
        vsep: s("1.05em"),
        hsep: s("0.15em plus 0.4em"),
        width: s("auto"),
        font: s("\\normalfont"),
        format: s(""),
        multiple: s(""),
        fancy: Some(false),
        lazy: Some(Lazy::Off),
        script: s("auto"),
        linebreak: Some(false),
        align: s("justify"),
        debug: Some(false),
    }
}

static DEFAULTS: LazyLock<Value> = LazyLock::new(|| jyutping_defaults().as_value());

const NUMBER: &str = r"-?(?:[0-9]{1,4}(?:\.[0-9]{1,4})?|\.[0-9]{1,4})";
const UNIT: &str = "(?:pt|em|ex|mm|cm|in|bp|pc|dd|cc|sp)";
static LENGTH: LazyLock<Regex> = LazyLock::new(|| re(&format!("^{NUMBER} ?{UNIT}$")));
static GLUE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        "^{NUMBER} ?{UNIT}(?: plus {NUMBER} ?(?:{UNIT}|fil{{1,3}}))?(?: minus {NUMBER} ?{UNIT})?$"
    ))
});
static RATIO: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]{0,2}(?:\.[0-9]{1,4})?$"));
static TEX_CHARS: LazyLock<Regex> = LazyLock::new(|| re(r"^[\p{L}\p{N} .,;:!=+\-/()\[\]{}\\'*]*$"));
static TEX_COMMAND: LazyLock<Regex> = LazyLock::new(|| re(r"\\([A-Za-z]+|[^A-Za-z]?)"));
// a font family as the system names it (Songti TC, 標楷體)
static SYSTEM_FONT: LazyLock<Regex> =
    LazyLock::new(|| re(r"^[\p{L}\p{N}][\p{L}\p{N} .\-']{0,79}$"));

// what font, format and multiple may use: fonts, sizes and colours
const COMMANDS: &[&str] = &[
    "normalfont",
    "rmfamily",
    "sffamily",
    "ttfamily",
    "bfseries",
    "mdseries",
    "itshape",
    "upshape",
    "slshape",
    "scshape",
    "normalshape",
    "em",
    "tiny",
    "scriptsize",
    "footnotesize",
    "small",
    "normalsize",
    "large",
    "Large",
    "LARGE",
    "huge",
    "Huge",
    "fontsize",
    "selectfont",
    "fontfamily",
    "fontseries",
    "fontshape",
    "usefont",
    "fontspec",
    "addfontfeature",
    "addfontfeatures",
    "color",
    "textcolor",
    "relax",
];

/// TeX the font, format and multiple options may hold: fonts, sizes and colours, braces one deep, none of
/// % # $ & ^ _ ~ @.
fn safe_tex(value: &str) -> bool {
    if utf16_len(value) > 120 || !TEX_CHARS.is_match(value) {
        return false;
    }
    let mut depth = 0i32;
    for c in value.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if !(0..=1).contains(&depth) {
            return false;
        }
    }
    depth == 0
        && TEX_COMMAND.captures_iter(value).all(|m| {
            m.get(1)
                .is_some_and(|name| COMMANDS.contains(&name.as_str()))
        })
}

fn valid(key: &str, value: &Value) -> bool {
    let s = value.as_str();
    let one_of = |choices: &[&str]| s.is_some_and(|s| choices.contains(&s));
    match key {
        "ratio" => s.is_some_and(|s| RATIO.is_match(s) && s.parse::<f64>().is_ok_and(|n| n > 0.0)),
        "vsep" => s.is_some_and(|s| LENGTH.is_match(s)),
        "hsep" => s.is_some_and(|s| GLUE.is_match(s)),
        "width" => s.is_some_and(|s| s == "auto" || s == "natural" || LENGTH.is_match(s)),
        "font" | "format" | "multiple" => s.is_some_and(safe_tex),
        "fancy" | "linebreak" | "debug" => value.is_boolean(),
        "lazy" => value.is_boolean() || s == Some("all"),
        "script" => one_of(&["auto", "simplified", "traditional"]),
        "align" => one_of(&["justify", "left", "centre", "right"]),
        _ => false,
    }
}

/// `cjkFont` is `''` (the default), `bundled:<a bundled font's id>` or a system font's family name.
pub fn is_cjk_font(value: &str) -> bool {
    value.is_empty()
        || match value.strip_prefix("bundled:") {
            Some(id) => BUNDLED_FONTS.iter().any(|f| f.id == id),
            None => SYSTEM_FONT.is_match(value),
        }
}

/// What's wrong with an options object, or `None`. Keys are checked in the JSON object's order.
pub fn options_problem(options: &Value) -> Option<String> {
    let Some(map) = options.as_object() else {
        return Some("options must be an object.".to_owned());
    };
    for (key, value) in map {
        if !KEYS.contains(&key.as_str()) {
            return Some(format!("There’s no option “{key}”."));
        }
        if !valid(key, value) {
            return Some(format!("The value of “{key}” can’t be used."));
        }
    }
    None
}

/// What's wrong with a project's Jyutping setting, or `None`: `{ mode, options, cjkFont }` and nothing else.
pub fn jyutping_problem(setting: &Value) -> Option<String> {
    let Some(map) = setting.as_object() else {
        return Some("The Jyutping setting must be an object.".to_owned());
    };
    if let Some(extra) = map
        .keys()
        .find(|k| !["mode", "options", "cjkFont"].contains(&k.as_str()))
    {
        return Some(format!("The Jyutping setting has no “{extra}”."));
    }
    if !map
        .get("mode")
        .and_then(Value::as_str)
        .is_some_and(|m| ["off", "auto", "manual"].contains(&m))
    {
        return Some("The Jyutping mode must be off, auto or manual.".to_owned());
    }
    if map
        .get("cjkFont")
        .is_some_and(|f| !f.as_str().is_some_and(is_cjk_font))
    {
        return Some("That Chinese font can’t be used.".to_owned());
    }
    map.get("options").and_then(options_problem)
}

/// The package options, without the defaults: `fancy,lazy=all,format={\color{gray}}`.
pub fn package_options(options: &JyutpingOptions) -> String {
    let value = options.as_value();
    let mut out = Vec::new();
    for key in KEYS {
        let Some(v) = value.get(key) else { continue };
        if DEFAULTS.get(key) == Some(v) || !valid(key, v) {
            continue;
        }
        if v == &Value::Bool(true) {
            out.push(key.to_owned());
        } else if let Some(s) = v.as_str() {
            // braced, so a comma or = in them stays theirs
            if ["font", "format", "multiple", "hsep"].contains(&key) {
                out.push(format!("{key}={{{s}}}"));
            } else {
                out.push(format!("{key}={s}"));
            }
        }
    }
    out.join(",")
}

/// What's wrong with a request's options, Chinese font and engine (2.8's route check), or `None`.
pub fn request_problem(options: &Value, cjk_font: &str, engine: &str) -> Option<String> {
    if JyutpingEngine::from_name(engine).is_none() {
        return Some("The engine must be auto, xelatex or lualatex.".to_owned());
    }
    if !is_cjk_font(cjk_font) {
        return Some("That Chinese font can’t be used.".to_owned());
    }
    options_problem(options)
}

/// [`request_problem`] for writing the preamble, with the document's text no longer than [`MAX_TEXT`].
pub fn preamble_request_problem(
    text: &str,
    options: &Value,
    cjk_font: &str,
    engine: &str,
) -> Option<String> {
    if utf16_len(text) > MAX_TEXT {
        return Some("Send the document’s text.".to_owned());
    }
    request_problem(options, cjk_font, engine)
}
