//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::ArchiveEscapes => {
            Some("壓縮檔中的「{entry}」指向項目以外的位置，因此沒有匯入任何內容。")
        }
        Key::CouldntMakeProject => Some("無法建立項目"),
        Key::NotATemplateDraft => Some("這個項目不是正在編輯的範本。"),
        Key::NoOriginalDetail => {
            Some("「{label}」不是 Spectrum 內置的範本，因此沒有可還原的原始版本。")
        }
        Key::ArxivUnreachable => Some("無法連線到 arXiv。請檢查網絡連線後再試一次。"),
        Key::UniverseUnreachable => {
            Some("無法連線到 Typst Universe（{error}）。請連上網絡後再試一次。")
        }
        Key::UniverseDownload => Some("無法下載 {name} {version}。請連上網絡後再試一次。"),
        Key::ProjectFolderMissing => Some("找不到項目資料夾"),
        Key::GiveProjectName => Some("請為項目命名。"),
        Key::FolderNotProject => Some("該資料夾無法作為項目。請選擇其中的資料夾。"),
        Key::ProjectNotFound => Some("找不到項目。"),
        Key::FolderOfAnother => Some("該資料夾屬於清單中的另一個項目。"),
        Key::FolderContains => Some("該資料夾包含已在項目清單中的「{name}」。"),
        Key::FolderInside => Some("該資料夾位於已在項目清單中的「{name}」之內。"),
        Key::FolderHoldsProjects => Some("該資料夾內有其他項目。請改為開啟其中一個。"),
        Key::MoveOutside => Some("這次移動會移到項目以外。"),
        Key::NotProjectFile => Some("「{path}」已不再是一般的項目檔案。"),
        Key::TooManyGroups => Some("一個項目最多只能有 {max} 個待辦事項群組。"),
        Key::DownloadMismatch => Some("下載的檔案與 SHA-256 校驗碼不符，因此已刪除。"),
        Key::UpdateBadAsset => Some("這個更新缺少校驗碼或檔案大小。"),
        Key::SearchBadRegex => Some("不是正則表達式：{error}"),
        _ => None,
    }
}
