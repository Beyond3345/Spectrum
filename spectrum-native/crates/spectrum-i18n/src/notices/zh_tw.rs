//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::InvalidApiKey => "API 金鑰無效",
        Key::InvalidApiKeyDetail => "請檢查金鑰後重新輸入。",
        Key::NoHomeFolder => "找不到個人資料夾",
        Key::NoHomeFolderDetail => "Spectrum 找不到你的個人資料夾。",
    })
}
