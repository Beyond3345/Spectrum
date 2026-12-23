//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::NotAPattern => Some("正則表達式無效"),
        Key::RegularExpression => Some("正則表達式"),
        Key::ThisProject => Some("此項目"),
        Key::AddToProjectDictionary => Some("加入此項目的字典"),
        Key::IgnoreRule => Some("在此項目中忽略這條規則"),
        Key::ServerNotRunning => Some("{server} 未在此項目中執行，因此 Spectrum 無法查詢。"),
        Key::RenameExplain => Some(
            "項目中每個使用「{name}」的地方都會變更，包括參考文獻。變更前會先儲存「重新命名前」檢查點。",
        ),
        _ => None,
    }
}
