//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::LocalAgents => Some("本地代理程式"),
        Key::NoLocalAgent => Some("尚未設定本地代理程式"),
        Key::WindowsOpenCode => Some(
            "OpenCode 2 會在自行選擇的連接埠上啟動本地伺服器，而 Windows 的隔離不會開放這個連接埠。它在 Mac 上可以使用。",
        ),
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
        Key::LocalModeTip => Some(
            "隔離：代理程式在副本上工作，由你審閱它的變更；你尚未允許的指示檔案（AGENTS.md、CLAUDE.md 等）不會放進副本。直接：代理程式直接編輯你的項目，每項任務前都會儲存檢查點，並在項目中讀取這些檔案。",
        ),
        Key::WindowsLimits => Some(
            "在 Windows 上，本地代理程式會在項目的副本上工作，再由你套用想要的變更：直接編輯和 Spectrum 的工具（編譯、大綱、書目）只適用於 Mac。",
        ),
        Key::AskAgentForTask => {
            Some("請代理程式處理一項任務。它會在項目的隔離副本上工作，再由你套用想要的變更。")
        }
        Key::AskNamedForTask => {
            Some("請 {name} 處理一項任務。它會在項目的隔離副本上工作，再由你套用想要的變更。")
        }
        Key::NoLocalAgentHelp => Some(
            "Claude Code、Codex、Gemini CLI 和這台電腦上的其他代理程式會在這裡，於項目的隔離副本中工作。請到「設定 › 代理程式」設定一個。",
        ),
        Key::DirectHelp => Some(
            "代理程式可以直接修改你的項目，每項任務前都會儲存檢查點。它會讀取項目中的 AGENTS.md 和其他指示檔案，隔離模式則不會放入這些檔案。",
        ),
        Key::DeleteChatDetail => {
            Some("這段對話會從這個項目移除。項目在 GitHub 上時，那裡的歷史記錄會保留先前的副本。")
        }
        Key::ApplyInterruptedOne => {
            Some("套用 1 個檔案時中斷了（{names}）。要還原它先前的內容，且不覆寫較新的編輯嗎？")
        }
        Key::ApplyInterruptedMany => {
            Some("套用 {n} 個檔案時中斷了（{names}）。要還原它們先前的內容，且不覆寫較新的編輯嗎？")
        }
        Key::OutsideHelp => Some(
            "你自己執行的代理程式（例如在終端機中執行的 Claude Code 或 Codex，或是 Cursor）可以在這個項目上使用 Spectrum 的工具：編譯項目、讀取它的大綱、標籤和書目，以及搜尋它的內文和文獻。那個代理程式會直接在項目資料夾中工作，不在 Spectrum 的隔離環境內。",
        ),
        Key::EndSessionBody => Some("代理程式所做、你尚未套用的變更會捨棄。你的項目維持不變。"),
        Key::CreateFileDetail => Some(
            "放在項目最上層的簡短檔案，寫下你給代理程式的長期指示：拼字、風格、絕對不能動的地方。每次請求時都會提供給助理和 Spectrum 代理程式，大多數本地代理程式也會自行讀取。你可以自由編輯。",
        ),
        Key::AgentsMdUnusedAssistant => Some(
            "AGENTS.md 是隨項目而來，或在 Spectrum 之外被修改過：在你使用它之前，不會提供給助理",
        ),
        Key::AgentsMdUnusedAgent => Some(
            "AGENTS.md 是隨項目而來，或在 Spectrum 之外被修改過：在你使用它之前，不會提供給代理程式",
        ),
        Key::AgentsMdNoneHelp => Some(
            "放在項目最上層的簡短檔案，寫下你給代理程式的長期指示：拼字、風格、絕對不能動的地方。",
        ),
        Key::AgentsMdInUseHelp => {
            Some("每次請求時都會提供給助理和 Spectrum 代理程式；大多數本地代理程式也會自行讀取。")
        }
        Key::AgentsMdUnusedHelp => Some(
            "它是隨項目而來，或在 Spectrum 之外被修改過，所以在你讀過並選擇「使用」之前，不會提供給助理。",
        ),
        Key::NoOtherFiles => Some(
            "這個項目沒有這類檔案（CLAUDE.md、GEMINI.md、Copilot 和 Cursor 的規則、.agents、.pi、.qoder 等）。",
        ),
        Key::OtherFilesHelp => Some(
            "本地代理程式會把這些檔案當作指示讀取。它們是隨項目而來，或在 Spectrum 之外被修改過，所以在你允許目前的內容之前，隔離工作階段不會把它們放進代理程式的副本；內容變更時會再次詢問。",
        ),
        Key::OtherFilesHelpWaiting => Some(
            "本地代理程式會把這些檔案當作指示讀取。它們是隨項目而來，或在 Spectrum 之外被修改過，所以在你允許目前的內容之前，隔離工作階段不會把它們放進代理程式的副本；內容變更時會再次詢問。有 {n} 個檔案等你決定。",
        ),
        _ => None,
    }
}
