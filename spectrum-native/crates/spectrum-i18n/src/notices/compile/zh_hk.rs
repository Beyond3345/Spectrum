//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::DlBuiltIn => Some("無法移除內置的 Typst。"),
        Key::DlFailed => Some("無法下載 {name} {version}。請檢查網絡連線後再試一次。"),
        Key::DlChecksum => Some("下載的檔案與校驗碼不符，因此未安裝。"),
        Key::CompilePrintsTooMuch => Some("編譯輸出的內容過多，已停止。文件可能陷入了無限循環。"),
        Key::MainOutside => Some("主檔案「{name}」不在項目中。"),
        Key::IncludeMissing => Some("前置資料的 include: 指定了 {name}，但它不是項目中的檔案。"),
        Key::NotWritten => Some("TeX 沒有寫入建置資料夾以外的 {files}；若是受信任的項目則會寫入。"),
        _ => None,
    }
}
