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
        Key::LinkIsLocal => Some("該連結指向這台電腦或區域網絡，因此沒有開啟。"),
        Key::KeyTaken => Some("{key} 已在項目中使用"),
        Key::SetUpSearch => Some("請在「設定 › 搜尋與網絡」中設定搜尋連線。"),
        Key::PdfNeedsEmail => Some(
            "目前找不到這篇論文的開放取用版本。請在「設定 › 搜尋與網絡」中加入你的電子郵件，讓 Spectrum 向 Unpaywall 查詢。",
        ),
        _ => None,
    }
}
