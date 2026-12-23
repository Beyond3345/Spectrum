//! The studios this build has. Sessions 9c–9e add theirs here: Circuits, Structures & Mechanics,
//! Maths & Geometry, Plots & Data, and the rest of Graphs & Flow.

pub mod circuits;
pub(crate) mod form;
pub mod graphs;
pub(crate) mod kit;
pub mod maths;
pub mod plots;
pub mod structures;
pub mod tikzcd;
pub mod venn;

use crate::studio::Studios;
use std::sync::Arc;

/// Every studio built so far. A drawing whose studio isn't here opens as code, its last line kept.
pub fn built_in() -> Studios {
    Studios::new(vec![
        Arc::new(graphs::Graphs),
        Arc::new(circuits::Circuits::new()),
        Arc::new(structures::Structures),
        Arc::new(maths::Maths),
        Arc::new(plots::Plots::default()),
    ])
}
