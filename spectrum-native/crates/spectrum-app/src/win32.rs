//! The Win32 calls the shell makes: the single-instance pipe, letting the running copy take the
//! foreground, and the per-user registry (`HKEY_CURRENT_USER`) for "Open with". Safe wrappers only.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{FromRawHandle as _, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_NONE, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A new instance of the inbound pipe `name`; `first` fails (access denied) when the pipe exists.
pub fn create_pipe(name: &str, first: bool) -> io::Result<OwnedHandle> {
    let name = wide(name);
    let mode = PIPE_ACCESS_INBOUND
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    // SAFETY: a NUL-terminated name, plain flags and no security attributes (the default: the
    // creator and administrators may write)
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            0,
            64 * 1024,
            0,
            ptr::null(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a fresh handle this function alone owns
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Waits for a client to open the pipe instance.
pub fn wait_for_client(pipe: &OwnedHandle) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle as _;
    // SAFETY: a live pipe handle, no overlapped IO
    let ok = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), ptr::null_mut()) };
    if ok != 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    // the client came between CreateNamedPipe and here
    if err.raw_os_error() == i32::try_from(ERROR_PIPE_CONNECTED).ok() {
        Ok(())
    } else {
        Err(err)
    }
}

/// Lets whichever process gets our message bring its window to the front (we're the foreground
/// process, launched by the user).
pub fn allow_foreground() {
    // SAFETY: no pointers
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// `HKEY_CURRENT_USER\<key>`'s string `value` (`None`: the key's default value).
pub fn reg_get(key: &str, value: Option<&str>) -> Option<String> {
    let key = wide(key);
    let value = value.map(wide);
    let value_ptr = value.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    let mut buffer = vec![0u16; 1024];
    let mut size = u32::try_from(buffer.len() * 2).unwrap_or(u32::MAX);
    // SAFETY: NUL-terminated names, a buffer of `size` bytes
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value_ptr,
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast::<c_void>(),
            &raw mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let len = usize::try_from(size).unwrap_or(0) / 2;
    let text = String::from_utf16_lossy(&buffer[..len.min(buffer.len())]);
    Some(text.trim_end_matches('\0').to_owned())
}

/// Sets `HKEY_CURRENT_USER\<key>`'s `value` (`None`: the default) to `data`, a string, or an empty
/// `REG_NONE` value with `data: None` (as `OpenWithProgids` lists ProgIDs). Creates the key.
pub fn reg_set(key: &str, value: Option<&str>, data: Option<&str>) -> io::Result<()> {
    let key = wide(key);
    let value = value.map(wide);
    let value_ptr = value.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    let data = data.map(wide);
    let (kind, bytes, len) = match &data {
        Some(d) => (REG_SZ, d.as_ptr().cast::<c_void>(), d.len() * 2),
        None => (REG_NONE, ptr::null(), 0),
    };
    // SAFETY: NUL-terminated names; `len` bytes at `bytes`
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value_ptr,
            kind,
            bytes,
            u32::try_from(len).unwrap_or(0),
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(
            i32::try_from(status).unwrap_or(-1),
        ))
    }
}

/// Tells Explorer the file associations changed.
pub fn associations_changed() {
    // SAFETY: no items for SHCNE_ASSOCCHANGED
    unsafe {
        SHChangeNotify(
            i32::try_from(SHCNE_ASSOCCHANGED).unwrap_or(0),
            SHCNF_IDLIST,
            ptr::null(),
            ptr::null(),
        );
    }
}
