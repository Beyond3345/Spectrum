//! The review's PDFs before and after (AG24, 2.8's `previewProposal`): the project as it is, or a copy with the
//! changes laid over it, compiled with no shell escape into a folder of its own. Nothing is written into the
//! project.

use std::path::{Path, PathBuf};

use spectrum_compile::Toolchain;
use tokio_util::sync::CancellationToken;

use super::build::{Built, CompileJob, ToolContext, compile};
use crate::workspace::{agent_hidden, safe_join, workspace_files};

/// Which of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// Writes the copy: the project's files as an agent's copy holds them, then `changes` (`None` deletes).
pub fn write_copy(
    root: &Path,
    work: &Path,
    changes: &[(String, Option<String>)],
) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let files = workspace_files(root).map_err(|e| e.to_string())?;
    let write = |rel: &str, bytes: &[u8]| -> Result<(), String> {
        let path = safe_join(work, rel).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    };
    for (rel, bytes) in &files {
        write(rel, bytes)?;
    }
    for (rel, text) in changes {
        if agent_hidden(rel) {
            continue;
        }
        match text {
            Some(text) => write(rel, text.as_bytes())?,
            None => {
                if let Ok(path) = safe_join(work, rel) {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }
    Ok(())
}

/// Compiles one side into `state/<before|after>`; its PDF is kept there after the copy is removed.
pub async fn review_pdf(
    toolchain: &Toolchain,
    root: &Path,
    changes: Vec<(String, Option<String>)>,
    side: Side,
    state: &Path,
    context: &ToolContext,
    cancel: &CancellationToken,
) -> Built {
    let state: PathBuf = state.join(match side {
        Side::Before => "before",
        Side::After => "after",
    });
    let work = state.join("work");
    let (from, to) = (root.to_path_buf(), work.clone());
    let changes = if side == Side::After {
        changes
    } else {
        Vec::new()
    };
    let copied = tokio::task::spawn_blocking(move || write_copy(&from, &to, &changes)).await;
    if let Some(error) = match copied {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(e) => Some(e.to_string()),
    } {
        return Built {
            answer: serde_json::json!({ "ok": false, "error": error }),
            pdf: None,
        };
    }
    let built = compile(CompileJob {
        toolchain,
        root: &work,
        state: &state,
        context,
        main: None,
        engine: None,
        typst_inputs: Vec::new(),
        cancel,
    })
    .await;
    let _ = std::fs::remove_dir_all(&work);
    built
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_has_the_changes_laid_over_the_project() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let (root, work) = (dir.path().join("p"), dir.path().join("w"));
        std::fs::create_dir_all(root.join("sec")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(root.join("main.tex"), "old").unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(root.join("sec/a.tex"), "a").unwrap_or_else(|e| panic!("{e}"));
        write_copy(
            &root,
            &work,
            &[
                ("main.tex".into(), Some("new".into())),
                ("sec/a.tex".into(), None),
                ("sec/b.tex".into(), Some("b".into())),
                (".spectrum/x".into(), Some("no".into())),
            ],
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let read = |p: &str| std::fs::read_to_string(work.join(p)).ok();
        assert_eq!(read("main.tex").as_deref(), Some("new"));
        assert_eq!(read("sec/a.tex"), None);
        assert_eq!(read("sec/b.tex").as_deref(), Some("b"));
        assert_eq!(read(".spectrum/x"), None);
        assert_eq!(
            std::fs::read_to_string(root.join("main.tex"))
                .ok()
                .as_deref(),
            Some("old")
        );
    }
}
