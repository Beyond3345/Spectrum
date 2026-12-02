//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Cancel => "取消",
        Key::Undo => "復原",
        Key::EscToClose => "按 Esc 關閉",
        Key::Choose => "選擇⋯",
        Key::MenuOptions => "「{name}」選項",
        Key::SidebarFiles => "檔案",
        Key::SidebarResearch => "研究",
        Key::SidebarTodos => "待辦事項",
    })
}
