//! Mermaid: the text-first diagrams of Blueprint 9E. 2.8's eleven starting points live here, and
//! the pure part of drawing one: the settings a diagram of its own may not widen, the SVG set to
//! its own size before it is rasterised, and the PNG put on one PDF page at its CSS size.

mod render;
#[cfg(test)]
mod tests;

pub(crate) use render::{Picture, Raster, cli_svg};

use crate::format::{DiagramCode, js_number};
use crate::i18n::t;
use crate::studio::{Parsed, StudioError};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use image::{ImageDecoder as _, ImageFormat};
use serde_json::{Map, Value, json};
use spectrum_core::{notice_fill, notice_text};
use spectrum_ui::i18n::diagram::graphs::Key as K;
use std::io::Write as _;

/// A Markdown document's `mermaid` fenced block drawn as a compile keeps it (2.8's `drawMermaid`): a PNG on
/// white at [`RASTER_SCALE`], in the composer's light settings, by the Mermaid CLI. Blocking: run it
/// off the UI thread.
pub fn draw_png(code: &str) -> Result<Vec<u8>, String> {
    let svg = cli_svg(code, &applied(false, code)).map_err(|e| e.to_string())?;
    Raster::from_svg(&svg)
        .map(|raster| raster.picture.png)
        .map_err(|e| e.to_string())
}

/// A starting point: its id, its name in the template menu, and the code it starts with.
pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    pub code: &'static str,
}

/// 2.8's starting points, in its order (``templates.ts``).
pub const TEMPLATES: [Template; 11] = [
    Template {
        id: "flowchart",
        label: "Flowchart",
        code: "flowchart TD\n  start([Start]) --> collect[/Collect the samples/]\n  collect --> check{Enough of them?}\n  check -- Yes --> measure[Measure each one]\n  check -- No --> collect\n  measure --> stop([Write up])\n",
    },
    Template {
        id: "sequence",
        label: "Sequence diagram",
        code: "sequenceDiagram\n  participant C as Client\n  participant S as Server\n  C->>S: Request a page\n  S-->>C: The page\n  C->>S: Send the form\n  S-->>C: Saved\n",
    },
    Template {
        id: "class",
        label: "Class diagram",
        code: "classDiagram\n  class Experiment {\n    +String name\n    +run() Result\n  }\n  class Result {\n    +float value\n  }\n  Experiment \"1\" --> \"*\" Result : produces\n",
    },
    Template {
        id: "state",
        label: "State diagram",
        code: "stateDiagram-v2\n  [*] --> Draft\n  Draft --> Submitted : submit\n  Submitted --> Draft : changes asked for\n  Submitted --> Accepted : accept\n  Accepted --> [*]\n",
    },
    Template {
        id: "gantt",
        label: "Gantt chart",
        code: "gantt\n  title Project plan\n  dateFormat YYYY-MM-DD\n  section Research\n  Reading      :r1, 2027-02-01, 30d\n  Experiments  :r2, after r1, 60d\n  section Writing\n  First draft  :w1, after r2, 45d\n  Revisions    :w2, after w1, 20d\n",
    },
    Template {
        id: "er",
        label: "Entity–relationship diagram",
        code: "erDiagram\n  STUDENT ||--o{ ENROLMENT : makes\n  COURSE ||--o{ ENROLMENT : has\n  STUDENT {\n    int id PK\n    string name\n  }\n  COURSE {\n    string code PK\n    string title\n  }\n  ENROLMENT {\n    int student FK\n    string course FK\n    int mark\n  }\n",
    },
    Template {
        id: "pie",
        label: "Pie chart",
        code: "pie showData\n  title Time spent on the project\n  \"Reading\" : 25\n  \"Experiments\" : 45\n  \"Writing\" : 30\n",
    },
    Template {
        id: "xychart",
        label: "Bar and line chart",
        code: "xychart-beta\n  title \"Samples measured each month\"\n  x-axis [Feb, Mar, Apr, May, Jun]\n  y-axis \"Samples\" 0 --> 60\n  bar [12, 25, 41, 38, 52]\n  line [12, 25, 41, 38, 52]\n",
    },
    Template {
        id: "mindmap",
        label: "Mind map",
        code: "mindmap\n  root((Thesis))\n    Background\n      Reading\n      Gaps\n    Method\n      Experiments\n      Analysis\n    Writing\n      Drafts\n      Revisions\n",
    },
    Template {
        id: "timeline",
        label: "Timeline",
        code: "timeline\n  title Project milestones\n  2027 Q1 : Reading : Proposal\n  2027 Q2 : Experiments\n  2027 Q3 : Analysis : First draft\n  2027 Q4 : Revisions : Submission\n",
    },
    Template {
        id: "gitgraph",
        label: "Git graph",
        code: "gitGraph\n  commit id: \"Start\"\n  branch feature\n  checkout feature\n  commit id: \"Add the form\"\n  commit id: \"Test it\"\n  checkout main\n  commit id: \"Fix a typo\"\n  merge feature\n  commit id: \"Release\"\n",
    },
];

/// The template with this id.
pub fn template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.id == id)
}

/// An empty Mermaid drawing's model: the flowchart template, as 2.8 starts one.
pub fn empty_model() -> Value {
    json!({ "code": TEMPLATES[0].code })
}

/// The code a Mermaid model holds.
pub fn code(model: &Value) -> Result<DiagramCode, StudioError> {
    let body = model
        .get("code")
        .and_then(Value::as_str)
        .ok_or_else(|| StudioError::Model(t(K::MermaidUnread).into()))?;
    Ok(DiagramCode {
        body: body.to_owned(),
        packages: Vec::new(),
        libraries: Vec::new(),
    })
}

/// A Mermaid drawing read back: the whole text is its model, as 2.8 keeps it.
pub fn parse(picture: &str) -> Parsed {
    Parsed {
        model: json!({ "code": picture }),
        style: None,
        raw: Vec::new(),
    }
}

// ─── the settings a diagram may not widen ───

/// The keys a diagram's own `` %%{init}%% `` line or front matter may not change (2.8's `secure`
/// list). Mermaid drops them at any depth, so `flowchart.htmlLabels` goes too: HTML labels would
/// let an `<img>` fetch, and theme CSS or a font family is written into a style sheet where `url()`
/// can. The first six are Mermaid's own; giving the list replaces them.
pub const SECURE: [&str; 10] = [
    "secure",
    "securityLevel",
    "startOnLoad",
    "maxTextSize",
    "suppressErrorRendering",
    "maxEdges",
    "htmlLabels",
    "themeCSS",
    "fontFamily",
    "altFontFamily",
];

/// Mermaid's settings: `strict` security, no HTML labels, no diagram CSS of its own, an error as a
/// rejection rather than Mermaid's own error picture, and the theme the app is in.
pub fn config(dark: bool) -> Value {
    json!({
        "startOnLoad": false,
        "securityLevel": "strict",
        "htmlLabels": false,
        "suppressErrorRendering": true,
        "theme": if dark { "dark" } else { "default" },
        "secure": SECURE,
    })
}

/// The settings a diagram asks for in a `` %%{init: …}%% `` directive, when it has one.
fn directive(code: &str) -> Option<Value> {
    let rest = &code[code.find("%%{")? + 3..];
    let body = rest[..rest.find("}%%")?].trim();
    let asked = body.strip_prefix("init:")?.trim();
    serde_json::from_str::<Value>(asked)
        .ok()
        .filter(Value::is_object)
}

/// The settings a diagram asks for in YAML front matter, when it has some. 2.8 hands front matter
/// to Mermaid's YAML reader; this reads the subset the composer writes: a `config:` block of
/// `key: value` lines whose values are JSON, or plain words.
fn front_matter(code: &str) -> Option<Value> {
    let rest = code
        .strip_prefix("---\n")
        .or_else(|| code.strip_prefix("---\r\n"))?;
    let end = rest.find("\n---")?;
    let mut inside = false;
    let mut config = Map::new();
    for line in rest[..end].lines() {
        if !line.starts_with(char::is_whitespace) {
            inside = line.trim_end() == "config:";
            continue;
        }
        if !inside {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let parsed = serde_json::from_str::<Value>(value).unwrap_or_else(|_| {
            let word = value
                .strip_prefix('\'')
                .and_then(|word| word.strip_suffix('\''))
                .unwrap_or(value);
            Value::String(word.to_owned())
        });
        config.insert(key.trim().to_owned(), parsed);
    }
    (!config.is_empty()).then_some(Value::Object(config))
}

/// What a diagram asks for, from its own directive or front matter.
pub fn own_config(code: &str) -> Option<Value> {
    directive(code).or_else(|| front_matter(code))
}

/// The settings in force for this diagram: 2.8's, with the diagram's own merged over them, except
/// for the keys it may not change, which are dropped at any depth.
pub fn applied(dark: bool, code: &str) -> Value {
    let mut config = config(dark);
    if let Some(own) = own_config(code)
        && let (Some(base), Some(own)) = (config.as_object_mut(), own.as_object())
    {
        merge_secure(base, own);
    }
    config
}

fn merge_secure(base: &mut Map<String, Value>, own: &Map<String, Value>) {
    for (key, value) in own {
        if SECURE.contains(&key.as_str()) {
            continue;
        }
        let clean = without_secure(value);
        match (base.get_mut(key), clean) {
            (Some(Value::Object(base)), Value::Object(own)) => merge_secure(base, &own),
            (_, clean) => {
                base.insert(key.clone(), clean);
            }
        }
    }
}

/// A setting with the keys a diagram may not change taken out at any depth.
fn without_secure(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| !SECURE.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), without_secure(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_secure).collect()),
        other => other.clone(),
    }
}

// ─── the SVG, at its own size ───

/// How many pixels each CSS pixel is drawn at, for a picture a document takes (2.8's
/// `RASTER_SCALE`).
pub const RASTER_SCALE: f64 = 3.;

/// An attribute of the SVG's root tag, as it was written.
struct Attr {
    name: String,
    value: String,
    quote: char,
}

/// The root tag's attributes, and the byte just after its `>`.
fn root(svg: &str) -> Option<(Vec<Attr>, usize)> {
    let start = svg.find("<svg")?;
    let rest = &svg[start + 4..];
    let mut quote = None;
    let mut end = None;
    for (i, c) in rest.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), close) if open == close => quote = None,
            (None, '>') => {
                end = Some(i);
                break;
            }
            _ => {}
        }
    }
    let end = start + 4 + end?;
    Some((attrs(&svg[start + 4..end]), end + 1))
}

fn attrs(text: &str) -> Vec<Attr> {
    let mut out = Vec::new();
    let mut at = 0;
    let bytes = text.as_bytes();
    while at < text.len() {
        while at < text.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let name_at = at;
        while at < text.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'=' {
            at += 1;
        }
        if name_at == at {
            at += 1;
            continue;
        }
        let name = text[name_at..at].to_owned();
        while at < text.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut quote = '"';
        let mut value = String::new();
        if at < text.len() && bytes[at] == b'=' {
            at += 1;
            while at < text.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            if at < text.len() && matches!(bytes[at], b'"' | b'\'') {
                quote = bytes[at] as char;
                at += 1;
                let value_at = at;
                while at < text.len() && bytes[at] as char != quote {
                    at += 1;
                }
                value.push_str(&text[value_at..at]);
                at += 1;
            } else {
                let value_at = at;
                while at < text.len() && !bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                value.push_str(&text[value_at..at]);
            }
        }
        out.push(Attr { name, value, quote });
    }
    out
}

/// The size a Mermaid SVG draws at, from its `viewBox`; 800 × 600 when it says nothing, as 2.8's
/// default.
pub fn svg_size(svg: &str) -> (f64, f64) {
    let Some((attributes, _)) = root(svg) else {
        return (800., 600.);
    };
    let view = attributes
        .iter()
        .find(|attribute| attribute.name == "viewBox")
        .map_or("", |attribute| attribute.value.as_str());
    let parts: Vec<f64> = view
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    match parts.get(2..4) {
        Some([width, height]) => (*width, *height),
        _ => (800., 600.),
    }
}

/// The SVG with its own width and height, and without the container style Mermaid gives it: an
/// image needs its own size to be drawn at (2.8's `svgToPng`).
pub fn image_svg(svg: &str) -> Option<String> {
    let (attributes, after) = root(svg)?;
    let (width, height) = svg_size(svg);
    let mut attributes: Vec<Attr> = attributes
        .into_iter()
        .filter(|attribute| attribute.name != "style")
        .collect();
    for (name, value) in [("width", js_number(width)), ("height", js_number(height))] {
        match attributes
            .iter_mut()
            .find(|attribute| attribute.name == name)
        {
            Some(attribute) => attribute.value = value,
            None => attributes.push(Attr {
                name: name.to_owned(),
                value,
                quote: '"',
            }),
        }
    }
    let mut out = String::from("<svg");
    for attribute in attributes {
        out.push(' ');
        out.push_str(&attribute.name);
        if !attribute.value.is_empty() {
            out.push('=');
            out.push(attribute.quote);
            out.push_str(&attribute.value);
            out.push(attribute.quote);
        }
    }
    out.push('>');
    out.push_str(&svg[after..]);
    Some(out)
}

// ─── the PNG on a PDF page ───

/// Why a Mermaid picture couldn't be made.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("{}", notice_text(K::MermaidScale))]
    Scale,
    #[error("{}", notice_fill(K::MermaidPngUnread, &[("why", .0)]))]
    Png(String),
}

impl ExportError {
    fn png(error: impl std::fmt::Display) -> Self {
        Self::Png(error.to_string())
    }
}

/// A PNG's width and height in pixels.
pub fn png_size(png: &[u8]) -> Result<(u32, u32), ExportError> {
    let decoder =
        image::codecs::png::PngDecoder::new(std::io::Cursor::new(png)).map_err(ExportError::png)?;
    Ok(decoder.dimensions())
}

/// A PNG as one PDF page, at the PNG's CSS size (96 pixels an inch, 72 PDF points an inch): the
/// picture is kept at its high resolution without being enlarged on the page (2.8's `pngToPdf`).
///
/// # Errors
/// The scale isn't a positive number, or the PNG can't be read.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a colour channel rounded and clamped to 0..=255"
)]
pub fn png_to_pdf(png: &[u8], raster_scale: f64) -> Result<Vec<u8>, ExportError> {
    if !raster_scale.is_finite() || raster_scale <= 0. {
        return Err(ExportError::Scale);
    }
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(ExportError::png)?
        .to_rgba8();
    let (width, height) = image.dimensions();
    let points = |pixels: u32| f64::from(pixels) / raster_scale * 72. / 96.;
    // drawn on white, as the canvas is before it is read back
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for pixel in image.pixels() {
        let [r, g, b, a] = pixel.0;
        let alpha = f64::from(a) / 255.;
        let over_white =
            |channel: u8| (f64::from(channel) * alpha + 255. * (1. - alpha)).round() as u8;
        rgb.extend([over_white(r), over_white(g), over_white(b)]);
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&rgb).map_err(ExportError::png)?;
    let data = encoder.finish().map_err(ExportError::png)?;
    Ok(pdf_page(
        points(width),
        points(height),
        (width, height),
        &data,
    ))
}

/// One page of one image: the catalog, the page tree, the page, the image's own object and the
/// content that draws it edge to edge, then the cross-reference table.
fn pdf_page(width: f64, height: f64, pixels: (u32, u32), image: &[u8]) -> Vec<u8> {
    let (w, h) = (js_number(width), js_number(height));
    let content = format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q");
    let mut image_object = format!(
        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
        pixels.0,
        pixels.1,
        image.len()
    )
    .into_bytes();
    image_object.extend_from_slice(image);
    image_object.extend_from_slice(b"\nendstream");
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>"
        )
        .into_bytes(),
        image_object,
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).into_bytes(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let count = objects.len() + 1;
    out.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}
