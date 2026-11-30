//! What agents and the Assistant are told in a project besides the request (session 6g): the skills on this
//! computer (`spectrum_ai::skills`), the project's `AGENTS.md`, the lines remembered for it and the other agents'
//! instruction files (`spectrum_ai::{instructions, memory}`). The sheet that shows them is `instructions/sheet.rs`.

pub mod sheet;

use spectrum_ai::skills::SkillStore;
use spectrum_core::AppPaths;
use std::path::{Path, PathBuf};

/// Where the bundled skills are: `$SPECTRUM_SKILLS`, the app bundle's (`Resources/skills`, or `skills` beside the
/// program on Windows), else the repository's in a dev build.
pub fn skills_dir() -> PathBuf {
    std::env::var_os("SPECTRUM_SKILLS")
        .map(PathBuf::from)
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let dir = exe.parent()?;
            [dir.join("../Resources/skills"), dir.join("skills")]
                .into_iter()
                .find(|d| d.join("manifest.json").is_file())
        })
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills"))
}

/// The skills on this computer (blocking calls: use them off the UI thread).
pub fn skill_store(paths: &AppPaths) -> SkillStore {
    SkillStore::new(&paths.data_dir, skills_dir(), crate::VERSION)
}

/// The project an Assistant or agent request is about, as the workspace has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLink {
    pub root: PathBuf,
    /// Its id (`.spectrum/project.json`), which names its memory file.
    pub id: String,
    /// This computer's cache folder for it, which holds `AGENTS.md`'s approval.
    pub cache_dir: PathBuf,
    pub main_file: Option<String>,
}

impl ProjectLink {
    pub fn instructions(&self) -> spectrum_ai::instructions::Instructions {
        spectrum_ai::instructions::Instructions::new(&self.root, &self.cache_dir)
    }

    pub fn memory(&self, paths: &AppPaths) -> spectrum_ai::memory::Memory {
        spectrum_ai::memory::Memory::new(&paths.data_dir, &self.id)
    }
}
