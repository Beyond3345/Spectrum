//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::InvalidApiKey => "Invalid API key",
        Key::InvalidApiKeyDetail => "Check the key and type it again.",
        Key::NoHomeFolder => "No home folder",
        Key::NoHomeFolderDetail => "Spectrum can’t find your home folder.",
    }
}
