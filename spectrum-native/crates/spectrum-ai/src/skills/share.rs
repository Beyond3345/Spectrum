//! Skills for agents outside Spectrum's own: links for agents the user runs themselves (`~/.agents/skills`,
//! `~/.claude/skills`, only where `~/.agents` or `~/.claude` already exists), and copies in a local agent's
//! private home before each session, each marked as Spectrum's.

use super::{ActiveSkill, SkillSource, SkillStore};
use crate::store::{StoreError, exists, refused, rename_dir};
use crate::workspace::agent_hidden_name;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The file that marks a skill folder in an agent's home as Spectrum's, holding its stamp.
pub const SKILL_MARK: &str = ".spectrum-managed";

/// One place sharing links skills into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareTarget {
    /// `agents` (Codex, `OpenCode`, Cursor, Kimi) or `claude`.
    pub agent: &'static str,
    /// The agent's folder, which must already exist (`~/.agents`, `~/.claude`).
    pub parent: PathBuf,
    /// Where the links go (`<parent>/skills`).
    pub dir: PathBuf,
}

/// Whether sharing is on and how each target stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareStatus {
    pub enabled: bool,
    /// Each target, whether its agent's folder is on this computer, and whether a link of ours is in it.
    pub targets: Vec<(ShareTarget, bool, bool)>,
}

/// Where sharing looks under `home`.
pub fn share_targets(home: &Path) -> Vec<ShareTarget> {
    [("agents", ".agents"), ("claude", ".claude")]
        .into_iter()
        .map(|(agent, folder)| ShareTarget {
            agent,
            parent: home.join(folder),
            dir: home.join(folder).join("skills"),
        })
        .collect()
}

fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\")
        .map_or_else(|| path.to_path_buf(), PathBuf::from)
}

fn is_dir(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_dir())
}

#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A junction, which needs no Developer Mode (a directory symlink does).
#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt as _;
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("mklink /J failed"))
    }
}

fn unlink(link: &Path) -> io::Result<()> {
    // a junction goes with remove_dir
    fs::remove_file(link).or_else(|_| fs::remove_dir(link))
}

impl SkillStore {
    fn in_store(&self, target: &Path) -> bool {
        let target = plain(target).to_string_lossy().to_lowercase();
        let store = plain(&self.dir).to_string_lossy().to_lowercase();
        target.starts_with(&format!("{store}{}", std::path::MAIN_SEPARATOR))
    }

    /// The links of ours in `dir`: name → where it points.
    fn our_links(&self, dir: &Path) -> Vec<(String, PathBuf, PathBuf)> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let link = entry.path();
                let target = fs::read_link(&link).ok()?;
                let target = dir.join(target);
                self.in_store(&target).then(|| {
                    (
                        entry.file_name().to_string_lossy().into_owned(),
                        link,
                        target,
                    )
                })
            })
            .collect()
    }

    /// With sharing on, a link to each of the user's skills that is on, in every target whose agent folder
    /// exists, never in place of anything already there; links of ours to anything else go, and all of them
    /// when sharing is turned off (`prune`). With it off, the user's agent folders aren't looked at.
    pub(super) fn sync_share(&self, prune: bool) -> Result<(), StoreError> {
        let (off, share) = self.state();
        let Some(home) = self.home.as_deref() else {
            return Ok(());
        };
        if !share && !prune {
            return Ok(());
        }
        let wanted: Vec<(String, PathBuf)> = if share {
            self.all()?
                .into_iter()
                .filter(|s| s.source == SkillSource::Own && !off.contains(&s.id))
                .map(|s| (s.id, s.dir))
                .collect()
        } else {
            Vec::new()
        };
        for target in share_targets(home) {
            if !is_dir(&target.parent) {
                continue;
            }
            let mut linked = Vec::new();
            for (name, link, points) in self.our_links(&target.dir) {
                let keep = wanted
                    .iter()
                    .any(|(id, dir)| *id == name && plain(&points) == plain(dir));
                if keep {
                    linked.push(name);
                } else {
                    unlink(&link)?;
                }
            }
            if wanted.is_empty() {
                continue;
            }
            fs::create_dir_all(&target.dir)?;
            for (id, dir) in &wanted {
                let link = target.dir.join(id);
                if linked.contains(id) || exists(&link) {
                    continue;
                }
                link_dir(dir, &link)?;
            }
        }
        Ok(())
    }

    pub fn share_status(&self) -> ShareStatus {
        let (_, enabled) = self.state();
        let targets = self
            .home
            .as_deref()
            .map(share_targets)
            .unwrap_or_default()
            .into_iter()
            .map(|t| {
                let present = is_dir(&t.parent);
                let linked = !self.our_links(&t.dir).is_empty();
                (t, present, linked)
            })
            .collect();
        ShareStatus { enabled, targets }
    }

    /// Turns sharing on or off, linking or unlinking at once.
    pub fn set_sharing(&self, on: bool) -> Result<ShareStatus, StoreError> {
        let _held = super::LOCK.lock();
        let (off, _) = self.state();
        self.write_state(&off, on)?;
        self.sync_share(true)?;
        Ok(self.share_status())
    }
}

/// The folders in a local agent's home where it looks for skills: `.agents/skills` and, but on Windows (no
/// Claude there), `.claude/skills`; Antigravity also its own global folder.
pub fn agent_skill_folders(agent_id: &str) -> Vec<&'static str> {
    let mut folders = vec![".agents/skills"];
    if !cfg!(windows) {
        folders.push(".claude/skills");
    }
    if agent_id == "antigravity" {
        folders.push(".gemini/config/skills");
    }
    folders
}

/// No link anywhere from `home` down to `dir`: the agent may have left one in its home to send a write elsewhere.
fn no_links(home: &Path, dir: &Path) -> Result<(), StoreError> {
    let Ok(rel) = dir.strip_prefix(home) else {
        return refused("The skills folder isn’t in the agent’s home.");
    };
    let mut at = home.to_path_buf();
    for part in rel.components() {
        at.push(part);
        if fs::symlink_metadata(&at).is_ok_and(|m| !m.is_dir()) {
            return refused(format!(
                "{} in the agent’s home is a link or a file, so Spectrum didn’t copy skills into it.",
                at.display()
            ));
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if agent_hidden_name(&name.to_string_lossy()) {
            continue;
        }
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.is_dir() {
            copy_tree(&entry.path(), &to.join(&name))?;
        } else if meta.is_file() {
            fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// Copies the skills on in the project into a local agent's private `home`, in each of `folders`, each marked
/// as Spectrum's ([`SKILL_MARK`] holding its stamp) so a skill the agent installed itself is never touched.
/// A marked folder whose stamp changed, or whose skill is off now, is replaced or removed; with `only_add`
/// (another project's session of the same agent is running) only missing ones are added. Names agents never
/// get (.git, .env files, keys) and links stay behind.
pub fn sync_agent_skills(
    home: &Path,
    skills: &[ActiveSkill],
    folders: &[&str],
    only_add: bool,
) -> Result<(), StoreError> {
    for folder in folders {
        let dir = home.join(folder);
        no_links(home, &dir)?;
        fs::create_dir_all(&dir)?;
        no_links(home, &dir)?;
        let mut wanted: Vec<&ActiveSkill> = skills.iter().collect();
        for entry in fs::read_dir(&dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let ours = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir())
                && fs::symlink_metadata(path.join(SKILL_MARK)).is_ok_and(|m| m.is_file());
            if !ours {
                // the agent's own, or something else: left alone, and a skill of ours by that name isn't added
                wanted.retain(|s| s.id != name);
                continue;
            }
            let stamp = fs::read_to_string(path.join(SKILL_MARK)).unwrap_or_default();
            if only_add || wanted.iter().any(|s| s.id == name && s.stamp == stamp) {
                wanted.retain(|s| s.id != name);
                continue;
            }
            fs::remove_dir_all(&path)?;
        }
        for skill in wanted {
            let staged = dir.join(format!(".{}-{}", skill.id, std::process::id()));
            let _ = fs::remove_dir_all(&staged);
            let result = copy_tree(&skill.dir, &staged)
                .and_then(|()| fs::write(staged.join(SKILL_MARK), &skill.stamp))
                .and_then(|()| rename_dir(&staged, &dir.join(&skill.id)));
            if result.is_err() {
                let _ = fs::remove_dir_all(&staged);
            }
            result?;
        }
    }
    Ok(())
}
