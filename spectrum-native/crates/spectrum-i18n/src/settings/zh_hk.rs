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
        _ => None,
    }
}
