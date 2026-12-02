//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::CompiledPreview => "Compiled Preview",
        Key::PreviewEmpty => "The compiled diagram shows here.",
        Key::Grid => "Grid",
    }
}
