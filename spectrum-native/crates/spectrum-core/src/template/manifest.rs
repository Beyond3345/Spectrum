//! `templates/manifest.json`, `{ templates: [...], categories: [...] }`, kept as raw JSON objects so keys
//! this version doesn't know (2.8's `origin`, `files`, `updatedAt`) come through every change: seeding it
//! from the shipped set, reading it for the gallery and changing it one writer at a time.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use super::files::{copy_dir, folder_hash, replace_folder};
use super::{Category, Template, TemplateList, USER};
use crate::{CoreError, json};

pub(super) type Entry = Map<String, Value>;

pub(super) fn str_of<'a>(entry: &'a Entry, key: &str) -> &'a str {
    entry.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Shipped and not edited: an unedited built-in, which follows the app's updates.
pub(super) fn follows_app(entry: &Entry) -> bool {
    str_of(entry, "author") != USER
        && !entry
            .get("edited")
            .and_then(Value::as_bool)
            .unwrap_or(false)
}

pub(super) fn objects(value: Option<&Value>) -> Vec<Entry> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_object().cloned())
                .collect()
        })
        .unwrap_or_default()
}

/// The shipped set's manifest entry for `id`.
pub(super) fn shipped_entry(seed: &Path, id: &str) -> Option<Entry> {
    let seed = json::read_object(&seed.join("manifest.json")).ok()??;
    objects(seed.get("templates"))
        .into_iter()
        .find(|t| str_of(t, "id") == id)
}

/// Copies in any shipped template the user doesn't have yet, refreshes the unedited shipped ones (files,
/// when an update changed them, and entries) and the categories, and keeps the user's own templates and
/// the shipped ones they edited as they are (2.8's `seedTemplates`). An unreadable manifest is left alone.
pub(super) fn seed(dir: &Path, seed: &Path) -> Result<(), CoreError> {
    if fs::canonicalize(dir).is_ok_and(|d| fs::canonicalize(seed).is_ok_and(|s| s == d)) {
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|e| CoreError::io("couldn't create", dir, e))?;
    for entry in fs::read_dir(seed).map_err(|e| CoreError::io("couldn't list", seed, e))? {
        let entry = entry.map_err(|e| CoreError::io("couldn't list", seed, e))?;
        let dest = dir.join(entry.file_name());
        if entry.file_type().is_ok_and(|t| t.is_dir()) && fs::symlink_metadata(&dest).is_err() {
            copy_dir(&entry.path(), &dest)?;
        }
    }
    let Ok(Some(shipped_manifest)) = json::read_object(&seed.join("manifest.json")) else {
        return Ok(());
    };
    let file = dir.join("manifest.json");
    let lock = json::lock_for(&file);
    let _held = lock.lock();
    let current = match json::read_object(&file) {
        Ok(Some(current)) => current,
        Ok(None) => return json::write_pretty(&file, &shipped_manifest),
        Err(err) => {
            tracing::error!(%err, "the template list can't be read; left as it is");
            return Ok(());
        }
    };
    let current_templates = objects(current.get("templates"));
    let mine: HashMap<&str, &Entry> = current_templates
        .iter()
        .map(|t| (str_of(t, "id"), t))
        .collect();
    let mut shipped = objects(shipped_manifest.get("templates"));
    for t in &mut shipped {
        let id = str_of(t, "id").to_owned();
        let was = mine.get(id.as_str());
        if was.is_some_and(|w| !follows_app(w)) {
            continue;
        }
        let Ok(hash) = folder_hash(&seed.join(&id)) else {
            continue;
        };
        if let Some(was) = was
            && str_of(was, "shippedHash") != hash
        {
            // a file held open (Windows) or a full disk: the old files stay, and the next start tries again
            if let Err(err) = replace_folder(dir, &id, |staged| copy_dir(&seed.join(&id), staged)) {
                tracing::warn!(%err, id, "couldn't bring a shipped template up to date");
                continue;
            }
        }
        t.insert("shippedHash".into(), Value::from(hash));
    }
    let by_id: HashMap<&str, &Entry> = shipped.iter().map(|t| (str_of(t, "id"), t)).collect();
    let mut templates: Vec<Value> = current_templates
        .iter()
        .map(|t| match by_id.get(str_of(t, "id")) {
            Some(s) if follows_app(t) => Value::Object((*s).clone()),
            _ => Value::Object(t.clone()),
        })
        .collect();
    let known: HashSet<&str> = current_templates.iter().map(|t| str_of(t, "id")).collect();
    templates.extend(
        shipped
            .iter()
            .filter(|t| !known.contains(str_of(t, "id")))
            .map(|t| Value::Object(t.clone())),
    );
    let mut next = current.clone();
    next.insert("templates".into(), Value::Array(templates));
    let categories = shipped_manifest
        .get("categories")
        .or_else(|| current.get("categories"))
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    next.insert("categories".into(), categories);
    if next != current {
        json::write_pretty(&file, &next)?;
    }
    Ok(())
}

/// The manifest's entries (2.8's English twins in place of older installs' Chinese text) and an entry for
/// every folder with a `.tex` file the manifest doesn't list; categories as stored.
pub(super) fn raw_list(dir: &Path) -> (Vec<Entry>, Vec<Entry>) {
    let data = json::read_object(&dir.join("manifest.json"))
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut templates: Vec<Entry> = objects(data.get("templates"))
        .into_iter()
        .map(|mut t| {
            if let Some(en) = t
                .remove("descriptionEn")
                .filter(|v| v.as_str().is_some_and(|s| !s.is_empty()))
            {
                t.insert("description".into(), en);
            }
            t
        })
        .collect();
    let categories = objects(data.get("categories"))
        .into_iter()
        .map(|mut c| {
            if let Some(en) = c
                .remove("labelEn")
                .filter(|v| v.as_str().is_some_and(|s| !s.is_empty()))
            {
                c.insert("label".into(), en);
            }
            c
        })
        .collect();
    let known: HashSet<String> = templates
        .iter()
        .map(|t| str_of(t, "id").to_owned())
        .collect();
    let mut found: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        // .<id>-…: a template being replaced or deleted
        .filter(|name| name != "node_modules" && !name.starts_with('.') && !known.contains(name))
        .filter(|name| {
            fs::read_dir(dir.join(name))
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .any(|f| f.file_name().to_string_lossy().ends_with(".tex"))
        })
        .collect();
    found.sort();
    for name in found {
        let auto = serde_json::json!({
            "id": name, "label": name, "mainFile": "main.tex", "category": "academic",
            "description": name, "tags": [], "author": "", "featured": false
        });
        if let Value::Object(entry) = auto {
            templates.push(entry);
        }
    }
    (templates, categories)
}

/// The gallery's list: featured first, otherwise manifest order; a category with no template dropped.
pub(super) fn list(dir: &Path) -> TemplateList {
    let (raw, raw_categories) = raw_list(dir);
    let mut templates: Vec<Template> = raw.into_iter().map(json::lenient).collect();
    // stable: manifest order within each group
    templates.sort_by_key(|t| !t.featured);
    let used: HashSet<&str> = templates.iter().map(|t| t.category.as_str()).collect();
    let categories = raw_categories
        .into_iter()
        .map(json::lenient::<Category>)
        .filter(|c| c.id == "all" || used.contains(c.id.as_str()))
        .collect();
    TemplateList {
        templates,
        categories,
    }
}

/// Lets `f` change the manifest's entries and writes it back. A missing manifest starts empty; an
/// unreadable one is `TemplateListUnreadable`, never written over.
pub(super) fn update(
    dir: &Path,
    f: impl FnOnce(Vec<Entry>) -> Vec<Entry>,
) -> Result<(), CoreError> {
    let file = dir.join("manifest.json");
    let lock = json::lock_for(&file);
    let _held = lock.lock();
    let mut data = match json::read_object(&file) {
        Ok(data) => data.unwrap_or_default(),
        Err(_) => return Err(CoreError::TemplateListUnreadable),
    };
    let templates = f(objects(data.get("templates")));
    data.insert(
        "templates".into(),
        Value::Array(templates.into_iter().map(Value::Object).collect()),
    );
    data.entry("categories")
        .or_insert_with(|| Value::Array(Vec::new()));
    json::write_pretty(&file, &data)
}
