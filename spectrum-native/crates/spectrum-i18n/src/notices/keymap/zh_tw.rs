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
        Key::KeptByCanvas => "{shortcut} 已由畫布保留。",
        Key::UsedOnCanvas => "{shortcut} 在同一個畫布上已用於 {what}。",
        Key::KeptBySystem => "{shortcut} 已由 {system} 保留。",
        Key::KeptFor => "{shortcut} 已保留給「{what}」。",
        Key::NeedsModifierMac => "請加上 ⌘、⌃ 或 ⌥，讓這個按鍵仍可用來輸入文字。",
        Key::NeedsModifierWindows => "請加上 Ctrl 或 Alt，讓這個按鍵仍可用來輸入文字。",
        Key::Then => "，然後 ",
    })
}
