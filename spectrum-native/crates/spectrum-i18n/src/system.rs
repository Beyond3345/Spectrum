//! The system's preferred languages, most preferred first, for Auto: macOS's `AppleLanguages`
//! (`NSLocale.preferredLanguages`), Windows' display languages (`GetUserPreferredUILanguages`).

/// The system's languages as BCP 47 tags (`zh-Hant-TW`, `en-AU`), most preferred first. Empty
/// where the system says nothing.
pub fn system_languages() -> Vec<String> {
    platform::languages()
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_foundation::NSLocale;

    pub(super) fn languages() -> Vec<String> {
        NSLocale::preferredLanguages()
            .to_vec()
            .iter()
            .map(ToString::to_string)
            .collect()
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod platform {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    pub(super) fn languages() -> Vec<String> {
        let (mut count, mut len) = (0u32, 0u32);
        // SAFETY: a null buffer asks for the length (in UTF-16 units) the list needs
        let sized = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &raw mut count,
                std::ptr::null_mut(),
                &raw mut len,
            )
        };
        if sized == 0 || len == 0 {
            return Vec::new();
        }
        let mut buffer = vec![0u16; len as usize];
        // SAFETY: the buffer holds `len` units, as the first call asked for
        let filled = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &raw mut count,
                buffer.as_mut_ptr(),
                &raw mut len,
            )
        };
        if filled == 0 {
            return Vec::new();
        }
        // a list of NUL-terminated names ending in an empty one
        buffer
            .split(|&unit| unit == 0)
            .filter(|name| !name.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod platform {
    // not a target (aarch64 macOS and x64 Windows only); Auto shows en-AU
    pub(super) fn languages() -> Vec<String> {
        Vec::new()
    }
}
