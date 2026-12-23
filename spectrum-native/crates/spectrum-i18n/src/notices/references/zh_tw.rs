//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Cancelled => "已取消。",
        Key::CancelledTitle => "已取消",
        Key::NotFoundTitle => "找不到",
        Key::LinkNotOpened => "未開啟連結",
        Key::LookupFailed => "查詢失敗",
        Key::CantDoThat => "無法執行",
        Key::CouldntSave => "無法儲存",
        Key::AllowInZotero => "在 Zotero 中允許 Spectrum",
        Key::ZoteroNotOpen => "Zotero 尚未開啟。請啟動 Zotero 後再試一次。",
        Key::AddedFromZotero => "已從 Zotero 將 {key} 加入 {bib}",
        Key::ZoteroApiOff => {
            "Zotero 的本機 API 已關閉。請在 Zotero 的「設定 › 進階」中勾選「Allow other applications on this computer to communicate with Zotero」。"
        }
        Key::ZoteroKeyRefused => {
            "Zotero 不再接受 Spectrum 的權限。請到「設定 › Zotero」再次允許 Spectrum，並選擇「Always Allow」。"
        }
        Key::ZoteroNeedsTen => {
            "Zotero {version} 可讓 Spectrum 讀取你的文獻庫。若要為每個專案保留一個收藏集，需要 Zotero 10。"
        }
        Key::ZoteroNeedsTenUnknown => {
            "這個版本的 Zotero 可讓 Spectrum 讀取你的文獻庫。若要為每個專案保留一個收藏集，需要 Zotero 10。"
        }
        Key::ZoteroTooSlow => "Zotero 回應時間過長。",
        Key::ZoteroHttp => "Zotero 回應 HTTP {status}。",
        Key::BetterBibtexSilent => "Better BibTeX 沒有回應。",
        Key::ZoteroRefusedChange => "Zotero 拒絕了這項變更（HTTP {status}）。",
        Key::ZoteroRefusedChangeDetail => "Zotero 拒絕了這項變更（HTTP {status}：{detail}）。",
        Key::ZoteroDidntAllow => "Zotero 沒有允許 Spectrum。請再試一次，並選擇「Always Allow」。",
        Key::ZoteroNoPermission => "Zotero 無法授予 Spectrum 權限（HTTP {status}）。",
        Key::ZoteroNoKey => "Zotero 的回應中沒有權限資訊。",
        Key::ZoteroCouldntExport => "Zotero 無法匯出「{item}」（HTTP {status}）。",
        Key::ZoteroPickerHttp => "Zotero 的引用選擇器回應 HTTP {status}。",
        Key::ZoteroItemGone => "該項目已不在你的 Zotero 文獻庫中。",
        Key::CouldntWriteTo => "無法寫入 {file}：{why}",
        Key::BibNotUtf8 => {
            "它不是以 UTF-8 儲存（較舊的檔案常是 Latin-1），因此沒有加入任何內容。請先將它轉換為 UTF-8。"
        }
        Key::ZoteroNoCollection => "Zotero 沒有建立收藏集：{why}。",
        Key::ZoteroKeptChanging => {
            "Spectrum 將項目加入收藏集時，Zotero 一直在變更該項目。下次會再試一次。"
        }
        Key::NoReason => "未提供原因",
        Key::ZoteroDidntTakeOne => "Zotero 未接受 1 個項目：{why}。",
        Key::ZoteroDidntTake => "Zotero 未接受 {count} 個項目：{why}。",
    })
}
