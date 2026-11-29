//! To-do colours: places on the 11-hue Spectrum wheel, as 2.8's `TODO_HUES` stored them (Red 0 … Purple 10), so a
//! group's stored hue means the same colour after an upgrade. The colours themselves (3.0.0's calm pastels) are
//! spectrum-theme's; here only which place each to-do or group takes.

use super::order::{group_of, ordered_groups};
use super::{Groups, Todo, TodoLink};
use std::collections::HashMap;

/// The wheel's names, in 2.8's order.
pub const HUE_NAMES: [&str; 11] = [
    "Red", "Orange", "Amber", "Yellow", "Green", "Mint", "Teal", "Cyan", "Blue", "Indigo", "Purple",
];
pub const HUE_COUNT: usize = HUE_NAMES.len();
const BLUE: usize = 8;

/// The hues a group can be given: every one but blue, the colour of the editor's selection.
pub const PICKER_HUES: [usize; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 9, 10];

/// The hues a to-do in no group is given: Red, Amber, Green, Teal and Indigo, no two neighbours on the wheel.
pub const AUTO_HUES: [usize; 5] = [0, 2, 4, 6, 9];

/// Groups a writer often wants, offered until the project has its own.
pub const STARTER_GROUPS: [&str; 4] = ["Checking", "Spelling", "References", "Still to write"];
/// Their colours: Red, Amber, Green, Cyan (the nearest hue to blue a group can have).
const STARTER_HUES: [usize; 4] = [0, 2, 4, 7];

/// Below this distance two highlights read as one colour (2.8's ΔE 10: neighbours on the wheel).
pub const NEAR: usize = 2;

/// A starter group's own colour.
pub fn starter_hue(name: &str) -> Option<usize> {
    STARTER_GROUPS
        .iter()
        .position(|s| *s == name)
        .map(|i| STARTER_HUES[i])
}

/// How far apart two hues look: steps round the wheel.
// ponytail: wheel steps stand in for 2.8's CIE ΔE of the drawn highlights; the calm pastels are evenly spaced,
// so the order of distances is the same. A ΔE table from spectrum-theme if two neighbours ever read as one.
pub fn hue_distance(a: usize, b: usize) -> usize {
    let d = a.abs_diff(b) % HUE_COUNT;
    d.min(HUE_COUNT - d)
}

/// A stored hue as a place on the wheel (a later version's wider wheel wraps).
pub fn hue_of(hue: Option<u32>) -> Option<usize> {
    hue.map(|h| h as usize % HUE_COUNT)
}

fn nearest(to: &[usize], hue: usize) -> usize {
    to.iter()
        .map(|h| hue_distance(*h, hue))
        .min()
        .unwrap_or(usize::MAX)
}

/// The hue to give among `candidates`: one nobody uses, the farthest from the `near` ones first and then from the
/// rest in use; when all are used, the least used, farthest from the near ones. Ties go to the first candidate.
pub fn pick_hue(candidates: &[usize], near: &[usize], rest: &[usize], used: &[usize]) -> usize {
    let all: Vec<usize> = near.iter().chain(rest).copied().collect();
    let score = |h: usize| -> (usize, i64, usize) {
        let taken = used.iter().filter(|u| **u == h).count();
        if taken > 0 {
            (
                0,
                -i64::try_from(taken).unwrap_or(i64::MAX),
                nearest(near, h),
            )
        } else {
            (
                1,
                i64::try_from(nearest(near, h)).unwrap_or(i64::MAX),
                nearest(&all, h),
            )
        }
    };
    let mut best = candidates.first().copied().unwrap_or(0);
    let mut top = score(best);
    for &h in candidates.iter().skip(1) {
        let s = score(h);
        if s > top {
            (best, top) = (h, s);
        }
    }
    best
}

/// Each group's hue: its own (the nearest the menu has when it is blue), or for one from before colours, one
/// picked clear of the groups above it.
pub fn group_hues(groups: &Groups) -> HashMap<String, usize> {
    let mut hues = HashMap::new();
    let mut used = Vec::new();
    for (id, g) in ordered_groups(groups) {
        let h = match hue_of(g.hue) {
            None => pick_hue(&PICKER_HUES, &[], &used, &used),
            Some(own) if own != BLUE => own,
            Some(own) => PICKER_HUES
                .into_iter()
                .min_by_key(|h| hue_distance(own, *h))
                .unwrap_or(0),
        };
        used.push(h);
        hues.insert(id.clone(), h);
    }
    hues
}

fn file_of(todo: &Todo) -> &str {
    match &todo.link {
        Some(TodoLink::Line(l)) => &l.file,
        _ => "",
    }
}

/// Each to-do's hue by id: its group's, or in no group one worked out each time and never stored: the open ones
/// oldest first, then the ticked ones, each from `AUTO_HUES` as far as can be from the open ones in no group in
/// its own file, then from all of them and the groups' colours.
// ponytail: ticking or deleting an older one can recolour the ones after it, as in 2.8
pub fn todo_hues(todos: &[Todo], groups: &Groups) -> HashMap<String, usize> {
    let by_group = group_hues(groups);
    let group_colours: Vec<usize> = by_group.values().copied().collect();
    let mut hues = HashMap::new();
    let mut loose: Vec<&Todo> = Vec::new();
    for t in todos {
        match by_group.get(group_of(t, groups)) {
            Some(h) => {
                hues.insert(t.id.clone(), *h);
            }
            None => loose.push(t),
        }
    }
    loose.sort_by(|a, b| a.done.cmp(&b.done).then(a.created_at.cmp(&b.created_at)));
    let mut given: Vec<(usize, &str, bool)> = Vec::new();
    for t in loose {
        let file = file_of(t);
        let open: Vec<&(usize, &str, bool)> = given.iter().filter(|g| g.2).collect();
        let near: Vec<usize> = open
            .iter()
            .filter(|g| !file.is_empty() && g.1 == file)
            .map(|g| g.0)
            .collect();
        let rest: Vec<usize> = open
            .iter()
            .map(|g| g.0)
            .chain(group_colours.iter().copied())
            .collect();
        let used: Vec<usize> = given
            .iter()
            .map(|g| g.0)
            .chain(group_colours.iter().copied())
            .collect();
        let h = pick_hue(&AUTO_HUES, &near, &rest, &used);
        given.push((h, file, !t.done));
        hues.insert(t.id.clone(), h);
    }
    hues
}

/// The hues to-dos in no group show: what a new group's colour steers clear of.
pub fn loose_hues(todos: &[Todo], groups: &Groups) -> Vec<usize> {
    let hues = todo_hues(todos, groups);
    todos
        .iter()
        .filter(|t| group_of(t, groups).is_empty())
        .filter_map(|t| hues.get(&t.id).copied())
        .collect()
}
