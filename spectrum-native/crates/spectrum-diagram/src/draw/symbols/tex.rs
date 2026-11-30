//! The symbol pages' TeX and what its log says of them (2.8's `symbolService.js`: `symbolsTex`,
//! `readPages` and the request check), text in and text out.

use super::{SymbolKind, SymbolRequest};
use crate::draw::sets;
use regex::Regex;
use std::sync::LazyLock;

/// The most parts on one sheet (2.8's).
pub const MAX_PARTS: usize = 300;
const BORDER_PT: f64 = 1.;
/// TeX's points to the PDF's.
const TO_BP: f64 = 72. / 72.27;

const PREAMBLE: [&str; 10] = [
    "\\documentclass[multi=spectrumpage,border=1pt]{standalone}",
    // one page each; \unskip, or the line's end before \end{spectrumpage} would widen the page by a space
    "\\newenvironment{spectrumpage}{}{\\unskip}",
    "\\makeatletter",
    // {node}{anchor}{when it has it}{when it doesn't}: pgf keeps a node's shape in \pgf@sh@ns@<node>, and the
    // shape's anchors as \pgf@anchor@<shape>@<anchor>
    "\\newcommand\\spectrumifanchor[4]{\\ifcsname pgf@sh@ns@#1\\endcsname\\ifcsname pgf@anchor@\\csname pgf@sh@ns@#1\\endcsname @#2\\endcsname#3\\else#4\\fi\\else#4\\fi}",
    // half the length of a path part's glyph, between its left and right anchors (which invert swaps), so it
    // draws between two points with no leads
    "\\newdimen\\spectrumhalf",
    "\\newcommand\\spectrummeasure[1]{\\global\\spectrumhalf=0.7cm\\spectrumifanchor{#1}{left}{\\spectrumifanchor{#1}{right}{\\pgfpointdiff{\\pgfpointanchor{#1}{left}}{\\pgfpointanchor{#1}{right}}\\global\\spectrumhalf=0.5\\pgf@x\\ifdim\\spectrumhalf<0pt\\global\\spectrumhalf=-\\spectrumhalf\\fi}{}}{}}",
    // {node}{anchor}{the pin's name}: a pic's pin is its coordinate <pic>-<pin>, read at its centre
    "\\newcommand\\spectrumpin[3]{\\spectrumifanchor{#1}{#2}{\\pgfpointanchor{#1}{#2}\\typeout{SPECTRUM pin \\the\\pgf@x\\space\\the\\pgf@y\\space#3}}{\\typeout{SPECTRUM nopin #3}}}",
    "\\newcommand\\spectrumbox{\\typeout{SPECTRUM box \\the\\pgf@picminx\\space\\the\\pgf@picminy\\space\\the\\pgf@picmaxx\\space\\the\\pgf@picmaxy}}",
    "\\makeatother",
    "",
];

/// What the TeX takes as it is (2.8's `SAFE`): key names and values, option lists and anchor
/// names, never anything TeX would read as code or that could close the option list (no
/// `\ { } [ ] ( ) % # $ & ~ ;` or quotes, and no `^^`).
fn safe(text: &str, max: usize) -> bool {
    text.len() <= max
        && !text.contains("^^")
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_ .,=+-/*<>^!|:".contains(&b))
}

fn names(list: &[String]) -> bool {
    list.len() <= 50 && list.iter().all(|v| safe(v, 200) && !v.trim().is_empty())
}

const ALLOWED: &str = "letters, digits, spaces and . , = + - / * < > ^ ! | :";

/// Why a part can't go to TeX; `None` when it can (2.8's `symbolsRequestError`, a part at a time).
pub fn part_error(part: &SymbolRequest) -> Option<String> {
    let id = &part.id;
    if id.is_empty() || id.len() > 200 {
        return Some("Each part needs an id.".into());
    }
    if !safe(&part.tikz, 200) || part.tikz.trim().is_empty() {
        return Some(format!("{id}: the circuitikz key can only have {ALLOWED}"));
    }
    if part.kind == SymbolKind::Pic && sets::set_of_pic(&part.tikz).is_none() {
        return Some(format!("{id}: {} is in no symbol set.", part.tikz));
    }
    if !names(&part.options) || !names(&part.pins) {
        return Some(format!("{id}: options and pins can only have {ALLOWED}"));
    }
    None
}

/// Why a style's circuitikz options can't go to TeX; `None` when they can.
pub fn options_error(options: &str) -> Option<String> {
    (!safe(options, 2000))
        .then(|| format!("The style’s circuitikz options can only have {ALLOWED}"))
}

/// Why these parts can't be drawn in this style; `None` when they can.
pub fn request_error(parts: &[SymbolRequest], options: &str) -> Option<String> {
    if parts.is_empty() || parts.len() > MAX_PARTS {
        return Some(format!("Send between 1 and {MAX_PARTS} parts."));
    }
    parts
        .iter()
        .find_map(part_error)
        .or_else(|| options_error(options))
}

/// A part's key and options as its picture takes them: `nmos, bodydiode`.
fn keys(part: &SymbolRequest) -> String {
    std::iter::once(part.tikz.as_str())
        .chain(part.options.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The pages' TeX (2.8's `symbolsTex`, the same text): the sets' packages, libraries and pics, and
/// the circuitikz shapes of Spectrum's own the parts use, then a path part between two points its
/// glyph's length apart, a node or pic part at the origin, a page each. The picture is
/// circuitikz's, in the style's `options`, when that's loaded. Empty for a request
/// [`request_error`] refuses: nothing but what `safe` passes ever reaches TeX.
pub fn sheet_tex(parts: &[SymbolRequest], options: &str) -> String {
    if request_error(parts, options).is_some() {
        return String::new();
    }
    // the sets the parts come from: a pic's own, circuitikz's for the rest, in the parts' order
    let mut used: Vec<sets::SetTex> = Vec::new();
    for part in parts {
        let set = match part.kind {
            SymbolKind::Pic => sets::set_of_pic(&part.tikz),
            _ => sets::set("circuitikz"),
        };
        if let Some(set) = set.filter(|set| used.iter().all(|u| u.id != set.id)) {
            used.push(set);
        }
    }
    let mut packages = vec!["tikz"];
    let mut libraries: Vec<&str> = Vec::new();
    for set in &used {
        for name in set.packages() {
            if !packages.contains(&name) {
                packages.push(name);
            }
        }
        for name in set.libraries() {
            if !libraries.contains(&name) {
                libraries.push(name);
            }
        }
    }
    let circuitikz = packages.contains(&"circuitikz");
    let environment = if circuitikz {
        "circuitikz"
    } else {
        "tikzpicture"
    };
    let picture = if circuitikz {
        format!("\\begin{{circuitikz}}[{options}]")
    } else {
        "\\begin{tikzpicture}".to_owned()
    };
    // a manometer with a liquid or a level set: its keyed body, which draws the plain ones the same
    let keyed = parts.iter().any(|part| {
        part.kind == SymbolKind::Pic
            && !part.options.is_empty()
            && sets::keyed_pic(&part.tikz).is_some()
    });

    let mut lines = vec![PREAMBLE[0].to_owned()];
    lines.extend(
        packages
            .iter()
            .map(|name| format!("\\usepackage{{{name}}}")),
    );
    if !libraries.is_empty() {
        lines.push(format!("\\usetikzlibrary{{{}}}", libraries.join(",")));
    }
    lines.extend(PREAMBLE[1..9].iter().map(|&line| line.to_owned()));
    if keyed {
        lines.push(sets::fluid_keys().to_owned());
    }
    for set in &used {
        lines.extend(set.pics().map(|(key, body)| {
            let body = sets::keyed_pic(key).filter(|_| keyed).unwrap_or(body);
            sets::pic_definition(key, body)
        }));
    }
    if circuitikz {
        // Spectrum's own circuitikz shapes the parts use
        let drawn: Vec<String> = parts
            .iter()
            .filter(|part| part.kind != SymbolKind::Pic)
            .map(keys)
            .collect();
        lines.extend(sets::shape_definitions(&drawn));
    }
    lines.push("\\begin{document}".to_owned());
    for (i, part) in parts.iter().enumerate() {
        let n = i + 1;
        let node = format!("spectrum{n}");
        let keys = keys(part);
        let pins: String = part
            .pins
            .iter()
            .map(|pin| match part.kind {
                SymbolKind::Pic => format!("\\spectrumpin{{{node}-{pin}}}{{center}}{{{pin}}}"),
                _ => format!("\\spectrumpin{{{node}}}{{{pin}}}{{{pin}}}"),
            })
            .collect();
        let drawn = match part.kind {
            // drawn once into a box that's thrown away, to measure the glyph
            SymbolKind::Path => format!(
                "\\sbox0{{{picture}\\draw (0,0) to[{keys}, n={node}m] (10,0);\\spectrummeasure{{{node}m}}\\end{{circuitikz}}}}{picture}\\draw (-\\the\\spectrumhalf,0) to[{keys}, n={node}] (\\the\\spectrumhalf,0);\\typeout{{SPECTRUM half \\the\\spectrumhalf}}"
            ),
            SymbolKind::Pic => {
                let options = if part.options.is_empty() {
                    String::new()
                } else {
                    format!("[{}]", part.options.join(", "))
                };
                format!(
                    "{picture}\\pic{options} ({node}) at (0,0) {{{}}};",
                    part.tikz
                )
            }
            SymbolKind::Node => format!("{picture}\\node[{keys}] ({node}) at (0,0) {{}};"),
        };
        lines.push(format!(
            "\\begin{{spectrumpage}}\\typeout{{SPECTRUM page {n}}}{drawn}{pins}\\spectrumbox\\end{{{environment}}}\\end{{spectrumpage}}"
        ));
    }
    lines.push("\\end{document}".to_owned());
    lines.push(String::new());
    lines.join("\n")
}

/// A pin as the log gives it: from the part's reference point in PDF points, y up.
#[derive(Clone, Debug, PartialEq)]
pub struct PagePin {
    pub name: String,
    pub x: f64,
    pub y: f64,
}

/// One part's page as the log describes it (2.8's `readPages`), in PDF points.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolPage {
    /// The request's id.
    pub id: String,
    /// 1-based.
    pub page: usize,
    pub width: f64,
    pub height: f64,
    /// The part's reference point from the page's top-left corner, y down.
    pub origin: (f64, f64),
    /// A path part's two ends first, as `start` and `end`.
    pub pins: Vec<PagePin>,
    /// The page's TeX error, its first line; empty when the part drew.
    pub error: String,
}

/// TeX's points as the PDF's, to three decimals (rounded as JavaScript's `Math.round` does).
fn points(pt: f64) -> f64 {
    (pt * TO_BP * 1000. + 0.5).floor() / 1000.
}

/// The number a dimension starts with, as JavaScript's `parseFloat` reads `12.5pt`.
fn dimension(text: &str) -> f64 {
    static NUMBER: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"^\s*[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?").ok());
    NUMBER
        .as_ref()
        .and_then(|number| number.find(text))
        .and_then(|found| found.as_str().trim().parse().ok())
        .unwrap_or(f64::NAN)
}

/// A `-file-line-error` line (`./main.tex:12: …`, `main.tex:12: …`, `C:/…/main.tex:12: …`) or a
/// plain TeX error (`! …`): what is left after its start.
fn error_of(line: &str) -> Option<&str> {
    static START: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^(?:(?:[A-Za-z]:)?[^:\n]*\.(?:tex|sty|cls|def|cfg):\d+: |! )").ok()
    });
    let found = START.as_ref()?.find(line)?;
    Some(line[found.end()..].trim())
}

/// TeX breaks its log's lines at 79 characters; a `SPECTRUM` line is put back together.
fn unwrapped(log: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut open = false;
    for line in log.lines() {
        match lines.last_mut() {
            Some(last) if open => last.push_str(line),
            _ => lines.push(line.to_owned()),
        }
        open = line.chars().count() == 79;
    }
    lines
}

#[derive(Default)]
struct Read {
    pins: Vec<PagePin>,
    half: Option<f64>,
    area: Option<Vec<f64>>,
    error: String,
}

/// Each part's page from the log: its size and reference point (from the page's top-left corner,
/// y down), and its pins as offsets from the reference point (y up, as TikZ has them), all in PDF
/// points. A path part's ends are its `start` and `end` pins. A page with a TeX error carries the
/// error's first line; `engine` names who didn't draw a page without one.
pub fn read_pages(parts: &[SymbolRequest], log: &str, engine: &str) -> Vec<SymbolPage> {
    let mut read: Vec<Read> = parts.iter().map(|_| Read::default()).collect();
    let mut page: Option<usize> = None;
    for line in unwrapped(log) {
        let spectrum = line
            .strip_prefix("SPECTRUM ")
            .and_then(|rest| rest.split_once(' '));
        if let Some(("page", rest)) = spectrum {
            page = rest
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .filter(|&i| i < read.len());
            // the last pass's is the page: a compile that ran TeX twice says everything twice
            if let Some(at) = page {
                read[at] = Read {
                    error: std::mem::take(&mut read[at].error),
                    ..Read::default()
                };
            }
            continue;
        }
        let Some(at) = page.and_then(|i| read.get_mut(i)) else {
            continue;
        };
        match spectrum {
            Some(("half", rest)) => at.half = rest.split(' ').next().map(dimension),
            Some(("pin", rest)) => {
                let mut words = rest.split(' ');
                let (x, y) = (words.next(), words.next());
                at.pins.push(PagePin {
                    name: words.collect::<Vec<_>>().join(" "),
                    x: points(x.map_or(f64::NAN, dimension)),
                    y: points(y.map_or(f64::NAN, dimension)),
                });
            }
            Some(("box", rest)) => at.area = Some(rest.split(' ').map(dimension).collect()),
            // MiKTeX names the file without TeX Live's ./, and may give a drive letter
            _ => {
                if at.error.is_empty()
                    && let Some(error) = error_of(&line)
                {
                    error.clone_into(&mut at.error);
                }
            }
        }
    }
    parts
        .iter()
        .zip(read)
        .enumerate()
        .map(|(i, (part, read))| {
            let mut page = SymbolPage {
                id: part.id.clone(),
                page: i + 1,
                width: 0.,
                height: 0.,
                origin: (0., 0.),
                pins: read.pins,
                error: read.error,
            };
            let area = read
                .area
                .filter(|area| area.len() >= 4 && area.iter().all(|d| d.is_finite()));
            let Some(area) = area else {
                if page.error.is_empty() {
                    page.error = format!("{engine} didn’t draw this part.");
                }
                return page;
            };
            let (min_x, min_y, max_x, max_y) = (area[0], area[1], area[2], area[3]);
            let half = read
                .half
                .filter(|half| part.kind == SymbolKind::Path && half.is_finite());
            if let Some(half) = half {
                page.pins
                    .retain(|pin| pin.name != "start" && pin.name != "end");
                let end = |name: &str, x: f64| PagePin {
                    name: name.to_owned(),
                    x: points(x),
                    y: 0.,
                };
                page.pins
                    .splice(0..0, [end("start", -half), end("end", half)]);
            }
            page.width = points(max_x - min_x + 2. * BORDER_PT);
            page.height = points(max_y - min_y + 2. * BORDER_PT);
            page.origin = (points(BORDER_PT - min_x), points(BORDER_PT + max_y));
            page
        })
        .collect()
}
