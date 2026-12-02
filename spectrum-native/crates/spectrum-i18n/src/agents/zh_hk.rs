//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::LocalAgents => Some("本地代理程式"),
        Key::NoLocalAgent => Some("尚未設定本地代理程式"),
        Key::OneFileChangedInProject => Some("已在你的項目中變更 1 個檔案：{files}"),
        Key::FilesChangedInProject => Some("已在你的項目中變更 {n} 個檔案：{files}"),
        Key::LocalAgentsTab => Some("本地代理程式"),
        Key::RememberLine => Some("為這個項目記住：{line}"),
        Key::StepListFiles => Some("列出項目的檔案"),
        Key::StepSearchProject => Some("搜尋項目"),
        Key::StepSearchProjectFor => Some("在項目中搜尋「{about}」"),
        Key::StepProjectMap => Some("讀取項目概覽"),
        Key::StepSearchWeb => Some("搜尋網絡"),
        Key::StepSearchWebFor => Some("在網絡上搜尋「{about}」"),
        Key::CompilingAsIs => Some("正在編譯目前的項目⋯"),
        Key::AsIsFailed => Some("目前的項目無法編譯。"),
        Key::CompilingWithChanges => Some("正在編譯套用變更後的項目⋯"),
        Key::WithChangesFailed => Some("套用變更後的項目無法編譯。"),
        Key::RecoverOne => Some("還原 1 個檔案"),
        Key::RecoverMany => Some("還原 {n} 個檔案"),
        Key::ToolsOffered => Some("這個項目的工具已提供給其他代理程式"),
        Key::OfferTools => Some("提供這個項目的工具"),
        Key::WouldDeleteBin => {
            Some("代理程式會刪除這個檔案。檔案會移到廢紙簍，所以你可以再找回來。")
        }
        Key::MoveToBin => Some("移到廢紙簍"),
        Key::RestoreAsk => Some("要將項目還原到這些 AI 變更之前嗎？"),
        Key::ScopeProject => Some("整個項目（Spectrum 代理程式）"),
        Key::CreateAgentsMdTip => Some("建立 AGENTS.md：你在這個項目中給代理程式的長期指示"),
        Key::MemoryTip => Some("項目指示與記憶：AGENTS.md、記住的內容、其他代理程式的檔案"),
        Key::NoSkillsOn => Some("這個項目沒有開啟任何技能。請到「設定 › 技能」中開啟。"),
        Key::RememberedHeading => Some("為這個項目記住的內容 · {n} / {max}"),
        Key::ProjectInstructions => Some("項目指示"),
        _ => None,
    }
}
