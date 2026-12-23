//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::OutsideProject => Some("「{path}」不在項目內。"),
        Key::CouldntCopy => Some("無法複製新項目"),
        _ => None,
    }
}
