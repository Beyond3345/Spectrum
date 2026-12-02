//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::Cancel => "Cancel",
        Key::Undo => "Undo",
        Key::EscToClose => "Esc to close",
        Key::Choose => "Choose…",
        Key::MenuOptions => "{name} options",
        Key::SidebarFiles => "Files",
        Key::SidebarResearch => "Research",
        Key::SidebarTodos => "To-dos",
    }
}
