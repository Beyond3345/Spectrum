//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::PaneShortcuts => Some("快捷鍵"),
        Key::PaneSystem => Some("系統與網絡"),
        Key::PaneProjects => Some("項目"),
        Key::PaneSearch => Some("搜尋與網絡"),
        Key::SysNetwork => Some("網絡"),
        Key::SysFoldersHelp => Some("Spectrum 存放資料與你的項目的位置"),
        Key::KeyboardShortcuts => Some("鍵盤快捷鍵"),
        Key::EdFont => Some("字體"),
        Key::EdFontHelp => Some("編輯器使用的字體"),
        Key::EdAnotherFont => Some("其他字體"),
        Key::EdAnotherFontHelp => Some("已安裝字體的名稱，在「字體」設為「其他字體」時使用"),
        Key::EdFontName => Some("字體名稱"),
        Key::EdFontSize => Some("字體大小"),
        Key::EnCompilerHelp => Some("項目選擇自己的編譯器之前所使用的編譯器"),
        Key::EnTectonicBuiltIn => Some("Tectonic（內置）"),
        Key::EnXjyutpingHelp => Some("你自己的 xjyutping 套件副本，用來取代內置的版本"),
        Key::BuiltIn => Some("內置"),
        Key::EnBiberHelp => Some("內置的 Tectonic 會在 biblatex 使用 Biber 時執行它"),
        Key::EnTypstVersionHelp => Some("內置的 Typst，或你下載的版本"),
        Key::PrAllProjects => Some("所有項目"),
        Key::PrSwitcherAt => Some("項目切換器開啟於"),
        Key::PrProjectFolder => Some("項目的資料夾"),
        Key::PrDefaultFolder => Some("新項目的預設資料夾"),
        Key::PrTidyHelp => Some("開啟項目時，將 .aux、.log 等檔案移到 .spectrum/tex-build"),
        Key::CpClearingHelp => Some("從開啟中的項目刪除自動檢查點"),
        Key::GhAccount => Some("帳戶"),
        Key::GhAccountHelp => Some("在 GitHub 上備份項目並保存你的設定"),
        Key::MoAutoPricesHelp => Some("每六小時重新取得一次；本地模型一律不計價"),
        Key::AgLocal => Some("本地代理程式"),
        Key::SeDefaultHelp => Some("代理程式與「研究」面板搜尋網絡時使用的服務"),
        Key::SeModelSearch => Some("模型內置的網絡搜尋"),
        Key::SeExaHelp => Some("為參考文獻提供出版資料，為對話搜尋網絡"),
        Key::SeExaKeyHelp => Some("為參考文獻提供出版資料，為對話搜尋整個網絡"),
        Key::SeTavilyKeyHelp => Some("為參考文獻優先提供可引用的來源，為對話進行一般網絡搜尋"),
        Key::SeBraveKeyHelp => Some("為參考文獻優先提供可引用的來源，為對話提供一般網絡結果"),
        Key::ZoCompletionHelp => Some("排在項目自己的引用鍵之後"),
        Key::EdAnotherFontChoice => Some("其他字體⋯"),
        Key::KeyKeptWindows => Some("已為你的 Windows 帳戶保存"),
        Key::ProxySystem => Some("來自這台 Mac 的網絡設定"),
        Key::ProjectsFolder => Some("項目資料夾"),
        Key::ProjectsFolderHelp => Some("新項目存放的位置，除非「項目」中另有設定"),
        Key::CpClearHelp => {
            Some("套用於這台電腦上的每個項目。「工具 › 版本」可對單一項目執行相同操作。")
        }
        Key::BuiltInVersion => Some("內置（{version}）"),
        Key::FixUndo => Some("還原"),
        Key::SpellBuiltIn => Some("拼字：內置"),
        Key::ThisProject => Some("這個項目"),
        Key::UsesYourList => Some("這個項目使用你的清單。"),
        Key::GiveOwnList => Some("為這個項目建立專屬清單"),
        Key::OpenAiCompatible => Some("兼容 OpenAI"),
        Key::KeysWindows => Some("金鑰已為你的 Windows 帳戶保存（DPAPI）"),
        Key::CustomEndpointNote => Some("兼容 OpenAI：LM Studio、vLLM 等"),
        Key::NetworkAccess => Some("網絡存取"),
        Key::SkScopeProject => Some("開關只會變更這個項目。它的選擇會隨項目一起移動。"),
        Key::SkScopeAll => Some("開關會變更所有尚未自行選擇的項目。"),
        Key::SkScopeNoProject => {
            Some("開關會變更所有項目。從項目中開啟「設定」即可只變更單一項目。")
        }
        Key::SkUseHere => Some("在這個項目中使用 {name}"),
        Key::SkUseAll => Some("在所有項目中使用 {name}"),
        Key::SkDeleteDetail => {
            Some("它的資料夾及其中所有檔案都會從這台電腦上刪除。此動作無法還原。")
        }
        Key::SkChangedHere => Some("已為這個項目變更"),
        Key::SkBuiltIn => Some("內置：製作副本後即可修改"),
        Key::RemoveTypstDetail => Some(
            "設為使用這個版本的項目，在重新下載之前將無法編譯。如果它是你的預設版本，預設會改回內置的 Typst。",
        ),
        Key::KeyboardShortcutsHelp => {
            Some("按一下快捷鍵，再按下新的按鍵。按 Delete 會移除，按 Escape 則取消。")
        }
        Key::SeModelSearchHelp => {
            Some("支援的 OpenAI 或 Claude API 使用原生網絡搜尋；其他則使用下方的連線")
        }
        Key::FolderSyncedDetail => Some(
            "同步 App 可能會在編譯期間破壞項目。請選擇該資料夾以外的位置；項目仍可備份到 GitHub。",
        ),
        Key::BiberInstalled => Some(
            "Biber {version}，由 Spectrum 下載。內置的 Tectonic 會在 biblatex 使用 Biber 時執行它；TeX Live 與 MiKTeX 使用各自的版本。",
        ),
        Key::RemoveBiberDetail => {
            Some("在重新下載之前，以 biblatex 搭配 Biber 的文件將無法使用內置的 Tectonic 編譯。")
        }
        Key::BiberMissing => Some(
            "內置的 Tectonic 會在 biblatex 使用 Biber 時執行它；它的 biblatex 需要這個版本 · {download}{size}",
        ),
        Key::ProjectListNote => Some(
            "這個項目的清單會隨項目一起移動，並在此項目中取代你的清單。字典會在你要求時從 GitHub 下載；大多小於 6 MB。",
        ),
        Key::KeepSettingsRepoHelp => Some(
            "外觀、編輯器、拼字、快捷鍵、角色、你自己的技能、首頁上的資料夾與標籤顏色，會透過 GitHub 上的 spectrum-settings 跟著你走。API 金鑰、權杖與磁碟上的資料夾則留在各台電腦上。",
        ),
        Key::SyncNotShared => {
            Some("這台電腦的設定不在其中：請到「設定 › 項目」開啟「在每台電腦上使用相同的設定」。")
        }
        Key::McpIntro => Some(
            "你自己的 MCP 伺服器，供 Spectrum 代理程式使用。每個伺服器都會像本地代理程式一樣隔離執行，只在你檢查它或代理程式需要時啟動。它的工具回傳的內容只會被當作資料，絕不會被視為你的指示；可能變更內容的工具會先詢問你。",
        ),
        Key::NoPorts => Some(
            "它無法連線到這台電腦上的任何服務（127.0.0.1）。請加入它需要的服務連接埠，例如 Zotero 的 23119。你允許的本地服務會為任何提出要求的程式做同樣的事：例如 Zotero 的服務可以讀取你的整個資料庫。",
        ),
        Key::VarsWindows => Some(
            "它的環境變數，已為你的 Windows 帳戶加密保存，只提供給這個伺服器。新增、取代或移除任何一個都會將它關閉，直到你再次檢查。",
        ),
        Key::VarsWhy => Some(
            "由於 Spectrum 無法將它們與你的 API 金鑰一起保存，它們存放在 Spectrum 資料夾中只有你的帳戶能讀取的檔案裡：{why}",
        ),
        Key::McpFooterWindows => Some(
            "新加入的伺服器預設為關閉。「檢查」會啟動它並列出它的工具；開啟後即可將工具交給代理程式。如果它的工具日後有變更，在你再次檢查之前，代理程式不會取得任何工具。它無法讀取你的項目或其他檔案，並可連線到網絡上的任何公開位址：在 Windows 上，隔離機制目前還無法將伺服器限制在主機清單內。它也無法連線到這台電腦上的服務（例如 Zotero），因為 Windows 的隔離機制會拒絕電腦本身的所有位址。",
        ),
        Key::McpFooterMac => Some(
            "新加入的伺服器預設為關閉。「檢查」會啟動它並列出它的工具；開啟後即可將工具交給代理程式。如果它的工具日後有變更，在你再次檢查之前，代理程式不會取得任何工具。它無法讀取你的項目或其他檔案，只能透過 HTTPS 連線到你為它列出的主機，以及你加入的這台電腦上的連接埠。以 npx 或 uvx 啟動的伺服器需要它的套件登錄庫（registry.npmjs.org，或 pypi.org 與 files.pythonhosted.org），Spectrum 會在第一次檢查前提供。檢查停止時，會說明伺服器要求了什麼，並提供允許的按鈕。",
        ),
        Key::SkIntro => Some(
            "採用 Agent Skills 格式的指示：一個含有 SKILL.md 的資料夾。助理會看到每個技能的名稱與說明，在需要時才讀取其餘內容；輸入 /skill-id 時則會立即讀取。本地代理程式會在它們的私人主資料夾中取得已開啟的技能。",
        ),
        _ => None,
    }
}
