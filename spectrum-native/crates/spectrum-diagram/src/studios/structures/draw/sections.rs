//! A joint's free-body diagram and a section's: what a truss course's method of joints and method
//! of sections draw.

use super::{Block, Builder, Ink, Item, Keep, Own, Scene, anchor_for, nudge, unit};
use crate::studios::kit::labels::Anchor;
use crate::studios::kit::{P, js_hypot};
use crate::studios::structures::model::{Cut, Look, Member, Model, Part, Place, sign};
use crate::studios::structures::solve::forces_at;
use std::collections::HashMap;

/// A member a cut crosses, where along it, and whether its a end is on the kept side.
pub(crate) struct Crossed<'a> {
    pub member: &'a Member,
    pub s: f64,
    pub keeps_a: bool,
}

pub(crate) struct Section<'a> {
    pub kept: Vec<&'a str>,
    pub crossed: Vec<Crossed<'a>>,
}

/// What a cut keeps: the nodes on its kept side, and the members it crosses with where. A cut
/// must pass between the nodes, and every member joining the two sides must cross it.
pub(crate) fn cut_section<'a>(model: &'a Model, cut: &Cut) -> Result<Section<'a>, String> {
    let d = cut.q.minus(cut.p);
    let length = js_hypot(d.x, d.y);
    if length == 0. {
        return Err("The section cut has no length.".into());
    }
    let side = |p: P| {
        ((d.x * (p.y - cut.p.y) - d.y * (p.x - cut.p.x)) / length) * if cut.flip { -1. } else { 1. }
    };
    let used: Vec<_> = model
        .nodes
        .iter()
        .filter(|n| model.members().any(|m| m.a == n.id || m.b == n.id))
        .collect();
    let scale = used.iter().fold(1e-12_f64.max(length), |max, n| {
        max.max(n.at.x.abs()).max(n.at.y.abs())
    });
    if let Some(on) = used.iter().find(|n| side(n.at).abs() < scale * 1e-9) {
        let joint = on
            .name
            .as_ref()
            .map_or_else(|| "a joint".to_owned(), |name| format!("joint {name}"));
        return Err(format!(
            "The cut passes through {joint}. Move it between the joints."
        ));
    }
    let kept: Vec<&str> = used
        .iter()
        .filter(|n| side(n.at) > 0.)
        .map(|n| n.id.as_str())
        .collect();
    if kept.is_empty() || kept.len() == used.len() {
        return Err("The cut doesn’t cross the structure.".into());
    }
    let mut crossed = Vec::new();
    for m in model.members() {
        let (keeps_a, keeps_b) = (kept.contains(&m.a.as_str()), kept.contains(&m.b.as_str()));
        if keeps_a == keeps_b {
            continue;
        }
        let f = model.frame_of(m);
        let (sa, sb) = (side(f.a), side(f.b));
        let s = (sa / (sa - sb)) * f.length;
        let x = P::new(f.a.x + f.u.x * s, f.a.y + f.u.y * s);
        let along = ((x.x - cut.p.x) * d.x + (x.y - cut.p.y) * d.y) / (length * length);
        if !(-1e-9..=1. + 1e-9).contains(&along) {
            return Err(format!(
                "The cut doesn’t split the structure in two: extend it across member {}.",
                model.member_name(m)
            ));
        }
        crossed.push(Crossed {
            member: m,
            s,
            keeps_a,
        });
    }
    Ok(Section { kept, crossed })
}

/// Where two members' lines meet, or `None` when they're parallel.
fn line_meet(model: &Model, m1: &Member, m2: &Member) -> Option<P> {
    let (f, g) = (model.frame_of(m1), model.frame_of(m2));
    let det = f.u.x * g.u.y - f.u.y * g.u.x;
    if det.abs() < 1e-9 {
        return None;
    }
    let t = ((g.a.x - f.a.x) * g.u.y - (g.a.y - f.a.y) * g.u.x) / det;
    Some(P::new(f.a.x + f.u.x * t, f.a.y + f.u.y * t))
}

/// Members whose lines all pass through one point.
fn concurrent(model: &Model, list: &[&Member]) -> bool {
    let Some(p) = line_meet(model, list[0], list[1]) else {
        return false;
    };
    list.iter().all(|m| {
        let f = model.frame_of(m);
        ((p.x - f.a.x) * f.n.x + (p.y - f.a.y) * f.n.y).abs() < 1e-6 * f.length.max(1.)
    })
}

impl Builder<'_> {
    #[allow(clippy::too_many_lines, reason = "2.8's jointScene, in its order")]
    pub(super) fn joint_scene(&self) -> Scene {
        let id = self
            .style
            .joint
            .as_deref()
            .filter(|j| self.model.node(j).is_some())
            .or_else(|| self.all.first().map(|m| m.a.as_str()));
        let node = id.and_then(|id| self.model.node(id));
        let Some(node) = node.filter(|_| self.solved) else {
            return self.scene(
                self.whole(true),
                self.solved
                    .then(|| "Choose a joint in the style menu.".to_owned()),
            );
        };
        let at = self.p(node.at);
        let tiny = self.solution.tiny;
        let none = Look::default();
        let mut items: Vec<Item> = Vec::new();
        let name = node.name.as_deref().unwrap_or_default();
        for m in self.all.iter().filter(|m| m.a == node.id || m.b == node.id) {
            let f = self.frame(m);
            let at_a = m.a == node.id;
            let out = if at_a { f.u } else { f.u.times(-1.) };
            // a bar's stub carries its force; a frame member's is longer, for its shear and
            // moment as well
            let reach = if m.bar { 1.5 } else { 2.1 };
            items.push(Item::line(
                vec![at.plus(out.times(0.1)), at.plus(out.times(reach))],
                Ink::Faint,
            ));
            let Some(end) = self
                .solution
                .ends
                .get(&m.id)
                .map(|ends| ends[usize::from(!at_a)])
            else {
                continue;
            };
            let axial = end.force.x * out.x + end.force.y * out.y;
            let label = format!("F_{{{}}}", self.model.member_name(m));
            let tip = at.plus(out.times(reach + 0.05));
            if axial.abs() < tiny {
                items.push(Item::text(tip, format!("${label} = 0$"), anchor_for(out)));
            } else {
                let (from, to) = if axial > 0. {
                    (reach - 1., reach)
                } else {
                    (reach, reach - 1.)
                };
                items.push(Item::arrow(
                    vec![at.plus(out.times(from)), at.plus(out.times(to))],
                    Ink::Force,
                    None,
                    Own::default(),
                ));
                items.push(Item::text(
                    tip,
                    format!(
                        "{}{}",
                        self.equals(&label, axial.abs(), self.force_unit()),
                        Self::tc(axial)
                    ),
                    anchor_for(out),
                ));
            }
            if m.bar {
                continue;
            }
            // a frame joint: the member's shear and moment on it too, the moment's label on the
            // side away from the shear
            let across = P::new(-out.y, out.x);
            let shear = end.force.x * across.x + end.force.y * across.y;
            let way = sign(shear);
            let d = across.times(if way == 0. || way.is_nan() { 1. } else { way });
            if shear.abs() > tiny {
                let c = at.plus(out.times(0.75));
                items.push(Item::arrow(
                    vec![c.plus(d.times(-0.35)), c.plus(d.times(0.35))],
                    Ink::Force,
                    None,
                    Own::default(),
                ));
                items.push(Item::text(
                    c.plus(d.times(0.4)),
                    self.value(shear.abs(), self.force_unit()),
                    anchor_for(d),
                ));
            }
            if end.moment.abs() > self.solution.tiny_moment {
                items.extend(self.moment_at(
                    at.plus(out.times(1.35)),
                    end.moment > 0.,
                    self.value(end.moment.abs(), &self.moment_unit()),
                    Ink::Force,
                    None,
                    0.2,
                    d.times(-1.),
                    &none,
                ));
            }
        }
        items.push(Item::Dot {
            at,
            r: 0.08,
            open: false,
        });
        if !name.is_empty() && self.style.names {
            items.push(Item::text(
                at.plus(P::new(-0.15, 0.15)),
                format!("${name}$"),
                Anchor::SouthEast,
            ));
        }
        let here = |id: &str| id == node.id;
        let keep = |part: &Part| match part {
            Part::Force(p) => keep_node(&p.on, &node.id),
            Part::Moment(p) => keep_node(&p.on, &node.id),
            _ => Keep::No,
        };
        let mut loads = self.load_items(&keep);
        loads.extend(self.settle_items(&here));
        self.scene(
            vec![
                Block::new(format!("Joint {name}").trim(), nudge(items)),
                Block::new("Loads", loads),
                Block::new("Reactions", self.reaction_items(&here)),
            ],
            None,
        )
    }

    #[allow(clippy::too_many_lines, reason = "2.8's sectionScene, in its order")]
    pub(super) fn section_scene(&self) -> Scene {
        let cuts = || {
            self.model.parts.iter().filter_map(|p| match p {
                Part::Cut(cut) => Some(cut),
                _ => None,
            })
        };
        let chosen = cuts().find(|c| Some(c.id.as_str()) == self.style.cut.as_deref());
        let Some(cut) = chosen.or_else(|| cuts().next()) else {
            return self.scene(
                self.whole(true),
                Some(
                    "Draw a section cut across the structure, then choose it in the style menu."
                        .into(),
                ),
            );
        };
        if !self.solved {
            return self.scene(self.whole(true), None);
        }
        let section = match cut_section(self.model, cut) {
            Ok(section) => section,
            Err(error) => return self.scene(self.whole(true), Some(error)),
        };
        let (kept, crossed) = (&section.kept, &section.crossed);
        let keep_node = |id: &str| kept.contains(&id);
        let mut ranges: HashMap<&str, (f64, f64)> = HashMap::new();
        for m in &self.all {
            if let Some(x) = crossed.iter().find(|c| c.member.id == m.id) {
                ranges.insert(
                    &m.id,
                    if x.keeps_a {
                        (0., x.s)
                    } else {
                        (x.s, self.frame(m).length)
                    },
                );
            } else if keep_node(&m.a) && keep_node(&m.b) {
                ranges.insert(&m.id, (0., f64::INFINITY));
            }
        }
        let (tiny, none) = (self.solution.tiny, Look::default());
        let force = self.force_unit();
        let mut items: Vec<Item> = Vec::new();
        for x in crossed {
            let m = x.member;
            let f = self.frame(m);
            let point = self.p(self.model.point_along(m, x.s, &f));
            let out = if x.keeps_a { f.u } else { f.u.times(-1.) };
            let [n, v, moment] = forces_at(self.solution, &m.id, x.s);
            let name = self.model.member_name(m);
            if n.abs() < tiny {
                if m.bar {
                    items.push(Item::text(
                        point.plus(out.times(0.15)),
                        format!("$F_{{{name}}} = 0$"),
                        anchor_for(out),
                    ));
                }
            } else {
                let (from, to) = if n > 0. { (0.05, 1.0) } else { (1.0, 0.05) };
                items.push(Item::arrow(
                    vec![point.plus(out.times(from)), point.plus(out.times(to))],
                    Ink::Force,
                    None,
                    Own::default(),
                ));
                let maths = if m.bar {
                    format!("F_{{{name}}}")
                } else {
                    "N".to_owned()
                };
                items.push(Item::text(
                    point.plus(out.times(1.05)),
                    format!("{}{}", self.equals(&maths, n.abs(), force), Self::tc(n)),
                    anchor_for(out),
                ));
            }
            if m.bar {
                continue;
            }
            let sv = f.n.times(if x.keeps_a { -v } else { v });
            let d = if v.abs() > tiny {
                unit(sv)
            } else {
                P::new(0., -1.)
            };
            if v.abs() > tiny {
                let c = point.plus(out.times(0.65));
                items.push(Item::arrow(
                    vec![c.plus(d.times(-0.4)), c.plus(d.times(0.4))],
                    Ink::Force,
                    None,
                    Own::default(),
                ));
                // labels lean away from the cut line, out over the part taken away
                items.push(Item::text(
                    c.plus(d.times(0.45)),
                    self.equals("V", v.abs(), force),
                    anchor_for(d.plus(out)),
                ));
            }
            let sense = if x.keeps_a { moment } else { -moment };
            if moment.abs() > self.solution.tiny_moment {
                items.extend(self.moment_at(
                    point,
                    sense > 0.,
                    self.equals("M", moment.abs(), &self.moment_unit()),
                    Ink::Force,
                    None,
                    0.3,
                    unit(out.plus(d.times(-1.))),
                    &none,
                ));
            }
        }
        // where two cut members' lines meet: the point to take moments about
        let mut meets: Vec<P> = Vec::new();
        for (i, first) in crossed.iter().enumerate() {
            for second in &crossed[i + 1..] {
                if let Some(p) = line_meet(self.model, first.member, second.member)
                    && !meets.iter().any(|q| js_hypot(p.x - q.x, p.y - q.y) < 1e-6)
                {
                    meets.push(p);
                }
            }
        }
        let b = self.bounds();
        let reach = (b.1.x - b.0.x).max(b.1.y - b.0.y) * 2.;
        let near: Vec<P> = meets
            .into_iter()
            .filter(|p| {
                p.x > b.0.x - reach
                    && p.x < b.1.x + reach
                    && p.y > b.0.y - reach
                    && p.y < b.1.y + reach
            })
            .collect();
        for (i, p) in near.iter().enumerate() {
            let at = self.p(*p);
            items.push(Item::Dot {
                at,
                r: 0.05,
                open: false,
            });
            let tex = if near.len() > 1 {
                format!("$O_{{{}}}$", i + 1)
            } else {
                "$O$".to_owned()
            };
            items.push(Item::text(
                at.plus(P::new(0.08, 0.08)),
                tex,
                Anchor::SouthWest,
            ));
        }
        let keep_load = |part: &Part| -> Keep {
            let on = match part {
                Part::Dist(load) => {
                    return ranges
                        .get(load.member.as_str())
                        .map_or(Keep::No, |r| Keep::Range(r.0, r.1));
                }
                Part::Force(p) => &p.on,
                Part::Moment(p) => &p.on,
                _ => return Keep::No,
            };
            let kept = match on {
                Place::Node(id) => keep_node(id),
                Place::Member(id, at) => ranges
                    .get(id.as_str())
                    .is_some_and(|r| *at >= r.0 - 1e-9 && *at <= r.1 + 1e-9),
            };
            if kept { Keep::All } else { Keep::No }
        };
        let members: Vec<&Member> = crossed.iter().map(|c| c.member).collect();
        let message = (crossed.len() > 3 && !concurrent(self.model, &members)).then(|| {
            format!(
                "The cut crosses {} members that don’t meet at one point, so this section alone can’t be solved by hand. The forces shown come from the whole structure.",
                crossed.len()
            )
        });
        let mut kept_part = self.member_items(&|m| ranges.get(m.id.as_str()).copied(), None);
        kept_part.extend(self.name_items(&keep_node));
        let mut loads = self.load_items(&keep_load);
        loads.extend(self.settle_items(&keep_node));
        let mut at_cut =
            vec![Item::line(vec![self.p(cut.p), self.p(cut.q)], Ink::Cut).with_id(&cut.id)];
        at_cut.extend(nudge(items));
        self.scene(
            vec![
                Block::new("Part kept", kept_part),
                Block::new("Loads", loads),
                Block::new("Reactions", self.reaction_items(&keep_node)),
                Block::new("Forces at the cut", at_cut),
            ],
            message,
        )
    }

    /// The structure's extent in drawing units: its nodes, and its cuts', labels' and axes'
    /// points. Lowest corner, then highest.
    fn bounds(&self) -> (P, P) {
        let mut points: Vec<P> = self.model.nodes.iter().map(|n| n.at).collect();
        for part in &self.model.parts {
            match part {
                Part::Cut(cut) => points.extend([cut.p, cut.q]),
                Part::Note(note) => points.push(note.at),
                Part::Axes { at, .. } => points.push(*at),
                _ => {}
            }
        }
        if points.is_empty() {
            return (P::default(), P::new(1., 1.));
        }
        let fold = |of: fn(&P) -> f64, pick: fn(f64, f64) -> f64, start: f64| {
            points.iter().map(of).fold(start, pick)
        };
        (
            P::new(
                fold(|p| p.x, f64::min, f64::INFINITY),
                fold(|p| p.y, f64::min, f64::INFINITY),
            ),
            P::new(
                fold(|p| p.x, f64::max, f64::NEG_INFINITY),
                fold(|p| p.y, f64::max, f64::NEG_INFINITY),
            ),
        )
    }
}

/// A point load or moment on this node is kept in its joint's diagram.
fn keep_node(on: &Place, node: &str) -> Keep {
    match on {
        Place::Node(id) if id == node => Keep::All,
        _ => Keep::No,
    }
}
