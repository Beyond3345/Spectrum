//! Symbols drawn by the user's own TeX in the drawing's style (2.8's `symbolService.js` and
//! `symbols.ts`): one standalone page per part, each part's pins read back from the log, and the
//! page's outlines kept as shapes the canvas draws at any size, turn and colour. No package's
//! drawing ships with Spectrum, and the symbols on the canvas match the PDF the figure compiles to.
//!
//! A studio asks [`SymbolStore::sheets`] for what it still needs, hands the sheets to the frame
//! ([`crate::studio::Studio::sheets`]) and gives what comes back to [`SymbolStore::drawn`].

mod tex;

use super::{GRID_PX, Outline, P, PT_PER_GRID, f};
use crate::scene::{Affine, Shape};
use crate::studio::{DrawnPage, DrawnSheet, Sheet};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
pub use tex::{MAX_PARTS, options_error, part_error};

/// How a part is drawn on its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    /// A circuitikz bipole between two points.
    Path,
    /// A circuitikz node at the origin.
    Node,
    /// A symbol set's `\pic` at the origin.
    Pic,
}

/// One part to draw: 2.8's `symbolRequest`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SymbolRequest {
    /// Names it in the store: the part's id and its options, sorted (`nmos|bodydiode`).
    pub id: String,
    /// The circuitikz key, or the pic's.
    pub tikz: String,
    pub kind: SymbolKind,
    /// Sorted.
    pub options: Vec<String>,
    /// The anchors to read back besides a path part's two ends.
    pub pins: Vec<String>,
}

/// A symbol as the canvas draws it, in grid steps: a node's from its reference point, a path
/// part's from the middle of its symbol with x along the part.
#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    /// Canvas-ready: y down, the reference point (or middle) at (0, 0).
    pub shapes: Vec<Shape>,
    /// What it covers, y up.
    pub outline: Outline,
    /// Its pins, y up. A path part's two ends are `start` and `end`.
    pub pins: Vec<(String, P)>,
    /// A path part's length between its ends.
    pub length: Option<f64>,
}

#[derive(Default)]
struct Inner {
    /// By the style's options, then the request's id.
    symbols: HashMap<String, HashMap<String, Arc<Symbol>>>,
    /// Asked for, drawn or not: `(options, id)`. A part TeX couldn't draw isn't asked for again.
    asked: HashSet<(String, String)>,
    /// Sheets out: key → the style's options and the requests, a page each.
    out: HashMap<String, (String, Vec<SymbolRequest>)>,
    /// Asked for and not drawn, with why (user copy).
    failed: HashMap<(String, String), String>,
}

/// Every symbol drawn so far, by style. One per studio, shared by its drawings.
#[derive(Default)]
pub struct SymbolStore(RwLock<Inner>);

/// A page of a sheet as the canvas draws the part: its outlines moved to the part's reference
/// point (a path part's middle) and sized in grid steps, its pins and what it covers.
fn symbol(part: &SymbolRequest, page: &tex::SymbolPage, drawn: &DrawnPage) -> Symbol {
    let pin = |name: &str| page.pins.iter().find(|pin| pin.name == name);
    // a path part's middle, between its two ends, from the reference point in points (y up)
    let (middle, length) = match (part.kind, pin("start"), pin("end")) {
        (SymbolKind::Path, Some(a), Some(b)) => (
            P::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y)),
            Some((b.x - a.x).abs() / PT_PER_GRID),
        ),
        (SymbolKind::Path, ..) => (P::new(page.width / 2. - page.origin.0, 0.), None),
        _ => (P::default(), None),
    };
    // the page's top-left corner from there, in grid steps
    let min_x = -(page.origin.0 + middle.x) / PT_PER_GRID;
    let max_y = (page.origin.1 - middle.y) / PT_PER_GRID;
    let scale = f(1. / PT_PER_GRID);
    let onto = Affine {
        a: scale,
        b: 0.,
        c: 0.,
        d: scale,
        e: f(min_x),
        f: f(-max_y),
    };
    // a line's width and a text's size are pixels at 100 %, whatever the shape is scaled by
    let look = GRID_PX;
    let shapes = drawn
        .shapes
        .iter()
        .map(|shape| match shape.transformed(&onto) {
            Shape::Path {
                segments,
                fill,
                stroke,
            } => Shape::Path {
                segments,
                fill,
                stroke: stroke.map(|mut stroke| {
                    stroke.width *= look;
                    stroke
                }),
            },
            Shape::Text {
                at,
                text,
                size,
                paint,
                backed,
            } => Shape::Text {
                at,
                text,
                size: size * look,
                paint,
                backed,
            },
            other => other,
        })
        .collect();
    Symbol {
        shapes,
        outline: Outline {
            min_x,
            max_x: min_x + page.width / PT_PER_GRID,
            min_y: max_y - page.height / PT_PER_GRID,
            max_y,
        },
        pins: page
            .pins
            .iter()
            .filter(|pin| part.kind != SymbolKind::Path || !matches!(&*pin.name, "start" | "end"))
            .map(|pin| {
                (
                    pin.name.clone(),
                    P::new(
                        (pin.x - middle.x) / PT_PER_GRID,
                        (pin.y - middle.y) / PT_PER_GRID,
                    ),
                )
            })
            .collect(),
        length,
    }
}

impl SymbolStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// A symbol in this style, once TeX has drawn it.
    pub fn symbol(&self, options: &str, id: &str) -> Option<Arc<Symbol>> {
        self.0.read().ok()?.symbols.get(options)?.get(id).cloned()
    }

    /// Why TeX couldn't draw a symbol in this style (user copy).
    pub fn failure(&self, options: &str, id: &str) -> Option<String> {
        let key = (options.to_owned(), id.to_owned());
        self.0.read().ok()?.failed.get(&key).cloned()
    }

    /// Lets [`Self::sheets`] ask again for what couldn't be drawn: once the user says so, as
    /// asking at every change would compile at every change.
    pub fn retry(&self) {
        if let Ok(mut inner) = self.0.write() {
            for key in std::mem::take(&mut inner.failed).into_keys() {
                inner.asked.remove(&key);
            }
        }
    }

    /// The sheets to compile for these parts in this style: those not drawn or asked for yet.
    /// Asking twice gives nothing the second time.
    pub fn sheets(&self, options: &str, wanted: &[SymbolRequest]) -> Vec<Sheet> {
        let Ok(mut inner) = self.0.write() else {
            return Vec::new();
        };
        if options_error(options).is_some() {
            return Vec::new();
        }
        let mut new: Vec<SymbolRequest> = Vec::new();
        for part in wanted {
            let key = (options.to_owned(), part.id.clone());
            if !inner.asked.contains(&key) && part_error(part).is_none() {
                inner.asked.insert(key);
                new.push(part.clone());
            }
        }
        new.chunks(MAX_PARTS)
            .map(|parts| {
                let tex = tex::sheet_tex(parts, options);
                let key = crate::format::hash_of(&tex);
                inner
                    .out
                    .insert(key.clone(), (options.to_owned(), parts.to_vec()));
                Sheet { key, tex }
            })
            .collect()
    }

    /// A sheet came back from the frame.
    pub fn drawn(&self, key: &str, sheet: Result<&DrawnSheet, &str>) {
        let Ok(mut inner) = self.0.write() else {
            return;
        };
        let Some((options, parts)) = inner.out.remove(key) else {
            return;
        };
        let sheet = match sheet {
            Ok(sheet) => sheet,
            Err(why) => {
                let failed = parts
                    .into_iter()
                    .map(|p| ((options.clone(), p.id), why.to_owned()));
                inner.failed.extend(failed);
                return;
            }
        };
        let missed = crate::i18n::t(spectrum_ui::i18n::diagram::Key::TexMissedSymbol);
        let mut pages = tex::read_pages(&parts, &sheet.log, "TeX").into_iter();
        for part in &parts {
            let page = pages.next();
            let drawn = page.as_ref().and_then(|p| sheet.pages.get(p.page - 1));
            let error = page.as_ref().map_or("", |p| p.error.as_str());
            if let (Some(page), Some(drawn), "") = (&page, drawn, error) {
                let symbol = Arc::new(symbol(part, page, drawn));
                let style = inner.symbols.entry(options.clone()).or_default();
                style.insert(part.id.clone(), symbol);
            } else {
                let why = if error.is_empty() { missed } else { error };
                let key = (options.clone(), part.id.clone());
                inner.failed.insert(key, why.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Pt, Seg, Stroke};

    fn resistor() -> SymbolRequest {
        SymbolRequest {
            id: "resistor".into(),
            tikz: "R".into(),
            kind: SymbolKind::Path,
            options: Vec::new(),
            pins: Vec::new(),
        }
    }

    #[test]
    fn a_sheet_is_asked_for_once_and_its_page_becomes_the_symbol() {
        let store = SymbolStore::new();
        let sheets = store.sheets("american", &[resistor()]);
        assert_eq!(sheets.len(), 1);
        assert!(sheets[0].tex.contains("to[R, n=spectrum1]"));
        assert_eq!(store.sheets("american", &[resistor()]).len(), 0);
        // another style is another sheet
        assert_eq!(store.sheets("european", &[resistor()]).len(), 1);

        // a page 2 grid steps wide and 1 high (plus the border), the part's ends at its sides
        let pt = PT_PER_GRID * 72.27 / 72.;
        let log = format!(
            "SPECTRUM page 1\nSPECTRUM half {pt}pt\nSPECTRUM box -{pt}pt -{h}pt {pt}pt {h}pt\n",
            h = pt / 2.
        );
        let line = Shape::Path {
            segments: vec![
                Seg::Move(Pt::new(1., 1. + f(PT_PER_GRID) / 2.)),
                Seg::Line(Pt::new(1. + 2. * f(PT_PER_GRID), 1. + f(PT_PER_GRID) / 2.)),
            ],
            fill: None,
            stroke: Some(Stroke {
                width: 0.4,
                ..Stroke::INK
            }),
        };
        let page = DrawnPage {
            width: 2. * f(PT_PER_GRID) + 2.,
            height: f(PT_PER_GRID) + 2.,
            shapes: vec![line],
        };
        store.drawn(
            &sheets[0].key,
            Ok(&DrawnSheet {
                pages: vec![page],
                log,
            }),
        );
        let symbol = store.symbol("american", "resistor");
        let symbol = symbol.as_deref();
        assert_eq!(store.failure("american", "resistor"), None);
        let length = symbol.and_then(|s| s.length).unwrap_or_default();
        assert!((length - 2.).abs() < 0.01, "{length}");
        let Some(Shape::Path {
            segments, stroke, ..
        }) = symbol.and_then(|s| s.shapes.first())
        else {
            panic!("no outline: {symbol:?}");
        };
        // from the middle of the part, in grid steps
        let Seg::Move(from) = segments[0] else {
            panic!("{segments:?}")
        };
        assert!(
            (from.x + 1.).abs() < 0.01 && from.y.abs() < 0.01,
            "{from:?}"
        );
        // 0.4 pt at 10 px a grid step
        let width = stroke.map_or(0., |s| s.width);
        assert!(
            (width - 0.4 / f(PT_PER_GRID) * GRID_PX).abs() < 0.01,
            "{width}"
        );
    }

    #[test]
    fn a_sheet_tex_could_not_draw_says_why_and_is_not_asked_for_again() {
        let store = SymbolStore::new();
        let sheets = store.sheets("american", &[resistor()]);
        store.drawn(&sheets[0].key, Err("pdfLaTeX isn’t installed."));
        let why = store.failure("american", "resistor");
        assert_eq!(why.as_deref(), Some("pdfLaTeX isn’t installed."));
        assert!(store.symbol("american", "resistor").is_none());
        assert_eq!(store.sheets("american", &[resistor()]).len(), 0);
        // until the user has installed it, and says so
        store.retry();
        assert_eq!(store.failure("american", "resistor"), None);
        assert_eq!(store.sheets("american", &[resistor()]).len(), 1);
    }
}
