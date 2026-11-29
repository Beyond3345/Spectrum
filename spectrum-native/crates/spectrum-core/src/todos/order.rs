//! Lists and groups as 2.8's `todos.ts` orders them: a to-do's place, where a moved or new one goes (one file
//! rewritten per move), the filters' counts, search, and the groups' order, names and colours.

use super::hues::{NEAR, PICKER_HUES, group_hues, hue_distance, pick_hue, starter_hue};
use super::{Groups, MAX_GROUP_NAME, MAX_NOTE, Todo, TodoGroup, TodoLink, truncate};
use std::collections::BTreeMap;

/// Milliseconds since 1970 of an ISO time as JavaScript writes it (`2026-11-28T09:30:00.000Z`); 0 when unreadable.
#[allow(
    clippy::many_single_char_names,
    reason = "the calendar formula's own names"
)]
fn parse_ms(iso: &str) -> f64 {
    let n = |r: std::ops::Range<usize>| iso.get(r).and_then(|s| s.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d)) = (n(0..4), n(5..7), n(8..10)) else {
        return 0.;
    };
    let (h, mi, s) = (
        n(11..13).unwrap_or(0),
        n(14..16).unwrap_or(0),
        n(17..19).unwrap_or(0),
    );
    let ms = iso
        .get(19..)
        .and_then(|r| r.strip_prefix('.'))
        .map(|r| {
            r.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .and_then(|f| format!("{f:0<3}").get(..3)?.parse::<i64>().ok())
        .unwrap_or(0);
    // Howard Hinnant's days_from_civil
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    #[allow(
        clippy::cast_precision_loss,
        reason = "ms since 1970 is far inside f64's exact range"
    )]
    let ms = ((days * 86_400 + h * 3600 + mi * 60 + s) * 1000 + ms) as f64;
    ms
}

/// Now in milliseconds since 1970, as `Date.now()`.
pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64() * 1000.)
        .floor()
}

/// A to-do's place in its list: its order, or for one from before orders the time it was made, so an old list
/// keeps its order (oldest first) and a new one goes after it.
pub fn order_of(todo: &Todo) -> f64 {
    todo.order.unwrap_or_else(|| parse_ms(&todo.created_at))
}

/// Open before done, then each by its place.
pub fn sort_todos(todos: &mut [Todo]) {
    todos.sort_by(|a, b| {
        a.done
            .cmp(&b.done)
            .then(order_of(a).total_cmp(&order_of(b)))
            .then(a.created_at.cmp(&b.created_at))
    });
}

/// The orders that put the to-do `id` at `index` among the others of a list (sorted, without it): one change,
/// half way between its new neighbours; every to-do of the list numbered again only when they're too close.
pub fn place_at(list: &[Todo], index: usize, id: &str, now: f64) -> BTreeMap<String, f64> {
    let at = index.min(list.len());
    let prev = at.checked_sub(1).and_then(|i| list.get(i));
    let next = list.get(at);
    let (a, b) = (prev.map(order_of), next.map(order_of));
    let order = match (a, b) {
        (Some(a), Some(b)) => f64::midpoint(a, b),
        (Some(a), None) => (a + 1.).max(now),
        (None, Some(b)) => b - 1.,
        (None, None) => now,
    };
    let fits = match (a, b) {
        (Some(a), Some(b)) => order > a && order < b,
        _ => true,
    };
    if fits {
        return BTreeMap::from([(id.to_owned(), order)]);
    }
    let mut changes = BTreeMap::new();
    let ids: Vec<(&str, Option<f64>)> = list[..at]
        .iter()
        .map(|t| (t.id.as_str(), Some(order_of(t))))
        .chain([(id, None)])
        .chain(
            list[at..]
                .iter()
                .map(|t| (t.id.as_str(), Some(order_of(t)))),
        )
        .collect();
    for (i, (tid, was)) in ids.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "a list's length")]
        let want = (i as f64 + 1.) * 1024.;
        if was != Some(want) {
            changes.insert(tid.to_owned(), want);
        }
    }
    changes
}

/// Settings › Editor › New to-dos go: at the end of their list, or by line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Added,
    Line,
}

/// The order a new to-do takes in its list (the others there): after them all, or with `Line` and a line link,
/// among those linking the same file by line and column.
pub fn new_order(list: &[Todo], link: Option<&TodoLink>, placement: Placement, now: f64) -> f64 {
    let mut sorted = list.to_vec();
    sorted.sort_by(|a, b| order_of(a).total_cmp(&order_of(b)));
    // ponytail: two neighbours too close to split leave it level with the first, after it by when it was made
    let slot = |i: usize| {
        let c = place_at(&sorted, i, "", now);
        match (c.len(), c.get("")) {
            (1, Some(o)) => *o,
            _ => order_of(&sorted[i - 1]),
        }
    };
    let end = slot(sorted.len());
    let Some(TodoLink::Line(here)) = link.filter(|_| placement == Placement::Line) else {
        return end;
    };
    let key = |l: &super::LineLink| {
        f64::from(l.line) * 1e6 + f64::from(l.range.as_ref().map_or(0, |r| r.col))
    };
    let same = |t: &Todo| matches!(&t.link, Some(TodoLink::Line(l)) if l.file == here.file);
    let after = sorted
        .iter()
        .position(|t| same(t) && matches!(&t.link, Some(TodoLink::Line(l)) if key(l) > key(here)));
    let final_same = sorted.iter().rposition(same);
    match (after, final_same) {
        (Some(i), _) => slot(i),
        (None, Some(l)) => slot(l + 1),
        (None, None) => end,
    }
}

/// Where a dragged to-do lands among the rows of its kind in a list: before or after the row it is over.
pub fn drop_index(ids: &[&str], over: Option<&str>, after: bool) -> usize {
    match over.and_then(|o| ids.iter().position(|i| *i == o)) {
        Some(at) => at + usize::from(after),
        None => ids.len(),
    }
}

/// The filters' counts: open is yours not ticked and every mark in the source, done yours ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub open: usize,
    pub done: usize,
    pub all: usize,
}

pub fn counts(mine: &[Todo], source: usize) -> Counts {
    let done = mine.iter().filter(|t| t.done).count();
    Counts {
        open: mine.len() - done + source,
        done,
        all: mine.len() + source,
    }
}

/// Whether a search (lower case, trimmed) finds a to-do: in its text, its note or what else it shows.
pub fn matches(needle: &str, todo: &Todo, shown: &[&str]) -> bool {
    needle.is_empty()
        || [todo.text.as_str(), todo.note.as_deref().unwrap_or("")]
            .iter()
            .chain(shown)
            .any(|t| t.to_lowercase().contains(needle))
}

/// A to-do with the note as typed: trimmed, capped, and taken off when it's empty.
pub fn with_note(mut todo: Todo, note: &str) -> Todo {
    let clean = truncate(note.trim(), MAX_NOTE);
    todo.note = (!clean.is_empty()).then_some(clean);
    todo
}

/// The tab's filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    Open,
    Done,
    All,
}

/// What the tab says when it shows nothing.
pub fn empty_text(total: usize, show: Show, search: &str) -> String {
    if total == 0 {
        "Type a task above, or right-click any line in the editor or a PDF page to link a to-do."
            .into()
    } else if !search.is_empty() {
        format!("No to-dos match “{search}”.")
    } else if show == Show::Done {
        "Nothing ticked off yet.".into()
    } else {
        "All done. Ticked ones are under Done.".into()
    }
}

/// The groups in their order (by name where two share a place, as a merge can leave them).
pub fn ordered_groups(groups: &Groups) -> Vec<(&String, &TodoGroup)> {
    let mut list: Vec<_> = groups.iter().collect();
    list.sort_by(|(ai, a), (bi, b)| {
        a.order
            .total_cmp(&b.order)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| ai.cmp(bi))
    });
    list
}

/// The group a to-do is in, `""` for none: also when it names a group that is gone.
pub fn group_of<'a>(todo: &'a Todo, groups: &Groups) -> &'a str {
    todo.group
        .as_deref()
        .filter(|g| groups.contains_key(*g))
        .unwrap_or("")
}

/// A name as a group keeps it: one line, trimmed, capped.
pub fn group_name(name: &str) -> String {
    truncate(
        &name.split_whitespace().collect::<Vec<_>>().join(" "),
        MAX_GROUP_NAME,
    )
}

/// The id of the group with this name in any letter case.
pub fn group_named(groups: &Groups, name: &str) -> Option<String> {
    let want = group_name(name).to_lowercase();
    ordered_groups(groups)
        .into_iter()
        .find(|(_, g)| g.name.to_lowercase() == want)
        .map(|(id, _)| id.clone())
}

/// A new group after the others, in a colour clear of the other groups' and of `taken` (the to-dos in no group);
/// a starter group in its own colour while no colour in use is near it.
pub fn new_group(groups: &Groups, name: &str, taken: &[usize]) -> TodoGroup {
    let others: Vec<usize> = group_hues(groups).into_values().collect();
    let name = group_name(name);
    let in_use: Vec<usize> = others.iter().chain(taken).copied().collect();
    let hue = match starter_hue(&name) {
        Some(own) if in_use.iter().all(|h| hue_distance(*h, own) >= NEAR) => own,
        _ => pick_hue(&PICKER_HUES, &others, taken, &in_use),
    };
    let order = groups.values().map(|g| g.order).fold(0., f64::max) + 1.;
    TodoGroup {
        name,
        order,
        hue: Some(u32::try_from(hue).unwrap_or(0)),
        extra: serde_json::Map::new(),
    }
}

/// What moves a group one place up (`-1`) or down (`1`): the order numbered again from 1, only the groups whose
/// place changed.
pub fn move_group(groups: &Groups, id: &str, by: isize) -> BTreeMap<String, Option<TodoGroup>> {
    let mut list: Vec<(String, TodoGroup)> = ordered_groups(groups)
        .into_iter()
        .map(|(i, g)| (i.clone(), g.clone()))
        .collect();
    let Some(at) = list.iter().position(|(i, _)| i == id) else {
        return BTreeMap::new();
    };
    let Some(to) = at.checked_add_signed(by).filter(|t| *t < list.len()) else {
        return BTreeMap::new();
    };
    list.swap(at, to);
    let mut changes = BTreeMap::new();
    for (i, (key, mut g)) in list.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "at most 100 groups")]
        let want = (i + 1) as f64;
        if (g.order - want).abs() > f64::EPSILON {
            g.order = want;
            changes.insert(key, Some(g));
        }
    }
    changes
}

/// The group a to-do dropped on a zone goes in: `Some("")` for the top (no group), a group's id, or `None` when it
/// stays where it is (outside any zone, on its own group, or on a group gone meanwhile).
pub fn drop_group(zone: Option<&str>, current: &str, groups: &Groups) -> Option<String> {
    let zone = zone?;
    let to = if zone.is_empty() {
        ""
    } else if groups.contains_key(zone) {
        zone
    } else {
        return None;
    };
    (to != current).then(|| to.to_owned())
}
