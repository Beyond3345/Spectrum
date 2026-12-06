//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::KeptByCanvas => "{shortcut} 已由画布保留。",
        Key::UsedOnCanvas => "{shortcut} 在同一个画布上已用于 {what}。",
        Key::KeptBySystem => "{shortcut} 已由 {system} 保留。",
        Key::KeptFor => "{shortcut} 已保留给“{what}”。",
        Key::NeedsModifierMac => "请加上 ⌘、⌃ 或 ⌥，让这个按键仍可用来输入文字。",
        Key::NeedsModifierWindows => "请加上 Ctrl 或 Alt，让这个按键仍可用来输入文字。",
        Key::Then => "，然后 ",
    })
}
