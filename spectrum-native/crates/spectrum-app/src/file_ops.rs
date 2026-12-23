//! A project's file actions from the sidebar: create, rename, upload, move to the Bin. Blocking
//! file IO: call from the background executor. Errors come back as the toast shows them. Ported
//! from 2.8's `routes/projects.js` (`editablePath`, `unfit`, rename's same-file check, `moveToBin`,
//! uploads' unique names and `.git`/`.spectrum` skipping).

use crate::locale::per_os;
use spectrum_core::project::{migrate_21, refs};
use spectrum_core::{CoreError, UserNotice};
use spectrum_git::history::{self, Reason};
use spectrum_i18n::Message as _;
use spectrum_i18n::shell::Key as K;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The Bin as the platform calls it.
pub const BIN: &str = if cfg!(windows) { "Recycle Bin" } else { "Bin" };

/// `key`'s words in the UI's language (file actions run off the main thread, with no `App`).
fn t(key: K) -> &'static str {
    key.text(crate::locale::current())
}

/// `key`'s template with its `{name}` filled.
fn named(key: K, name: &str) -> String {
    key.fill(crate::locale::current(), &[("name", &name)])
}

fn shown(rel: &Path) -> String {
    rel.file_name()
        .unwrap_or(rel.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// A name NTFS or a sync app can't hold: `:` makes a hidden stream on NTFS, Windows drops a
/// trailing dot or space, and CON and the like are devices. Refused on every system for a name
/// typed here, since the project may be opened on Windows.
pub fn unfit_name(name: &str) -> bool {
    spectrum_core::names::sync_safe(name).is_err()
}

/// `rel` inside `root`, as a path the user may change: relative, no `..`, not the project folder
/// itself, not the app's `.spectrum` folder, and not through a link to somewhere outside.
pub fn editable(root: &Path, rel: &Path) -> Result<PathBuf, UserNotice> {
    let invalid = || UserNotice::new(t(K::PathCantChange), rel.display().to_string());
    let mut parts = rel.components().peekable();
    if parts.peek().is_none() || !parts.all(|c| matches!(c, Component::Normal(_))) {
        return Err(invalid());
    }
    let first = rel
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    if first.as_deref() == Some(spectrum_core::project::APP_DIR) {
        return Err(invalid());
    }
    let abs = root.join(rel);
    // the deepest folder that exists decides where the path really goes (the last part may be a
    // link: renaming or binning a link changes only the link)
    if let (Ok(real_root), Some(parent)) = (fs::canonicalize(root), abs.parent()) {
        let existing = parent.ancestors().find(|p| p.exists());
        if let Some(real) = existing.and_then(|p| fs::canonicalize(p).ok())
            && !real.starts_with(&real_root)
        {
            return Err(UserNotice::new(t(K::PathCantChange), t(K::PathThroughLink)));
        }
    }
    Ok(abs)
}

fn checked_name(rel: &Path) -> Result<(), UserNotice> {
    let name = rel
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    if unfit_name(&name) {
        return Err(UserNotice::new(
            named(K::CantUseName, &name),
            t(K::FileUnfit),
        ));
    }
    Ok(())
}

fn io_notice(title: String, err: &io::Error) -> UserNotice {
    UserNotice::new(title, err.to_string())
}

/// Makes an empty file, never replacing one (APFS and NTFS also match other letter cases).
pub fn create_file(root: &Path, rel: &Path) -> Result<PathBuf, UserNotice> {
    let abs = editable(root, rel)?;
    checked_name(rel)?;
    let title = || named(K::CouldntCreate, &shown(rel));
    if let Some(parent) = abs.parent() {
        fs::create_dir_all(parent).map_err(|e| io_notice(title(), &e))?;
    }
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&abs)
    {
        Ok(_) => Ok(abs),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            Err(UserNotice::new(title(), t(K::NameTaken)))
        }
        Err(e) => Err(io_notice(title(), &e)),
    }
}

/// Makes a folder (and any missing folders above it).
pub fn create_folder(root: &Path, rel: &Path) -> Result<PathBuf, UserNotice> {
    let abs = editable(root, rel)?;
    checked_name(rel)?;
    let title = || named(K::CouldntCreate, &shown(rel));
    if fs::symlink_metadata(&abs).is_ok() {
        return Err(UserNotice::new(title(), t(K::NameTaken)));
    }
    fs::create_dir_all(&abs).map_err(|e| io_notice(title(), &e))?;
    Ok(abs)
}

/// What a new bibliography starts with: a comment saying what it is, so it isn't a blank file.
const BIB_STARTER: &str = "% References for this project. Add BibTeX entries below, e.g.
% @article{key,
%   author = {Author, A.},
%   title  = {A title},
%   year   = {2025},
% }
";

/// A free name for a new bibliography in `folder`: `references.bib`, else `references-2.bib`,
/// `references-3.bib`… A folder of the name counts as taken, as the file couldn't be made there.
fn bib_name(folder: &Path) -> String {
    let taken = |name: &str| fs::symlink_metadata(folder.join(name)).is_ok();
    if !taken("references.bib") {
        return "references.bib".to_owned();
    }
    let mut n = 2u64;
    loop {
        let name = format!("references-{n}.bib");
        if !taken(&name) {
            return name;
        }
        n += 1;
    }
}

/// Makes a new bibliography in `folder` (project-relative; empty is the project's top) with a
/// starter comment, never replacing one already there. Blocking. Returns its project-relative path.
pub fn create_bib(root: &Path, folder: &Path) -> Result<PathBuf, UserNotice> {
    let rel = folder.join(bib_name(&root.join(folder)));
    let abs = create_file(root, &rel)?;
    let title = || named(K::CouldntWrite, &shown(&rel));
    fs::write(&abs, BIB_STARTER).map_err(|e| io_notice(title(), &e))?;
    Ok(rel)
}

/// Renames or moves `from` to `to`, never over another file. A change of letter case only is a
/// rename of the same file, which case-insensitive disks allow.
pub fn rename(root: &Path, from: &Path, to: &Path) -> Result<PathBuf, UserNotice> {
    let abs_from = editable(root, from)?;
    let abs_to = editable(root, to)?;
    // a name already there may still move into another folder
    if from.file_name() != to.file_name() {
        checked_name(to)?;
    }
    let title = || named(K::CouldntRename, &shown(from));
    let source = fs::symlink_metadata(&abs_from).map_err(|e| io_notice(title(), &e))?;
    if fs::symlink_metadata(&abs_to).is_ok() {
        // the same file under another letter case, which a disk that ignores case finds under both
        // names. A link and the file it points at also resolve to one file, but are two.
        // ponytail: a change of accent form only (é as one character or as two) counts as taken;
        // compare the names normalised if that is ever wanted
        let lower = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
        let same = abs_from.parent() == abs_to.parent()
            && lower(&abs_from) == lower(&abs_to)
            && matches!(
                (fs::canonicalize(&abs_from), fs::canonicalize(&abs_to)),
                (Ok(a), Ok(b)) if a == b
            );
        if !same {
            return Err(UserNotice::new(title(), t(K::NameTaken)));
        }
    }
    let updates = if source.is_symlink() || from == to {
        Vec::new()
    } else {
        refs::plan_rewrite(root, from, to).map_err(|err| err.notice())?
    };
    if !updates.is_empty() {
        checkpoint(root, "Before updating references").map_err(|err| err.notice())?;
    }
    if let Some(parent) = abs_to.parent() {
        fs::create_dir_all(parent).map_err(|e| io_notice(title(), &e))?;
    }
    fs::rename(&abs_from, &abs_to).map_err(|e| io_notice(title(), &e))?;
    if !updates.is_empty()
        && let Err(error) = refs::apply_rewrite(root, &updates)
    {
        let can_restore = matches!(
            fs::symlink_metadata(&abs_from),
            Err(err) if err.kind() == io::ErrorKind::NotFound
        ) || matches!(
            (fs::canonicalize(&abs_from), fs::canonicalize(&abs_to)),
            (Ok(a), Ok(b)) if a == b
        );
        if can_restore && fs::rename(&abs_to, &abs_from).is_ok() {
            return Err(error.notice());
        }
        return Err(UserNotice::new(
            t(K::RefsNotUpdated),
            K::RefsNotUpdatedDetail.fill(
                crate::locale::current(),
                &[("detail", &error.notice().detail)],
            ),
        ));
    }
    Ok(abs_to)
}

fn checkpoint(root: &Path, label: &str) -> Result<(), CoreError> {
    history::create(root, label, Reason::Manual)
        .map(|_| ())
        .map_err(|err| CoreError::Refused {
            title: K::CouldntSaveCheckpoint.fill(crate::locale::current(), &[("label", &label)]),
            detail: err.to_string(),
        })
}

/// The pre-2.1 layout move, after its checkpoint; how many files moved. Blocking.
pub(crate) fn migrate_project_layout(root: &Path) -> Result<usize, CoreError> {
    migrate_21::migrate(root, || checkpoint(root, migrate_21::CHECKPOINT))
}

static TEST_BIN: OnceLock<PathBuf> = OnceLock::new();

/// For tests: what this process bins goes to `folder` from now on, never to the user's own Bin.
#[doc(hidden)]
pub fn bin_into(folder: PathBuf) {
    let _ = TEST_BIN.set(folder);
}

/// Sends `path` to the system Bin, or to the tests' folder.
pub(crate) fn to_bin(path: &Path) -> Result<(), trash::Error> {
    let refused = |description: String| trash::Error::Unknown { description };
    match TEST_BIN.get() {
        Some(folder) => {
            let place = folder.join(NEXT_BACKUP.fetch_add(1, Ordering::Relaxed).to_string());
            fs::create_dir_all(&place)
                .and_then(|()| fs::rename(path, place.join(path.file_name().unwrap_or_default())))
                .map_err(|e| refused(e.to_string()))
        }
        None if cfg!(test) => Err(refused("a test must call bin_into first".into())),
        None => spectrum_diagram::to_system_bin(path),
    }
}

/// Moves a file or folder to the system Bin. A link goes for good (only the link is lost).
pub fn move_to_bin(root: &Path, rel: &Path) -> Result<(), UserNotice> {
    let abs = editable(root, rel)?;
    let title = || {
        named(
            per_os(K::CouldntMoveToBin, K::CouldntMoveToRecycleBin),
            &shown(rel),
        )
    };
    let meta = fs::symlink_metadata(&abs).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => UserNotice::new(title(), t(K::NoLongerThere)),
        _ => io_notice(title(), &e),
    })?;
    if meta.file_type().is_symlink() {
        return fs::remove_file(&abs).map_err(|e| io_notice(title(), &e));
    }
    to_bin(&abs).map_err(|e| UserNotice::new(title(), e.to_string()))?;
    // the Bin's tools can report success and leave it where it was
    if fs::symlink_metadata(&abs).is_ok() {
        return Err(UserNotice::new(title(), t(K::StillInProject)));
    }
    Ok(())
}

/// Why moving to the Bin failed. `no_bin` means the platform refused it (the volume has no Bin,
/// or the Trash tools are unavailable), so the user may delete the item permanently instead.
#[derive(Debug, Clone)]
pub struct BinFailure {
    pub notice: UserNotice,
    pub no_bin: bool,
}

impl BinFailure {
    fn failed(notice: UserNotice) -> Self {
        Self {
            notice,
            no_bin: false,
        }
    }

    fn no_bin(notice: UserNotice) -> Self {
        Self {
            notice,
            no_bin: true,
        }
    }
}

/// A copy of an item, in the temp folder, taken before it goes to the Bin so Undo can put it back.
#[derive(Debug)]
struct Backup {
    dir: PathBuf,
    path: PathBuf,
}

static NEXT_BACKUP: AtomicU64 = AtomicU64::new(0);

impl Backup {
    /// Copies `source` (a file, a folder or a link) into a fresh temp folder. Blocking.
    fn of(source: &Path) -> io::Result<Self> {
        let name = source.file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "The path has no file name.")
        })?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join("spectrum-undo").join(format!(
            "{}-{stamp}-{}",
            std::process::id(),
            NEXT_BACKUP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir)?;
        let path = dir.join(name);
        if let Err(err) = copy_entry(source, &path) {
            let _ = fs::remove_dir_all(&dir);
            return Err(err);
        }
        Ok(Self { dir, path })
    }

    /// Puts the copy at `to`, which must not exist. A rename keeps a link or a folder whole; across
    /// volumes (the temp folder may be elsewhere) the copy is made instead. Blocking.
    fn restore_to(&self, to: &Path) -> io::Result<()> {
        if fs::rename(&self.path, to).is_ok() {
            return Ok(());
        }
        copy_entry(&self.path, to)?;
        if fs::symlink_metadata(&self.path)?.is_dir() {
            fs::remove_dir_all(&self.path)
        } else {
            fs::remove_file(&self.path)
        }
    }
}

impl Drop for Backup {
    fn drop(&mut self) {
        // the toast hid itself, or Undo ran: the copy is no longer needed
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Copies `from` to `to` exactly: folders recursively, links as links. Blocking.
fn copy_entry(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        let target = fs::read_link(from)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, to)?;
        #[cfg(windows)]
        {
            let dir = fs::metadata(from).is_ok_and(|m| m.is_dir());
            if dir {
                std::os::windows::fs::symlink_dir(&target, to)?;
            } else {
                std::os::windows::fs::symlink_file(&target, to)?;
            }
        }
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_entry(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if meta.is_file() {
        fs::copy(from, to)?;
    }
    Ok(())
}

/// What a move to the Bin left behind for its toast. A link goes for good (only the link is lost),
/// so it has nothing to undo.
#[derive(Debug)]
pub struct Binned {
    root: PathBuf,
    rel: PathBuf,
    backup: Option<Backup>,
    in_bin: bool,
}

impl Binned {
    /// Whether the toast can offer Undo.
    pub fn can_undo(&self) -> bool {
        self.backup.is_some()
    }

    /// Whether the item went to the Bin (a link is only deleted, so it didn't).
    pub fn moved_to_bin(&self) -> bool {
        self.in_bin
    }

    /// Puts the item back from the copy taken before the Bin (blocking). The copy in the Bin stays:
    /// the platform's Bin doesn't say where it put the item on every system.
    pub fn restore(self) -> Result<PathBuf, UserNotice> {
        let Self {
            root, rel, backup, ..
        } = self;
        let title = || t(K::CouldntPutBack).to_owned();
        let Some(backup) = backup else {
            return Err(UserNotice::new(title(), t(K::NoCopyToPutBack)));
        };
        let abs = editable(&root, &rel)?;
        if fs::symlink_metadata(&abs).is_ok() {
            return Err(UserNotice::new(
                title(),
                named(K::SomethingThereNow, &shown(&rel)),
            ));
        }
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).map_err(|e| io_notice(title(), &e))?;
        }
        backup.restore_to(&abs).map_err(|e| {
            io_notice(title(), &e)
                .with_action(t(per_os(K::PutBackFromBin, K::PutBackFromRecycleBin)))
        })?;
        Ok(rel)
    }
}

/// Moves a file or folder to the system Bin for the tree, keeping a copy so its toast can offer
/// Undo. Blocking.
pub fn move_to_bin_with_undo(root: &Path, rel: &Path) -> Result<Binned, BinFailure> {
    let abs = editable(root, rel).map_err(BinFailure::failed)?;
    let title = || {
        named(
            per_os(K::CouldntMoveToBin, K::CouldntMoveToRecycleBin),
            &shown(rel),
        )
    };
    let meta = fs::symlink_metadata(&abs).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => {
            BinFailure::failed(UserNotice::new(title(), t(K::NoLongerThere)))
        }
        _ => BinFailure::failed(io_notice(title(), &e)),
    })?;
    if meta.file_type().is_symlink() {
        fs::remove_file(&abs).map_err(|e| BinFailure::failed(io_notice(title(), &e)))?;
        return Ok(Binned {
            root: root.to_path_buf(),
            rel: rel.to_path_buf(),
            backup: None,
            in_bin: false,
        });
    }
    // a copy is only for Undo: if the disk won't hold one, the move to the Bin still goes ahead
    let backup = match Backup::of(&abs) {
        Ok(backup) => Some(backup),
        Err(err) => {
            tracing::warn!(path = %abs.display(), error = %err, "couldn't keep a copy for Undo");
            None
        }
    };
    if let Err(err) = to_bin(&abs) {
        // the copy goes with the failure: the item is still in the project
        return Err(BinFailure::no_bin(UserNotice::new(
            title(),
            err.to_string(),
        )));
    }
    // the Bin's tools can report success and leave it where it was
    if fs::symlink_metadata(&abs).is_ok() {
        return Err(BinFailure::no_bin(UserNotice::new(
            title(),
            t(K::StillInProject),
        )));
    }
    Ok(Binned {
        root: root.to_path_buf(),
        rel: rel.to_path_buf(),
        backup,
        in_bin: true,
    })
}

/// Deletes a file or folder for good, the fallback where there is no Bin. Blocking.
pub fn delete_permanently(root: &Path, rel: &Path) -> Result<(), UserNotice> {
    let abs = editable(root, rel)?;
    let title = || named(K::CouldntDelete, &shown(rel));
    let meta = fs::symlink_metadata(&abs).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => UserNotice::new(title(), t(K::NoLongerThere)),
        _ => io_notice(title(), &e),
    })?;
    if meta.is_dir() {
        fs::remove_dir_all(&abs).map_err(|e| io_notice(title(), &e))
    } else {
        fs::remove_file(&abs).map_err(|e| io_notice(title(), &e))
    }
}

/// Folders that never go into a project: a repository's own data, the app's, and macOS's junk.
fn private_name(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    [".git", ".spectrum", ".DS_Store"]
        .iter()
        .any(|private| name.eq_ignore_ascii_case(private))
}

fn private_path(path: &Path) -> bool {
    path.components()
        .any(|part| matches!(part, Component::Normal(name) if private_name(name)))
}

/// A name no entry in `folder` holds: `foo.tex`, else `foo-2.tex`, `foo-3.tex`…
fn free_name(folder: &Path, name: &OsStr) -> OsString {
    if fs::symlink_metadata(folder.join(name)).is_err() {
        return name.to_os_string();
    }
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or(name);
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    let mut n = 2u64;
    loop {
        let candidate = match &ext {
            Some(ext) if !stem.is_empty() => format!("{}-{n}.{ext}", stem.to_string_lossy()),
            _ => format!("{}-{n}", name.to_string_lossy()),
        };
        if fs::symlink_metadata(folder.join(&candidate)).is_err() {
            return candidate.into();
        }
        n += 1;
    }
}

/// Copies a file without ever replacing one already at `to`. Blocking.
fn copy_file_new(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let mut target = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    io::copy(&mut source, &mut target)?;
    if let Ok(meta) = fs::metadata(from) {
        let _ = fs::set_permissions(to, meta.permissions());
    }
    Ok(())
}

/// Copies a folder recursively, leaving out `.git`, `.spectrum`, `.DS_Store` and links. Blocking.
// stops at a name Windows or a sync app can't hold
fn copy_dir_filtered(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if private_name(&name) {
            continue;
        }
        if unfit_name(&name.to_string_lossy()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                named(K::UnfitInside, &name.to_string_lossy()),
            ));
        }
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let from = entry.path();
        let to = to.join(&name);
        if file_type.is_dir() {
            copy_dir_filtered(&from, &to)?;
        } else if file_type.is_file() {
            copy_file_new(&from, &to)?;
        }
    }
    Ok(())
}

/// Copies uploaded files or folders into `folder` (project-relative; empty is the project's top).
/// Links and `.git`, `.spectrum` and `.DS_Store` are skipped at any depth, and a name already there
/// is never replaced: `foo.tex` becomes `foo-2.tex`. Blocking. Returns the new project-relative
/// paths.
pub fn copy_into(
    root: &Path,
    folder: &Path,
    sources: &[PathBuf],
) -> Result<Vec<PathBuf>, UserNotice> {
    let title = || t(K::CouldntUpload).to_owned();
    if private_path(folder) {
        return Err(UserNotice::new(title(), t(K::FolderReserved)));
    }
    let dest = if folder.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        editable(root, folder)?
    };
    let real_dest = fs::canonicalize(&dest).map_err(|e| io_notice(title(), &e))?;
    if !real_dest.is_dir() {
        return Err(UserNotice::new(title(), t(K::NotAFolder)));
    }
    let mut copied = Vec::new();
    for source in sources {
        if private_path(source) {
            continue;
        }
        let Some(name) = source.file_name() else {
            continue;
        };
        if unfit_name(&name.to_string_lossy()) {
            return Err(UserNotice::new(
                named(K::CantUpload, &name.to_string_lossy()),
                t(K::FileUnfit),
            ));
        }
        let meta = fs::symlink_metadata(source).map_err(|e| io_notice(title(), &e))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let real_source = fs::canonicalize(source).map_err(|e| io_notice(title(), &e))?;
            if real_dest.starts_with(&real_source) {
                return Err(UserNotice::new(
                    t(K::CantUploadIntoItself),
                    t(K::CantUploadIntoItselfDetail),
                ));
            }
        }
        let name = free_name(&dest, name);
        let to = dest.join(&name);
        if to.parent() != Some(dest.as_path()) {
            return Err(UserNotice::new(title(), t(K::OutsideProject)));
        }
        if meta.is_dir() {
            if let Err(err) = copy_dir_filtered(source, &to) {
                let _ = fs::remove_dir_all(&to);
                return Err(io_notice(
                    named(K::CouldntUploadName, &name.to_string_lossy()),
                    &err,
                ));
            }
        } else if meta.is_file() {
            if let Err(err) = copy_file_new(source, &to) {
                let _ = fs::remove_file(&to);
                return Err(io_notice(
                    named(K::CouldntUploadName, &name.to_string_lossy()),
                    &err,
                ));
            }
        } else {
            continue;
        }
        copied.push(folder.join(&name));
    }
    Ok(copied)
}

/// A new file's or folder's path: `name` in the folder of `near` (inside it when it is a folder).
pub fn sibling_path(near: Option<(&Path, bool)>, name: &str) -> PathBuf {
    let folder = match near {
        Some((path, true)) => path.to_path_buf(),
        Some((path, false)) => path.parent().map(Path::to_path_buf).unwrap_or_default(),
        None => PathBuf::new(),
    };
    folder.join(name.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("main.tex"), "x").unwrap();
        fs::create_dir(dir.path().join(".spectrum")).unwrap();
        dir
    }

    #[test]
    fn refuses_names_windows_or_sync_apps_cant_hold() {
        for bad in [
            "a:b",
            "CON",
            "con.tex",
            "com1",
            "trailing.",
            "space ",
            "a*b",
            "",
            "..",
        ] {
            assert!(unfit_name(bad), "{bad:?}");
        }
        for good in [
            "main.tex",
            "Chapter 1.tex",
            "console.tex",
            "com.tex",
            ".latexmkrc",
        ] {
            assert!(!unfit_name(good), "{good:?}");
        }
    }

    #[test]
    fn refuses_paths_outside_or_into_app_data() {
        let dir = project();
        let root = dir.path();
        for bad in [
            "",
            "../x",
            "/etc/passwd",
            ".spectrum/project.json",
            ".SPECTRUM/x",
            "a/../../b",
        ] {
            assert!(editable(root, Path::new(bad)).is_err(), "{bad:?}");
        }
        assert!(editable(root, Path::new("figures/plot.pdf")).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_folder_link_leading_outside() {
        let dir = project();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("out")).unwrap();
        assert!(create_file(dir.path(), Path::new("out/x.tex")).is_err());
        assert!(!outside.path().join("x.tex").exists());
        // the link itself may go
        assert!(move_to_bin(dir.path(), Path::new("out")).is_ok());
        assert!(outside.path().exists());
    }

    #[test]
    fn creates_files_and_folders_without_replacing() {
        let dir = project();
        let root = dir.path();
        create_file(root, Path::new("chapters/intro.tex")).unwrap();
        assert!(root.join("chapters/intro.tex").is_file());
        let again = create_file(root, Path::new("main.tex")).unwrap_err();
        assert!(again.detail.contains("already exists"));
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), "x");
        create_folder(root, Path::new("figures")).unwrap();
        assert!(create_folder(root, Path::new("figures")).is_err());
        assert!(create_file(root, Path::new("bad:name.tex")).is_err());
    }

    #[test]
    fn a_new_bibliography_never_replaces_one_already_there() {
        let dir = project();
        let root = dir.path();
        fs::write(root.join("references.bib"), "mine").unwrap();

        let second = create_bib(root, Path::new("")).unwrap();
        assert_eq!(second, PathBuf::from("references-2.bib"));
        assert_eq!(
            fs::read_to_string(root.join("references.bib")).unwrap(),
            "mine",
            "the bibliography already there is untouched"
        );
        let body = fs::read_to_string(root.join("references-2.bib")).unwrap();
        assert!(body.starts_with("% References"), "{body}");

        assert_eq!(
            create_bib(root, Path::new("")).unwrap(),
            PathBuf::from("references-3.bib")
        );

        // in a folder of its own it starts at references.bib again
        create_folder(root, Path::new("bib")).unwrap();
        let nested = create_bib(root, Path::new("bib")).unwrap();
        assert_eq!(nested, PathBuf::from("bib/references.bib"));
        assert!(root.join("bib/references.bib").is_file());
        assert_eq!(
            create_bib(root, Path::new("bib")).unwrap(),
            PathBuf::from("bib/references-2.bib")
        );
    }

    #[test]
    fn renames_never_over_another_file_but_allows_a_case_change() {
        let dir = project();
        let root = dir.path();
        fs::write(root.join("refs.bib"), "y").unwrap();
        assert!(rename(root, Path::new("refs.bib"), Path::new("main.tex")).is_err());
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), "x");

        rename(root, Path::new("refs.bib"), Path::new("bib/refs.bib")).unwrap();
        assert!(root.join("bib/refs.bib").is_file());

        rename(root, Path::new("main.tex"), Path::new("Main.tex")).unwrap();
        let names: Vec<_> = fs::read_dir(root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"Main.tex".to_owned()), "{names:?}");
        assert!(rename(root, Path::new("gone.tex"), Path::new("x.tex")).is_err());
    }

    #[test]
    fn a_reference_checkpoint_keeps_the_original_files_and_text() {
        let dir = project();
        let root = dir.path();
        let before = r"\input{intro}";
        fs::write(root.join("main.tex"), before).unwrap();
        fs::write(root.join("intro.tex"), "introduction").unwrap();
        rename(root, Path::new("intro.tex"), Path::new("chapter.tex")).unwrap();
        let versions = history::list(root).unwrap();
        let checkpoint = versions
            .iter()
            .find(|v| v.label == "Before updating references")
            .unwrap();
        assert_eq!(
            history::read_file(root, checkpoint.id, "intro.tex").unwrap(),
            b"introduction"
        );
        assert_eq!(
            history::read_file(root, checkpoint.id, "main.tex").unwrap(),
            before.as_bytes()
        );
        assert_eq!(
            fs::read_to_string(root.join("main.tex")).unwrap(),
            r"\input{chapter}"
        );
    }

    #[test]
    fn migration_creates_the_diagram_checkpoint_before_moving() {
        let dir = project();
        let root = dir.path();
        spectrum_core::project::write_meta(
            root,
            &spectrum_core::project::ProjectMeta {
                id: "legacy".into(),
                ..spectrum_core::project::ProjectMeta::default()
            },
        )
        .unwrap();
        fs::create_dir(root.join("figures")).unwrap();
        fs::write(root.join("figures/old.mmd"), "graph TD").unwrap();
        migrate_project_layout(root).unwrap();
        let versions = history::list(root).unwrap();
        let checkpoint = versions
            .iter()
            .find(|v| v.label == migrate_21::CHECKPOINT)
            .unwrap();
        assert_eq!(
            history::read_file(root, checkpoint.id, "figures/old.mmd").unwrap(),
            b"graph TD"
        );
        assert!(root.join("diagrams/old.mmd").is_file());
    }

    #[test]
    fn binning_a_missing_file_says_so() {
        let dir = project();
        let err = move_to_bin(dir.path(), Path::new("gone.tex")).unwrap_err();
        assert_eq!(err.detail, "It's no longer there.");
    }

    #[test]
    fn binning_a_missing_file_does_not_offer_permanent_delete() {
        let dir = project();
        let err = move_to_bin_with_undo(dir.path(), Path::new("gone.tex")).unwrap_err();
        assert!(!err.no_bin);
        assert_eq!(err.notice.detail, "It's no longer there.");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_moved_to_the_bin_goes_for_good_and_has_no_undo() {
        let dir = project();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("out")).unwrap();
        let binned = move_to_bin_with_undo(dir.path(), Path::new("out")).unwrap();
        assert!(!binned.can_undo());
        assert!(!binned.moved_to_bin());
        assert!(!dir.path().join("out").exists());
        assert!(outside.path().exists());
    }

    #[test]
    fn a_backup_restores_a_folder_whole() {
        let dir = project();
        let root = dir.path();
        fs::create_dir_all(root.join("figures/sub")).unwrap();
        fs::write(root.join("figures/plot.png"), "png").unwrap();
        fs::write(root.join("figures/sub/data.txt"), "data").unwrap();
        let backup = Backup::of(&root.join("figures")).unwrap();
        fs::remove_dir_all(root.join("figures")).unwrap();
        backup.restore_to(&root.join("figures")).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("figures/plot.png")).unwrap(),
            "png"
        );
        assert_eq!(
            fs::read_to_string(root.join("figures/sub/data.txt")).unwrap(),
            "data"
        );
    }

    #[test]
    fn undo_restores_a_file_and_refuses_to_replace_one_that_took_its_name() {
        let dir = project();
        let root = dir.path();
        let source = root.join("notes.tex");
        fs::write(&source, "notes").unwrap();
        let backup = Backup::of(&source).unwrap();
        fs::remove_file(&source).unwrap();
        let rel = PathBuf::from("notes.tex");
        let binned = Binned {
            root: root.to_path_buf(),
            rel: rel.clone(),
            backup: Some(backup),
            in_bin: true,
        };
        assert!(binned.can_undo());
        assert!(binned.moved_to_bin());
        assert_eq!(binned.restore().unwrap(), rel);
        assert_eq!(fs::read_to_string(&source).unwrap(), "notes");

        // something new now holds the old name: the copy is not allowed to replace it
        let backup = Backup::of(&source).unwrap();
        fs::remove_file(&source).unwrap();
        fs::write(&source, "other").unwrap();
        let binned = Binned {
            root: root.to_path_buf(),
            rel,
            backup: Some(backup),
            in_bin: true,
        };
        let err = binned.restore().unwrap_err();
        assert!(err.detail.contains("is there now"), "{err:?}");
        assert_eq!(fs::read_to_string(&source).unwrap(), "other");
    }

    #[test]
    fn deleting_permanently_removes_files_and_folders() {
        let dir = project();
        let root = dir.path();
        fs::create_dir(root.join("figures")).unwrap();
        fs::write(root.join("figures/plot.png"), "png").unwrap();
        delete_permanently(root, Path::new("figures")).unwrap();
        assert!(!root.join("figures").exists());
        delete_permanently(root, Path::new("main.tex")).unwrap();
        assert!(!root.join("main.tex").exists());
        let err = delete_permanently(root, Path::new("main.tex")).unwrap_err();
        assert_eq!(err.detail, "It's no longer there.");
    }

    #[test]
    fn uploads_copy_files_and_never_replace_a_name() {
        let dir = project();
        let root = dir.path();
        let from = tempfile::tempdir().unwrap();
        fs::write(from.path().join("main.tex"), "new").unwrap();
        let copied = copy_into(root, Path::new(""), &[from.path().join("main.tex")]).unwrap();
        assert_eq!(copied, vec![PathBuf::from("main-2.tex")]);
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), "x");
        assert_eq!(fs::read_to_string(root.join("main-2.tex")).unwrap(), "new");

        let copied = copy_into(root, Path::new(""), &[from.path().join("main.tex")]).unwrap();
        assert_eq!(copied, vec![PathBuf::from("main-3.tex")]);
        assert_eq!(fs::read_to_string(root.join("main-3.tex")).unwrap(), "new");

        // into a folder of the project, as the tree's Upload here does
        create_folder(root, Path::new("chapters")).unwrap();
        let copied =
            copy_into(root, Path::new("chapters"), &[from.path().join("main.tex")]).unwrap();
        assert_eq!(copied, vec![PathBuf::from("chapters/main.tex")]);
        assert_eq!(
            fs::read_to_string(root.join("chapters/main.tex")).unwrap(),
            "new"
        );
    }

    #[test]
    fn uploads_folders_recursively_and_rename_a_folder_on_collision() {
        let dir = project();
        let root = dir.path();
        let from = tempfile::tempdir().unwrap();
        let source = from.path().join("figures");
        fs::create_dir_all(source.join("sub")).unwrap();
        fs::write(source.join("plot.png"), "png").unwrap();
        fs::write(source.join("sub/deep.tex"), "deep").unwrap();
        fs::create_dir(root.join("figures")).unwrap();
        fs::write(root.join("figures/keep.txt"), "keep").unwrap();

        let copied = copy_into(root, Path::new(""), &[source]).unwrap();
        assert_eq!(copied, vec![PathBuf::from("figures-2")]);
        assert_eq!(
            fs::read_to_string(root.join("figures-2/plot.png")).unwrap(),
            "png"
        );
        assert_eq!(
            fs::read_to_string(root.join("figures-2/sub/deep.tex")).unwrap(),
            "deep"
        );
        assert_eq!(
            fs::read_to_string(root.join("figures/keep.txt")).unwrap(),
            "keep"
        );
    }

    #[test]
    fn a_folder_holding_a_name_windows_cant_hold_is_not_uploaded() {
        let dir = project();
        let root = dir.path();
        let from = tempfile::tempdir().unwrap();
        let source = from.path().join("figures");
        fs::create_dir_all(source.join("sub")).unwrap();
        fs::write(source.join("plot.png"), "png").unwrap();
        // Windows can't create `aux.` itself (it trims the dot and `aux` is a device), so there the
        // folder holds a name only sync apps refuse
        let bad = if cfg!(windows) { "desktop.ini" } else { "aux." };
        fs::write(source.join("sub").join(bad), "x").unwrap();
        let err = copy_into(root, Path::new(""), &[source]).unwrap_err();
        assert!(
            err.detail.contains(&format!("“{bad}” inside it")),
            "{}",
            err.detail
        );
        assert!(!root.join("figures").exists());
    }

    #[test]
    fn uploads_skip_git_and_spectrum_folders_at_any_depth() {
        let dir = project();
        let root = dir.path();
        let from = tempfile::tempdir().unwrap();
        let source = from.path().join("paper");
        fs::create_dir_all(source.join(".git/objects")).unwrap();
        fs::create_dir_all(source.join(".spectrum")).unwrap();
        fs::create_dir_all(source.join("chapters/.git")).unwrap();
        fs::create_dir_all(source.join("chapters/.spectrum")).unwrap();
        fs::write(source.join(".git/config"), "git").unwrap();
        fs::write(source.join(".spectrum/state"), "app").unwrap();
        fs::write(source.join("chapters/.git/head"), "git").unwrap();
        fs::write(source.join("chapters/.spectrum/data"), "app").unwrap();
        fs::write(source.join("chapters/intro.tex"), "intro").unwrap();
        fs::write(source.join(".DS_Store"), "junk").unwrap();

        let copied = copy_into(root, Path::new(""), &[source]).unwrap();
        assert_eq!(copied, vec![PathBuf::from("paper")]);
        assert_eq!(
            fs::read_to_string(root.join("paper/chapters/intro.tex")).unwrap(),
            "intro"
        );
        assert!(!root.join("paper/.git").exists());
        assert!(!root.join("paper/.spectrum").exists());
        assert!(!root.join("paper/chapters/.git").exists());
        assert!(!root.join("paper/chapters/.spectrum").exists());
        assert!(!root.join("paper/.DS_Store").exists());
    }

    #[test]
    fn uploads_stay_inside_the_project() {
        let dir = project();
        let root = dir.path();
        let from = tempfile::tempdir().unwrap();
        fs::write(from.path().join("a.tex"), "a").unwrap();
        assert!(copy_into(root, Path::new("../out"), &[from.path().join("a.tex")]).is_err());
        assert!(copy_into(root, Path::new(".spectrum"), &[from.path().join("a.tex")]).is_err());
        assert!(copy_into(root, Path::new("missing"), &[from.path().join("a.tex")]).is_err());

        // a folder can't be uploaded into itself, or it would copy its own copy for ever
        fs::create_dir(root.join("figs")).unwrap();
        fs::write(root.join("figs/a.tex"), "a").unwrap();
        let err = copy_into(root, Path::new("figs"), &[root.join("figs")]).unwrap_err();
        assert_eq!(err.title, "Can't upload a folder into itself");
    }

    #[cfg(unix)]
    #[test]
    fn uploads_do_not_follow_links() {
        let dir = project();
        let root = dir.path();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret"), "secret").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret"), root.join("link.tex")).unwrap();
        let copied = copy_into(root, Path::new(""), &[root.join("link.tex")]).unwrap();
        assert_eq!(copied, Vec::<PathBuf>::new());
        assert!(!root.join("link-2.tex").exists());
        assert_eq!(
            fs::read_to_string(outside.path().join("secret")).unwrap(),
            "secret"
        );
    }

    #[test]
    fn new_paths_go_beside_or_inside_the_selection() {
        assert_eq!(sibling_path(None, " a.tex "), PathBuf::from("a.tex"));
        assert_eq!(
            sibling_path(Some((Path::new("figs"), true)), "a.tex"),
            PathBuf::from("figs/a.tex")
        );
        assert_eq!(
            sibling_path(Some((Path::new("figs/b.png"), false)), "a.tex"),
            PathBuf::from("figs/a.tex")
        );
    }

    /// patterns-01
    #[cfg(unix)]
    #[test]
    fn a_link_renamed_to_its_files_name_leaves_the_file() {
        let dir = project();
        let root = dir.path();
        fs::write(root.join("real.tex"), "the text").unwrap();
        std::os::unix::fs::symlink(root.join("real.tex"), root.join("link.tex")).unwrap();
        let done = rename(root, Path::new("link.tex"), Path::new("real.tex"));
        assert_eq!(
            fs::read_to_string(root.join("real.tex")).ok().as_deref(),
            Some("the text"),
            "the file was replaced by a link to itself"
        );
        assert!(done.is_err(), "the name is taken");
        // and the other way round: the link stays a link
        assert!(rename(root, Path::new("real.tex"), Path::new("link.tex")).is_err());
        assert!(
            fs::symlink_metadata(root.join("link.tex"))
                .unwrap()
                .is_symlink()
        );
        assert!(root.join("real.tex").is_file());
    }
}
