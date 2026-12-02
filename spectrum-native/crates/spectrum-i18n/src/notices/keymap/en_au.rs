//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::KeptByCanvas => "{shortcut} is kept by the canvas.",
        Key::UsedOnCanvas => "{shortcut} is used to {what} on the same canvas.",
        Key::KeptBySystem => "{shortcut} is kept by {system}.",
        Key::KeptFor => "{shortcut} is kept for {what}.",
        Key::NeedsModifierMac => "Add ⌘, ⌃ or ⌥ so the key can still be typed.",
        Key::NeedsModifierWindows => "Add Ctrl or Alt so the key can still be typed.",
        Key::Then => ", then ",
    }
}
