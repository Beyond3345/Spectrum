//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::NewProject => Some("新增項目⋯"),
        Key::ShowProjects => Some("顯示項目"),
        Key::Undo => Some("還原"),
        Key::ToggleFullScreen => Some("進入或離開全屏幕"),
        Key::Minimise => Some("最小化"),
        Key::SectionProject => Some("項目"),
        Key::SectionProjects => Some("項目"),
        Key::CmdMoveToBin => Some("將檔案移到廢紙簍⋯"),
        Key::CmdShowProjects => Some("顯示項目"),
        Key::CmdNewProject => Some("新增項目⋯"),
        Key::MoveToBinMenu => Some("移到廢紙簍⋯"),
        Key::FileUnfit => Some("這個名稱無法在 Windows 或同步軟件中使用。請改用其他名稱。"),
        Key::PathThroughLink => Some("這個路徑經由連結指向項目以外的位置。"),
        Key::CouldntMoveToBin => Some("無法將「{name}」移到廢紙簍"),
        Key::StillInProject => Some("它仍在項目中。"),
        Key::PutBackFromBin => Some("請改從廢紙簍放回。"),
        Key::OutsideProject => Some("這個路徑位於項目以外。"),
        Key::AlreadyInProjectFolder => Some("項目資料夾中已有「{name}」"),
        Key::TipProjects => Some("項目"),
        Key::ReadingProjects => Some("正在讀取項目⋯"),
        Key::FolderToBin => Some("這個資料夾及其中所有內容都會移到廢紙簍。"),
        Key::PutBackFromBinLater => Some("你可以從廢紙簍將它放回。"),
        Key::MoveToBinAsk => Some("要將「{name}」移到廢紙簍嗎？"),
        Key::MoveToBinButton => Some("移到廢紙簍"),
        Key::MovedToBin => Some("已將「{name}」移到廢紙簍"),
        Key::CantBinDeleteDetail => Some("無法移到廢紙簍：{reason}\n刪除後就無法還原。"),
        Key::CantRecycleDeleteDetail => Some("無法移到資源回收筒：{reason}\n刪除後就無法還原。"),
        Key::SearchProjects => Some("搜尋項目"),
        Key::CrumbProjects => Some("項目"),
        Key::PlaceAll => Some("所有項目"),
        Key::TagsHint => Some("從項目的選單加上標籤，就能在這裡分組。"),
        Key::BlankProject => Some("空白項目⋯"),
        Key::DeleteFolderInto => Some("其中的內容會移到「{name}」。不會刪除任何項目。"),
        Key::Unarchived => Some("「{name}」已回到「所有項目」。"),
        Key::ProjectToBin => Some("項目資料夾及其中所有內容都會移到廢紙簍：\n{path}{sync}"),
        Key::ProjectToRecycleBin => {
            Some("項目資料夾及其中所有內容都會移到資源回收筒：\n{path}{sync}")
        }
        Key::CouldntBinProject => Some("無法將項目移到廢紙簍"),
        Key::CouldntRecycleProject => Some("無法將項目移到資源回收筒"),
        Key::MovedProjectToBin => Some("已將「{name}」移到廢紙簍。"),
        Key::NoProjectsHere => Some("這裡沒有項目"),
        Key::ProjectsOne => Some("{n} 個項目"),
        Key::ProjectsMany => Some("{n} 個項目"),
        Key::ProjectActions => Some("項目動作"),
        Key::NoProjectsYet => Some("還沒有項目"),
        Key::NoProjectsYetHint => {
            Some("按「+ 新增」可從範本、.zip 檔或 arXiv 建立項目，或開啟資料夾。")
        }
        Key::FolderEmptyHint => Some("將項目拖移到這裡，或按「+ 新增」建立一個。"),
        Key::NothingArchived => Some("沒有已封存的項目"),
        Key::NothingArchivedHint => Some("從項目的選單封存它，就不會擋路。"),
        Key::NoTaggedProject => Some("沒有項目使用這個標籤"),
        Key::NoTaggedProjectHint => Some("從項目的選單加上標籤。"),
        Key::DeleteTemplateDetail => Some("此動作無法還原。已用它建立的項目不會改變。"),
        Key::NoGithubProjects => Some("GitHub 上還沒有項目"),
        Key::RenameProject => Some("重新命名項目"),
        Key::BlankProjectName => Some("空白項目"),
        Key::NewProjectTitle => Some("新增項目"),
        Key::ProjectNamePlaceholder => Some("項目名稱"),
        Key::CouldntMakeProject => Some("無法建立項目"),
        Key::SavedBeforeRestart => Some("重新啟動前會儲存所有變更的檔案 • 項目與設定不受影響"),
        Key::VerifiedBySpectrum => Some("下載與驗證皆由 Spectrum 自行完成 • 項目與設定不受影響"),
        Key::StateBuiltIn => Some("內置"),
        Key::MarkdownPandoc => Some("內置即時預覽；PDF 可透過 Pandoc、LaTeX 或 Typst 產生。"),
        Key::MarkdownNoPandoc => Some("內置即時預覽；PDF 可透過 LaTeX 或 Typst 產生。"),
        Key::LocalAgentsMcp => Some("本地代理程式與 MCP"),
        Key::FirstProject => Some("第一個項目"),
        Key::RegularExpression => Some("正則表達式"),
        Key::CmPdfEngine => Some("PDF 引擎（此項目）"),
        Key::CmCompiler => Some("編譯引擎（此項目）"),
        Key::CmTypstVersion => Some("Typst 版本（此項目）"),
        Key::CmTypstDefaultBuiltIn => Some("預設（Typst {version}，內置）"),
        Key::CmUseForAll => Some("套用到所有項目"),
        Key::CmTrust => Some("信任此項目"),
        Key::CmTrustTitle => Some("要信任這個項目嗎？"),
        Key::RefsNotUpdatedDetail => {
            Some("{detail} 還原「Before updating references」檢查點即可取消這次移動。")
        }
        Key::UnfitInside => {
            Some("其中的「{name}」：這個名稱無法在 Windows 或同步軟件中使用。請改用其他名稱。")
        }
        Key::DeleteFolderTop => {
            Some("其中的資料夾會移到最上層，項目仍會留在「所有項目」中。不會刪除任何項目。")
        }
        Key::RestoreTemplateDetail => {
            Some("你對它所做的變更會被 Spectrum 內附的原始範本取代。已用它建立的項目不會改變。")
        }
        Key::SignInGithubDetail => Some(
            "你的項目會透過 GitHub 在你的電腦之間同步。請先登入，再從項目的 ··· 選單或「工具 › GitHub」標籤頁備份項目。",
        ),
        Key::NoGithubProjectsDetail => Some(
            "從項目的 ··· 選單選擇「與 GitHub 同步」，即可將它備份到私人存放庫，讓你的其他電腦找到它。",
        ),
        Key::LicenceNote => Some(
            "{licence} · 這個授權與 MIT 不兼容。分享或發布以此範本建立的項目前，請先閱讀其條款。",
        ),
        Key::StillOpenLeaving => {
            Some("{files}\n\n你的工作仍保持開啟。離開項目前請再儲存一次，或將它複製到安全的地方。")
        }
        Key::TectonicBuiltIn => {
            Some("未安裝 TeX：由內置的 Tectonic 編譯，每個套件會在第一次需要時下載。")
        }
        Key::ModelsProvidersText => Some(
            "供助理、自動完成與參考文獻使用的 API 金鑰（OpenAI、Claude、Gemini、DeepSeek⋯）或本地 Ollama 模型。",
        ),
        Key::DiskChangedDetail => Some(
            "這裡有尚未儲存的變更，因此在你選擇之前不會儲存。「保留我的」會先將磁碟上的內容存成檢查點；「使用他們的」可以還原。",
        ),
        Key::ImportedTidyDetail => {
            Some("它會讓項目可以編譯，並清除匯入時留下的內容。每項變更都由你審閱。")
        }
        Key::CmTrustMessage => Some(
            "它的 LaTeX 編譯將不受限制並啟用完整的 shell escape，文件及其套件可以在這台電腦上執行程式。請只信任屬於你或你已檢查過的項目。",
        ),
        _ => None,
    }
}
