//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::ZoteroApiOff => Some(
            "Zotero 的本地 API 已關閉。請在 Zotero 的「設定 › 進階」中勾選「Allow other applications on this computer to communicate with Zotero」。",
        ),
        Key::ZoteroNeedsTen => Some(
            "Zotero {version} 可讓 Spectrum 讀取你的文獻庫。若要為每個項目保留一個收藏集，需要 Zotero 10。",
        ),
        Key::ZoteroNeedsTenUnknown => Some(
            "這個版本的 Zotero 可讓 Spectrum 讀取你的文獻庫。若要為每個項目保留一個收藏集，需要 Zotero 10。",
        ),
        _ => None,
    }
}
