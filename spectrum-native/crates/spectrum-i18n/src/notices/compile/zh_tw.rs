//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CompileIoTitle => "編譯時無法使用檔案",
        Key::EnginesDamaged => "Spectrum 的編譯引擎清單已損毀",
        Key::Reinstall => "請重新安裝 Spectrum。",
        Key::NotAvailable => "無法使用 {name}",
        Key::NotFound => "在這台電腦上找不到 {name}。",
        Key::InstallOrChoose => "請安裝它，或在「編譯」選單中選擇其他編譯引擎。",
        Key::EngineCouldntInstall => "無法安裝編譯引擎",
        Key::EngineNotInstalled => "未安裝編譯引擎",
        Key::DlUnavailable => "{name} {version} 沒有適用於這台電腦的版本。",
        Key::DlBadVersion => "請選擇 Typst 版本。",
        Key::DlBuiltIn => "無法移除內建的 Typst。",
        Key::DlFailed => "無法下載 {name} {version}。請檢查網路連線後再試一次。",
        Key::DlCancelled => "下載已停止。",
        Key::DlChecksum => "下載的檔案與總和檢查碼不符，因此未安裝。",
        Key::DlUnreadable => "無法讀取下載的 {name}，因此未安裝。",
        Key::DlNoProgram => "下載的 {name} 中沒有 {program}，因此未安裝。",
        Key::DlNoSlice => "下載的 {name} 沒有適用於這台 Mac 的版本，因此未安裝。",
        Key::CompileStopped => "編譯已停止。",
        Key::CompileTimedOut => "編譯時間過長，已停止。",
        Key::CompilePrintsTooMuch => "編譯輸出的內容過多，已停止。文件可能陷入了無限迴圈。",
        Key::TooLongToPreview => "內容太長，無法預覽。",
        Key::NoPdf => "沒有產生 PDF。",
        Key::NoLatexEngine => "找不到 LaTeX 編譯引擎。請安裝 {tex}、TeX Live 或 Tectonic。",
        Key::TectonicBiberFile => {
            "這份文件的資料夾中有名為 tectonic-biber 的檔案，Tectonic 會把它當成程式執行。請重新命名或移除它，或改用其他編譯引擎編譯。"
        }
        Key::TectonicOffline => {
            "Tectonic 無法連線到它的伺服器，下載這份文件需要的 TeX 套件。請檢查網路連線後再編譯一次，或安裝 TeX Live（Mac 上為 MacTeX，Windows 上為 MiKTeX）。"
        }
        Key::BiblatexNote => {
            "搭配 Biber 的 biblatex 需要與內建 Tectonic 相符的 Biber，但 Spectrum 剛才無法下載。請在「記錄」中下載 Biber，或到「設定 › 編譯引擎 › LaTeX」下載，或安裝 TeX Live 或 MiKTeX。"
        }
        Key::BiblatexVersionNote => {
            "這份文件使用 biblatex，而 Tectonic 內附的 biblatex 需要的 biber 版本與已安裝的不同。請改用「自動」、pdfLaTeX 或 XeLaTeX 編譯。"
        }
        Key::TypstNotInstalled => "這台電腦上沒有安裝 Typst {version}。請下載它，或使用預設版本。",
        Key::TypstMissing => "這份 Spectrum 中沒有可用的 Typst。",
        Key::TypstFailed => "無法使用 Typst：{error}",
        Key::MainOutside => "主檔案「{name}」不在專案中。",
        Key::MainDash => "主檔案的名稱不能以「-」開頭。",
        Key::MainMissing => "主檔案「{name}」不存在。",
        Key::TexRootMissing => {
            "「{file}」中的「% !TEX root」指定了「{named}」，但它不是專案中的檔案。"
        }
        Key::BuildNotCleared => "無法清空建置資料夾 {path}：{error}",
        Key::BuildNotMade => "無法建立建置資料夾 {path}：{error}",
        Key::PandocMissing => "Markdown 需要 pandoc。請到「設定 › 編譯引擎 › Markdown」下載。",
        Key::PandocUnreadable => "pandoc 無法讀取這份 Markdown。",
        Key::IncludeMissing => "前置資料的 include: 指定了 {name}，但它不是專案中的檔案。",
        Key::CitationMissing => "參考書目中沒有引用 @{key} 的項目。",
        Key::LinkedFirst => "已先編譯 {file}，以取得它的交互參照。",
        Key::LinkedFailed => "{file} 未能編譯，因此指向它的參照可能顯示為 ??。",
        Key::StatusStarting => "正在開始⋯⋯",
        Key::StatusDownloadingOne => "正在下載 {name}⋯⋯（目前 1 個檔案）",
        Key::StatusDownloading => "正在下載 {name}⋯⋯（目前 {count} 個檔案）",
        Key::StatusDownloadingFirst => {
            "正在下載 {name}⋯⋯（目前 {count} 個檔案）。第一次編譯會下載所需的套件，之後就會很快。"
        }
        Key::StatusTexAgain => "正在再次執行 TeX",
        Key::StatusTex => "正在執行 TeX",
        Key::StatusRunning => "正在執行 {tool}",
        Key::StatusRunningRun => "正在執行 {tool}（第 {run} 次）",
        Key::StatusWriting => "正在寫入 PDF",
        Key::StatusMiktexInstalling => "MiKTeX 正在安裝套件⋯⋯",
        Key::StatusMiktexList => "MiKTeX 正在讀取套件清單⋯⋯",
        Key::StatusMiktexPackage => "MiKTeX 正在安裝 {package}⋯⋯",
        Key::PassStarting => "正在執行 {engine}，第 {pass} 遍：開始",
        Key::PassReading => "正在執行 {engine}，第 {pass} 遍：讀取 {file}",
        Key::PassReadingPage => "正在執行 {engine}，第 {pass} 遍：讀取 {file}，目前 1 頁",
        Key::PassReadingPages => "正在執行 {engine}，第 {pass} 遍：讀取 {file}，目前 {pages} 頁",
        Key::PassPage => "正在執行 {engine}，第 {pass} 遍：目前 1 頁",
        Key::PassPages => "正在執行 {engine}，第 {pass} 遍：目前 {pages} 頁",
        Key::CheckBroken => "已安裝但無法運作：{line}",
        Key::CheckBrokenBare => "已安裝但無法運作",
        Key::HintTexcountWindows => "隨附於 TeX Live",
        Key::HintTexcountMac => "隨附於 MacTeX（brew install --cask mactex-no-gui）",
        Key::HintTectonicWindows => "請從 tectonic-typesetting.github.io 安裝",
        Key::HintTexWindows => "請安裝 TeX Live 或 MiKTeX",
        Key::BiberForTectonic => "Tectonic 用的 Biber",
        Key::BiberOther => {
            "尚未下載。這台電腦上的 Biber 版本為 {other}，而內建 Tectonic 的 biblatex 需要 {wanted}。"
        }
        Key::NotDownloaded => "尚未下載",
        Key::DownloadBiber => {
            "請到「設定 › 編譯引擎 › LaTeX」下載 Biber {wanted}，供以內建 Tectonic 編譯的 biblatex 文件使用。"
        }
        Key::NoDdgs => "{python} 沒有安裝 ddgs。",
        Key::NoPython => "找不到 Python。",
        Key::InstallPython => "請安裝 Python 3，然後執行：python3 -m pip install ddgs",
        Key::SandboxUsing => {
            "Spectrum 的沙箱已阻止這次編譯使用 {things}。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網路。"
        }
        Key::SandboxNetwork => {
            "Spectrum 的沙箱已阻止這次編譯使用網路。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網路。"
        }
        Key::SandboxBoth => {
            "Spectrum 的沙箱已阻止這次編譯使用 {things} 及網路。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網路。"
        }
        Key::SandboxSomething => {
            "Spectrum 的沙箱已阻止這次編譯嘗試的某項操作。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網路。"
        }
        Key::ShellEscape => {
            "這份文件需要完整的 shell escape。Spectrum 以 TeX 的受限 shell escape 編譯，只會執行 TeX 本身少數幾個程式；信任這個專案即可開啟完整的 shell escape。"
        }
        Key::ShellEscapeRun => {
            "這份文件需要完整的 shell escape 才能執行 {commands}。Spectrum 以 TeX 的受限 shell escape 編譯，只會執行 TeX 本身少數幾個程式；信任這個專案即可開啟完整的 shell escape。"
        }
        Key::NotWritten => "TeX 沒有寫入建置資料夾以外的 {files}；若是受信任的專案則會寫入。",
        Key::TrustHint => {
            "如果這是你的專案，或你已確認它會做什麼，請在「編譯」選單中開啟「信任這個專案」，然後再編譯一次。"
        }
        Key::ListItem => "「{item}」",
        Key::ListSeparator => "、",
        Key::TypstPackageNote => {
            "Typst 會在文件第一次匯入某個套件時下載它。請連上網路後再編譯一次；之後就能離線使用。"
        }
        Key::TypstStoppedAfter => "typst 已在 {seconds} 秒後停止。",
        Key::PdfNotWritten => "無法寫入 PDF：{error}",
        Key::CjkEngine => "這次編譯使用了 {name}，因為中文、日文或韓文需要 XeLaTeX 或 LuaLaTeX。",
    })
}
