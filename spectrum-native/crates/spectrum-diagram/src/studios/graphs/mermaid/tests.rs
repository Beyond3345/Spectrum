//! The Mermaid templates, settings, SVG wrapper and PDF page against 2.8's own checks
//! (`render.check.ts` and `pdf.check.ts`), and against the file 2.8 starts a diagram with.

use super::*;
use crate::format::{DiagramLanguage, read_diagram_file};
use serde_json::json;
use std::io::Read as _;

#[test]
fn the_templates_are_2_8_s() {
    assert_eq!(
        TEMPLATES.map(|template| template.id),
        [
            "flowchart",
            "sequence",
            "class",
            "state",
            "gantt",
            "er",
            "pie",
            "xychart",
            "mindmap",
            "timeline",
            "gitgraph"
        ]
    );
    assert_eq!(TEMPLATES[0].label, "Flowchart");
    assert_eq!(
        TEMPLATES[0].code,
        "flowchart TD\n  start([Start]) --> collect[/Collect the samples/]\n  collect --> check{Enough of them?}\n  check -- Yes --> measure[Measure each one]\n  check -- No --> collect\n  measure --> stop([Write up])\n"
    );
    for template in &TEMPLATES {
        assert!(template.code.ends_with('\n'), "{}", template.id);
        assert!(template.label.len() > 3, "{}", template.id);
        assert_eq!(
            self::template(template.id).map(|found| found.label),
            Some(template.label)
        );
    }
    // the nine the composer names, and the class and state diagrams 2.8 also starts
    for (id, start) in [
        ("sequence", "sequenceDiagram"),
        ("class", "classDiagram"),
        ("state", "stateDiagram-v2"),
        ("gantt", "gantt"),
        ("er", "erDiagram"),
        ("pie", "pie showData"),
        ("xychart", "xychart-beta"),
        ("mindmap", "mindmap"),
        ("timeline", "timeline"),
        ("gitgraph", "gitGraph"),
    ] {
        assert!(
            self::template(id).unwrap().code.starts_with(start),
            "{id} starts {start}"
        );
    }
    assert!(template("nope").is_none());
}

#[test]
fn a_model_is_its_code() {
    assert_eq!(empty_model(), json!({ "code": TEMPLATES[0].code }));
    let model = json!({ "code": "flowchart LR\n  a --> b\n" });
    let written = code(&model).unwrap();
    assert_eq!(written.body, "flowchart LR\n  a --> b\n");
    assert!(written.packages.is_empty() && written.libraries.is_empty());
    let parsed = parse(&written.body);
    assert_eq!(parsed.model, model, "the whole text is the model");
    assert_eq!(parsed.raw.len(), 0);
    assert!(
        code(&json!({})).is_err(),
        "a model without its code is refused"
    );
}

#[test]
fn the_mermaid_file_2_8_wrote_reads_as_its_code() {
    let text = crate::format::tests::fixtures()
        .into_iter()
        .find(|(path, _)| path == "figures/mermaid-1.mmd")
        .map(|(_, text)| text)
        .unwrap();
    let read = read_diagram_file(&text);
    let drawing = read.drawing.unwrap();
    assert_eq!(drawing.language(), DiagramLanguage::Mermaid);
    assert_eq!(code(drawing.model()).unwrap().body, read.code);
    assert_eq!(parse(&read.code).model["code"], read.code);
}

#[test]
fn a_diagram_cannot_widen_the_security() {
    let asks = json!({
        "securityLevel": "loose",
        "htmlLabels": true,
        "flowchart": { "htmlLabels": true, "curve": "linear" },
        "themeCSS": ".node rect { fill: red }",
        "fontFamily": "serif; color: red",
        "altFontFamily": "serif"
    });
    let directive = format!(
        "%%{{init: {}}}%%\nflowchart LR\n  A --> B",
        serde_json::to_string(&asks).unwrap()
    );
    let front_matter = format!(
        "---\nconfig:\n{}\n---\nflowchart LR\n  A --> B",
        asks.as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| format!("  {key}: {}", serde_json::to_string(value).unwrap()))
            .collect::<Vec<_>>()
            .join("\n")
    );
    for (name, code) in [("directive", directive), ("front matter", front_matter)] {
        let config = applied(false, &code);
        assert_eq!(config["securityLevel"], "strict", "{name}: security level");
        assert_eq!(config["htmlLabels"], false, "{name}: HTML labels");
        assert!(
            config["flowchart"].get("htmlLabels").is_none(),
            "{name}: flowchart HTML labels"
        );
        assert_eq!(
            config["flowchart"]["curve"], "linear",
            "{name}: other settings still apply"
        );
        assert!(
            config.get("themeCSS").is_none() && config.get("altFontFamily").is_none(),
            "{name}: no CSS of its own"
        );
        assert!(
            !config["fontFamily"].to_string().contains("red"),
            "{name}: no font family CSS"
        );
        assert_eq!(config["secure"], json!(SECURE), "{name}: the list stays");
    }
    assert_eq!(applied(true, "")["theme"], "dark");
    assert_eq!(applied(false, "")["theme"], "default");
    assert_eq!(applied(false, "")["securityLevel"], "strict");
}

#[test]
fn the_svg_gets_its_own_size() {
    let svg = "<svg id=\"spectrum\" width=\"100%\" style=\"max-width: 800px\" viewBox=\"0 0 640, 480\" xmlns=\"http://www.w3.org/2000/svg\"><g/></svg>";
    assert_eq!(svg_size(svg), (640., 480.));
    let ready = image_svg(svg).unwrap();
    assert!(ready.contains("width=\"640\""), "{ready}");
    assert!(ready.contains("height=\"480\""), "{ready}");
    assert!(!ready.contains("style="), "{ready}");
    assert!(ready.contains("viewBox=\"0 0 640, 480\""), "{ready}");
    assert!(ready.ends_with("<g/></svg>"), "{ready}");
    // no viewBox: 2.8's own default size
    assert_eq!(svg_size("<svg></svg>"), (800., 600.));
    assert_eq!(
        image_svg("<svg class='x'></svg>").unwrap(),
        "<svg class='x' width=\"800\" height=\"600\"></svg>"
    );
    assert!(image_svg("not a picture").is_none());
    assert_eq!(svg_size("<svg viewBox=\"0 0 100\"></svg>"), (800., 600.));
}

/// The four red pixels by two that 2.8's check draws at twice their resolution.
fn tiny_png() -> Vec<u8> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAB/qH1jAAAAEklEQVR4nGP4z8DwHxkzoAsAAA8hD/EEN8afAAAAAElFTkSuQmCC")
        .unwrap()
}

/// The bytes of an object's stream: after its `>>`, `stream` and line break, the Length it gives.
fn stream_of<'a>(pdf: &'a [u8], header: &[u8]) -> &'a [u8] {
    let at = pdf
        .windows(header.len())
        .position(|part| part == header)
        .unwrap()
        + header.len();
    let rest = &pdf[at..];
    let digits: String = rest
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .map(|byte| *byte as char)
        .collect();
    let length: usize = digits.parse().unwrap();
    let marker = b">>\nstream\n";
    let start = at
        + rest
            .windows(marker.len())
            .position(|part| part == marker)
            .unwrap()
        + marker.len();
    &pdf[start..start + length]
}

#[test]
fn a_png_goes_on_one_pdf_page_at_its_own_size() {
    let png = tiny_png();
    assert_eq!(png_size(&png).unwrap(), (4, 2), "four by two pixels");
    let bytes = png_to_pdf(&png, 2.).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&bytes[..5]),
        "%PDF-",
        "PDF file signature"
    );
    let pdf = String::from_utf8_lossy(&bytes);
    assert!(pdf.contains("/Count 1"), "one diagram per page");
    assert!(
        pdf.contains("/MediaBox [0 0 1.5 0.75]"),
        "CSS pixels become PDF points without enlarging the raster: {pdf}"
    );
    assert!(
        pdf.contains("/Subtype /Image"),
        "the picture is embedded, not an empty page"
    );
    assert!(pdf.trim_end().ends_with("%%EOF"));
    // the cross-reference table points at each object in turn
    let table_at = pdf.find("xref\n0 ").unwrap();
    let lines: Vec<&str> = pdf[table_at..].lines().collect();
    let count: usize = lines[1].split(' ').nth(1).unwrap().parse().unwrap();
    assert_eq!(
        count, 6,
        "the catalog, the tree, the page, the picture, the content, the free entry"
    );
    for (i, line) in lines[2..2 + count].iter().enumerate().skip(1) {
        let offset: usize = line[..10].parse().unwrap();
        assert!(
            bytes[offset..].starts_with(format!("{i} 0 obj").as_bytes()),
            "object {i} at its offset"
        );
    }
    // the picture's own stream is the pixels, compressed, red on white
    let header = b"/Filter /FlateDecode /Length ";
    let stream = stream_of(&bytes, header);
    let mut pixels = Vec::new();
    flate2::read::ZlibDecoder::new(stream)
        .read_to_end(&mut pixels)
        .unwrap();
    assert_eq!(pixels.len(), 4 * 2 * 3, "RGB, one byte a channel");
    assert_eq!(&pixels[..3], [255, 0, 0], "the first pixel is red");
    // malformed inputs are refused
    for scale in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(
            matches!(png_to_pdf(&png, scale), Err(ExportError::Scale)),
            "invalid raster scale {scale} refused"
        );
    }
    assert!(png_to_pdf(&[0], 3.).is_err(), "damaged PNG refused");
    assert!(png_size(&[0]).is_err(), "damaged PNG has no size");
}
