//! Win32: what an open file is, which `std` does not say yet (its hard-link count and its identity on the
//! volume). The only `unsafe` of the workspace.

use std::fs::File;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
};

pub(crate) struct Identity {
    /// The names the file has: more than one is a hard link.
    pub(crate) links: u32,
    pub(crate) volume: u32,
    pub(crate) index: u64,
}

pub(crate) fn identity(file: &File) -> std::io::Result<Identity> {
    // SAFETY: a plain struct of integers, for which all zeroes is a value
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle is open for as long as `file` is borrowed, and `info` is a valid place to write
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle().cast(), &raw mut info) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(Identity {
        links: info.nNumberOfLinks,
        volume: info.dwVolumeSerialNumber,
        index: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
    })
}
