//! Convert to Typst project… / Convert to LaTeX project…: a new project of the other kind from one
//! of a project's documents, which stays as it is. 2.8's `routes/convert.js`.

use std::path::{Path, PathBuf};

use spectrum_core::AppPaths;
use spectrum_core::project::{ProjectMeta, create_project, read_meta, write_meta};

use super::{Conversion, ConvertOptions, latex_to_typst, typst_to_latex};
use crate::ConvertError;

/// What a document converts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Typst,
    Latex,
}

impl Target {
    /// The suffix of the new project's name: "Stress (Typst)".
    fn suffix(self) -> &'static str {
        match self {
            Self::Typst => " (Typst)",
            Self::Latex => " (LaTeX)",
        }
    }

    fn takes(self, doc: &str) -> bool {
        let ext = Path::new(doc)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match self {
            Self::Typst => ext == "tex" || ext == "ltx",
            Self::Latex => ext == "typ",
        }
    }

    fn wrong(self) -> &'static str {
        match self {
            Self::Typst => "Only a LaTeX document (.tex) converts to Typst.",
            Self::Latex => "Only a Typst document (.typ) converts to LaTeX.",
        }
    }
}

/// The new project and how its conversion went.
#[derive(Debug)]
pub struct ConvertedProject {
    pub root: PathBuf,
    pub meta: ProjectMeta,
    pub conversion: Conversion,
}

/// Converts `doc` (project-relative) of the project at root into a new project beside the others
/// (`paths.projects_dir`), named after the source with " (Typst)" or " (LaTeX)", its main file the
/// converted document. The source project is only read. `on_step` hears each step as it starts.
pub async fn convert_project(
    paths: &AppPaths,
    root: &Path,
    doc: &str,
    to: Target,
    options: &ConvertOptions,
    on_step: &(dyn Fn(&str) + Send + Sync),
) -> Result<ConvertedProject, ConvertError> {
    if !to.takes(doc) {
        return Err(ConvertError::Refused(to.wrong().into()));
    }
    if !crate::tex::safe_join(root, doc).is_some_and(|p| p.is_file()) {
        return Err(ConvertError::Refused("That document doesn’t exist.".into()));
    }
    let name = read_meta(root)
        .ok()
        .flatten()
        .map(|m| m.name)
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let staging = tempfile::Builder::new()
        .prefix("spectrum-convert-")
        .tempdir()
        .map_err(|e| ConvertError::io("A folder for the conversion", e))?;
    let conversion = match to {
        Target::Typst => latex_to_typst(root, doc, staging.path(), options, on_step).await?,
        Target::Latex => typst_to_latex(root, doc, staging.path(), options, on_step).await?,
    };
    let from = staging.path().to_path_buf();
    let (project, mut meta) = create_project(
        &paths.registry_file(),
        &paths.projects_dir,
        &format!("{name}{}", to.suffix()),
        |target| {
            copy_tree(&from, target).map_err(|source| spectrum_core::CoreError::Io {
                action: "couldn't copy the conversion into",
                path: target.to_path_buf(),
                source,
            })
        },
    )
    .map_err(|e| ConvertError::Tool(e.to_string()))?;
    meta.main_file = Some(conversion.main_file.clone());
    write_meta(&project, &meta).map_err(|e| ConvertError::Tool(e.to_string()))?;
    Ok(ConvertedProject {
        root: project,
        meta,
        conversion,
    })
}

/// Every file and folder of from, copied into to.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            std::fs::create_dir_all(&dest)?;
            copy_tree(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}
