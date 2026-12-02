//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::LinkElsewhereDetail => Some("它的 PDF 不屬於此項目；請從頁面列開啟。"),
        _ => None,
    }
}
