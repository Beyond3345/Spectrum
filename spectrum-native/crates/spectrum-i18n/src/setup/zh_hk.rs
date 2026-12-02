//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::SubtitleUninstall => Some("從這個 Windows 帳戶移除 Spectrum"),
        _ => None,
    }
}
