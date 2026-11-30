//! The PDFium thread on a real pdfLaTeX PDF (`fixtures/three-pages.pdf`). Skips, saying why,
//! when PDFium hasn't been fetched (`cargo xtask fetch-pdfium`).

use futures::executor::block_on;
use spectrum_pdf::{PageColour, PdfDoc, PdfEngine, PdfError, PixelRect, RenderRequest};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/three-pages.pdf")
}

fn engine() -> Option<PdfEngine> {
    match PdfEngine::shared() {
        Ok(engine) => Some(engine),
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

fn full(doc: &PdfDoc, page: u32, scale: f32, colour: PageColour) -> RenderRequest {
    let (width, height) = spectrum_pdf::page_pixels(doc.pages[page as usize], scale);
    RenderRequest {
        doc: doc.id,
        page,
        scale,
        colour,
        rects: vec![PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        }],
    }
}

fn pixel(bgra: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * width + x) * 4) as usize;
    [bgra[i + 2], bgra[i + 1], bgra[i]]
}

#[test]
fn opens_a_multi_page_pdf_with_its_page_sizes() {
    let Some(engine) = engine() else { return };
    let doc = block_on(engine.open(fixture())).unwrap();
    assert_eq!(doc.pages.len(), 3);
    let (a5w, a5h) = (419.53, 595.28);
    assert!((doc.pages[0].width - a5w).abs() < 0.1 && (doc.pages[0].height - a5h).abs() < 0.1);
    assert!(
        (doc.pages[2].width - a5h).abs() < 0.1,
        "page 3 is landscape"
    );
    let again = block_on(engine.open(fixture())).unwrap();
    assert_ne!(doc.id, again.id, "a reload is a new document");
    engine.close(doc.id);
    engine.close(again.id);
}

#[test]
fn renders_pages_and_regions_with_colours() {
    let Some(engine) = engine() else { return };
    let doc = block_on(engine.open(fixture())).unwrap();
    let request = full(&doc, 1, 1.5, PageColour::White);
    let rect = request.rects[0];
    let page = block_on(engine.render(request)).unwrap().remove(0);
    assert_eq!(page.bgra.len(), (rect.width * rect.height * 4) as usize);
    assert_eq!(pixel(&page.bgra, rect.width, 2, 2), [255, 255, 255]);
    let inked = page
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 128 && p[2] > 200) // the red curve and orange dots
        .count();
    assert!(inked > 100, "the TikZ figure is drawn ({inked} red pixels)");

    // a region is the same pixels as that part of the whole page
    let region = PixelRect {
        x: 100,
        y: 150,
        width: 200,
        height: 120,
    };
    let tile = block_on(engine.render(RenderRequest {
        rects: vec![region],
        ..full(&doc, 1, 1.5, PageColour::White)
    }))
    .unwrap()
    .remove(0);
    let mut differ = 0;
    for y in 0..region.height {
        for x in 0..region.width {
            let a = pixel(&tile.bgra, region.width, x, y);
            let b = pixel(&page.bgra, rect.width, region.x + x, region.y + y);
            if a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 8) {
                differ += 1;
            }
        }
    }
    assert!(differ < 20, "{differ} pixels differ from the full render");

    let dark = block_on(engine.render(full(&doc, 0, 1., PageColour::Dark)))
        .unwrap()
        .remove(0);
    assert_eq!(
        pixel(&dark.bgra, dark.rect.width, 1, 1),
        PageColour::Dark.paper()
    );
    engine.close(doc.id);
}

#[test]
fn errors_say_what_happened() {
    let Some(engine) = engine() else { return };
    let missing = block_on(engine.open("/no/such/file.pdf"));
    assert!(matches!(missing, Err(PdfError::Open { .. })));
    let dir = std::env::temp_dir().join(format!("spectrum-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let half = dir.join("half.pdf");
    let bytes = std::fs::read(fixture()).unwrap();
    std::fs::write(&half, &bytes[..bytes.len() / 3]).unwrap();
    // a half-written PDF either opens what it can or fails; it never takes the engine down
    let _ = block_on(engine.open(&half));
    std::fs::write(&half, b"not a pdf").unwrap();
    assert!(matches!(
        block_on(engine.open(&half)),
        Err(PdfError::Open { .. })
    ));
    let doc = block_on(engine.open(fixture())).unwrap();
    engine.close(doc.id);
    let closed = block_on(engine.render(full(&doc, 0, 1., PageColour::White)));
    assert!(matches!(closed, Err(PdfError::Closed)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn reads_a_pages_text_as_lines_with_boxes() {
    let Some(engine) = engine() else { return };
    let doc = block_on(engine.open(fixture())).unwrap();
    let lines = block_on(engine.lines(doc.id, 0)).unwrap();
    let heading = &lines[0];
    assert!(heading.text.contains("Analysis problems"), "{lines:?}");
    // 18 mm margins on A5: the heading starts at the left margin, near the top
    assert!(
        (heading.x - 51.).abs() < 3. && heading.y < 90.,
        "{heading:?}"
    );
    let found = spectrum_pdf::text::find_words(&lines, &["keep", "their", "hue"]).unwrap();
    let line = &lines[found.start];
    assert!(line.y > heading.y && line.width > 100., "{line:?}");
    let under = spectrum_pdf::text::line_at(&lines, line.y + line.height / 2.).unwrap();
    assert_eq!(under.text, line.text);
    assert!(matches!(
        block_on(engine.lines(doc.id, 9)),
        Err(PdfError::Text { page: 10, .. })
    ));
    engine.close(doc.id);
}

#[test]
fn reads_what_review_checks() {
    let Some(engine) = engine() else { return };
    let facts = block_on(engine.facts(fixture())).unwrap();
    assert_eq!(facts.version, "1.7");
    assert!(!facts.encrypted && !facts.tagged && !facts.outline);
    assert_eq!(facts.pages.len(), 3);
    assert!(facts.pages[0].text.contains("Analysis problems"));
    assert!(facts.pages[0].chars > 100 && facts.pages[0].small_chars == 0);
    // the landscape page keeps the portrait text block, so its text runs past the page's foot
    let outside: Vec<bool> = facts.pages.iter().map(|p| p.outside).collect();
    assert_eq!(outside, [false, false, true]);
    assert!((facts.pages[2].width - 595.28).abs() < 0.1, "landscape");
    let fonts = facts.fonts.unwrap();
    assert!(
        !fonts.is_empty() && fonts.iter().all(|f| f.embedded && !f.type3),
        "{fonts:?}"
    );
    assert!(matches!(
        block_on(engine.facts(fixture().with_file_name("none.pdf"))),
        Err(PdfError::Open { .. })
    ));
}

fn links_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/links.pdf")
}

#[test]
fn reads_bookmarks_links_and_finds_words() {
    use spectrum_pdf::LinkTarget;
    let Some(engine) = engine() else { return };
    let doc = block_on(engine.open(links_fixture())).unwrap();
    let outline = block_on(engine.outline(doc.id)).unwrap();
    let titles: Vec<(&str, usize)> = outline
        .iter()
        .map(|e| (e.title.as_str(), e.level))
        .collect();
    assert_eq!(
        titles,
        [("Introduction", 0), ("Background", 1), ("Method", 0)]
    );
    let method = outline[2].target.unwrap();
    assert_eq!(method.page, 1);
    assert!(method.y.is_some_and(|y| y > 0. && y < 200.), "{method:?}");

    let links = block_on(engine.links(doc.id, 0)).unwrap();
    assert!(
        links
            .iter()
            .any(|l| matches!(&l.target, LinkTarget::Page(t) if t.page == 1)),
        "the ref goes to page 2: {links:?}"
    );
    assert!(
        links.iter().any(
            |l| matches!(&l.target, LinkTarget::Web(u) if u == "https://example.org/spectrum")
        )
    );
    assert!(links.iter().all(|l| l.area.page == 0 && l.area.width > 0.));

    let found = block_on(engine.search(doc.id, "zebra")).unwrap();
    assert_eq!(found.len(), 3, "zebra twice and Zebra once: {found:?}");
    assert_eq!(found[0][0].page, 0);
    assert_eq!(found[2][0].page, 1);
    assert_eq!(
        block_on(engine.search(doc.id, "no such words"))
            .unwrap()
            .len(),
        0
    );
    engine.close(doc.id);
}

#[test]
fn reads_a_tikz_figures_paths_and_text_y_down() {
    use spectrum_pdf::{PageMark, PathStep};
    let Some(engine) = engine() else { return };
    let doc = block_on(engine.open(fixture())).unwrap();
    let page = block_on(engine.vectors(doc.id, 1)).unwrap();
    engine.close(doc.id);
    assert!((page.height - 595.28).abs() < 0.1);
    let paths: Vec<_> = page
        .marks
        .iter()
        .filter_map(|m| match m {
            PageMark::Path(p) => Some(p),
            PageMark::Text(_) => None,
        })
        .collect();
    // the blue!20 rectangle, filled only, 4.4 cm wide
    let rectangle = paths
        .iter()
        .find(|p| p.fill == Some([204, 204, 255, 255]))
        .unwrap();
    assert!(rectangle.stroke.is_none());
    let xs: Vec<f32> = rectangle
        .steps
        .iter()
        .filter_map(|s| match *s {
            PathStep::Move { x, .. } | PathStep::Line { x, .. } => Some(x),
            _ => None,
        })
        .collect();
    let width =
        xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min);
    assert!((width - 4.4 / 2.54 * 72.).abs() < 0.5, "{width}");
    // the very thick red plot: 1.2 TeX points
    let red = paths
        .iter()
        .find_map(|p| p.stroke.as_ref().filter(|s| s.colour == [255, 0, 0, 255]))
        .unwrap();
    assert!(
        (red.width - 1.2 * 72. / 72.27).abs() < 0.01,
        "{}",
        red.width
    );
    // nine orange dots, each four curves; the third is highest, so nearest the page's top
    let dots: Vec<_> = paths
        .iter()
        .filter(|p| p.fill == Some([255, 128, 0, 255]))
        .collect();
    assert_eq!(dots.len(), 9);
    assert_eq!(
        dots[0]
            .steps
            .iter()
            .filter(|s| matches!(s, PathStep::Curve { .. }))
            .count(),
        4
    );
    let top = |p: &spectrum_pdf::PagePath| match p.steps[0] {
        PathStep::Move { y, .. } => y,
        _ => f32::NAN,
    };
    assert!(top(dots[2]) < top(dots[0]) && top(dots[2]) < top(dots[6]));
    // the axis labels, above the x axis's line and beside the y axis's
    let word = |text: &str| {
        page.marks.iter().find_map(|m| match m {
            PageMark::Text(w) if w.text == text => Some(w.clone()),
            _ => None,
        })
    };
    let (x, y) = (word("x").unwrap(), word("y").unwrap());
    assert!(y.y < x.y && (x.size - 10.9091).abs() < 0.01);
}
