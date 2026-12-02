//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::AboutSpectrum => "關於 Spectrum",
        Key::CheckForUpdates => "檢查更新項目⋯",
        Key::Settings => "設定⋯",
        Key::Services => "服務",
        Key::HideSpectrum => "隱藏 Spectrum",
        Key::HideOthers => "隱藏其他",
        Key::ShowAll => "顯示全部",
        Key::QuitSpectrum => "結束 Spectrum",
        Key::FileMenu => "檔案",
        Key::NewProject => "新增專案⋯",
        Key::NewFile => "新增檔案⋯",
        Key::Save => "儲存",
        Key::CloseTab => "關閉標籤頁",
        Key::ShowProjects => "顯示專案",
        Key::EditMenu => "編輯",
        Key::Undo => "復原",
        Key::Redo => "重做",
        Key::Cut => "剪下",
        Key::Copy => "複製",
        Key::Paste => "貼上",
        Key::SelectAll => "全選",
        Key::ViewMenu => "顯示方式",
        Key::CommandPalette => "指令面板⋯",
        Key::ShowEditorOnly => "只顯示編輯器",
        Key::ShowEditorAndPdf => "顯示編輯器與 PDF",
        Key::ShowPdfOnly => "只顯示 PDF",
        Key::ToggleSidebar => "顯示或隱藏側邊欄",
        Key::ToggleTools => "顯示或隱藏工具",
        Key::ToggleFullScreen => "進入或離開全螢幕",
        Key::WindowMenu => "視窗",
        Key::Minimise => "縮到最小",
        Key::Zoom => "縮放",
        Key::BackTo => "回到「{name}」",
    })
}
