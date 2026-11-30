//! The operating system's Reduce Transparency preference.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
pub(super) fn reduce_transparency() -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};

    // SAFETY: AppKit is loaded by GPUI. These are NSWorkspace's shared instance and BOOL getter.
    unsafe {
        let workspace: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        msg_send![&workspace, accessibilityDisplayShouldReduceTransparency]
    }
}

#[cfg(windows)]
pub(super) fn reduce_transparency() -> bool {
    use std::ptr;
    use windows_sys::{
        Win32::{
            Foundation::ERROR_SUCCESS,
            System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        w,
    };

    let mut value = 1_u32;
    let mut size = 4;
    // SAFETY: Both names are static NUL-terminated UTF-16 strings. The data buffer is a DWORD
    // and size describes its capacity. The predefined HKCU handle does not need closing.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            ptr::from_mut(&mut value).cast(),
            &raw mut size,
        )
    };
    status == ERROR_SUCCESS && value == 0
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(super) fn reduce_transparency() -> bool {
    false
}
