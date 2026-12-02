//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::InvalidApiKey => "Invalid API key",
        Key::InvalidApiKeyDetail => "Check the key and type it again.",
        Key::NoHomeFolder => "No home folder",
        Key::NoHomeFolderDetail => "Spectrum can’t find your home folder.",
        Key::FileProblem => "Couldn’t use a file",
        Key::FileProblemDetail => "“{path}”: {error}.",
        Key::CouldntSave => "Couldn’t save",
        Key::CouldntWrite => "“{name}” couldn’t be written.",
        Key::SettingsUnreadable => "Settings file can’t be read",
        Key::FileUnreadable => "“{path}” can’t be read, so it wasn’t changed.",
        Key::FixOrRemove => "Fix or remove the file, then try again.",
        Key::ArchiveRefused => "Archive refused",
        Key::ArchiveEscapes => {
            "“{entry}” in the archive points outside the project, so nothing was imported."
        }
        Key::ArchiveUnreadable => "Couldn’t read the archive",
        Key::NoLatexSource => "No LaTeX source",
        Key::ArxivPdfOnly => "This arXiv entry has no LaTeX source (PDF only).",
        Key::Keychain => "Keychain",
        Key::CantFollow => "Can’t follow changes",
        Key::CantWatch => "Spectrum can’t watch “{name}” for changes: {error}.",
        Key::ChooseFullPath => "Choose a full path",
        Key::NotFullPath => "“{path}” must be a full folder path.",
        Key::LegacyUnreadable => "Couldn’t read Spectrum 2.8’s settings",
        Key::LegacyUnreadableDetail => {
            "“{path}” couldn’t be read, so Spectrum starts with its own settings."
        }
        Key::NotAProxy => "Not a proxy",
        Key::ProxyForm => {
            "Give a proxy as http://host:port or socks5://host:port, with a name and password before the host if it needs them."
        }
        Key::ChooseAnotherName => "Choose another name",
        Key::TemplateNotFound => "Template not found",
        Key::TemplateExists => "Template already exists",
        Key::ChooseSection => "Choose a section",
        Key::TemplatesUnreadable => "Templates can’t be read",
        Key::FixTemplateList => "Fix or remove templates/manifest.json in Spectrum’s data folder.",
        Key::NotATemplate => "Not a template",
        Key::UnsavedChanges => "Unsaved changes",
        Key::NoOriginal => "No original",
        Key::CantDelete => "Can’t delete",
        Key::NotZipTitle => "Not a .zip archive",
        Key::ArxivImportFailed => "Couldn’t import from arXiv",
        Key::UniverseLoadFailed => "Couldn’t load Typst Universe",
        Key::CouldntMakeProject => "Couldn’t make the project",
        Key::BadTemplateName => "Template names can only use letters, digits, “.”, “-” and “_”.",
        Key::TemplateGoneAny => "That template doesn’t exist any more.",
        Key::TemplateGone => {
            "The “{name}” template doesn’t exist any more. Save it as a new template instead."
        }
        Key::TemplateNameTaken => "A template with that name already exists.",
        Key::TemplateNeedsName => "Give the template a name.",
        Key::TemplateNeedsSection => "Choose a section for the template.",
        Key::TemplateListUnreadable => {
            "The list of templates can’t be read, so nothing was changed."
        }
        Key::NotATemplateDraft => "This project isn’t a template being edited.",
        Key::UnsavedTemplate => "This template has changes that aren’t saved yet.",
        Key::NoOriginalDetail => {
            "“{label}” doesn’t come with Spectrum, so there’s no original to restore."
        }
        Key::NotYourTemplate => "Only templates you made or uploaded can be deleted.",
        Key::NotZip => "That file isn’t a valid .zip archive.",
        Key::BadArxivId => "Invalid arXiv ID.",
        Key::ArxivUnreachable => {
            "Couldn’t reach arXiv. Check the internet connection and try again."
        }
        Key::ArxivNoSource => "arXiv has no source for that ID. Check the ID or link.",
        Key::ArxivHttp => "arXiv returned an error (HTTP {status}). Try again later.",
        Key::UniverseUnreachable => {
            "Couldn’t reach Typst Universe ({error}). Connect to the internet and try again."
        }
        Key::NotUniverseTemplate => "That isn’t a Typst Universe template.",
        Key::UniverseMissing => "{name} {version} isn’t a template in Typst Universe.",
        Key::UniverseDownload => {
            "Couldn’t download {name} {version}. Connect to the internet and try again."
        }
        Key::KeysUnreadable => "Spectrum’s keys in the keychain can’t be read.",
        Key::KeysNotLoaded => "Spectrum’s keys couldn’t be loaded.",
        Key::KeysNotSaved => "Spectrum couldn’t save its keys.",
        Key::KeysDidntReadBack => {
            "Spectrum couldn’t save keys in the keychain: what it saved didn’t read back."
        }
        Key::KeyMissing => "A key saved in the keychain is missing. Type it again in Settings.",
        Key::KeychainReadFailed => "Spectrum couldn’t read its keys from the keychain: {error}.",
        Key::KeychainSaveFailed => "Spectrum couldn’t save keys in the keychain: {error}.",
        Key::KeysReadFailed => "Spectrum couldn’t read its keys: {error}.",
        Key::KeysSaveFailed => "Spectrum couldn’t save its keys: {error}.",
        Key::NoKeychain => "This system has no keychain Spectrum can use.",
        Key::RandomFailed => "The system’s random source failed: {error}.",
        Key::ProjectFolderMissing => "Project folder missing",
        Key::ProjectFolderMoved => {
            "The folder for this project isn’t at {path} any more. It may have been moved, renamed or deleted."
        }
        Key::CouldntRename => "Couldn’t rename",
        Key::GiveProjectName => "Give the project a name.",
        Key::CantUseFolder => "Couldn’t use that folder",
        Key::FolderMissing => "That folder doesn’t exist.",
        Key::PathIsFile => "That path is a file, not a folder.",
        Key::FolderNotProject => {
            "That folder can’t be used as a project. Choose a folder inside it."
        }
        Key::ProjectNotFound => "Project not found.",
        Key::FolderOfAnother => "That folder belongs to another project in the list.",
        Key::FolderContains => {
            "That folder contains “{name}”, which is already in the project list."
        }
        Key::FolderInside => {
            "That folder is inside “{name}”, which is already in the project list."
        }
        Key::CouldntOpenFolder => "Couldn’t open the folder",
        Key::FolderHoldsProjects => "That folder holds other projects. Open one of them instead.",
        Key::CloudCopy => {
            "This is the cloud copy of “{name}” that Spectrum 1.10 kept in step with the project on this computer. Open “{name}” from the projects list instead."
        }
        Key::CloudCopyUnnamed => {
            "This is the cloud copy of “a project” that Spectrum 1.10 kept in step with the project on this computer. Open “a project” from the projects list instead."
        }
        Key::CouldntOpenFile => "Couldn’t open that file",
        Key::UseFullPath => "Open a file using its full path.",
        Key::FileMissing => "That file doesn’t exist.",
        Key::OpensWhichFiles => "Spectrum opens LaTeX, BibTeX, Typst and Markdown files.",
        Key::FileNeedsFolder => {
            "Spectrum opens a file together with the folder it’s in, and “{folder}” can’t be a project. Move “{file}” into a folder of its own."
        }
        Key::CouldntUpdateRefs => "Couldn’t update references",
        Key::MoveOutside => "The move goes outside the project.",
        Key::NotProjectFile => "“{path}” is no longer a regular project file.",
        Key::ChangedSincePlanned => "“{path}” changed since the move was planned.",
        Key::CouldntReadRefs => "Couldn’t read references",
        Key::CouldntFindDiagrams => "Couldn’t find old diagrams",
        Key::CouldntSaveItem => "Couldn’t save the item",
        Key::InvalidId => "“{id}” isn’t a valid id.",
        Key::CouldntChangeGroups => "Couldn’t change the to-do groups",
        Key::InvalidGroupId => "Invalid group id.",
        Key::TooManyGroups => "A project has at most {max} to-do groups.",
        Key::UpdateUnreachable => "Spectrum couldn’t reach GitHub. It asks again in half an hour.",
        Key::UpdateAnswer => {
            "GitHub’s release page answered oddly ({status}). Spectrum asks again in half an hour."
        }
        Key::UpdateNoTag => {
            "GitHub’s release page didn’t name a version. Spectrum asks again in half an hour."
        }
        Key::DownloadStopped => "The download stopped: {error}. It picks up where it left off.",
        Key::GithubAnswer => "GitHub answered oddly ({status}).",
        Key::DownloadTooLarge => {
            "The download was larger than the release said, so it was deleted."
        }
        Key::DownloadMismatch => {
            "The download didn’t match its SHA-256 checksum, so it was deleted."
        }
        Key::DownloadPaused => "The download was paused. It picks up where it left off.",
        Key::DownloadNotSaved => "Spectrum couldn’t save the download: {error}",
        Key::UpdateGithubUnreachable => "Spectrum couldn’t reach GitHub.",
        Key::UpdateUnsigned => {
            "This release has no signed update, so it installs from its release page."
        }
        Key::UpdateDetailsTooLarge => "The update’s details are larger than any release’s.",
        Key::UpdateBadSignature => {
            "The update isn’t signed with Spectrum’s release key, so it wasn’t used."
        }
        Key::UpdateUnreadable => "The update’s details can’t be read.",
        Key::UpdateNotOffered => "The update is for a version this copy doesn’t take ({why}).",
        Key::UpdateNoAsset => "The update has no download for this computer.",
        Key::UpdateBadUrl => "The update’s download isn’t on GitHub, so it wasn’t used.",
        Key::UpdateBadAsset => "The update’s checksum or size is missing.",
        Key::InstallNotBundle => {
            "Spectrum isn’t running from an app bundle, so it can’t replace itself. The release page has the new version."
        }
        Key::InstallReadOnly => {
            "Move Spectrum to Applications to update in place. This copy runs from a disk image or a quarantined folder that can’t be changed."
        }
        Key::InstallNotWritable => {
            "Move Spectrum to Applications to update in place. You can’t change the folder this copy is in."
        }
        Key::InstallUnsafe => {
            "The update’s archive holds a path outside the app ({path}), so it wasn’t used."
        }
        Key::InstallNotSpectrum => "The update’s archive isn’t a Spectrum {version} app.",
        Key::InstallStillRunning => {
            "Spectrum didn’t quit in time, so the update wasn’t put in place."
        }
        Key::InstallIo => {
            "The update couldn’t be put in place: {error}. Your current Spectrum was kept."
        }
        Key::SearchEmpty => "Give text to search for.",
        Key::SearchBadRegex => "Not a regular expression: {error}",
        Key::SearchTooSlow => "The expression could not finish on {path}. Write a simpler one.",
        Key::NameEmpty => "A name can't be empty.",
        Key::NameDevice => {
            "Windows keeps that name for a device (like CON, AUX or COM1). Choose another one."
        }
        Key::NameSync => "OneDrive and SharePoint won't sync that name. Choose another one.",
        Key::NameCharacter => "A name can't contain < > : \" / \\ | ? * or control characters.",
        Key::NameEdge => "A name can't start or end with a space, or end with a dot.",
        Key::LicenceNote => {
            "This licence isn’t MIT-compatible. Read its terms before you share or publish a project made from this template."
        }
    }
}
