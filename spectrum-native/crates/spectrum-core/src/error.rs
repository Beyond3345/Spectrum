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

    /// The error as the window shows it, in the UI's language (Display stays English, for the logs).
    pub fn notice(&self) -> UserNotice {
        use crate::locale::{notice_fill as fill, notice_text as t};
        use spectrum_i18n::notices::Key as K;
        let name = |p: &Path| {
            p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        };
        let titled = |title: K, detail: String| UserNotice::new(t(title), detail);
        match self {
            Self::Io { path, source, .. } => titled(
                K::FileProblem,
                fill(
                    K::FileProblemDetail,
                    &[("path", &path.display()), ("error", source)],
                ),
            ),
            Self::Json { path, .. } => titled(
                K::CouldntSave,
                fill(K::CouldntWrite, &[("name", &name(path))]),
            ),
            Self::Unreadable { path } => titled(
                K::SettingsUnreadable,
                fill(K::FileUnreadable, &[("path", &path.display())]),
            )
            .with_action(t(K::FixOrRemove)),
            Self::UnsafeArchive { entry } => titled(
                K::ArchiveRefused,
                fill(K::ArchiveEscapes, &[("entry", entry)]),
            ),
            Self::Archive(detail) => titled(K::ArchiveUnreadable, format!("{detail}.")),
            Self::ArxivPdfOnly => titled(K::NoLatexSource, t(K::ArxivPdfOnly).to_owned()),
            Self::Keystore(detail) => titled(K::Keychain, detail.clone()),
            Self::InvalidKey => titled(K::InvalidApiKey, t(K::InvalidApiKeyDetail).to_owned()),
            Self::Watch { path, source } => titled(
                K::CantFollow,
                fill(K::CantWatch, &[("name", &name(path)), ("error", source)]),
            ),
            Self::NoHome => titled(K::NoHomeFolder, t(K::NoHomeFolderDetail).to_owned()),
            Self::NotAbsolute(path) => titled(
                K::ChooseFullPath,
                fill(K::NotFullPath, &[("path", &path.display())]),
            ),
            Self::Legacy { path, .. } => titled(
                K::LegacyUnreadable,
                fill(K::LegacyUnreadableDetail, &[("path", &path.display())]),
            ),
            Self::BadProxy => titled(K::NotAProxy, t(K::ProxyForm).to_owned()),
            Self::Refused { title, detail } => UserNotice::new(title.clone(), detail.clone()),
            Self::BadTemplateName | Self::TemplateNeedsName => {
                titled(K::ChooseAnotherName, self.words())
            }
            Self::TemplateNotFound | Self::TemplateGone { .. } => {
                titled(K::TemplateNotFound, self.words())
            }
            Self::TemplateExists => titled(K::TemplateExists, self.words()),
            Self::TemplateNeedsSection => titled(K::ChooseSection, self.words()),
            Self::TemplateListUnreadable => {
                titled(K::TemplatesUnreadable, self.words()).with_action(t(K::FixTemplateList))
            }
            Self::NotATemplateDraft => titled(K::NotATemplate, self.words()),
            Self::UnsavedTemplate => titled(K::UnsavedChanges, self.words()),
            Self::NoOriginal { .. } => titled(K::NoOriginal, self.words()),
            Self::NotYourTemplate => titled(K::CantDelete, self.words()),
            Self::NotZip => titled(K::NotZipTitle, self.words()),
            Self::BadArxivId
            | Self::ArxivUnreachable
            | Self::ArxivNoSource
            | Self::ArxivHttp(_) => titled(K::ArxivImportFailed, self.words()),
            Self::UniverseUnreachable(_) => titled(K::UniverseLoadFailed, self.words()),
            Self::NotUniverseTemplate
            | Self::UniverseMissing { .. }
            | Self::UniverseDownload { .. } => titled(K::CouldntMakeProject, self.words()),
        }
    }

    /// The template, import and Typst Universe errors' sentence (their Display) in the UI's language;
    /// the others' Display.
    pub fn words(&self) -> String {
        use crate::locale::{notice_fill as fill, notice_text as t};
        use spectrum_i18n::notices::Key as K;
        let key = match self {
            Self::BadTemplateName => K::BadTemplateName,
            Self::TemplateNotFound => K::TemplateGoneAny,
            Self::TemplateGone { name } => return fill(K::TemplateGone, &[("name", name)]),
            Self::TemplateExists => K::TemplateNameTaken,
            Self::TemplateNeedsName => K::TemplateNeedsName,
            Self::TemplateNeedsSection => K::TemplateNeedsSection,
            Self::TemplateListUnreadable => K::TemplateListUnreadable,
            Self::NotATemplateDraft => K::NotATemplateDraft,
            Self::UnsavedTemplate => K::UnsavedTemplate,
            Self::NoOriginal { label } => return fill(K::NoOriginalDetail, &[("label", label)]),
            Self::NotYourTemplate => K::NotYourTemplate,
            Self::NotZip => K::NotZip,
            Self::BadArxivId => K::BadArxivId,
            Self::ArxivUnreachable => K::ArxivUnreachable,
            Self::ArxivNoSource => K::ArxivNoSource,
            Self::ArxivHttp(status) => return fill(K::ArxivHttp, &[("status", status)]),
            Self::UniverseUnreachable(error) => {
                return fill(K::UniverseUnreachable, &[("error", error)]);
            }
            Self::NotUniverseTemplate => K::NotUniverseTemplate,
            Self::UniverseMissing { name, version } => {
                return fill(K::UniverseMissing, &[("name", name), ("version", version)]);
            }
            Self::UniverseDownload { name, version } => {
                return fill(K::UniverseDownload, &[("name", name), ("version", version)]);
            }
            _ => return self.to_string(),
        };
        t(key).to_owned()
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
