//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::KindData => Some("數據檔案"),
        Key::NoFileChosen => Some("尚未選擇數據檔案"),
        _ => None,
    }
}
