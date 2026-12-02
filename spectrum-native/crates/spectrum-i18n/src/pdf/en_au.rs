//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::NoPdfYet => "No PDF yet",
        Key::Pages => "Pages",
        Key::PageThumbnails => "Page thumbnails",
    }
}
