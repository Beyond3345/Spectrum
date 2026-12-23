//! The system's store for the keys' text: the login keychain on a Mac, a DPAPI-sealed file on Windows.

use super::SecretStore;
use crate::{AppPaths, CoreError};
use std::sync::atomic::{AtomicBool, Ordering};

static OPEN: AtomicBool = AtomicBool::new(false);

/// Spectrum's own `main` opens the store. Until then this process finds no saved keys and saves none, as in
/// every test program: a Mac has one login keychain whatever the data folder, so a test would read the person's
/// own keys, and macOS would stop to ask about it.
pub fn open_system_store() {
    OPEN.store(true, Ordering::Relaxed);
}

fn closed() -> bool {
    !OPEN.load(Ordering::Relaxed)
}

/// The keys' store on this system. Not exercised by tests, which must never touch the real keychain.
pub struct SystemSecretStore {
    #[cfg(windows)]
    file: std::path::PathBuf,
}

impl SystemSecretStore {
    #[cfg_attr(not(windows), allow(unused_variables))]
    pub fn new(paths: &AppPaths) -> Self {
        Self {
            #[cfg(windows)]
            file: paths.keys_file(),
        }
    }
}

#[cfg(target_os = "macos")]
impl SecretStore for SystemSecretStore {
    fn read(&self) -> Result<Option<String>, CoreError> {
        use security_framework::passwords::get_generic_password;
        // errSecItemNotFound
        const NOT_FOUND: i32 = -25_300;
        if closed() {
            return Ok(None);
        }
        match get_generic_password(super::KEYCHAIN_SERVICE, super::KEYCHAIN_ACCOUNT) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).trim().to_owned())),
            Err(err) if err.code() == NOT_FOUND => Ok(None),
            Err(err) => Err(CoreError::Keystore(crate::notice_fill(
                crate::notices::Key::KeychainReadFailed,
                &[("error", &err)],
            ))),
        }
    }

    fn write(&self, text: &str) -> Result<(), CoreError> {
        if closed() {
            return Ok(());
        }
        security_framework::passwords::set_generic_password(
            super::KEYCHAIN_SERVICE,
            super::KEYCHAIN_ACCOUNT,
            text.as_bytes(),
        )
        .map_err(|err| {
            CoreError::Keystore(crate::notice_fill(
                crate::notices::Key::KeychainSaveFailed,
                &[("error", &err)],
            ))
        })
    }
}

/// `keys.dpapi` holds base64 of the DPAPI blob of the text, as 2.8's PowerShell wrote it.
#[cfg(windows)]
impl SecretStore for SystemSecretStore {
    fn read(&self) -> Result<Option<String>, CoreError> {
        use base64::Engine;
        if closed() {
            return Ok(None);
        }
        let sealed = match std::fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(CoreError::io("couldn't read", &self.file, err)),
        };
        let unreadable = |detail: String| {
            CoreError::Keystore(crate::notice_fill(
                crate::notices::Key::KeysReadFailed,
                &[("error", &detail)],
            ))
        };
        let blob = super::BASE64
            .decode(sealed.trim())
            .map_err(|e| unreadable(e.to_string()))?;
        let plain = crate::win32::unprotect(&blob).map_err(|e| unreadable(e.to_string()))?;
        Ok(Some(String::from_utf8_lossy(&plain).trim().to_owned()))
    }

    fn write(&self, text: &str) -> Result<(), CoreError> {
        use base64::Engine;
        if closed() {
            return Ok(());
        }
        let sealed = crate::win32::protect(text.as_bytes()).map_err(|e| {
            CoreError::Keystore(crate::notice_fill(
                crate::notices::Key::KeysSaveFailed,
                &[("error", &e)],
            ))
        })?;
        crate::json::write_atomic(&self.file, super::BASE64.encode(sealed).as_bytes())
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
impl SecretStore for SystemSecretStore {
    fn read(&self) -> Result<Option<String>, CoreError> {
        if closed() { Ok(None) } else { Err(no_store()) }
    }

    fn write(&self, _text: &str) -> Result<(), CoreError> {
        Err(no_store())
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn no_store() -> CoreError {
    CoreError::Keystore(crate::notice_text(crate::notices::Key::NoKeychain).to_owned())
}

#[cfg(test)]
mod tests {
    /// B-340: a settings test read the developer's own keys.
    #[test]
    fn a_test_program_never_reaches_the_system_store() {
        assert!(super::closed());
    }
}
