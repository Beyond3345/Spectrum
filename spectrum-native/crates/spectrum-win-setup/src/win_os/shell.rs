use super::{Integration, PROGRAM, wide};
use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, HWND, LPARAM, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, DETACHED_PROCESS, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_LocalAppData, FOLDERID_Programs,
    FOLDERID_RoamingAppData, IShellLinkW, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};
use windows::core::{BOOL, GUID, Interface as _, PCWSTR};

pub(super) struct Folders {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub programs: PathBuf,
    pub desktop: PathBuf,
    pub documents: PathBuf,
}

impl Folders {
    pub fn current() -> io::Result<Self> {
        Ok(Self {
            local: known_folder(&FOLDERID_LocalAppData)?,
            roaming: known_folder(&FOLDERID_RoamingAppData)?,
            programs: known_folder(&FOLDERID_Programs)?,
            desktop: known_folder(&FOLDERID_Desktop)?,
            documents: known_folder(&FOLDERID_Documents)?,
        })
    }
}

pub(super) fn known_local_data() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

fn known_folder(id: &GUID) -> io::Result<PathBuf> {
    // SAFETY: the API supplies an owned null-terminated name allocated by COM.
    unsafe {
        let value = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None)?;
        let path = OsString::from_wide(value.as_wide());
        CoTaskMemFree(Some(value.as_ptr().cast()));
        Ok(path.into())
    }
}

struct Com;

impl Com {
    fn enter() -> io::Result<Self> {
        // SAFETY: this thread owns the apartment and balances successful initialisation in Drop.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: the guard exists only on the initialising thread.
        unsafe { CoUninitialize() };
    }
}

/// The shortcut's name, and the one it has where another vendor's Spectrum has the first.
const SHORTCUTS: [&str; 2] = ["Spectrum.lnk", "Spectrum (Beyond3345).lnk"];

/// Whether a shortcut called Spectrum is ours to write again: it starts this installation, or a `spectrum.exe`
/// that is gone. One that can't be read, or starts anything else, is someone else's.
fn may_replace(shortcut: &Path, dir: &Path) -> bool {
    target(shortcut).is_ok_and(|to| {
        super::same_path(&to, &dir.join(PROGRAM))
            || (to
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(PROGRAM))
                && !to.exists())
    })
}

pub(super) fn set_shortcuts(folders: &Folders, dir: &Path, options: Integration) -> io::Result<()> {
    let _com = Com::enter()?;
    for (folder, enabled) in [
        (&folders.programs, options.start_menu),
        (&folders.desktop, options.desktop),
    ] {
        let paths = SHORTCUTS.map(|name| folder.join(name));
        if enabled {
            std::fs::create_dir_all(folder)?;
            // another vendor's Spectrum keeps its own
            let path = &paths[usize::from(paths[0].is_file() && !may_replace(&paths[0], dir))];
            shortcut(path, dir)?;
            super::registry::notify_shell_path(path);
            continue;
        }
        for path in &paths {
            if path.is_file() && points_to(path, &dir.join(PROGRAM))? {
                super::registry::gone(std::fs::remove_file(path))?;
                super::registry::notify_shell_path(path);
            }
        }
    }
    Ok(())
}

fn shortcut(shortcut: &Path, dir: &Path) -> io::Result<()> {
    let link = wide(shortcut.as_os_str());
    let dir_wide = wide(dir.as_os_str());
    let executable = wide(dir.join(PROGRAM).as_os_str());
    // SAFETY: COM is initialised and each string is UTF-16 and NUL-terminated.
    unsafe {
        let object: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        object.SetPath(PCWSTR(executable.as_ptr()))?;
        object.SetWorkingDirectory(PCWSTR(dir_wide.as_ptr()))?;
        object.SetIconLocation(PCWSTR(executable.as_ptr()), 0)?;
        let persist: IPersistFile = object.cast()?;
        persist.Save(PCWSTR(link.as_ptr()), true)?;
    }
    Ok(())
}

fn points_to(shortcut: &Path, program: &Path) -> io::Result<bool> {
    Ok(super::same_path(&target(shortcut)?, program))
}

/// What a shortcut starts; empty for one an MSI package installed.
fn target(shortcut: &Path) -> io::Result<PathBuf> {
    let path = wide(shortcut.as_os_str());
    let mut executable = vec![0; 32_768];
    // SAFETY: COM is initialised and the output buffer is writable for the reported length.
    unsafe {
        let object: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let persist: IPersistFile = object.cast()?;
        persist.Load(
            PCWSTR(path.as_ptr()),
            windows::Win32::System::Com::STGM_READ,
        )?;
        object.GetPath(&mut executable, std::ptr::null_mut(), 0)?;
    }
    let end = executable
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(executable.len());
    Ok(OsString::from_wide(&executable[..end]).into())
}

pub(super) fn wait_for_exit(pid: u32) -> io::Result<()> {
    // SAFETY: OpenProcess is passed just a process ID and a restricted access mask.
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(handle) => handle,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let result = wait(process, pid);
    // SAFETY: this handle was acquired above and has no other owners.
    let closed = unsafe { CloseHandle(process) };
    result.and_then(|()| Ok(closed?))
}

fn wait(process: windows::Win32::Foundation::HANDLE, pid: u32) -> io::Result<()> {
    // SAFETY: the handle is live and the callback context is a stack local used synchronously.
    unsafe {
        match WaitForSingleObject(process, 5_000) {
            WAIT_OBJECT_0 => return Ok(()),
            WAIT_TIMEOUT => {}
            _ => return Err(io::Error::last_os_error()),
        }
        let mut target = CloseWindow { pid, sent: false };
        let enumerated = EnumWindows(Some(close_window), LPARAM((&raw mut target) as isize));
        if !target.sent {
            enumerated?;
        }
        match WaitForSingleObject(process, 25_000) {
            WAIT_OBJECT_0 => Ok(()),
            WAIT_TIMEOUT => Err(still_open()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// The setup card shows its words in the installer's language, by its kind.
pub(super) fn still_open() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "Spectrum is still open. Close it before running Setup again.",
    )
}

struct CloseWindow {
    pid: u32,
    sent: bool,
}

unsafe extern "system" fn close_window(window: HWND, context: LPARAM) -> BOOL {
    // SAFETY: EnumWindows supplies a live HWND and the context passed to it by wait.
    unsafe {
        let target = &mut *(context.0 as *mut CloseWindow);
        let mut owner = 0;
        GetWindowThreadProcessId(window, Some(&raw mut owner));
        if owner == target.pid && IsWindowVisible(window).as_bool() {
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            target.sent = true;
            return false.into();
        }
    }
    true.into()
}

pub(super) fn relaunch(dir: &Path) -> io::Result<()> {
    Command::new(dir.join(PROGRAM))
        .current_dir(dir)
        .creation_flags(DETACHED_PROCESS.0)
        .spawn()?;
    Ok(())
}

pub(super) fn schedule_self_delete(executable: &Path, dir: &Path) -> io::Result<()> {
    let system = std::env::var_os("SystemRoot")
        .ok_or_else(|| io::Error::other("Windows system folder is unavailable"))?;
    // Expand each path once inside quotes with delayed expansion disabled.
    Command::new(Path::new(&system).join("System32/cmd.exe"))
        .args(["/D", "/V:OFF", "/S", "/C"])
        .raw_arg(r#"""%SystemRoot%\System32\ping.exe" 127.0.0.1 -n 3 >nul & del /F /Q "%SPECTRUM_SETUP_SELF%" & rmdir "%SPECTRUM_SETUP_DIR%""#)
        .env("SPECTRUM_SETUP_SELF", executable)
        .env("SPECTRUM_SETUP_DIR", dir)
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    Ok(())
}

pub(crate) fn browse_folder(default: &Path, owner: HWND) -> io::Result<Option<PathBuf>> {
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    let _com = Com::enter()?;
    let initial = wide(default.as_os_str());
    // SAFETY: the owning window is live for the modal call. Returned task memory is freed once.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS | FOS_NOCHANGEDIR,
        )?;
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, windows::Win32::UI::Shell::IShellItem>(
            PCWSTR(initial.as_ptr()),
            None,
        ) {
            dialog.SetFolder(&folder)?;
        }
        match dialog.Show(Some(owner)) {
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            result => result?,
        }
        let result = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(OsString::from_wide(result.as_wide()));
        CoTaskMemFree(Some(result.as_ptr().cast()));
        Ok(Some(path))
    }
}
