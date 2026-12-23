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
        Key::ResearchDeleteSessionBody => {
            Some("這個工作階段的搜尋與決定會從項目中移除，筆記、PDF 與 .bib 條目則會保留。")
        }
        Key::SourcePinHelp => {
            Some("釘選的來源會留在上方的按鈕列；排列順序請到「設定 › 搜尋與網絡」調整。")
        }
        Key::InsightsEstimateFailedWindows => Some(
            "估計值：texcount 執行失敗（{why}）。texcount 需要 Perl：TeX Live 內置 Perl，MiKTeX 則需要 Strawberry Perl 和 texcount 套件。",
        ),
        Key::CheckpointHelp => Some(
            "檢查點保存在這台電腦上項目的隱藏 .spectrum 資料夾中。在 AI 變更、還原和更換範本之前，以及每次編譯成功之後（若「設定 › 檢查點」已開啟），也會自動儲存一個檢查點。",
        ),
        Key::CheckpointRestoreDetail => Some(
            "每個檔案都會回到這個檢查點時的狀態。系統會先為目前狀態儲存一個檢查點，因此可以還原。",
        ),
        Key::CheckpointMovedOne => Some(
            "Spectrum 現在會將圖表編輯器的圖表放在 diagrams/，插入的圖片放在 figures/，因此已將 1 個檔案移到那裡。若要改回，請還原檢查點「{checkpoint}」。",
        ),
        Key::CheckpointMovedMany => Some(
            "Spectrum 現在會將圖表編輯器的圖表放在 diagrams/，插入的圖片放在 figures/，因此已將 {n} 個檔案移到那裡。若要改回，請還原檢查點「{checkpoint}」。",
        ),
        Key::InsertKeyTabularText => Some(
            "LaTeX 內置的表格：每欄的寬度等於該欄最寬的儲存格。最適合簡短的項目與數字。不需套件。",
        ),
        Key::InsertKeyMergedText => Some(
            "「合併」將儲存格與右邊的儲存格合併（\\multicolumn，內置）；「向下合併」則與下方的合併（\\multirow，來自 multirow 套件，會自動加入）。會穿過合併儲存格的線會在它的兩側中斷。",
        ),
        Key::ReviewAboutSubmission => {
            Some("投稿單位與 arXiv 會拒收的項目：字體、PDF 版本、可攜的路徑、書籤與標題順序。")
        }
        Key::ReviewAboutAccessibility => {
            Some("屏幕閱讀器能從 PDF 讀到的內容：標題與語言、沒有文字的頁面，以及含糊的連結。")
        }
        Key::ReviewReaderIntro => Some(
            "屏幕閱讀器從 {pdf} 讀到的文字，依讀取順序列出。這裡缺少或順序錯亂的文字，屏幕閱讀器讀到的也一樣。",
        ),
        Key::LogsBiberNeeded => Some(
            "這份文件的參考文獻使用 biblatex 搭配 Biber。內置的 Tectonic 需要自己的 Biber 才能處理，而 Spectrum 無法自行下載。",
        ),
        Key::ConvertDoneAll => Some(
            "原始內容已全部轉換。新項目中的 conversion/notes.md 列出了保留為 PDF 的圖片，以及以近似方式轉換的部分。",
        ),
        Key::ConvertDoneSome => Some(
            "部分原始內容未能轉換。新項目中的 conversion/notes.md 列出了保留為 PDF 的圖片，以及以近似方式轉換的部分。",
        ),
        Key::ConvertIntro => Some(
            "Spectrum 會從這份 {source} 建立新的 {target} 項目，這個項目保持不變。圖片會編譯成 PDF，並保留原始碼在旁；新項目中的 conversion/notes.md 會列出需要檢查的地方。",
        ),
        Key::ConvertIntroLatex => Some(
            "Spectrum 會從這份 {source} 建立新的 {target} 項目，這個項目保持不變。圖片會編譯成 PDF，並保留原始碼在旁；新項目中的 conversion/notes.md 會列出需要檢查的地方。產生的 LaTeX 會用你的 LaTeX 編譯引擎編譯來檢查。",
        ),
        Key::ConvertReviewHelp => {
            Some("這些修改都還沒寫入新項目：你接受的修改會寫入，拒絕的部分則維持轉換結果。")
        }
        Key::JyutpingManualHelp => Some(
            "套件會以這些選項和字體加入導言區。請把中文文字放在 jyutpingscope 或 \\xjyutping*{…} 中。",
        ),
        Key::JyutpingFontHelp => {
            Some("Spectrum 的字體皆為開放原始碼，會自動載入。文件需要時會自動開啟 CJK 支援。")
        }
        Key::JyutpingEngineError => Some(
            "粵拼（xjyutping）需要 TeX 發行版中的 XeLaTeX 或 LuaLaTeX，內置 Tectonic 的 LaTeX 版本太舊。請安裝 MacTeX、TeX Live 或 MiKTeX，或在「設定 › 編譯引擎 › LaTeX」中選擇其資料夾。",
        ),
        Key::GitDeleteFilesBody => Some(
            "這些檔案已從 GitHub 上的項目中移除，一次刪除的數量比平常多。會先儲存檢查點，之後可在「工具 › 版本」中還原。",
        ),
        Key::GitMoveBody => Some(
            "{why} Spectrum 會將它拷貝到你的項目資料夾，之後在那裡處理。同步軟件資料夾中的那份會保持原樣。",
        ),
        Key::GitSyncAppWarning => Some(
            "同步軟件會損壞 Git 存放庫，所以 Spectrum 不會從 {app} 將這個項目備份到 GitHub。請先將它移到這台電腦：Spectrum 會把它拷貝到你的項目資料夾，{app} 中的那份則保持原樣。",
        ),
        Key::GitSharedBody => Some(
            "{name} 是公開的或有其他協作者，所以這個項目的聊天、待辦事項、PDF 筆記和研究工作階段只會留在你的電腦上。也要將它們備份到那裡嗎？",
        ),
        Key::GitLinkBodyPanel => Some(
            "這個項目已從你的另一台電腦放上 GitHub，名稱為 {name}。連結後即可合併兩者：Spectrum 會先顯示將從 GitHub 取得的內容，再寫入任何檔案。",
        ),
        Key::GitCreateBody => Some(
            "{copy}Spectrum 會在你的 GitHub 上為這個項目建立私人存放庫並保持更新：開啟項目時拉取，停止輸入一分鐘後備份。",
        ),
        Key::GitWhatGoes => Some(
            "GitHub 會收到原始檔、圖片和 .bib，以及項目的設定、聊天、待辦事項、PDF 筆記和研究。檢查點、編譯出的 PDF、TeX 的建置檔、看起來像金鑰的檔案以及超過 100 MB 的檔案會留在這台電腦上。",
        ),
        _ => None,
    }
}
