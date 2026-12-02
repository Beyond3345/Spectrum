//! The project's to-dos and PDF notes as 2.8 keeps them (`routes/todos.js`, `routes/notes.js`): one file per
//! item in `.spectrum/todos/<id>.json` and `.spectrum/notes/<id>.json`, so two computers' lists join rather than
//! one replacing the other, and the user's to-do groups in the project settings' `todoGroups`
//! (`{ id: { name, order, hue? } }`). Fields a later version adds are kept through a save. The order, group,
//! colour and link logic of 2.8's `todos.ts` is in the submodules. Blocking: call off the UI thread.

mod hues;
mod links;
mod order;
#[cfg(test)]
mod tests;

pub use hues::{
    AUTO_HUES, HUE_COUNT, HUE_NAMES, NEAR, PICKER_HUES, STARTER_GROUPS, group_hues, hue_distance,
    hue_of, loose_hues, pick_hue, starter_hue, todo_hues,
};
pub use links::{
    MAX_RANGE_TEXT, Place, find_key, find_line, find_range, line_link, place_of, quote_of,
    range_label, range_link, snippet_of,
};
pub use order::{
    Counts, Placement, Show, counts, drop_group, drop_index, empty_text, group_name, group_named,
    group_of, matches, move_group, new_group, new_order, now_ms, order_of, ordered_groups,
    place_at, sort_todos, with_note,
};

use crate::notices::Key as K;
use crate::{notice_fill, notice_text};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::project::APP_DIR;
use crate::{CoreError, names};

/// A to-do's text, a note's text and a range's words are at most this long (2.8's `MAX_TEXT`).
pub const MAX_TEXT: usize = 2000;
/// A to-do's note (2.8's `MAX_NOTE`).
pub const MAX_NOTE: usize = 4000;
pub const MAX_GROUP_NAME: usize = 80;
pub const MAX_GROUPS: usize = 100;
/// The highest stored hue: room for a later version's wider wheel.
pub const MAX_HUE: u32 = 63;

/// The folder of to-dos, and of PDF notes.
pub const TODOS: &str = "todos";
pub const NOTES: &str = "notes";

/// An item's id as 2.8 checks it: `[A-Za-z0-9_-]{1,64}`.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A new item's id: a random UUID, as 2.8's `crypto.randomUUID()`.
pub fn new_id() -> Result<String, CoreError> {
    crate::random::uuid_v4()
}

/// Now as 2.8 stamps `createdAt` / `updatedAt`.
pub fn now() -> String {
    crate::project::now_iso()
}

/// Where a to-do points: a source line (with the words it was added on, when it was added on a selection), a PDF
/// page, a reference, or a kind of link a later version adds (kept as it is).
#[derive(Debug, Clone, PartialEq)]
pub enum TodoLink {
    Line(LineLink),
    Page {
        doc: String,
        /// From 1.
        page: u32,
        extra: Map<String, Value>,
    },
    Key {
        key: String,
        extra: Map<String, Value>,
    },
    Other(Map<String, Value>),
}

/// A source line, found again by its snippet once lines move; with `range`, the words it was added on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LineLink {
    pub file: String,
    /// From 1.
    pub line: u32,
    pub snippet: Option<String>,
    pub range: Option<Range>,
    /// The words were deleted here.
    pub removed: bool,
    pub extra: Map<String, Value>,
}

/// The words a line link was added on: where they ran (columns in UTF-16 units from 0, as 2.8 kept them) and
/// the words themselves, which find them again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Todo {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub created_at: String,
    pub updated_at: String,
    pub link: Option<TodoLink>,
    pub note: Option<String>,
    /// Its group's id; one whose group is gone is in no group.
    pub group: Option<String>,
    /// A colour stored by a later version for one in no group; passed over (colours are worked out).
    pub hue: Option<u32>,
    /// Its place in its list (after 2.6.1); `None` for an older one, placed by when it was made.
    pub order: Option<f64>,
    pub extra: Map<String, Value>,
}

/// A sticky note on a PDF: `doc` is the document whose PDF it's on; `x`, `y` in PDF points from the page's top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub id: String,
    pub doc: String,
    /// From 1.
    pub page: u32,
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub colour: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TodoGroup {
    pub name: String,
    pub order: f64,
    pub hue: Option<u32>,
    pub extra: Map<String, Value>,
}

/// The groups by id.
pub type Groups = BTreeMap<String, TodoGroup>;

fn take_str(map: &mut Map<String, Value>, key: &str) -> Option<String> {
    match map.remove(key) {
        Some(Value::String(s)) => Some(s),
        Some(other) => {
            map.insert(key.to_owned(), other);
            None
        }
        None => None,
    }
}

fn take_u32(map: &mut Map<String, Value>, key: &str) -> Option<u32> {
    let n = map.get(key)?.as_u64().and_then(|n| u32::try_from(n).ok())?;
    map.remove(key);
    Some(n)
}

fn take_f64(map: &mut Map<String, Value>, key: &str) -> Option<f64> {
    let n = map.get(key)?.as_f64().filter(|n| n.is_finite())?;
    map.remove(key);
    Some(n)
}

fn hue_ok(h: Option<u32>) -> Option<u32> {
    h.filter(|h| *h <= MAX_HUE)
}

impl TodoLink {
    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(mut map) = value else {
            return None;
        };
        if map.contains_key("file") {
            let file = take_str(&mut map, "file").filter(|f| !f.is_empty());
            let line = take_u32(&mut map, "line").filter(|l| *l > 0);
            let (Some(file), Some(line)) = (file, line) else {
                return Some(Self::Other(map));
            };
            let snippet = take_str(&mut map, "snippet");
            let range = (|| {
                let r = Range {
                    col: map.get("col")?.as_u64()?.try_into().ok()?,
                    end_line: map.get("endLine")?.as_u64()?.try_into().ok()?,
                    end_col: map.get("endCol")?.as_u64()?.try_into().ok()?,
                    text: map.get("text")?.as_str()?.to_owned(),
                };
                let after = r.end_line > line || (r.end_line == line && r.end_col > r.col);
                (after && !r.text.is_empty()).then_some(r)
            })();
            if range.is_some() {
                for key in ["col", "endLine", "endCol", "text"] {
                    map.remove(key);
                }
            }
            let removed = map.get("removed").and_then(Value::as_bool) == Some(true);
            if map.get("removed").is_some_and(Value::is_boolean) {
                map.remove("removed");
            }
            return Some(Self::Line(LineLink {
                file,
                line,
                snippet,
                range,
                removed,
                extra: map,
            }));
        }
        if map.contains_key("doc") {
            let doc = take_str(&mut map, "doc").filter(|d| !d.is_empty());
            let page = take_u32(&mut map, "page").filter(|p| *p > 0);
            return Some(match (doc, page) {
                (Some(doc), Some(page)) => Self::Page {
                    doc,
                    page,
                    extra: map,
                },
                _ => Self::Other(map),
            });
        }
        if let Some(key) = take_str(&mut map, "key").filter(|k| !k.is_empty()) {
            return Some(Self::Key { key, extra: map });
        }
        Some(Self::Other(map))
    }

    pub fn to_value(&self) -> Value {
        let mut map;
        match self {
            Self::Line(l) => {
                map = l.extra.clone();
                map.insert("file".into(), l.file.clone().into());
                map.insert("line".into(), l.line.into());
                if let Some(s) = &l.snippet {
                    map.insert("snippet".into(), truncate(s, MAX_TEXT).into());
                }
                if let Some(r) = &l.range {
                    map.insert("col".into(), r.col.into());
                    map.insert("endLine".into(), r.end_line.into());
                    map.insert("endCol".into(), r.end_col.into());
                    map.insert("text".into(), r.text.clone().into());
                }
                if l.removed {
                    map.insert("removed".into(), true.into());
                }
            }
            Self::Page { doc, page, extra } => {
                map = extra.clone();
                map.insert("doc".into(), doc.clone().into());
                map.insert("page".into(), (*page).into());
            }
            Self::Key { key, extra } => {
                map = extra.clone();
                map.insert("key".into(), key.clone().into());
            }
            Self::Other(other) => map = other.clone(),
        }
        Value::Object(map)
    }

    pub fn line(&self) -> Option<&LineLink> {
        match self {
            Self::Line(l) => Some(l),
            _ => None,
        }
    }
}

/// A number as JavaScript writes it: a whole one without `.0`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "only whole numbers inside i64's range"
)]
fn js_number(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 {
        Value::from(n as i64)
    } else {
        Value::from(n)
    }
}

/// At most `max` characters.
pub(crate) fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

impl Todo {
    /// A new open to-do made now.
    pub fn new(id: String, text: &str, link: Option<TodoLink>, group: Option<String>) -> Self {
        let now = now();
        Self {
            id,
            text: truncate(text.trim(), MAX_TEXT),
            done: false,
            created_at: now.clone(),
            updated_at: now,
            link,
            note: None,
            group,
            hue: None,
            order: None,
            extra: Map::new(),
        }
    }

    /// A to-do file as 2.8 reads it: an id, text and createdAt are needed; the rest is read leniently.
    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(mut map) = value else {
            return None;
        };
        let id = take_str(&mut map, "id")?;
        let text = take_str(&mut map, "text")?;
        let created_at = take_str(&mut map, "createdAt")?;
        let done = map
            .remove("done")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let updated_at = take_str(&mut map, "updatedAt").unwrap_or_else(|| created_at.clone());
        let link = map.remove("link").and_then(TodoLink::from_value);
        let note = take_str(&mut map, "note").filter(|n| !n.is_empty());
        let group = take_str(&mut map, "group").filter(|g| valid_id(g));
        let hue = hue_ok(take_u32(&mut map, "hue"));
        let order = take_f64(&mut map, "order");
        Some(Self {
            id,
            text,
            done,
            created_at,
            updated_at,
            link,
            note,
            group,
            hue,
            order,
            extra: map,
        })
    }

    pub fn to_value(&self) -> Value {
        let mut map = self.extra.clone();
        map.insert("id".into(), self.id.clone().into());
        map.insert("text".into(), truncate(&self.text, MAX_TEXT).into());
        map.insert("done".into(), self.done.into());
        map.insert("createdAt".into(), self.created_at.clone().into());
        map.insert("updatedAt".into(), self.updated_at.clone().into());
        if let Some(link) = &self.link {
            map.insert("link".into(), link.to_value());
        }
        if let Some(note) = &self.note {
            map.insert("note".into(), truncate(note, MAX_NOTE).into());
        }
        if let Some(group) = &self.group {
            map.insert("group".into(), group.clone().into());
        }
        if let Some(hue) = self.hue {
            map.insert("hue".into(), hue.into());
        }
        if let Some(order) = self.order {
            map.insert("order".into(), js_number(order));
        }
        Value::Object(map)
    }

    /// Marks it changed now.
    #[must_use]
    pub fn touched(mut self) -> Self {
        self.updated_at = now();
        self
    }
}

impl Note {
    pub fn new(id: String, doc: String, page: u32, x: f64, y: f64, text: &str) -> Self {
        let now = now();
        Self {
            id,
            doc,
            page,
            x,
            y,
            text: truncate(text.trim(), MAX_TEXT),
            colour: None,
            created_at: now.clone(),
            updated_at: now,
            extra: Map::new(),
        }
    }

    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(mut map) = value else {
            return None;
        };
        let id = take_str(&mut map, "id")?;
        let text = take_str(&mut map, "text")?;
        let created_at = take_str(&mut map, "createdAt")?;
        let doc = take_str(&mut map, "doc")?;
        let page = take_u32(&mut map, "page").filter(|p| *p > 0)?;
        let x = take_f64(&mut map, "x")?;
        let y = take_f64(&mut map, "y")?;
        let updated_at = take_str(&mut map, "updatedAt").unwrap_or_else(|| created_at.clone());
        let colour = take_str(&mut map, "colour");
        Some(Self {
            id,
            doc,
            page,
            x,
            y,
            text,
            colour,
            created_at,
            updated_at,
            extra: map,
        })
    }

    pub fn to_value(&self) -> Value {
        let mut map = self.extra.clone();
        map.insert("id".into(), self.id.clone().into());
        map.insert("doc".into(), self.doc.clone().into());
        map.insert("page".into(), self.page.into());
        map.insert("x".into(), js_number(self.x));
        map.insert("y".into(), js_number(self.y));
        map.insert("text".into(), truncate(&self.text, MAX_TEXT).into());
        if let Some(c) = &self.colour {
            map.insert("colour".into(), c.clone().into());
        }
        map.insert("createdAt".into(), self.created_at.clone().into());
        map.insert("updatedAt".into(), self.updated_at.clone().into());
        Value::Object(map)
    }
}

impl TodoGroup {
    fn from_value(value: &Value) -> Option<Self> {
        let mut map = value.as_object()?.clone();
        let name = take_str(&mut map, "name").filter(|n| !n.trim().is_empty())?;
        if name.chars().count() > MAX_GROUP_NAME {
            return None;
        }
        let order = take_f64(&mut map, "order")?;
        let hue = match map.get("hue") {
            None | Some(Value::Null) => None,
            Some(_) => Some(hue_ok(take_u32(&mut map, "hue"))?),
        };
        Some(Self {
            name,
            order,
            hue,
            extra: map,
        })
    }

    fn to_value(&self) -> Value {
        let mut map = self.extra.clone();
        map.insert("name".into(), self.name.trim().into());
        map.insert("order".into(), js_number(self.order));
        if let Some(h) = self.hue {
            map.insert("hue".into(), h.into());
        }
        Value::Object(map)
    }
}

/// `.spectrum/<folder>` of the project.
pub fn folder(root: &Path, folder: &str) -> PathBuf {
    root.join(APP_DIR).join(folder)
}

fn item_file(root: &Path, dir: &str, id: &str) -> Result<PathBuf, CoreError> {
    let name = format!("{id}.json");
    if !valid_id(id) || names::sync_safe(&name).is_err() {
        return Err(CoreError::refused(
            notice_text(K::CouldntSaveItem),
            notice_fill(K::InvalidId, &[("id", &id)]),
        ));
    }
    Ok(folder(root, dir).join(name))
}

/// Every readable item in the folder, oldest first; a sync app's conflict copy (not named by its id) isn't listed.
fn read_items<T>(
    root: &Path,
    dir: &str,
    parse: fn(Value) -> Option<T>,
    id: fn(&T) -> &str,
    created: fn(&T) -> &str,
) -> Vec<T> {
    let mut items = Vec::new();
    let Ok(entries) = fs::read_dir(folder(root, dir)) else {
        return items;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if std::path::Path::new(&name)
            .extension()
            .is_none_or(|e| e != "json")
        {
            continue;
        }
        // half-written or hand-edited files are passed by
        let Some(item) = fs::read(entry.path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .and_then(parse)
        else {
            continue;
        };
        if name == format!("{}.json", id(&item)) {
            items.push(item);
        }
    }
    items.sort_by(|a, b| created(a).cmp(created(b)));
    items
}

fn write_item(root: &Path, dir: &str, id: &str, value: &Value) -> Result<(), CoreError> {
    let file = item_file(root, dir, id)?;
    let parent = folder(root, dir);
    fs::create_dir_all(&parent).map_err(|e| CoreError::io("couldn't create", &parent, e))?;
    let lock = crate::json::lock_for(&file);
    let _held = lock.lock();
    crate::json::write_pretty(&file, value)
}

fn delete_item(root: &Path, dir: &str, id: &str) -> Result<(), CoreError> {
    let file = item_file(root, dir, id)?;
    match fs::remove_file(&file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(CoreError::io("couldn't delete", &file, e))
        }
        _ => Ok(()),
    }
}

pub fn read_todos(root: &Path) -> Vec<Todo> {
    read_items(root, TODOS, Todo::from_value, |t| &t.id, |t| &t.created_at)
}

pub fn save_todo(root: &Path, todo: &Todo) -> Result<(), CoreError> {
    write_item(root, TODOS, &todo.id, &todo.to_value())
}

pub fn delete_todo(root: &Path, id: &str) -> Result<(), CoreError> {
    delete_item(root, TODOS, id)
}

pub fn read_notes(root: &Path) -> Vec<Note> {
    read_items(root, NOTES, Note::from_value, |n| &n.id, |n| &n.created_at)
}

pub fn save_note(root: &Path, note: &Note) -> Result<(), CoreError> {
    write_item(root, NOTES, &note.id, &note.to_value())
}

pub fn delete_note(root: &Path, id: &str) -> Result<(), CoreError> {
    delete_item(root, NOTES, id)
}

/// The groups as the settings hold them, each one that can't be read left out (2.8's `todoGroups`).
pub fn groups_of(value: Option<&Value>) -> Groups {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter(|(id, _)| valid_id(id))
                .filter_map(|(id, g)| Some((id.clone(), TodoGroup::from_value(g)?)))
                .collect()
        })
        .unwrap_or_default()
}

/// The project's to-do groups; none when the settings can't be read.
pub fn read_groups(root: &Path) -> Groups {
    crate::settings::read_project_settings(root)
        .map(|s| groups_of(s.todo_groups.as_ref()))
        .unwrap_or_default()
}

/// Adds or changes (`Some`) or deletes (`None`) the groups given, the others staying as they are (fields a later
/// version adds kept). The to-dos of a deleted group keep its id, so they come back with an Undo.
pub fn change_groups(
    root: &Path,
    changes: &BTreeMap<String, Option<TodoGroup>>,
) -> Result<Groups, CoreError> {
    if changes.keys().any(|id| !valid_id(id)) {
        return Err(CoreError::refused(
            notice_text(K::CouldntChangeGroups),
            notice_text(K::InvalidGroupId),
        ));
    }
    let mut refused = None;
    let settings = crate::settings::update_project_settings(root, |s| {
        let mut next = s
            .todo_groups
            .as_ref()
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (id, g) in changes {
            match g {
                None => {
                    next.remove(id);
                }
                Some(g) => {
                    let mut value = g.to_value();
                    if let (Some(Value::Object(old)), Value::Object(new)) =
                        (next.get(id), &mut value)
                    {
                        for (k, v) in old {
                            new.entry(k.clone()).or_insert_with(|| v.clone());
                        }
                    }
                    next.insert(id.clone(), value);
                }
            }
        }
        if next.len() > MAX_GROUPS {
            refused = Some(notice_fill(K::TooManyGroups, &[("max", &MAX_GROUPS)]));
            return;
        }
        s.todo_groups = (!next.is_empty()).then_some(Value::Object(next));
    })?;
    if let Some(detail) = refused {
        return Err(CoreError::refused(
            notice_text(K::CouldntChangeGroups),
            detail,
        ));
    }
    Ok(groups_of(settings.todo_groups.as_ref()))
}

/// PDF notes' documents and to-dos' files and documents follow a rename of `from` (a file, or a folder's files)
/// to `to` (project paths with `/`). Returns how many couldn't be rewritten; the rest still move.
pub fn follow_rename(root: &Path, from: &str, to: &str) -> usize {
    let moved = |p: &str| {
        (p == from || p.strip_prefix(from).is_some_and(|r| r.starts_with('/')))
            .then(|| format!("{to}{}", &p[from.len()..]))
    };
    let mut unmoved = 0;
    for mut note in read_notes(root) {
        if let Some(doc) = moved(&note.doc) {
            note.doc = doc;
            unmoved += usize::from(save_note(root, &note).is_err());
        }
    }
    for mut todo in read_todos(root) {
        let changed = match &mut todo.link {
            Some(TodoLink::Line(l)) => moved(&l.file).map(|f| l.file = f).is_some(),
            Some(TodoLink::Page { doc, .. }) => moved(doc).map(|d| *doc = d).is_some(),
            _ => false,
        };
        if changed {
            unmoved += usize::from(save_todo(root, &todo).is_err());
        }
    }
    unmoved
}
