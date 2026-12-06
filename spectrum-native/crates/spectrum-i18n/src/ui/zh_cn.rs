//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Cancel => "取消",
        Key::Undo => "撤销",
        Key::EscToClose => "按 Esc 关闭",
        Key::Choose => "选择…",
        Key::MenuOptions => "“{name}”选项",
        Key::SidebarFiles => "文件",
        Key::SidebarResearch => "研究",
        Key::SidebarTodos => "待办事项",
    })
}
