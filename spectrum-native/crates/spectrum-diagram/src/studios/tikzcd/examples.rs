//! The drawings the Commutative diagram studio's starters open with (2.8's
//! `modes/tikzcd/examples.ts`), and the starters' cards (2.8's `starters.ts` entries for
//! `tikz-cd`). Every model is 2.8's own JSON, so a starter opens exactly as 2.8's did.

use super::model::{Arrow, Cell, Model};

/// The blank drawing a new commutative diagram starts from.
pub fn empty() -> Model {
    Model::default()
}

/// A commutative square: f then h is g then k.
pub fn square() -> Model {
    Model {
        cells: vec![
            Cell::new("c1", 0, 0, "A"),
            Cell::new("c2", 0, 1, "B"),
            Cell::new("c3", 1, 0, "C"),
            Cell::new("c4", 1, 1, "D"),
        ],
        arrows: vec![
            Arrow {
                label: Some("f".to_owned()),
                ..Arrow::new("a1", "c1", "c2")
            },
            Arrow {
                label: Some("g".to_owned()),
                swap: true,
                ..Arrow::new("a2", "c1", "c3")
            },
            Arrow {
                label: Some("h".to_owned()),
                ..Arrow::new("a3", "c2", "c4")
            },
            Arrow {
                label: Some("k".to_owned()),
                swap: true,
                ..Arrow::new("a4", "c3", "c4")
            },
        ],
    }
}

/// A pullback: P with its maps to A and B, and the one dashed arrow u from any X with x and y
/// that agree.
pub fn pullback() -> Model {
    Model {
        cells: vec![
            Cell::new("c1", 0, 0, "X"),
            Cell::new("c2", 1, 1, "P"),
            Cell::new("c3", 1, 2, "B"),
            Cell::new("c4", 2, 1, "A"),
            Cell::new("c5", 2, 2, "C"),
        ],
        arrows: vec![
            Arrow {
                label: Some("u".to_owned()),
                dashed: true,
                ..Arrow::new("a1", "c1", "c2")
            },
            Arrow {
                label: Some("y".to_owned()),
                ..Arrow::new("a2", "c1", "c3")
            },
            Arrow {
                label: Some("x".to_owned()),
                swap: true,
                ..Arrow::new("a3", "c1", "c4")
            },
            Arrow {
                label: Some("p_2".to_owned()),
                ..Arrow::new("a4", "c2", "c3")
            },
            Arrow {
                label: Some("p_1".to_owned()),
                swap: true,
                ..Arrow::new("a5", "c2", "c4")
            },
            Arrow {
                label: Some("g".to_owned()),
                ..Arrow::new("a6", "c3", "c5")
            },
            Arrow {
                label: Some("f".to_owned()),
                swap: true,
                ..Arrow::new("a7", "c4", "c5")
            },
        ],
    }
}

/// A short exact sequence: 0 → A → B → C → 0.
pub fn exact_sequence() -> Model {
    Model {
        cells: vec![
            Cell::new("c1", 0, 0, "0"),
            Cell::new("c2", 0, 1, "A"),
            Cell::new("c3", 0, 2, "B"),
            Cell::new("c4", 0, 3, "C"),
            Cell::new("c5", 0, 4, "0"),
        ],
        arrows: vec![
            Arrow::new("a1", "c1", "c2"),
            Arrow {
                label: Some("f".to_owned()),
                ..Arrow::new("a2", "c2", "c3")
            },
            Arrow {
                label: Some("g".to_owned()),
                ..Arrow::new("a3", "c3", "c4")
            },
            Arrow::new("a4", "c4", "c5"),
        ],
    }
}

/// A starter's card and the drawing it opens with; every one opens in `tikz-cd`.
#[derive(Clone, Copy)]
pub struct Starter {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    /// `<category>/<group>`: where it's listed in All.
    pub home: &'static str,
    pub aliases: &'static [&'static str],
    /// The start of a new file's name.
    pub file: &'static str,
    pub model: fn() -> Model,
}

/// 2.8's commutative diagram starters, in its own order.
pub const STARTERS: [Starter; 4] = [
    Starter {
        id: "commutative",
        title: "Commutative diagram",
        blurb: "Maths objects on a grid, with labelled arrows",
        home: "mathematics/algebra",
        aliases: &["category theory", "exact sequence", "morphism", "square"],
        file: "square",
        model: empty,
    },
    Starter {
        id: "commutative-square",
        title: "Commutative square",
        blurb: "Four objects and the two ways round, f then h and g then k",
        home: "mathematics/algebra",
        aliases: &["category theory", "square", "morphism", "commutes"],
        file: "square",
        model: square,
    },
    Starter {
        id: "pullback",
        title: "Pullback",
        blurb: "P with its maps p₁ and p₂, and the one arrow u from any X",
        home: "mathematics/algebra",
        aliases: &[
            "category theory",
            "fibre product",
            "fiber product",
            "universal property",
            "limit",
        ],
        file: "pullback",
        model: pullback,
    },
    Starter {
        id: "exact-sequence",
        title: "Short exact sequence",
        blurb: "0 → A → B → C → 0, with f and g",
        home: "mathematics/algebra",
        aliases: &[
            "exact sequence",
            "homological algebra",
            "chain",
            "category theory",
        ],
        file: "exact-sequence",
        model: exact_sequence,
    },
];
