//! User-facing errors and notices from the libraries: spectrum-core, spectrum-compile,
//! spectrum-checkers, spectrum-references and spectrum-ai (`UserNotice` titles, details, actions).
//! `Key` is spectrum-core's; each other library has its own module (`notices::references::Key`, …).
//! The libraries word them through `spectrum_core::notice_text` / `notice_fill`, in the UI's locale.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

// one table per library, so each can be translated on its own
pub mod ai;
pub mod checkers;
pub mod compile;
pub mod git;
pub mod keymap;
pub mod references;
crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A key the provider turned down: the title.
        InvalidApiKey,
        /// A key the provider turned down: what to do.
        InvalidApiKeyDetail,
        /// The home folder is missing: the title.
        NoHomeFolder,
        /// The home folder is missing: the detail.
        NoHomeFolderDetail,
        /// A file couldn't be read or written: the title.
        FileProblem,
        /// …: the path and the system's reason.
        FileProblemDetail,
        /// JSON couldn't be written: the title.
        CouldntSave,
        /// …: the file.
        CouldntWrite,
        /// A settings file that isn't JSON: the title.
        SettingsUnreadable,
        /// …: the detail.
        FileUnreadable,
        /// …: what to do.
        FixOrRemove,
        /// An archive entry escaping the project: the title.
        ArchiveRefused,
        /// …: the detail.
        ArchiveEscapes,
        /// An archive that can't be read: the title.
        ArchiveUnreadable,
        /// An arXiv entry with only a PDF: the title.
        NoLatexSource,
        /// …: the detail.
        ArxivPdfOnly,
        /// A keychain error: the title.
        Keychain,
        /// A folder that can't be watched: the title.
        CantFollow,
        /// …: the detail.
        CantWatch,
        /// A folder setting that isn't a full path: the title.
        ChooseFullPath,
        /// …: the detail.
        NotFullPath,
        /// 2.8's settings couldn't be read: the title.
        LegacyUnreadable,
        /// …: the detail.
        LegacyUnreadableDetail,
        /// A proxy address that isn't one: the title.
        NotAProxy,
        /// …: how to write one.
        ProxyForm,
        /// A template name refused: the title.
        ChooseAnotherName,
        /// A template that's gone: the title.
        TemplateNotFound,
        /// A template name taken: the title.
        TemplateExists,
        /// A template without a section: the title.
        ChooseSection,
        /// The template list can't be read: the title.
        TemplatesUnreadable,
        /// …: what to do.
        FixTemplateList,
        /// Save template on a project that isn't one: the title.
        NotATemplate,
        /// A template with unsaved changes: the title.
        UnsavedChanges,
        /// Restore on a template Spectrum didn't ship: the title.
        NoOriginal,
        /// Delete on a built-in template: the title.
        CantDelete,
        /// An upload that isn't a .zip: the title.
        NotZipTitle,
        /// An arXiv import failed: the title.
        ArxivImportFailed,
        /// Typst Universe's index couldn't load: the title.
        UniverseLoadFailed,
        /// A project from Typst Universe failed: the title.
        CouldntMakeProject,
        /// A template name with other characters.
        BadTemplateName,
        /// A template that's gone.
        TemplateGoneAny,
        /// The working copy's template was deleted.
        TemplateGone,
        /// A template name taken.
        TemplateNameTaken,
        /// A template without a name.
        TemplateNeedsName,
        /// A template without a section.
        TemplateNeedsSection,
        /// The template list can't be read.
        TemplateListUnreadable,
        /// Save template on a project that isn't one.
        NotATemplateDraft,
        /// A template with unsaved changes.
        UnsavedTemplate,
        /// Restore on a template Spectrum didn't ship.
        NoOriginalDetail,
        /// Delete on a built-in template.
        NotYourTemplate,
        /// An upload that isn't a .zip.
        NotZip,
        /// An arXiv ID that isn't one.
        BadArxivId,
        /// arXiv can't be reached.
        ArxivUnreachable,
        /// arXiv has no source for the ID.
        ArxivNoSource,
        /// arXiv answered with an HTTP error.
        ArxivHttp,
        /// Typst Universe can't be reached.
        UniverseUnreachable,
        /// A Typst Universe package that isn't a template.
        NotUniverseTemplate,
        /// A template version Typst Universe hasn't.
        UniverseMissing,
        /// A Typst Universe template that didn't download.
        UniverseDownload,
        /// The keychain entry can't be read.
        KeysUnreadable,
        /// The keys couldn't be loaded.
        KeysNotLoaded,
        /// The keys couldn't be saved.
        KeysNotSaved,
        /// Saved keys that read back differently.
        KeysDidntReadBack,
        /// A key ref with no key behind it.
        KeyMissing,
        /// macOS Keychain refused a read.
        KeychainReadFailed,
        /// macOS Keychain refused a write.
        KeychainSaveFailed,
        /// Windows' sealed keys couldn't be opened.
        KeysReadFailed,
        /// Windows couldn't seal the keys.
        KeysSaveFailed,
        /// A system with no keychain.
        NoKeychain,
        /// The system's random source failed.
        RandomFailed,
        /// A listed project whose folder is gone: the title.
        ProjectFolderMissing,
        /// …: the detail.
        ProjectFolderMoved,
        /// Rename refused: the title.
        CouldntRename,
        /// Rename to nothing.
        GiveProjectName,
        /// Locate… refused: the title.
        CantUseFolder,
        /// Locate… on a folder that doesn't exist.
        FolderMissing,
        /// Locate… on a file.
        PathIsFile,
        /// A folder that can't be a project (home, Documents, a drive).
        FolderNotProject,
        /// Locate… on a project no longer listed.
        ProjectNotFound,
        /// Locate… on another listed project's folder.
        FolderOfAnother,
        /// A folder holding a listed project.
        FolderContains,
        /// A folder inside a listed project.
        FolderInside,
        /// Open folder refused: the title.
        CouldntOpenFolder,
        /// A folder holding other projects.
        FolderHoldsProjects,
        /// 1.10's cloud copy of a project.
        CloudCopy,
        /// …of a project without a name.
        CloudCopyUnnamed,
        /// Open file refused: the title.
        CouldntOpenFile,
        /// A file given without its full path.
        UseFullPath,
        /// A file that doesn't exist.
        FileMissing,
        /// A file of a kind Spectrum doesn't open.
        OpensWhichFiles,
        /// A file whose folder can't be a project.
        FileNeedsFolder,
        /// Updating references after a move failed: the title.
        CouldntUpdateRefs,
        /// A move outside the project.
        MoveOutside,
        /// A file that stopped being a plain project file.
        NotProjectFile,
        /// A file changed between planning and doing a move.
        ChangedSincePlanned,
        /// The reference patterns failed: the title.
        CouldntReadRefs,
        /// The 2.1 diagram search failed: the title.
        CouldntFindDiagrams,
        /// A to-do or note with a bad id: the title.
        CouldntSaveItem,
        /// …: the detail.
        InvalidId,
        /// To-do groups refused: the title.
        CouldntChangeGroups,
        /// A bad group id.
        InvalidGroupId,
        /// More groups than a project can have.
        TooManyGroups,
        /// The update check couldn't reach GitHub.
        UpdateUnreachable,
        /// GitHub's release page answered with an HTTP error.
        UpdateAnswer,
        /// GitHub's release page named no version.
        UpdateNoTag,
        /// An update download that stopped.
        DownloadStopped,
        /// GitHub answered a download or manifest with an HTTP error.
        GithubAnswer,
        /// A download larger than the release said.
        DownloadTooLarge,
        /// A download with the wrong checksum.
        DownloadMismatch,
        /// A download the user paused.
        DownloadPaused,
        /// A download that couldn't be written.
        DownloadNotSaved,
        /// The manifest couldn't be fetched.
        UpdateGithubUnreachable,
        /// A release with no signed update.
        UpdateUnsigned,
        /// A manifest larger than any release's.
        UpdateDetailsTooLarge,
        /// A manifest not signed with the release key.
        UpdateBadSignature,
        /// A manifest that can't be read.
        UpdateUnreadable,
        /// A manifest for a version this copy doesn't take.
        UpdateNotOffered,
        /// A manifest with no download for this computer.
        UpdateNoAsset,
        /// A manifest whose download isn't on GitHub.
        UpdateBadUrl,
        /// A manifest without a checksum or size.
        UpdateBadAsset,
        /// macOS: not running from an app bundle.
        InstallNotBundle,
        /// macOS: running from a disk image or quarantined folder.
        InstallReadOnly,
        /// macOS: a folder the user can't change.
        InstallNotWritable,
        /// macOS: an archive path outside the app.
        InstallUnsafe,
        /// macOS: an archive that isn't Spectrum.
        InstallNotSpectrum,
        /// macOS: Spectrum didn't quit in time.
        InstallStillRunning,
        /// macOS: the update couldn't be put in place.
        InstallIo,
        /// Search in the project with nothing typed.
        SearchEmpty,
        /// Search with an expression that isn't one.
        SearchBadRegex,
        /// An expression that couldn't finish on a file.
        SearchTooSlow,
        /// A file or folder name that's empty.
        NameEmpty,
        /// A name Windows keeps for a device.
        NameDevice,
        /// A name OneDrive won't sync.
        NameSync,
        /// A name with a character Windows refuses.
        NameCharacter,
        /// A name with a space at an end or a dot last.
        NameEdge,
        /// Typst Universe: a licence that isn't MIT-compatible.
        LicenceNote,
    }
}
