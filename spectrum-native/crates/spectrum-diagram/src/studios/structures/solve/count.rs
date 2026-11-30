//! What a support holds, which member ends slide, and the degree of indeterminacy.

use crate::studios::structures::model::{Member, Model, Support};
use std::collections::HashSet;

/// A support's freedoms held in its own frame (0 along its surface, 1 out of it, 2 turning), and
/// the one it springs on.
pub(super) fn restraints(kind: &str) -> (&'static [usize], Option<usize>) {
    match kind {
        "roller" => (&[1], None),
        "fixed" => (&[0, 1, 2], None),
        "guided" => (&[1, 2], None),
        "spring" => (&[], Some(1)),
        "rotspring" => (&[0, 1], Some(2)),
        _ => (&[0, 1], None),
    }
}

pub(super) fn holds_turning(kind: &str) -> bool {
    matches!(kind, "fixed" | "guided" | "rotspring")
}

/// The member ends whose shear is released, as (member, end): at a node with a shear release,
/// every beam member's end but the first one's, which carries the node.
pub(crate) fn slid_ends(model: &Model) -> HashSet<(String, usize)> {
    let mut out = HashSet::new();
    for n in model.nodes.iter().filter(|n| n.shear) {
        for m in model
            .members()
            .filter(|m| !m.bar && (m.a == n.id || m.b == n.id))
            .skip(1)
        {
            out.insert((m.id.clone(), usize::from(m.a != n.id)));
        }
    }
    out
}

pub(super) fn end_released(model: &Model, m: &Member, end: usize) -> bool {
    let hinge = |id: &str| model.node(id).is_some_and(|n| n.hinge);
    !m.bar && (m.release.is_some_and(|r| r[end]) || hinge(if end == 1 { &m.b } else { &m.a }))
}

/// The degree of indeterminacy: unknown forces (3 a beam, 1 a bar, less each released end, plus
/// reactions) less equations.
pub(crate) fn indeterminacy(model: &Model) -> i64 {
    let all: Vec<&Member> = model.members().filter(|m| m.a != m.b).collect();
    let mut used: Vec<&str> = Vec::new();
    for m in &all {
        for id in [m.a.as_str(), m.b.as_str()] {
            if !used.contains(&id) {
                used.push(id);
            }
        }
    }
    let sups: Vec<&Support> = model
        .supports()
        .filter(|s| used.contains(&s.node.as_str()))
        .collect();
    let turns = |id: &str| {
        all.iter().any(|m| {
            !m.bar
                && ((m.a == id && !end_released(model, m, 0))
                    || (m.b == id && !end_released(model, m, 1)))
        }) || sups.iter().any(|s| s.node == id && holds_turning(&s.kind))
    };
    let slid = slid_ends(model);
    let count = |n: usize| i64::try_from(n).unwrap_or(0);
    let unknowns: i64 = all
        .iter()
        .map(|m| {
            if m.bar {
                1
            } else {
                3 - count((0..2).filter(|end| end_released(model, m, *end)).count())
                    - count(
                        (0..2)
                            .filter(|end| slid.contains(&(m.id.clone(), *end)))
                            .count(),
                    )
            }
        })
        .sum();
    let reactions: i64 = sups
        .iter()
        .map(|s| {
            let (fixed, spring) = restraints(&s.kind);
            count(fixed.len()) + i64::from(spring.is_some())
        })
        .sum();
    let equations: i64 = used.iter().map(|id| if turns(id) { 3 } else { 2 }).sum();
    unknowns + reactions - equations
}
