//! The sheets a studio's canvas wants drawn (a circuit's symbols in the drawing's style): each is
//! compiled off the UI thread with the preview's compiler, its pages' outlines are read out of the
//! PDF, and the studio is handed them, then draws with them from then on.

use super::ComposerView;
use crate::i18n::{t, tf};
use crate::preview::PreviewCompiler;
use crate::scene::{Dash, Paint, Pt, Seg, Shape, Stroke};
use crate::studio::{DrawnPage, DrawnSheet, Sheet};
use gpui_kit::Context;
use spectrum_pdf::{PageMark, PageVectors, PathStep, PathStroke, PdfEngine, PdfError, Rgba};
use spectrum_ui::i18n::diagram::Key;
use std::sync::Arc;

/// Black is the canvas's ink, so a dark canvas turns it light; white is its paper.
fn paint(colour: Rgba) -> Paint {
    match colour {
        [0, 0, 0, _] => Paint::Ink,
        [255, 255, 255, _] => Paint::Paper,
        [r, g, b, _] => Paint::Rgb(r, g, b),
    }
}

fn stroke(line: &PathStroke) -> Stroke {
    // TikZ's dots are under a point long, its dashes longer
    let dash = match line.dash.first() {
        None => Dash::Solid,
        Some(&on) if on < 1. => Dash::Dotted,
        Some(_) => Dash::Dashed,
    };
    Stroke {
        paint: paint(line.colour),
        width: line.width,
        dash,
    }
}

/// A page's paths and text as the studio keeps them: points from its top left, y down, a line's
/// width and a text's size in points.
pub(crate) fn drawn_page(page: &PageVectors) -> DrawnPage {
    let shapes = page
        .marks
        .iter()
        .map(|mark| match mark {
            PageMark::Path(path) => Shape::Path {
                segments: path
                    .steps
                    .iter()
                    .map(|step| match *step {
                        PathStep::Move { x, y } => Seg::Move(Pt::new(x, y)),
                        PathStep::Line { x, y } => Seg::Line(Pt::new(x, y)),
                        PathStep::Curve {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => Seg::Curve {
                            c1: Pt::new(x1, y1),
                            c2: Pt::new(x2, y2),
                            to: Pt::new(x, y),
                        },
                        PathStep::Close => Seg::Close,
                    })
                    .collect(),
                fill: path.fill.map(paint),
                stroke: path.stroke.as_ref().map(stroke),
            },
            PageMark::Text(word) => Shape::Text {
                at: Pt::new(word.x + word.width / 2., word.y + word.height / 2.),
                text: word.text.clone(),
                size: word.size,
                paint: paint(word.colour),
                backed: false,
            },
        })
        .collect();
    DrawnPage {
        width: page.width,
        height: page.height,
        shapes,
    }
}

/// Compiles a sheet and reads every page of its PDF. `Err` is user copy.
async fn draw(compiler: Arc<dyn PreviewCompiler>, sheet: Sheet) -> Result<DrawnSheet, String> {
    let outcome = compiler.draw_sheet(sheet).await;
    let Some(pdf) = outcome.pdf else {
        return Err(outcome
            .failure
            .unwrap_or_else(|| t(Key::NoSymbolsPdf).into()));
    };
    let unreadable = |e: PdfError| tf(Key::SymbolsPdfUnreadable, &[("error", &e)]);
    let engine = PdfEngine::shared().map_err(unreadable)?;
    let doc = engine.open(pdf).await.map_err(unreadable)?;
    let mut read = Vec::with_capacity(doc.pages.len());
    for page in (0u32..).take(doc.pages.len()) {
        read.push(engine.vectors(doc.id, page).await);
    }
    engine.close(doc.id);
    let pages = read
        .into_iter()
        .map(|page| page.map(|vectors| drawn_page(&vectors)))
        .collect::<Result<_, _>>()
        .map_err(unreadable)?;
    Ok(DrawnSheet {
        pages,
        log: outcome.log,
    })
}

impl ComposerView {
    /// The drawing opened or changed: the sheets its studio still wants, each drawn off the UI
    /// thread and handed back, then the canvas drawn again with them.
    pub(super) fn ask_sheets(&self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let (Some(studio), Some(drawing)) = (editor.session.studio(), editor.session.drawing())
        else {
            return;
        };
        for sheet in studio.sheets(drawing) {
            let studio = studio.clone();
            let key = sheet.key.clone();
            let drawing = cx
                .background_executor()
                .spawn(draw(self.options.compiler.clone(), sheet));
            cx.spawn(async move |this, cx| {
                let drawn = drawing.await;
                // told even when the window has closed, so the studio stops waiting for it
                studio.sheet_drawn(&key, drawn.as_ref().map_err(String::as_str));
                let _ = this.update(cx, |this, cx| {
                    if let Some(editor) = this.editor_mut() {
                        editor.scene = editor.session.scene();
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;
    use crate::draw::PT_PER_GRID;
    use crate::draw::symbols::{SymbolKind, SymbolRequest, SymbolStore};
    use crate::preview::SheetOutcome;
    use futures::future::BoxFuture;
    use spectrum_pdf::{PagePath, PageWord};

    #[test]
    fn a_pages_paths_and_text_become_shapes_in_points() {
        let page = PageVectors {
            width: 40.,
            height: 20.,
            marks: vec![
                PageMark::Path(PagePath {
                    steps: vec![
                        PathStep::Move { x: 1., y: 2. },
                        PathStep::Curve {
                            x1: 3.,
                            y1: 4.,
                            x2: 5.,
                            y2: 6.,
                            x: 7.,
                            y: 8.,
                        },
                        PathStep::Close,
                    ],
                    fill: Some([255, 255, 255, 255]),
                    stroke: Some(PathStroke {
                        colour: [0, 0, 0, 255],
                        width: 0.4,
                        dash: vec![0.4, 2.],
                    }),
                }),
                PageMark::Text(PageWord {
                    text: "R".into(),
                    x: 10.,
                    y: 4.,
                    width: 6.,
                    height: 8.,
                    size: 10.,
                    colour: [200, 0, 0, 255],
                }),
            ],
        };
        let drawn = drawn_page(&page);
        assert_eq!((drawn.width, drawn.height), (40., 20.));
        assert_eq!(
            drawn.shapes,
            vec![
                Shape::Path {
                    segments: vec![
                        Seg::Move(Pt::new(1., 2.)),
                        Seg::Curve {
                            c1: Pt::new(3., 4.),
                            c2: Pt::new(5., 6.),
                            to: Pt::new(7., 8.),
                        },
                        Seg::Close,
                    ],
                    fill: Some(Paint::Paper),
                    stroke: Some(Stroke {
                        paint: Paint::Ink,
                        width: 0.4,
                        dash: Dash::Dotted,
                    }),
                },
                Shape::Text {
                    at: Pt::new(13., 8.),
                    text: "R".into(),
                    size: 10.,
                    paint: Paint::Rgb(200, 0, 0),
                    backed: false,
                },
            ]
        );
    }

    /// Answers every sheet with a PDF already made.
    struct Made(SheetOutcome);

    impl PreviewCompiler for Made {
        fn compile(
            &self,
            _: crate::preview::PreviewJob,
        ) -> BoxFuture<'static, crate::preview::PreviewOutcome> {
            Box::pin(async { crate::preview::PreviewOutcome::default() })
        }

        fn draw_sheet(&self, _: Sheet) -> BoxFuture<'static, SheetOutcome> {
            let made = self.0.clone();
            Box::pin(async move { made })
        }
    }

    /// The whole road with the TeX on this computer: the store's sheet through pdfLaTeX, PDFium
    /// and [`drawn_page`] back into symbols. Skipped without pdfLaTeX on the PATH or PDFium.
    #[test]
    fn pdflatex_draws_a_resistor_and_an_nmos_with_their_pins() {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let Some(pdflatex) = spectrum_compile::find_executable("pdflatex", &path) else {
            return;
        };
        if PdfEngine::shared().is_err() {
            return;
        }
        let part = |id: &str, kind, pins: &[&str]| SymbolRequest {
            id: id.into(),
            tikz: id.into(),
            kind,
            options: Vec::new(),
            pins: pins.iter().map(|&p| p.to_owned()).collect(),
        };
        let parts = [
            SymbolRequest {
                tikz: "R".into(),
                ..part("resistor", SymbolKind::Path, &[])
            },
            part("nmos", SymbolKind::Node, &["G", "D", "S"]),
        ];
        let store = SymbolStore::new();
        let sheet = store.sheets("american", &parts).remove(0);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("symbols.tex"), &sheet.tex).unwrap();
        std::process::Command::new(pdflatex)
            .args([
                "-interaction=nonstopmode",
                "-no-shell-escape",
                "-file-line-error",
                "symbols.tex",
            ])
            .current_dir(dir.path())
            .output()
            .unwrap();
        let made = Made(SheetOutcome {
            pdf: Some(dir.path().join("symbols.pdf")),
            log: std::fs::read_to_string(dir.path().join("symbols.log")).unwrap(),
            failure: None,
        });
        let key = sheet.key.clone();
        let drawn = futures::executor::block_on(draw(Arc::new(made), sheet)).unwrap();
        assert_eq!(drawn.pages.len(), 2);
        store.drawn(&key, Ok(&drawn));
        assert_eq!(store.failure("american", "resistor"), None);

        let resistor = store.symbol("american", "resistor").unwrap();
        assert!(resistor.shapes.len() >= 2, "its leads and zigzag");
        // circuit.json's outline: its ends at ±15.874 pt
        let length = resistor.length.unwrap();
        assert!(
            (length - 2. * 15.874 / PT_PER_GRID).abs() < 0.05,
            "{length}"
        );
        assert!(resistor.outline.min_x < -2. && resistor.outline.max_x > 2.);

        let nmos = store.symbol("american", "nmos").unwrap();
        assert!(nmos.shapes.len() >= 3);
        let pin = |name: &str| nmos.pins.iter().find(|(n, _)| n == name).unwrap().1;
        let near = |p: crate::draw::P, x: f64, y: f64| {
            (p.x - x / PT_PER_GRID).abs() < 0.05 && (p.y - y / PT_PER_GRID).abs() < 0.05
        };
        assert!(near(pin("G"), -27.779, 0.), "{:?}", pin("G"));
        assert!(near(pin("D"), 0., 21.827), "{:?}", pin("D"));
        assert!(near(pin("S"), 0., -21.827), "{:?}", pin("S"));
    }
}
