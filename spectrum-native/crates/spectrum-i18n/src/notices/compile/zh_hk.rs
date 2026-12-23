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
        Key::TectonicOffline => Some(
            "Tectonic 無法連線到它的伺服器，下載這份文件需要的 TeX 套件。請檢查網絡連線後再編譯一次，或安裝 TeX Live（Mac 上為 MacTeX，Windows 上為 MiKTeX）。",
        ),
        Key::BiblatexNote => Some(
            "搭配 Biber 的 biblatex 需要與內置 Tectonic 相符的 Biber，但 Spectrum 剛才無法下載。請在「記錄」中下載 Biber，或到「設定 › 編譯引擎 › LaTeX」下載，或安裝 TeX Live 或 MiKTeX。",
        ),
        Key::TexRootMissing => {
            Some("「{file}」中的「% !TEX root」指定了「{named}」，但它不是項目中的檔案。")
        }
        Key::BiberOther => Some(
            "尚未下載。這台電腦上的 Biber 版本為 {other}，而內置 Tectonic 的 biblatex 需要 {wanted}。",
        ),
        Key::DownloadBiber => Some(
            "請到「設定 › 編譯引擎 › LaTeX」下載 Biber {wanted}，供以內置 Tectonic 編譯的 biblatex 文件使用。",
        ),
        Key::SandboxUsing => Some(
            "Spectrum 的沙箱已阻止這次編譯使用 {things}。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網絡。",
        ),
        Key::SandboxNetwork => Some(
            "Spectrum 的沙箱已阻止這次編譯使用網絡。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網絡。",
        ),
        Key::SandboxBoth => Some(
            "Spectrum 的沙箱已阻止這次編譯使用 {things} 及網絡。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網絡。",
        ),
        Key::SandboxSomething => Some(
            "Spectrum 的沙箱已阻止這次編譯嘗試的某項操作。編譯只能寫入自己的建置檔案、只能執行 TeX 本身的程式，而且不能使用網絡。",
        ),
        Key::ShellEscape => Some(
            "這份文件需要完整的 shell escape。Spectrum 以 TeX 的受限 shell escape 編譯，只會執行 TeX 本身少數幾個程式；信任這個項目即可開啟完整的 shell escape。",
        ),
        Key::ShellEscapeRun => Some(
            "這份文件需要完整的 shell escape 才能執行 {commands}。Spectrum 以 TeX 的受限 shell escape 編譯，只會執行 TeX 本身少數幾個程式；信任這個項目即可開啟完整的 shell escape。",
        ),
        Key::TrustHint => Some(
            "如果這是你的項目，或你已確認它會做什麼，請在「編譯」選單中開啟「信任這個項目」，然後再編譯一次。",
        ),
        Key::TypstPackageNote => Some(
            "Typst 會在文件第一次匯入某個套件時下載它。請連上網絡後再編譯一次；之後就能離線使用。",
        ),
        _ => None,
    }
}
