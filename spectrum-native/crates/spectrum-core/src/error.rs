//! `CoreError`, and `UserNotice`, the user-facing error shape every crate shares.

use std::path::{Path, PathBuf};

/// What went wrong in `spectrum-core`.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("couldn't write JSON to {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    /// The file exists but isn't a JSON object, so it was left as it is rather than replaced.
    #[error("{path} can't be read, so it wasn't changed")]
    Unreadable { path: PathBuf },
    /// An archive entry names a place outside the folder it is extracted into.
    #[error("the archive entry {entry:?} points outside the project")]
    UnsafeArchive { entry: String },
    #[error("couldn't read the archive: {0}")]
    Archive(String),
    #[error("the arXiv entry has no LaTeX source (PDF only)")]
    ArxivPdfOnly,
    #[error("{0}")]
    Keystore(String),
    #[error("invalid API key")]
    InvalidKey,
    #[error("couldn't watch {path}: {source}")]
    Watch {
        path: PathBuf,
        #[source]
        source: notify::Error,
    },
    #[error("the home folder can't be found")]
    NoHome,
    #[error("{0} must be a full folder path")]
    NotAbsolute(PathBuf),
    /// 2.8's window storage exists but couldn't be read.
    #[error("couldn't read 2.8's storage at {path}: {why}")]
    Legacy { path: PathBuf, why: String },
    /// A proxy that isn't `http://host:port` or `socks5://host:port`.
    #[error("not a proxy address")]
    BadProxy,
    /// A project action refused, with 2.8's words for why (`title`: what couldn't be done).
    #[error("{detail}")]
    Refused { title: String, detail: String },
    // Templates, Typst Universe and imports: Display is 2.8's copy.
    #[error("Template names can only use letters, digits, “.”, “-” and “_”.")]
    BadTemplateName,
    #[error("That template doesn’t exist any more.")]
    TemplateNotFound,
    /// Save template on a working copy whose template was deleted meanwhile.
    #[error("The “{name}” template doesn’t exist any more. Save it as a new template instead.")]
    TemplateGone { name: String },
    #[error("A template with that name already exists.")]
    TemplateExists,
    #[error("Give the template a name.")]
    TemplateNeedsName,
    #[error("Choose a section for the template.")]
    TemplateNeedsSection,
    /// `templates/manifest.json` exists but can't be read; it holds the user's own templates, so it is
    /// never replaced.
    #[error("The list of templates can’t be read, so nothing was changed.")]
    TemplateListUnreadable,
    #[error("This project isn’t a template being edited.")]
    NotATemplateDraft,
    /// Done on a working copy with changes not saved to its template: ask, then close with `discard`.
    #[error("This template has changes that aren’t saved yet.")]
    UnsavedTemplate,
    #[error("“{label}” doesn’t come with Spectrum, so there’s no original to restore.")]
    NoOriginal { label: String },
    #[error("Only templates you made or uploaded can be deleted.")]
    NotYourTemplate,
    #[error("That file isn’t a valid .zip archive.")]
    NotZip,
    #[error("Invalid arXiv ID.")]
    BadArxivId,
    #[error("Couldn’t reach arXiv. Check the internet connection and try again.")]
    ArxivUnreachable,
    #[error("arXiv has no source for that ID. Check the ID or link.")]
    ArxivNoSource,
    #[error("arXiv returned an error (HTTP {0}). Try again later.")]
    ArxivHttp(u16),
    /// No index fetched and none kept from before.
    #[error("Couldn’t reach Typst Universe ({0}). Connect to the internet and try again.")]
    UniverseUnreachable(String),
    #[error("That isn’t a Typst Universe template.")]
    NotUniverseTemplate,
    #[error("{name} {version} isn’t a template in Typst Universe.")]
    UniverseMissing { name: String, version: String },
    #[error("Couldn’t download {name} {version}. Connect to the internet and try again.")]
    UniverseDownload { name: String, version: String },
}

impl CoreError {
    pub(crate) fn refused(title: &str, detail: impl Into<String>) -> Self {
        Self::Refused {
            title: title.to_owned(),
            detail: detail.into(),
        }
    }

    pub(crate) fn io(action: &'static str, path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }

    /// The error as the window shows it.
    pub fn notice(&self) -> UserNotice {
        let name = |p: &Path| {
            p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        };
        match self {
            Self::Io { path, source, .. } => UserNotice::new(
                "Couldn’t use a file",
                format!("“{}”: {source}.", path.display()),
            ),
            Self::Json { path, .. } => UserNotice::new(
                "Couldn’t save",
                format!("“{}” couldn’t be written.", name(path)),
            ),
            Self::Unreadable { path } => UserNotice::new(
                "Settings file can’t be read",
                format!("“{}” can’t be read, so it wasn’t changed.", path.display()),
            )
            .with_action("Fix or remove the file, then try again."),
            Self::UnsafeArchive { entry } => UserNotice::new(
                "Archive refused",
                format!(
                    "“{entry}” in the archive points outside the project, so nothing was imported."
                ),
            ),
            Self::Archive(detail) => {
                UserNotice::new("Couldn’t read the archive", format!("{detail}."))
            }
            Self::ArxivPdfOnly => UserNotice::new(
                "No LaTeX source",
                "This arXiv entry has no LaTeX source (PDF only).",
            ),
            Self::Keystore(detail) => UserNotice::new("Keychain", detail.clone()),
            Self::InvalidKey => {
                UserNotice::new("Invalid API key", "Check the key and type it again.")
            }
            Self::Watch { path, source } => UserNotice::new(
                "Can’t follow changes",
                format!(
                    "Spectrum can’t watch “{}” for changes: {source}.",
                    name(path)
                ),
            ),
            Self::NoHome => {
                UserNotice::new("No home folder", "Spectrum can’t find your home folder.")
            }
            Self::NotAbsolute(path) => UserNotice::new(
                "Choose a full path",
                format!("“{}” must be a full folder path.", path.display()),
            ),
            Self::Legacy { path, .. } => UserNotice::new(
                "Couldn’t read Spectrum 2.8’s settings",
                format!(
                    "“{}” couldn’t be read, so Spectrum starts with its own settings.",
                    path.display()
                ),
            ),
            Self::BadProxy => UserNotice::new(
                "Not a proxy",
                "Give a proxy as http://host:port or socks5://host:port, with a name and password before the host if it needs them.",
            ),
            Self::Refused { title, detail } => UserNotice::new(title.clone(), detail.clone()),
            Self::BadTemplateName | Self::TemplateNeedsName => {
                UserNotice::new("Choose another name", self.to_string())
            }
            Self::TemplateNotFound | Self::TemplateGone { .. } => {
                UserNotice::new("Template not found", self.to_string())
            }
            Self::TemplateExists => UserNotice::new("Template already exists", self.to_string()),
            Self::TemplateNeedsSection => UserNotice::new("Choose a section", self.to_string()),
            Self::TemplateListUnreadable => {
                UserNotice::new("Templates can’t be read", self.to_string())
                    .with_action("Fix or remove templates/manifest.json in Spectrum’s data folder.")
            }
            Self::NotATemplateDraft => UserNotice::new("Not a template", self.to_string()),
            Self::UnsavedTemplate => UserNotice::new("Unsaved changes", self.to_string()),
            Self::NoOriginal { .. } => UserNotice::new("No original", self.to_string()),
            Self::NotYourTemplate => UserNotice::new("Can’t delete", self.to_string()),
            Self::NotZip => UserNotice::new("Not a .zip archive", self.to_string()),
            Self::BadArxivId
            | Self::ArxivUnreachable
            | Self::ArxivNoSource
            | Self::ArxivHttp(_) => UserNotice::new("Couldn’t import from arXiv", self.to_string()),
            Self::UniverseUnreachable(_) => {
                UserNotice::new("Couldn’t load Typst Universe", self.to_string())
            }
            Self::NotUniverseTemplate
            | Self::UniverseMissing { .. }
            | Self::UniverseDownload { .. } => {
                UserNotice::new("Couldn’t make the project", self.to_string())
            }
        }
    }
}

/// A user-facing error: what happened, the details, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserNotice {
    pub title: String,
    pub detail: String,
    pub action: Option<String>,
}

impl UserNotice {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            action: None,
        }
    }

    #[must_use]
    pub fn with_action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }
}

impl From<&CoreError> for UserNotice {
    fn from(err: &CoreError) -> Self {
        err.notice()
    }
}
