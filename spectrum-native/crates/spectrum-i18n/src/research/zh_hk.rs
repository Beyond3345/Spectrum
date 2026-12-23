//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::ResearchPdfExists => Some("「{path}」已在項目中。"),
        Key::ZoteroSyncOff => Some("在 Zotero 中允許 Spectrum，即可為這個項目保存一個文獻集。"),
        Key::ZoteroVersion => Some("Zotero {version} · 本地 API {api}"),
        Key::RefNotFoundOnline => Some("網上找不到 · 保留貼上的內容"),
        Key::RefNoMainBody => Some("請設定項目的主檔案，或開啟要設定參考書目的文件。"),
        Key::RefTypeSoftware => Some("軟件"),
        Key::TodoNotProjectFile => Some("{file} 不是這個項目的檔案。"),
        Key::TodoReferenceNotInProject => Some("它不在這個項目中。"),
        Key::TodoNotesRemoved => Some("附註會從項目中移除。"),
        Key::FigureNeedsImage => Some("拖放、貼上或選擇圖片，或從項目的圖片中挑選一張。"),
        Key::FigureProjectHeading => Some("項目的圖片與圖表（按一下以選取／重新排序）"),
        Key::FigureNoneInProject => Some("項目中還沒有圖片。"),
        Key::ReviewBriefSubmission => Some("（字體、PDF 版本、路徑）"),
        Key::ReviewAboutVerify => Some("在網上查詢每筆參考文獻條目，找出錯誤的資料與撤稿。"),
        Key::ReviewAboutPrivacy => {
            Some("掃描項目中外洩的金鑰、遺留的草稿註記，以及透露作者身分的內容。")
        }
        Key::ReviewTagFonts => Some("內嵌字體與 Type 3 字體"),
        Key::ReviewProjectUnreadable => Some("無法再次讀取項目。"),
        Key::ReviewScreenReader => Some("屏幕閱讀器檢視"),
        Key::ReviewReaderEmpty => Some("這一頁沒有屏幕閱讀器能讀取的文字"),
        Key::GrammarStopFlagging => Some("在這個項目中不再標示「{rule}」"),
        Key::ConvertMenuToTypst => Some("轉換成 Typst 項目⋯"),
        Key::ConvertMenuToLatex => Some("轉換成 LaTeX 項目⋯"),
        Key::ConvertCouldntMake => Some("無法建立 {target} 項目"),
        Key::ConvertOpenNew => Some("開啟新項目"),
        Key::ConvertAskTitle => Some("要轉換成 {target} 項目嗎？"),
        Key::JyutpingOffHelp => Some("Spectrum 不會為這個項目加上粵拼。"),
        Key::JyutpingOtherFont => Some("這台電腦上安裝的其他字體⋯"),
        Key::JyutpingFontsFailed => Some("無法列出字體"),
        Key::JyutpingChineseFont => Some("中文字體"),
        Key::JyutpingFont => Some("粵拼字體"),
        Key::JyutpingFontOptionHelp => Some("粵拼使用的字體。"),
        Key::JyutpingFontPlaceholder => Some("字體名稱，例如 Songti TC"),
        Key::JyutpingBuiltIn => Some("內置"),
        Key::JyutpingCopyMissing => Some("找不到 Spectrum 內置的 xjyutping。"),
        Key::GitInitialised => Some("這個項目現在是 Git 存放庫了。"),
        Key::GitInSyncFolder => Some("這個項目位於同步軟件的資料夾中。"),
        Key::GitInSyncApp => Some("這個項目位於 {app} 中，而同步軟件會損壞 Git 存放庫。"),
        Key::GitMoveTitle => Some("要將這個項目移到這台電腦嗎？"),
        Key::GitCouldntMove => Some("無法移動項目：{error}"),
        Key::GitKeepOnGitHub => Some("將這個項目保存在 GitHub"),
        Key::GitSignInFirst => Some("項目會透過 GitHub 在你的電腦之間傳遞。請先登入 GitHub。"),
        Key::GitCopyOf => Some("這是 GitHub 上 {repo} 項目的副本。"),
        Key::GitUseCopyBody => {
            Some("它會取代「{file}」，副本隨即移除。會先儲存檢查點，所以可以還原。")
        }
        Key::GitMovedToBin => Some("已將「{name}」移到廢紙簍。"),
        Key::GitBinFailed => Some("無法移到廢紙簍（{why}）。刪除後無法還原。"),
        Key::GitRecycleBinFailed => Some("無法移到資源回收筒（{why}）。刪除後無法還原。"),
        Key::JyutpingFontNotFound => Some("找不到字體"),
        Key::JyutpingMissingCharacters => {
            Some("這個中文字體沒有 {characters}，預覽中不會顯示。請改用其他字體。")
        }
        _ => None,
    }
}
