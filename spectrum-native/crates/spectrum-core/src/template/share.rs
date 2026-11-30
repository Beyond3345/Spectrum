//! The user's own templates and the shipped ones they edited, following them to their other computers
//! through the settings repository (2.8's `syncTemplates`), `DATA_DIR/settings-repo/templates/<id>/`:
//!   template.json  the manifest entry with `updatedAt`, `origin` and each file's SHA-1 (`files`), or
//!                  `{ id, origin, deleted: true, updatedAt }`
//!   files/         the template's files
//! The manifest entry keeps the same `updatedAt`, `origin` and `files`, so files that no longer match were
//! changed outside this build (2.8 1.7.0, or by hand). `origin` is made when a template is first shared,
//! so two with one id made apart are both kept. Copied each way, never moved; the newest save wins. The
//! repository's pull and push are spectrum-git's `SettingsRepo`; this only reads and writes its folder.
// ponytail: a template deleted while the repository isn't set up comes back from it, as 2.8; keep
// tombstones here too if that bites

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path};

use serde_json::{Value, json};
use sha1::{Digest, Sha1};

use super::files::{file_hashes, replace_folder};
use super::manifest::{self, Entry, follows_app, objects, str_of};
use super::{Templates, USER};
use crate::project::{now_iso, write_meta};
use crate::{CoreError, json, random};

type Hashes = BTreeMap<String, String>;

fn hashes_of(entry: &Entry) -> Option<Hashes> {
    entry.get("files")?.as_object().map(|files| {
        files
            .iter()
            .filter_map(|(rel, sha)| Some((rel.clone(), sha.as_str()?.to_owned())))
            .collect()
    })
}

fn deleted(entry: &Entry) -> bool {
    entry.get("deleted").and_then(Value::as_bool) == Some(true)
}

/// A template's deletion, to share: its origin, so only the same template goes on the other computers.
pub(super) fn tombstone(template: &Entry) -> Entry {
    let mut out = Entry::new();
    if let Some(origin) = template.get("origin") {
        out.insert("origin".into(), origin.clone());
    }
    out.insert("deleted".into(), Value::Bool(true));
    out
}

fn with(entry: &Entry, fields: &Entry) -> Entry {
    let mut out = entry.clone();
    out.extend(fields.clone());
    out
}

fn syncing(path: &Path) -> CoreError {
    CoreError::io("still syncing", path, io::ErrorKind::InvalidData.into())
}

/// Copies the files `hashes` lists from `src` into `dest`, refusing any that isn't all there yet (or that
/// would land outside `dest`).
fn copy_shared_files(src: &Path, hashes: &Hashes, dest: &Path) -> Result<(), CoreError> {
    if hashes.is_empty() {
        return Err(syncing(src));
    }
    for (rel, sha) in hashes {
        let plain = Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        let from = src.join(rel);
        if !plain {
            return Err(syncing(&from));
        }
        let bytes = fs::read(&from).map_err(|e| CoreError::io("couldn't read", &from, e))?;
        if random::hex(&Sha1::digest(&bytes)) != *sha {
            return Err(syncing(&from));
        }
        let to = dest.join(rel);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| CoreError::io("couldn't create", dir, e))?;
        }
        fs::write(&to, bytes).map_err(|e| CoreError::io("couldn't write", &to, e))?;
    }
    Ok(())
}

impl Templates {
    /// The settings repository is on this computer to share through.
    fn sharing(&self) -> bool {
        self.shared.parent().is_some_and(Path::is_dir)
    }

    /// Writes a template, or its deletion ([`tombstone`]), to the repository's copy. Only logs when it
    /// can't: the template itself is saved either way.
    pub(super) fn share(&self, id: &str, entry: &Entry) {
        if self.sharing()
            && let Err(err) = self.try_share(id, entry)
        {
            tracing::warn!(%err, id, "couldn't share a template with the other computers");
        }
    }

    fn try_share(&self, id: &str, entry: &Entry) -> Result<(), CoreError> {
        let item = self.shared.join(id);
        let files = item.join("files");
        match fs::remove_dir_all(&files) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                return Err(CoreError::io("couldn't remove", &files, err));
            }
            _ => {}
        }
        let mut out = entry.clone();
        if deleted(entry) {
            out.insert("id".into(), Value::from(id));
            out.insert("updatedAt".into(), Value::from(now_iso()));
            return json::write_pretty(&item.join("template.json"), &out);
        }
        let src = self.dir.join(id);
        let hashes = file_hashes(&src)?;
        for rel in hashes.keys() {
            let to = files.join(rel);
            if let Some(dir) = to.parent() {
                fs::create_dir_all(dir).map_err(|e| CoreError::io("couldn't create", dir, e))?;
            }
            fs::copy(src.join(rel), &to).map_err(|e| CoreError::io("couldn't copy", &to, e))?;
        }
        out.insert("files".into(), json!(hashes));
        json::write_pretty(&item.join("template.json"), &out)
    }

    /// Merges `fields` into template `id`'s manifest entry.
    fn stamp(&self, id: &str, fields: &Entry) -> Result<(), CoreError> {
        manifest::update(&self.dir, |mut templates| {
            for t in templates.iter_mut().filter(|t| str_of(t, "id") == id) {
                t.extend(fields.clone());
            }
            templates
        })
    }

    /// Brings in the templates the user saved or deleted on their other computers and shares this
    /// computer's newer ones, through the settings repository's copy (after its pull, before its push).
    /// `machine` names this computer for a template moved aside. Without the repository, nothing happens.
    pub fn sync_shared(&self, machine: &str) -> Result<(), CoreError> {
        if !self.sharing() {
            return Ok(());
        }
        let lock = json::lock_for(&self.shared);
        let _held = lock.lock();
        // an unreadable manifest is the user's to see, never synced over
        let Ok(data) = json::read_object(&self.dir.join("manifest.json")) else {
            return Ok(());
        };
        let local: BTreeMap<String, Entry> = objects(data.unwrap_or_default().get("templates"))
            .into_iter()
            .map(|t| (str_of(&t, "id").to_owned(), t))
            .collect();
        let mut shared = BTreeMap::new();
        for e in fs::read_dir(&self.shared).into_iter().flatten().flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if self.path(&id).is_err() {
                continue;
            }
            if let Ok(Some(s)) = json::read_object(&e.path().join("template.json"))
                && str_of(&s, "id") == id
                && s.get("updatedAt").is_some_and(Value::is_string)
            {
                shared.insert(id, s);
            }
        }
        let ids: BTreeSet<&String> = local.keys().chain(shared.keys()).collect();
        for id in ids {
            if self.path(id).is_err() {
                continue;
            }
            if let Err(err) = self.sync_one(id, local.get(id), shared.get(id), machine) {
                tracing::warn!(%err, id, "couldn't follow a template");
            }
        }
        Ok(())
    }

    fn sync_one(
        &self,
        id: &str,
        t: Option<&Entry>,
        s: Option<&Entry>,
        machine: &str,
    ) -> Result<(), CoreError> {
        let live = s.filter(|s| !deleted(s));
        if let Some(t) = t.filter(|t| !follows_app(t)) {
            let Ok(files) = file_hashes(&self.dir.join(id)) else {
                return Ok(());
            };
            let origin = str_of(t, "origin");
            let joined = !origin.is_empty() && s.is_some_and(|s| str_of(s, "origin") == origin);
            // changed since this build saved, shared or took it in: in 2.8 1.7.0, or by hand
            let outside = hashes_of(t).is_some_and(|h| h != files);
            let (t_at, s_at) = (
                str_of(t, "updatedAt"),
                s.map_or("", |s| str_of(s, "updatedAt")),
            );
            if let Some(s) = live.filter(|s| !joined && hashes_of(s).unwrap_or_default() == files) {
                // the same files on both (from before templates followed the user, or stamped on both
                // before the repository synced): one template from now on
                let theirs = str_of(s, "origin");
                let origin = match [theirs, origin].into_iter().find(|o| !o.is_empty()) {
                    Some(o) => o.to_owned(),
                    None => random::uuid_v4()?,
                };
                let fields = fields(&origin, &files, s_at);
                self.stamp(id, &fields)?;
                if theirs.is_empty() {
                    self.share(id, &with(t, &fields));
                }
                return Ok(());
            }
            if live.is_some() && (!joined || (outside && s_at > t_at)) {
                // another template under this id, or this one changed on both: this computer's moves
                // aside, theirs comes in
                self.move_aside(t, &files, machine)?;
            } else if !joined || outside || t_at > s_at {
                // new to the repository (or over another one's deletion), changed outside this build, or
                // saved here since
                let origin = match origin {
                    "" => random::uuid_v4()?,
                    o => o.to_owned(),
                };
                let at = if t_at.is_empty() || outside {
                    now_iso()
                } else {
                    t_at.to_owned()
                };
                let fields = fields(&origin, &files, &at);
                self.stamp(id, &fields)?;
                self.share(id, &with(t, &fields));
                return Ok(());
            } else if s_at <= t_at {
                return Ok(());
            } else if live.is_none() {
                let gone = if str_of(t, "author") == USER {
                    self.remove(id, false)
                } else {
                    self.restore_original(id, false).map(|_| ())
                };
                if let Err(err) = gone {
                    tracing::warn!(%err, id, "couldn't take in a template deleted on another computer");
                }
                return Ok(());
            }
        }
        let Some(s) = live else {
            return Ok(());
        };
        let src = self.shared.join(id).join("files");
        let hashes = hashes_of(s).unwrap_or_default();
        if let Err(err) = replace_folder(&self.dir, id, |staged| {
            copy_shared_files(&src, &hashes, staged)
        }) {
            // still syncing: next time
            tracing::debug!(%err, id, "a shared template isn't all here yet");
            return Ok(());
        }
        let mut entry = s.clone();
        entry.remove("deleted");
        manifest::update(&self.dir, |mut templates| {
            match templates.iter_mut().find(|x| str_of(x, "id") == id) {
                Some(x) => *x = entry,
                None => templates.push(entry),
            }
            templates
        })
    }

    /// Template `t` moved to an id of its own, named after this computer, and shared there: another
    /// template has its id on the user's other computers (made apart), or it changed on both since. Its
    /// working copy goes with it.
    fn move_aside(&self, t: &Entry, files: &Hashes, machine: &str) -> Result<(), CoreError> {
        let old = str_of(t, "id");
        let label = format!("{} ({machine})", str_of(t, "label"));
        let id = self.new_folder(&label)?;
        let (from, to) = (self.dir.join(old), self.dir.join(&id));
        fs::remove_dir(&to).map_err(|e| CoreError::io("couldn't move", &to, e))?;
        json::rename_over(&from, &to).map_err(|e| CoreError::io("couldn't move", &from, e))?;
        let origin = random::uuid_v4()?;
        let mut saved = None;
        manifest::update(&self.dir, |mut templates| {
            for x in templates.iter_mut().filter(|x| str_of(x, "id") == old) {
                // the user's own now, with an origin of its own: Spectrum ships nothing under this id
                x.remove("edited");
                x.extend(fields(&origin, files, &now_iso()));
                for (key, value) in [("id", &id), ("label", &label), ("author", &USER.to_owned())] {
                    x.insert(key.into(), Value::from(value.as_str()));
                }
                saved = Some(x.clone());
            }
            templates
        })?;
        for (root, mut meta) in self.drafts_of(old)? {
            meta.template_draft = Some(id.clone());
            if let Err(err) = write_meta(&root, &meta) {
                tracing::warn!(%err, "couldn't move a template's working copy along with it");
            }
        }
        if let Some(entry) = saved {
            self.share(&id, &entry);
        }
        Ok(())
    }
}

fn fields(origin: &str, files: &Hashes, at: &str) -> Entry {
    let mut out = Entry::new();
    out.insert("origin".into(), Value::from(origin));
    out.insert("files".into(), json!(files));
    out.insert("updatedAt".into(), Value::from(at));
    out
}

#[cfg(test)]
mod tests;
