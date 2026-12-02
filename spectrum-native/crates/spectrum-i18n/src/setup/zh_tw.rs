//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::WindowTitle => "Spectrum 安裝程式",
        // Segoe UI has no Chinese; Windows' Traditional Chinese UI face
        Key::Font => "Microsoft JhengHei UI",
        Key::InstallFolder => "安裝資料夾",
        Key::Browse => "瀏覽⋯",
        Key::DesktopShortcut => "桌面捷徑",
        Key::StartMenu => "開始功能表",
        Key::Associations => "關聯 .tex / .typ 檔案",
        Key::RemoveData => "一併移除 Spectrum 的設定與快取",
        Key::Install => "安裝",
        Key::UpdateTo => "更新至 {version}",
        Key::Repair => "修復",
        Key::Uninstall => "解除安裝",
        Key::Back => "返回",
        Key::Close => "關閉",
        Key::SubtitleInstall => "安裝 Spectrum v{version}（Native Rust + GPUI）",
        Key::SubtitleUpdateFrom => "偵測到更新：v{old} → v{new}（Native Rust + GPUI）",
        Key::SubtitleUpdate => "將 Spectrum 更新至 v{version}（Native Rust + GPUI）",
        Key::SubtitleRepair => "還原 Spectrum 已安裝的檔案",
        Key::SubtitleUninstall => "從這個 Windows 帳號移除 Spectrum",
        Key::Installing => "正在安裝 Spectrum⋯",
        Key::Updating => "正在更新 Spectrum⋯",
        Key::Repairing => "正在修復 Spectrum⋯",
        Key::Uninstalling => "正在解除安裝 Spectrum⋯",
        Key::Ready => "Spectrum 已就緒。",
        Key::CouldNotStart => "安裝程式無法啟動。",
        Key::CouldNotFinish => "安裝程式無法完成。",
        Key::StoppedUnexpectedly => "安裝程式意外停止",
        Key::StillOpen => "Spectrum 仍在執行。請先結束它，再重新執行安裝程式。",
        Key::Occupied => "請選擇 Spectrum 專用的安裝資料夾。「{path}」裡已有其他檔案。",
        Key::WrongDirectory => "Spectrum 已安裝在「{path}」。請使用該資料夾進行修復或更新。",
        Key::Missing => "在「{path}」找不到已安裝的 Spectrum。",
        Key::Incomplete => "安裝套件裡沒有 spectrum.exe。",
        Key::Reserved => "安裝套件含有安裝程式保留的檔案：{name}",
        Key::ProtectedData => {
            "無法移除「{path}」裡的應用程式資料，因為其中有專案或重新導向的資料夾。"
        }
        Key::Busy => "另一個 Spectrum 安裝程式正在執行。",
        Key::PayloadHeader => "安裝程式的 Spectrum 安裝套件標頭無效或遺失",
        Key::PayloadFormat => "安裝程式使用不支援的安裝套件格式",
        Key::PayloadBounds => "Spectrum 安裝套件的範圍無效",
        Key::PayloadChecksum => "Spectrum 安裝套件未通過 SHA-256 驗證",
        Key::PayloadUnsafe => "Spectrum 安裝套件含有不安全的項目：{entry}",
    })
}
