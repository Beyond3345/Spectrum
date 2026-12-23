//! Skills in the Agent Skills format: a folder with a SKILL.md whose front matter names and describes it. Kept
//! where 2.8 keeps them, so upgraders keep theirs: `DATA_DIR/skills/bundled` (Spectrum's, read-only, copied
//! from the app's resources with their licences when the version changes), `DATA_DIR/skills/own` (the user's),
//! `DATA_DIR/skills/state.json` (`{ off: [ids], share }`), and a project's own choices in its
//! `.spectrum/settings.json` (`skills: { on: [ids], off: [ids] }`). Blocking; call off the UI thread.

mod front_matter;
mod share;
#[cfg(test)]
mod tests;

pub use front_matter::{FrontMatter, read_front_matter};
pub use share::{
    SKILL_MARK, ShareStatus, ShareTarget, agent_skill_folders, share_targets, sync_agent_skills,
};

use crate::store::{StoreError, exists, read_json, refused, rename_dir, write_json};
use crate::workspace::{agent_hidden_name, file_hash, safe_join, unique_id};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 500;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_TEXT: usize = 1024 * 1024;

// ponytail: one lock for every skill change, as 2.8's serialiser; per skill if changes ever pile up
static LOCK: Mutex<()> = Mutex::new(());

/// Settings' groups, in order; a bundled skill not in [`group_of`]'s list shows under Writing.
pub const SKILL_GROUPS: [&str; 5] = ["Research", "Writing", "Review", "Submission", "Your skills"];

/// Whether `id` is a skill's id: up to 64 lowercase letters, digits and single hyphens, and a name every
/// computer can make a folder of (`sync_safe`: no `con`, `aux`, `nul` …).
pub fn is_skill_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.split('-').all(|w| {
            !w.is_empty()
                && w.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
        && spectrum_core::names::sync_safe(id).is_ok()
}

/// A skill's folder name from what it's called: lowercase words joined by hyphens (2.8's `skillId`).
/// ponytail: accents aren't folded (2.8 used NFKD), so "Café" is `caf`; fold them if users ask
pub fn skill_id(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let cut: String = out.chars().take(64).collect();
    cut.trim_matches('-').to_owned()
}

/// Where a skill came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillSource {
    Bundled,
    Own,
}

/// A skill as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub licence: String,
    pub version: String,
    pub source: SkillSource,
    pub files: usize,
    /// What its scripts need (the front matter's `compatibility`).
    pub compatibility: String,
    /// On for every project that made no choice of its own.
    pub enabled: bool,
    /// The project's own choice, if it made one.
    pub project: Option<bool>,
    /// Whether it is on where it was listed for.
    pub active: bool,
}

impl Skill {
    pub fn group(&self) -> &'static str {
        if self.source == SkillSource::Own {
            "Your skills"
        } else {
            group_of(&self.id)
        }
    }
}

fn group_of(id: &str) -> &'static str {
    match id {
        "paper-lookup" | "literature-review" | "citation-management" | "hypothesis-generation" => {
            "Research"
        }
        "peer-review" | "scientific-critical-thinking" | "spectrum-verify-claims" => "Review",
        "venue-templates"
        | "scientific-slides"
        | "latex-posters"
        | "spectrum-template-transfer" => "Submission",
        _ => "Writing",
    }
}

/// The skills matching every word of `query`, in their groups by name; empty groups are left out.
pub fn group_skills<'a>(skills: &'a [Skill], query: &str) -> Vec<(&'static str, Vec<&'a Skill>)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    SKILL_GROUPS
        .iter()
        .filter_map(|group| {
            let mut list: Vec<&Skill> = skills
                .iter()
                .filter(|s| s.group() == *group)
                .filter(|s| {
                    let hay = format!("{} {} {} {}", s.id, s.name, s.description, s.author)
                        .to_lowercase();
                    words.iter().all(|w| hay.contains(w.as_str()))
                })
                .collect();
            list.sort_by_key(|s| s.name.to_lowercase());
            (!list.is_empty()).then_some((*group, list))
        })
        .collect()
}

/// A project's skill choices with one changed: on, off, or `None` to follow Settings again.
pub fn project_skills(current: &Value, id: &str, on: Option<bool>) -> Value {
    let others = |key: &str| -> Vec<Value> {
        current
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|v| v.as_str().is_some_and(|s| s != id))
            .cloned()
            .collect()
    };
    let (mut on_list, mut off_list) = (others("on"), others("off"));
    match on {
        Some(true) => on_list.push(json!(id)),
        Some(false) => off_list.push(json!(id)),
        None => {}
    }
    json!({ "on": on_list, "off": off_list })
}

/// Changes a project's own choice for a skill (in its `.spectrum/settings.json`).
pub fn set_project_skill(root: &Path, id: &str, on: Option<bool>) -> Result<(), StoreError> {
    spectrum_core::settings::update_project_settings(root, |s| {
        let current = s.skills.clone().unwrap_or(Value::Null);
        s.skills = Some(project_skills(&current, id, on));
    })?;
    Ok(())
}

/// A skill on where it was asked for: its folder, and a stamp telling one version of its files from another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSkill {
    pub id: String,
    pub description: String,
    pub dir: PathBuf,
    pub stamp: String,
}

/// A skill as an agent loads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSkill {
    pub id: String,
    pub description: String,
    /// Its instructions, with a note on the scripts Spectrum doesn't ship where they name one.
    pub body: String,
    pub files: Vec<String>,
}

/// A new skill of the user's own.
#[derive(Debug, Clone, Default)]
pub struct NewSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub body: String,
}

/// A skill's instructions as an agent reads them: K-Dense's figure and slide scripts spend an `OpenRouter` key,
/// so Spectrum leaves them out and says so where a skill names one.
pub fn skill_body(body: &str) -> String {
    if body.contains("generate_schematic") || body.contains("generate_slide_image") {
        format!(
            "{body}\n\nSpectrum doesn’t ship the generate_schematic or generate_slide_image scripts (they need an OpenRouter key): build figures and slides in TikZ or Beamer instead."
        )
    } else {
        body.to_owned()
    }
}

struct Found {
    id: String,
    dir: PathBuf,
    source: SkillSource,
    front: FrontMatter,
    shipped: Value,
}

/// The regular files of a folder, '/'-separated, with sizes and modified times; links are passed over.
fn walk(dir: &Path) -> Vec<(String, u64, u128)> {
    fn go(base: &Path, rel: &str, out: &mut Vec<(String, u64, u128)>) {
        let Ok(entries) = fs::read_dir(base.join(rel)) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let item = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                go(base, &item, out);
            } else if meta.is_file() {
                let time = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis());
                out.push((item, meta.len(), time));
            }
        }
    }
    let mut out = Vec::new();
    go(dir, "", &mut out);
    out.sort();
    out
}

/// Copies regular files and folders only, refusing a link, a device or more than the limits; what agents never
/// get (git's folder, .env files, keys) stays behind. Files are opened without following a link.
fn copy_skill_folder(from: &Path, to: &Path) -> Result<(), StoreError> {
    fn go(
        from: &Path,
        to: &Path,
        rel: &Path,
        count: &mut usize,
        total: &mut u64,
    ) -> Result<(), StoreError> {
        for entry in fs::read_dir(from.join(rel))? {
            let entry = entry?;
            let name = entry.file_name();
            if agent_hidden_name(&name.to_string_lossy()) {
                continue;
            }
            let item = rel.join(&name);
            let meta = fs::symlink_metadata(from.join(&item))?;
            if meta.is_dir() {
                fs::create_dir_all(to.join(&item))?;
                go(from, to, &item, count, total)?;
                continue;
            }
            let shown = item.to_string_lossy().replace('\\', "/");
            if !meta.is_file() {
                return refused(format!(
                    "“{shown}” is a link or not an ordinary file, so the folder wasn’t added."
                ));
            }
            *count += 1;
            *total += meta.len();
            if *count > MAX_FILES || *total > MAX_BYTES {
                return refused("This folder is too large for a skill (over 500 files or 20 MB).");
            }
            let mut file = open_no_follow(&from.join(&item))?;
            if !file.metadata()?.is_file() {
                return refused(format!("“{shown}” is not an ordinary file."));
            }
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            fs::write(to.join(&item), bytes)?;
        }
        Ok(())
    }
    fs::create_dir_all(to)?;
    go(from, to, Path::new(""), &mut 0, &mut 0)
}

fn open_no_follow(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        // FILE_FLAG_OPEN_REPARSE_POINT: a link that took the file's place is opened as itself, not followed
        options.custom_flags(0x0020_0000);
    }
    options.open(path)
}

/// The skills on this computer and how they are switched (see the module).
#[derive(Debug, Clone)]
pub struct SkillStore {
    dir: PathBuf,
    seed: PathBuf,
    version: String,
    home: Option<PathBuf>,
}

impl SkillStore {
    /// `data_dir`: Spectrum's data folder; `seed`: the app's bundled `skills` folder (with `manifest.json`);
    /// `version`: the app's, which a new one of re-copies the bundled skills.
    pub fn new(data_dir: &Path, seed: PathBuf, version: &str) -> Self {
        Self {
            dir: data_dir.join("skills"),
            seed,
            version: version.to_owned(),
            home: std::env::home_dir(),
        }
    }

    /// The home folder sharing looks in (tests).
    #[must_use]
    pub fn with_home(mut self, home: PathBuf) -> Self {
        self.home = Some(home);
        self
    }

    fn bundled_dir(&self) -> PathBuf {
        self.dir.join("bundled")
    }

    fn own_dir(&self) -> PathBuf {
        self.dir.join("own")
    }

    fn state_file(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    /// The bundled skills copied in afresh when the version or the pack's manifest changed: each skill's folder,
    /// the manifest and the licence files beside them.
    pub fn seed(&self) -> Result<(), StoreError> {
        let _held = LOCK.lock();
        self.seed_locked()
    }

    fn seed_locked(&self) -> Result<(), StoreError> {
        let bundled = self.bundled_dir();
        let manifest = fs::read(self.seed.join("manifest.json")).unwrap_or_default();
        let hash = file_hash(&manifest);
        let mark = format!("{} {}", self.version, hash.get(..16).unwrap_or(&hash));
        if fs::read_to_string(bundled.join(".version")).is_ok_and(|m| m == mark) {
            return Ok(());
        }
        let staged = self.dir.join(format!(".bundled-{}", unique_id()));
        let result: Result<(), StoreError> = (|| {
            fs::create_dir_all(&staged)?;
            for entry in fs::read_dir(&self.seed).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.is_dir() && is_skill_id(&name) && path.join("SKILL.md").is_file() {
                    copy_skill_folder(&path, &staged.join(&name))?;
                } else if meta.is_file() && !name.starts_with('.') {
                    // manifest.json and the licences the pack ships under (Apache-2.0.txt, K-Dense-LICENSE.md)
                    fs::copy(&path, staged.join(&name))?;
                }
            }
            fs::write(staged.join(".version"), &mark)?;
            rename_dir(&staged, &bundled)?;
            Ok(())
        })();
        let _ = fs::remove_dir_all(&staged);
        result
    }

    fn state(&self) -> (Vec<String>, bool) {
        let state = read_json(&self.state_file());
        let off = state
            .get("off")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| is_skill_id(id))
            .map(str::to_owned)
            .collect();
        (off, state.get("share") == Some(&Value::Bool(true)))
    }

    fn write_state(&self, off: &[String], share: bool) -> Result<(), StoreError> {
        write_json(&self.state_file(), &json!({ "off": off, "share": share }))
    }

    /// Every skill, the user's first, which hide a bundled one of the same id.
    fn all(&self) -> Result<Vec<Found>, StoreError> {
        self.seed_locked()?;
        let manifest = read_json(&self.bundled_dir().join("manifest.json"));
        let mut found: Vec<Found> = Vec::new();
        for (source, root) in [
            (SkillSource::Own, self.own_dir()),
            (SkillSource::Bundled, self.bundled_dir()),
        ] {
            let mut names: Vec<String> = fs::read_dir(&root)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| is_skill_id(n))
                .collect();
            names.sort();
            for id in names {
                if found.iter().any(|f| f.id == id) {
                    continue;
                }
                let dir = root.join(&id);
                let Ok(text) = fs::read_to_string(dir.join("SKILL.md")) else {
                    continue;
                };
                let shipped = if source == SkillSource::Bundled {
                    manifest["skills"][&id].clone()
                } else {
                    Value::Null
                };
                found.push(Found {
                    id,
                    dir,
                    source,
                    front: read_front_matter(&text),
                    shipped,
                });
            }
        }
        found.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(found)
    }

    fn find(&self, id: &str, own: bool) -> Result<Found, StoreError> {
        if !is_skill_id(id) {
            return refused("Invalid skill id.");
        }
        let Some(skill) = self.all()?.into_iter().find(|s| s.id == id) else {
            return refused("Skill not found.");
        };
        if own && skill.source != SkillSource::Own {
            return refused("Built-in skills can’t be changed. Duplicate one to edit it.");
        }
        Ok(skill)
    }

    /// Every skill as Settings lists it, for `project` (its own choices) or every project.
    pub fn list(&self, project: Option<&Path>) -> Result<Vec<Skill>, StoreError> {
        let _held = LOCK.lock();
        self.list_locked(project)
    }

    fn list_locked(&self, project: Option<&Path>) -> Result<Vec<Skill>, StoreError> {
        let (off, _) = self.state();
        let choices = project
            .and_then(|root| spectrum_core::settings::read_project_settings(root).ok())
            .and_then(|s| s.skills)
            .unwrap_or(Value::Null);
        let chose = |key: &str, id: &str| {
            choices
                .get(key)
                .and_then(Value::as_array)
                .is_some_and(|l| l.iter().any(|v| v.as_str() == Some(id)))
        };
        Ok(self
            .all()?
            .into_iter()
            .map(|s| {
                let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
                let first = |a: String, b: &str| if a.is_empty() { b.to_owned() } else { a };
                let enabled = !off.contains(&s.id);
                let project = if chose("on", &s.id) {
                    Some(true)
                } else if chose("off", &s.id) {
                    Some(false)
                } else {
                    None
                };
                let name = first(
                    s.front.meta("title").to_owned(),
                    &first(s.front.text("name").to_owned(), &s.id),
                );
                Skill {
                    name,
                    description: s.front.text("description").chars().take(1024).collect(),
                    author: first(
                        text(&s.shipped["author"]),
                        &first(
                            s.front.meta("skill-author").to_owned(),
                            s.front.meta("author"),
                        ),
                    ),
                    licence: first(text(&s.shipped["licence"]), s.front.text("license")),
                    version: s.front.meta("version").to_owned(),
                    source: s.source,
                    files: walk(&s.dir).len(),
                    compatibility: s.front.text("compatibility").to_owned(),
                    enabled,
                    project,
                    active: project.unwrap_or(enabled),
                    id: s.id,
                }
            })
            .collect())
    }

    /// The skills on in `project` (or on this computer, without one), with their folders and stamps.
    pub fn active(&self, project: Option<&Path>) -> Result<Vec<ActiveSkill>, StoreError> {
        let _held = LOCK.lock();
        self.active_locked(project)
    }

    fn active_locked(&self, project: Option<&Path>) -> Result<Vec<ActiveSkill>, StoreError> {
        Ok(self
            .list_locked(project)?
            .into_iter()
            .filter(|s| s.active)
            .map(|s| {
                let root = match s.source {
                    SkillSource::Own => self.own_dir(),
                    SkillSource::Bundled => self.bundled_dir(),
                };
                let dir = root.join(&s.id);
                let listing = walk(&dir)
                    .iter()
                    .fold(String::new(), |mut out, (p, size, time)| {
                        let _ = writeln!(out, "{p} {size} {time}");
                        out
                    });
                ActiveSkill {
                    stamp: file_hash(listing.as_bytes()),
                    id: s.id,
                    description: s.description,
                    dir,
                }
            })
            .collect())
    }

    /// Switches a skill on or off for every project that made no choice of its own.
    pub fn set_enabled(&self, id: &str, on: bool) -> Result<(), StoreError> {
        let _held = LOCK.lock();
        self.find(id, false)?;
        let (mut off, share) = self.state();
        off.retain(|o| o != id);
        if !on {
            off.push(id.to_owned());
        }
        self.write_state(&off, share)?;
        self.sync_share(false)
    }

    /// One of the user's own, as `own/<id>/SKILL.md`.
    pub fn create(&self, new: &NewSkill) -> Result<Skill, StoreError> {
        let _held = LOCK.lock();
        if !is_skill_id(&new.id) {
            return refused(
                "A skill’s id is up to 64 lowercase letters, digits and single hyphens, and not a name Windows keeps for itself.",
            );
        }
        let description = new.description.trim();
        if description.is_empty() || description.chars().count() > 1024 {
            return refused("A skill needs a description of up to 1,024 characters.");
        }
        if new.name.chars().count() > 200 || new.body.len() > MAX_TEXT {
            return refused("Invalid skill.");
        }
        self.free_id(&new.id)?;
        let title = if new.name.trim().is_empty() {
            String::new()
        } else {
            format!(
                "metadata:\n  title: {}\n",
                Value::String(new.name.trim().to_owned())
            )
        };
        let text = format!(
            "---\nname: {}\ndescription: {}\n{title}---\n\n{}\n",
            new.id,
            Value::String(description.to_owned()),
            new.body.trim()
        );
        spectrum_core::write_atomic(
            &self.own_dir().join(&new.id).join("SKILL.md"),
            text.as_bytes(),
        )?;
        self.sync_share(false)?;
        self.listed(&new.id)
    }

    /// Refuses a name a skill has, or a folder of the user's skills has: one Spectrum can't read as a skill
    /// (no SKILL.md, or not UTF-8) isn't listed, and is the user's all the same.
    fn free_id(&self, id: &str) -> Result<(), StoreError> {
        if self.all()?.iter().any(|s| s.id == id) || exists(&self.own_dir().join(id)) {
            return refused(format!("A skill called “{id}” already exists."));
        }
        Ok(())
    }

    fn listed(&self, id: &str) -> Result<Skill, StoreError> {
        match self.list_locked(None)?.into_iter().find(|s| s.id == id) {
            Some(skill) => Ok(skill),
            None => refused("Skill not found."),
        }
    }

    /// A copy of the folder at `folder` as one of the user's skills, named by its SKILL.md, else by the folder.
    pub fn import(&self, folder: &Path) -> Result<Skill, StoreError> {
        let _held = LOCK.lock();
        if !folder.is_absolute() {
            return refused("Choose a skill’s folder.");
        }
        if !fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir()) {
            return refused("That isn’t a folder.");
        }
        let Ok(text) = fs::read_to_string(folder.join("SKILL.md")) else {
            return refused("A skill’s folder has a SKILL.md in it, and this one doesn’t.");
        };
        let named = read_front_matter(&text).text("name").to_owned();
        let id = if is_skill_id(&named) {
            named
        } else {
            folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        if !is_skill_id(&id) {
            return refused(
                "A skill’s name is up to 64 lowercase letters, digits and single hyphens, and this one’s isn’t.",
            );
        }
        self.free_id(&id)?;
        let staged = self.own_dir().join(format!(".import-{}", unique_id()));
        let result = copy_skill_folder(folder, &staged)
            .and_then(|()| Ok(rename_dir(&staged, &self.own_dir().join(&id))?));
        let _ = fs::remove_dir_all(&staged);
        result?;
        self.sync_share(false)?;
        self.listed(&id)
    }

    /// An editable copy, `<id>-copy` (then `-copy-2` …), its SKILL.md named after it and its title marked as a
    /// copy; the licence (the shipped one where its front matter names none) and author lines go with it.
    pub fn duplicate(&self, id: &str) -> Result<Skill, StoreError> {
        let _held = LOCK.lock();
        let skill = self.find(id, false)?;
        let taken: Vec<String> = self.all()?.into_iter().map(|s| s.id).collect();
        let cut = |n: usize| {
            id.get(..n.min(id.len()))
                .unwrap_or(id)
                .trim_end_matches('-')
                .to_owned()
        };
        let mut copy = format!("{}-copy", cut(59));
        let mut n = 2;
        while taken.contains(&copy) || !is_skill_id(&copy) || exists(&self.own_dir().join(&copy)) {
            let tail = format!("-copy-{n}");
            copy = format!("{}{tail}", cut(64 - tail.len()));
            n += 1;
        }
        let staged = self.own_dir().join(format!(".copy-{}", unique_id()));
        let result: Result<(), StoreError> = (|| {
            copy_skill_folder(&skill.dir, &staged)?;
            let file = staged.join("SKILL.md");
            let source = fs::read_to_string(&file)?;
            fs::write(&file, duplicated_text(&source, &copy, &skill))?;
            rename_dir(&staged, &self.own_dir().join(&copy))?;
            Ok(())
        })();
        let _ = fs::remove_dir_all(&staged);
        result?;
        self.sync_share(false)?;
        self.listed(&copy)
    }

    /// Deletes one of the user's own skills.
    pub fn delete(&self, id: &str) -> Result<(), StoreError> {
        let _held = LOCK.lock();
        let skill = self.find(id, true)?;
        fs::remove_dir_all(&skill.dir)?;
        let (mut off, share) = self.state();
        if off.iter().any(|o| o == id) {
            off.retain(|o| o != id);
            self.write_state(&off, share)?;
        }
        self.sync_share(false)
    }

    /// A skill's files, '/'-separated, with their sizes.
    pub fn files(&self, id: &str) -> Result<Vec<(String, u64)>, StoreError> {
        let _held = LOCK.lock();
        let skill = self.find(id, false)?;
        Ok(walk(&skill.dir)
            .into_iter()
            .map(|(p, s, _)| (p, s))
            .collect())
    }

    /// A text file of a skill, up to 1 MB.
    pub fn read_file(&self, id: &str, rel: &str) -> Result<String, StoreError> {
        let _held = LOCK.lock();
        let skill = self.find(id, false)?;
        let Ok(file) = safe_join(&skill.dir, rel) else {
            return refused("That file isn’t in the skill.");
        };
        match fs::symlink_metadata(&file) {
            Ok(m) if m.is_file() && m.len() > MAX_TEXT as u64 => {
                return refused(format!("That file is over {} KB.", MAX_TEXT / 1024));
            }
            Ok(m) if m.is_file() => {}
            _ => return refused("That file isn’t in the skill."),
        }
        // never with replacement marks: Settings saves what it showed, and the marks would go into the file
        match String::from_utf8(fs::read(&file)?) {
            Ok(text) if !text.contains('\0') => Ok(text),
            _ => refused("That file isn’t text."),
        }
    }

    /// Writes a text file of one of the user's own skills; every name in `rel` must be sync-safe.
    pub fn write_file(&self, id: &str, rel: &str, text: &str) -> Result<(), StoreError> {
        let _held = LOCK.lock();
        let skill = self.find(id, true)?;
        if text.len() > MAX_TEXT {
            return refused("A skill’s file is text of up to 1 MB.");
        }
        let names_ok = !rel.is_empty()
            && rel
                .split(['/', '\\'])
                .all(|n| spectrum_core::names::sync_safe(n).is_ok());
        let Some(file) = safe_join(&skill.dir, rel).ok().filter(|_| names_ok) else {
            return refused("Invalid path.");
        };
        if file == skill.dir || file.is_dir() {
            return refused("Invalid path.");
        }
        if !exists(&file) && walk(&skill.dir).len() >= MAX_FILES {
            return refused("A skill has at most 500 files.");
        }
        spectrum_core::write_atomic(&file, text.as_bytes())?;
        Ok(())
    }

    /// The skill's instructions and files, as an agent loads it.
    pub fn load(&self, id: &str) -> Result<LoadedSkill, StoreError> {
        let _held = LOCK.lock();
        let skill = self.find(id, false)?;
        Ok(LoadedSkill {
            description: skill.front.text("description").to_owned(),
            body: skill_body(skill.front.body.trim()),
            files: walk(&skill.dir).into_iter().map(|(p, _, _)| p).collect(),
            id: skill.id,
        })
    }

    /// A skill picked with `/` for one request, while it is on in `project`: `(id, body)` for
    /// [`crate::personas::user_instructions`].
    pub fn picked(&self, id: &str, project: Option<&Path>) -> Result<(String, String), StoreError> {
        let loaded = self.load(id)?;
        let on = self.active(project)?.iter().any(|s| s.id == id);
        if !on {
            return refused("That skill is off for this project.");
        }
        Ok((loaded.id, loaded.body))
    }
}

/// SKILL.md of a duplicate named `copy` (2.8's `duplicateSkill`).
fn duplicated_text(source: &str, copy: &str, skill: &Found) -> String {
    let clean = source.strip_prefix('\u{feff}').unwrap_or(source);
    let head_end = clean
        .strip_prefix("---\n")
        .or_else(|| clean.strip_prefix("---\r\n"))
        .and_then(|rest| {
            let start = clean.len() - rest.len();
            rest.find("\n---").map(|at| start + at + 4)
        });
    let title = skill.front.meta("title");
    let licence = (skill.front.text("license").is_empty())
        .then(|| skill.shipped["licence"].as_str())
        .flatten();
    let Some(end) = head_end else {
        let description = skill.front.text("description");
        let description = if description.is_empty() {
            copy
        } else {
            description
        };
        return format!(
            "---\nname: {copy}\ndescription: {}\n---\n\n{source}",
            Value::String(description.to_owned())
        );
    };
    let (head, rest) = clean.split_at(end);
    let mut lines: Vec<String> = head.lines().map(str::to_owned).collect();
    match lines.iter().position(|l| l.starts_with("name:")) {
        Some(at) => lines[at] = format!("name: {copy}"),
        None => lines.insert(1, format!("name: {copy}")),
    }
    if !title.is_empty()
        && let Some(line) = lines
            .iter_mut()
            .find(|l| l.starts_with(char::is_whitespace) && l.trim_start().starts_with("title:"))
    {
        let pad = &line[..line.len() - line.trim_start().len()];
        *line = format!("{pad}title: {}", Value::String(format!("{title} (copy)")));
    }
    if let Some(licence) = licence
        && let Some(at) = lines.iter().position(|l| l.starts_with("name:"))
    {
        lines.insert(at + 1, format!("license: {licence}"));
    }
    format!("{}{rest}", lines.join("\n"))
}
