//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::SubtitleUninstall => Some("從這個 Windows 帳戶移除 Spectrum"),
        Key::ProtectedData => {
            Some("無法移除「{path}」裡的應用程式資料，因為其中有項目或重新導向的資料夾。")
        }
        _ => None,
    }
}
