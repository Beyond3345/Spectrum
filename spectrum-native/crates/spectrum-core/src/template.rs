//! Templates (2.8's `templateService.js`, on its on-disk formats so 2.8 and 3.0 share one data folder):
//! `DATA_DIR/templates` (`manifest.json` + a folder per template) seeded from the shipped set, new projects
//! from a template, and editing templates through working copies in `DATA_DIR/template-drafts` (projects
//! with `templateDraft` in their project.json, one per template, which Home leaves out of its list).
//!
//! Every function blocks on file IO: call them off the UI thread.

pub(crate) mod files;
mod manifest;
mod share;

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub use files::folder_hash;
use files::{copy_template_files, draft_hash, file_hashes, own_files, replace_folder};
use manifest::{Entry, str_of};

use crate::project::{
    ProjectMeta, create_project, detect_main_file, extract_zip, load_registry, now_iso, read_meta,
    register, update_registry, write_meta,
};
use crate::{AppPaths, CoreError, random};

/// The author of the user's own templates (made, saved as or uploaded).
pub const USER: &str = "User";

/// A template's manifest entry, as the gallery shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Template {
    /// Its folder's name in `DATA_DIR/templates`.
    pub id: String,
    pub label: String,
    pub main_file: String,
    pub category: String,
    pub description: String,
    pub tags: Vec<String>,
    /// [`USER`] for the user's own, `Spectrum` (or empty) for the shipped ones.
    pub author: String,
    pub featured: bool,
    /// A shipped template the user changed: kept through updates, with Restore original.
    pub edited: bool,
}

impl Template {
    /// Made or uploaded by the user: marked Yours, and the only ones that can be deleted.
    pub fn is_users(&self) -> bool {
        self.author == USER
    }

    /// The gallery's search: the query in the label, description or a tag, ignoring case.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || std::iter::once(&self.label)
                .chain([&self.description])
                .chain(&self.tags)
                .any(|s| s.to_lowercase().contains(&q))
    }
}

/// A gallery section. `all` is always there.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Category {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TemplateList {
    /// Featured first, otherwise in manifest order.
    pub templates: Vec<Template>,
    /// Only the ones with a template in them (and `all`).
    pub categories: Vec<Category>,
}

/// A working copy of a template, opened as a project.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub root: PathBuf,
    pub meta: ProjectMeta,
    /// The copy was already there (Continue editing), not made now.
    pub existing: bool,
}

/// The template folders, the shipped set they are seeded from and the working copies.
#[derive(Debug, Clone)]
pub struct Templates {
    dir: PathBuf,
    seed: PathBuf,
    drafts: PathBuf,
    registry: PathBuf,
    /// The settings repository's `templates/`, through which the user's own follow them.
    shared: PathBuf,
}

impl Templates {
    /// `seed_dir` is the shipped set, read-only: the repository's `templates/` in development, the app
    /// bundle's copy in a release.
    pub fn new(paths: &AppPaths, seed_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: paths.data_dir.join("templates"),
            seed: seed_dir.into(),
            drafts: paths.data_dir.join("template-drafts"),
            registry: paths.registry_file(),
            shared: paths.data_dir.join("settings-repo").join("templates"),
        }
    }

    /// `DATA_DIR/templates`.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Brings the shipped templates in at start: new ones copied, unedited ones refreshed when an update
    /// changed them (by [`folder_hash`], `shippedHash`), the user's own and edited ones left as they are.
    pub fn seed(&self) -> Result<(), CoreError> {
        manifest::seed(&self.dir, &self.seed)
    }

    /// The gallery: featured first, a category with no template left out, a folder the manifest doesn't
    /// list (with a `.tex` file) entered as it is. An unreadable manifest lists only those folders.
    pub fn list(&self) -> TemplateList {
        manifest::list(&self.dir)
    }

    /// A template's folder, refusing an id that isn't a plain folder name.
    pub fn path(&self, id: &str) -> Result<PathBuf, CoreError> {
        let plain = !id.is_empty()
            && !id.starts_with('.')
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
        if plain {
            Ok(self.dir.join(id))
        } else {
            Err(CoreError::BadTemplateName)
        }
    }

    fn find(&self, id: &str) -> Result<Entry, CoreError> {
        self.path(id)?;
        // 2.8 read an unreadable list as empty here, so the user's own templates looked like no one's
        if crate::json::read_object(&self.dir.join("manifest.json")).is_err() {
            return Err(CoreError::TemplateListUnreadable);
        }
        manifest::raw_list(&self.dir)
            .0
            .into_iter()
            .find(|t| str_of(t, "id") == id)
            .ok_or(CoreError::TemplateNotFound)
    }

    /// A new project from a template, `<parent>/<name>`: the template's files without build leftovers or
    /// links, its main file the template's.
    pub fn new_project(
        &self,
        id: &str,
        parent: &Path,
        name: &str,
    ) -> Result<(PathBuf, ProjectMeta), CoreError> {
        let src = self.path(id)?;
        if !src.is_dir() {
            return Err(CoreError::TemplateNotFound);
        }
        let main = self
            .find(id)
            .map(|t| str_of(&t, "mainFile").to_owned())
            .unwrap_or_default();
        let (root, meta) = create_project(&self.registry, parent, name, |root| {
            copy_template_files(&src, root, &main, &BTreeSet::new())
        })?;
        if main.is_empty() || meta.main_file.as_deref() == Some(main.as_str()) {
            return Ok((root, meta));
        }
        self.finish(root, meta, |m| m.main_file = Some(main))
    }

    fn finish(
        &self,
        root: PathBuf,
        meta: ProjectMeta,
        change: impl FnOnce(&mut ProjectMeta),
    ) -> Result<(PathBuf, ProjectMeta), CoreError> {
        finish_project(&self.registry, root, meta, change)
    }

    fn forget(&self, root: &Path, id: &str) {
        forget_project(&self.registry, root, id);
    }

    fn drafts_dir(&self) -> PathBuf {
        crate::paths::real_path(&self.drafts).unwrap_or_else(|_| self.drafts.clone())
    }

    /// The working copies of template `id` still on disk.
    fn drafts_of(&self, id: &str) -> Result<Vec<(PathBuf, ProjectMeta)>, CoreError> {
        let drafts = self.drafts_dir();
        Ok(load_registry(&self.registry)?
            .projects
            .into_iter()
            .filter(|p| p.path.parent() == Some(drafts.as_path()))
            .filter_map(|p| {
                let meta = read_meta(&p.path).ok()??;
                (meta.template_draft.as_deref() == Some(id)).then_some((p.path, meta))
            })
            .collect())
    }

    /// A working copy's folder and metadata. Only a folder in the drafts folder counts, as Done deletes it.
    fn draft_of(&self, root: &Path) -> Result<(PathBuf, ProjectMeta), CoreError> {
        let root =
            crate::paths::real_path(root).map_err(|e| CoreError::io("couldn't find", root, e))?;
        let meta = read_meta(&root)?.ok_or(CoreError::NotATemplateDraft)?;
        if meta.template_draft.is_none() || root.parent() != Some(self.drafts_dir().as_path()) {
            return Err(CoreError::NotATemplateDraft);
        }
        Ok((root, meta))
    }

    /// Edit template: a working copy of the whole template as a project, or the one already open for it
    /// (Continue editing).
    pub fn edit(&self, id: &str) -> Result<Draft, CoreError> {
        let template = self.find(id)?;
        if let Some((root, meta)) = self.drafts_of(id)?.into_iter().next() {
            return Ok(Draft {
                root,
                meta,
                existing: true,
            });
        }
        let src = self.path(id)?;
        let (root, meta) = create_project(
            &self.registry,
            &self.drafts,
            str_of(&template, "label"),
            |root| files::copy_dir(&src, root),
        )?;
        let main = match str_of(&template, "mainFile") {
            "" => main_file_of(&root, &meta)?,
            main => main.to_owned(),
        };
        let hash = match draft_hash(&root, &main, &own_files(&src)) {
            Ok(hash) => hash,
            Err(err) => {
                self.forget(&root, &meta.id);
                return Err(err);
            }
        };
        let (root, meta) = self.finish(root, meta, |m| {
            m.template_draft = Some(id.to_owned());
            m.main_file = Some(main);
            m.template_hash = Some(hash);
        })?;
        Ok(Draft {
            root,
            meta,
            existing: false,
        })
    }

    /// Adds or merges an entry into the manifest, stamped with when it was saved and, for one that
    /// follows the user (theirs, or an edited built-in), each file's SHA-1 as 2.8 stamps it.
    fn put_entry(&self, mut entry: Entry) -> Result<Template, CoreError> {
        let id = str_of(&entry, "id").to_owned();
        entry.insert("updatedAt".into(), Value::from(now_iso()));
        let follows_user = str_of(&entry, "author") == USER
            || entry
                .get("edited")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        if follows_user && let Ok(hashes) = file_hashes(&self.dir.join(&id)) {
            entry.insert("files".into(), serde_json::json!(hashes));
        }
        let mut saved = entry.clone();
        manifest::update(&self.dir, |mut templates| {
            match templates.iter_mut().find(|t| str_of(t, "id") == id) {
                Some(t) => {
                    t.extend(entry);
                    saved.clone_from(t);
                }
                None => templates.push(entry),
            }
            templates
        })?;
        Ok(crate::json::lenient(saved))
    }

    /// Save template: the working copy's files (without build leftovers, but every file the template had)
    /// in the template's place. A shipped template is marked edited, which seeding leaves alone.
    pub fn save_draft(&self, root: &Path) -> Result<Template, CoreError> {
        let (root, mut meta) = self.draft_of(root)?;
        let id = meta.template_draft.clone().unwrap_or_default();
        let mut template = self.find(&id).map_err(|_| CoreError::TemplateGone {
            name: meta.name.clone(),
        })?;
        let main = main_file_of(&root, &meta)?;
        let keep = own_files(&self.dir.join(&id));
        // taken first, so a change made while the files copy still counts as unsaved
        let saved_at = now_iso();
        let hash = draft_hash(&root, &main, &keep)?;
        replace_folder(&self.dir, &id, |dest| {
            copy_template_files(&root, dest, &main, &keep)
        })?;
        let edited = str_of(&template, "author") != USER
            && manifest::shipped_entry(&self.seed, &id).is_some();
        template.insert("mainFile".into(), Value::from(main));
        if edited {
            template.insert("edited".into(), Value::Bool(true));
        }
        let saved = self.put_entry(template)?;
        meta.template_saved_at = Some(saved_at);
        meta.template_hash = Some(hash);
        write_meta(&root, &meta)?;
        Ok(saved)
    }

    /// Save as new template (and Save as template from any project): a template of the user's own from
    /// the project's files. A working copy carries on as the new template's.
    pub fn save_as(
        &self,
        root: &Path,
        label: &str,
        category: &str,
        description: &str,
    ) -> Result<Template, CoreError> {
        let name: String = label.trim().chars().take(100).collect();
        if name.is_empty() {
            return Err(CoreError::TemplateNeedsName);
        }
        if category == "all" || !self.list().categories.iter().any(|c| c.id == category) {
            return Err(CoreError::TemplateNeedsSection);
        }
        let root =
            crate::paths::real_path(root).map_err(|e| CoreError::io("couldn't find", root, e))?;
        let meta = read_meta(&root)?.unwrap_or_default();
        let id = self.new_folder(&name)?;
        let dest = self.dir.join(&id);
        let main = main_file_of(&root, &meta)?;
        let saved_at = now_iso();
        let none = BTreeSet::new();
        let copied = draft_hash(&root, &main, &none)
            .and_then(|hash| copy_template_files(&root, &dest, &main, &none).map(|()| hash));
        let hash = match copied {
            Ok(hash) => hash,
            Err(err) => {
                let _ = fs::remove_dir_all(&dest);
                return Err(err);
            }
        };
        let description: String = description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(200)
            .collect();
        let saved = self.put_entry(users_entry(&id, &name, &main, category, &description))?;
        if meta.template_draft.is_some() {
            let mut meta = meta;
            meta.name = name;
            meta.template_draft = Some(id);
            meta.template_saved_at = Some(saved_at);
            meta.template_hash = Some(hash);
            write_meta(&root, &meta)?;
            register(&self.registry, &root, &meta)?;
        }
        Ok(saved)
    }

    /// A folder for a new template named after its label (`lab-report-2` when `lab-report` is taken);
    /// returns its id.
    fn new_folder(&self, label: &str) -> Result<String, CoreError> {
        let folded: String = label
            .nfkd()
            .filter(|c| !is_combining_mark(*c))
            .collect::<String>()
            .to_lowercase();
        let mut base = String::new();
        for c in folded.chars() {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                base.push(c);
            } else if !base.ends_with('-') {
                base.push('-');
            }
        }
        let mut base: String = base
            .chars()
            .take(60)
            .collect::<String>()
            .trim_matches('-')
            .to_owned();
        if base.is_empty() {
            "template".clone_into(&mut base);
        }
        let device = crate::names::is_reserved_device(&base);
        if device {
            base.push_str("-template");
        }
        // and the ones on the user's other computers, not all here yet
        let shared = fs::read_dir(&self.shared).into_iter().flatten().flatten();
        let taken: BTreeSet<String> = manifest::raw_list(&self.dir)
            .0
            .iter()
            .map(|t| str_of(t, "id").to_lowercase())
            .chain(shared.map(|e| e.file_name().to_string_lossy().to_lowercase()))
            .collect();
        fs::create_dir_all(&self.dir)
            .map_err(|e| CoreError::io("couldn't create", &self.dir, e))?;
        for n in 1u32.. {
            let id = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            if taken.contains(&id) {
                continue;
            }
            let path = self.path(&id)?;
            match fs::create_dir(&path) {
                Ok(()) => return Ok(id),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(CoreError::io("couldn't create", &path, err)),
            }
        }
        Err(CoreError::TemplateExists)
    }

    /// Done: forgets the working copy and deletes its folder. Changes not saved to the template are
    /// `UnsavedTemplate` unless `discard`.
    pub fn close_draft(&self, root: &Path, discard: bool) -> Result<(), CoreError> {
        let (root, meta) = self.draft_of(root)?;
        let id = meta.template_draft.clone().unwrap_or_default();
        // by content when the copy has a fingerprint (edits made outside the app count, a compile
        // doesn't), else by time
        let changed = match &meta.template_hash {
            Some(hash) => {
                let main = main_file_of(&root, &meta)?;
                &draft_hash(&root, &main, &own_files(&self.dir.join(&id)))? != hash
            }
            None => meta.updated_at > *meta.template_saved_at.as_ref().unwrap_or(&meta.created_at),
        };
        if changed && !discard {
            return Err(CoreError::UnsavedTemplate);
        }
        self.forget(&root, &meta.id);
        Ok(())
    }

    /// Restore original: the files and manifest entry Spectrum ships for a built-in the user edited.
    pub fn restore(&self, id: &str) -> Result<Template, CoreError> {
        self.restore_original(id, true)
    }

    /// `share`: restored here, so on the user's other computers too; otherwise restored on one of those.
    fn restore_original(&self, id: &str, share: bool) -> Result<Template, CoreError> {
        let template = self.find(id)?;
        let shipped = (str_of(&template, "author") != USER)
            .then(|| manifest::shipped_entry(&self.seed, id))
            .flatten()
            .ok_or_else(|| CoreError::NoOriginal {
                label: str_of(&template, "label").to_owned(),
            })?;
        let src = self.seed.join(id);
        replace_folder(&self.dir, id, |dest| files::copy_dir(&src, dest))?;
        manifest::update(&self.dir, |templates| {
            templates
                .into_iter()
                .map(|t| {
                    if str_of(&t, "id") == id {
                        shipped.clone()
                    } else {
                        t
                    }
                })
                .collect()
        })?;
        if share {
            self.share(id, &share::tombstone(&template));
        }
        Ok(crate::json::lenient(shipped))
    }

    /// Deletes one of the user's own templates, and its working copy (unsaved changes and all, or a later
    /// template given the same name would open it). Shipped ones can only be restored.
    pub fn delete(&self, id: &str) -> Result<(), CoreError> {
        self.remove(id, true)
    }

    /// `share`: deleted here, so on the user's other computers too; otherwise deleted on one of those,
    /// and a working copy with unsaved changes stays.
    fn remove(&self, id: &str, share: bool) -> Result<(), CoreError> {
        let template = self.find(id)?;
        if str_of(&template, "author") != USER {
            return Err(CoreError::NotYourTemplate);
        }
        // out of the gallery in one step, then out of the manifest and off the disk
        let gone = self.dir.join(format!(".{id}-{}", random::uuid_v4()?));
        let from = self.path(id)?;
        match crate::json::rename_over(&from, &gone) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                return Err(CoreError::io("couldn't delete", &from, err));
            }
            _ => {}
        }
        manifest::update(&self.dir, |templates| {
            templates
                .into_iter()
                .filter(|t| str_of(t, "id") != id)
                .collect()
        })?;
        if let Err(err) = fs::remove_dir_all(&gone)
            && err.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%err, path = %gone.display(), "couldn't remove a deleted template's files");
        }
        for (root, _) in self.drafts_of(id)? {
            if let Err(err) = self.close_draft(&root, share) {
                tracing::warn!(%err, "couldn't close a deleted template's working copy");
            }
        }
        if share {
            self.share(id, &share::tombstone(&template));
        }
        Ok(())
    }

    /// Upload a template: a .zip extracted as a project's is (litter and a Git repository left out, a
    /// lone top-level folder unwrapped) into a new template of the user's, named after the file. Never
    /// merges into or relabels an existing template.
    pub fn upload(&self, zip_file: &Path) -> Result<Template, CoreError> {
        let name = zip_file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let label = match name.len().checked_sub(4) {
            Some(i) if name.is_char_boundary(i) && name[i..].eq_ignore_ascii_case(".zip") => {
                &name[..i]
            }
            _ => name.as_str(),
        };
        let known = manifest::raw_list(&self.dir).0;
        let reader =
            fs::File::open(zip_file).map_err(|e| CoreError::io("couldn't open", zip_file, e))?;
        let id = if label.is_ascii() {
            let id = label.to_ascii_lowercase().replace(
                |c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'),
                "_",
            );
            let root = self.path(&id)?;
            if known.iter().any(|t| str_of(t, "id").to_lowercase() == id) {
                return Err(CoreError::TemplateExists);
            }
            fs::create_dir_all(&self.dir)
                .map_err(|e| CoreError::io("couldn't create", &self.dir, e))?;
            match fs::create_dir(&root) {
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    return Err(CoreError::TemplateExists);
                }
                Err(err) => return Err(CoreError::io("couldn't create", &root, err)),
                Ok(()) => id,
            }
        } else {
            // every Chinese letter would be a `_`, so two names of one length would be one id
            if known.iter().any(|t| str_of(t, "label") == label) {
                return Err(CoreError::TemplateExists);
            }
            self.new_folder(label)?
        };
        let root = self.path(&id)?;
        let main = extract_zip(io::BufReader::new(reader), &root)
            .map_err(|err| match err {
                CoreError::Archive(_) => CoreError::NotZip,
                other => other,
            })
            .and_then(|()| detect_main_file(&root, &[]));
        let main = match main {
            Ok(main) => main.unwrap_or_else(|| "main.tex".to_owned()),
            Err(err) => {
                let _ = fs::remove_dir_all(&root);
                return Err(err);
            }
        };
        self.put_entry(users_entry(&id, label, &main, "academic", label))
    }
}

/// Writes the metadata of a project `create_project` just made; on failure the project goes.
pub(crate) fn finish_project(
    registry: &Path,
    root: PathBuf,
    mut meta: ProjectMeta,
    change: impl FnOnce(&mut ProjectMeta),
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    change(&mut meta);
    match write_meta(&root, &meta) {
        Ok(()) => Ok((root, meta)),
        Err(err) => {
            forget_project(registry, &root, &meta.id);
            Err(err)
        }
    }
}

/// Takes a project off the list and deletes its folder (a working copy's, or one half made).
fn forget_project(registry: &Path, root: &Path, id: &str) {
    if let Err(err) = update_registry(registry, |r| r.projects.retain(|p| p.id != id)) {
        tracing::warn!(%err, "couldn't take a project off the list");
    }
    // a folder Windows still holds open is only clutter
    if let Err(err) = fs::remove_dir_all(root)
        && err.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%err, path = %root.display(), "couldn't delete a project's folder");
    }
}

/// A new manifest entry for a template of the user's own.
fn users_entry(id: &str, label: &str, main: &str, category: &str, description: &str) -> Entry {
    let mut entry = Entry::new();
    for (key, value) in [
        ("id", id),
        ("label", label),
        ("mainFile", main),
        ("category", category),
        ("description", description),
    ] {
        entry.insert(key.into(), Value::from(value));
    }
    entry.insert("tags".into(), Value::Array(Vec::new()));
    entry.insert("author".into(), Value::from(USER));
    entry.insert("featured".into(), Value::Bool(false));
    entry
}

/// The project's main file as its metadata has it while that file is there, else the one detected, else
/// `main.tex`.
fn main_file_of(root: &Path, meta: &ProjectMeta) -> Result<String, CoreError> {
    if let Some(main) = &meta.main_file
        && root.join(main).is_file()
    {
        return Ok(main.clone());
    }
    Ok(detect_main_file(root, &[])?.unwrap_or_else(|| "main.tex".to_owned()))
}

#[cfg(test)]
mod tests;
