//! 2.8's shortcut notation: parsing, one spelling per shortcut, labels, what can't be used, and
//! the GPUI keystrokes it means. `mac` picks the platform (⌘ or Ctrl for Mod).

use gpui::{Keystroke, OperatingSystem};

use super::{
    BTreeMap, FIXED_WORDS, ShortcutGroup, fixed_shortcuts, shortcut, shortcut_key, shortcut_label,
};
use spectrum_core::notices::keymap::Key as K;
use spectrum_core::{notice_fill, notice_locale, notice_text};
use spectrum_i18n::Message as _;

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
struct Parsed {
    command: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

/// The system GPUI reads a keystroke for.
pub(crate) fn os(mac: bool) -> OperatingSystem {
    if mac {
        OperatingSystem::Mac
    } else {
        OperatingSystem::Windows
    }
}

/// 2.8's `parse`: modifiers split on `-` (a last `-` is the key), a one-character key lowercased;
/// off a Mac Ctrl and Mod are one key.
fn parse(binding: &str, mac: bool) -> Option<Parsed> {
    if binding.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = binding.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '-' && i + 1 < chars.len() {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(*c);
        }
    }
    let key = current;
    let has = |name: &str| parts.iter().any(|p| p.eq_ignore_ascii_case(name));
    let mut parsed = Parsed {
        command: has("mod") || has("cmd") || has("meta"),
        ctrl: has("ctrl"),
        alt: has("alt"),
        shift: has("shift"),
        key: if key.chars().count() == 1 {
            key.to_lowercase()
        } else {
            key
        },
    };
    if !mac && parsed.ctrl {
        parsed.command = true;
        parsed.ctrl = false;
    }
    Some(parsed)
}

/// 2.8's `canonical`: one spelling per shortcut, for comparing and storing.
pub fn canonical(binding: &str, mac: bool) -> String {
    let Some(p) = parse(binding, mac) else {
        return String::new();
    };
    let mut out: Vec<&str> = Vec::new();
    for (on, name) in [
        (p.ctrl, "Ctrl"),
        (p.alt, "Alt"),
        (p.shift, "Shift"),
        (p.command, "Mod"),
    ] {
        if on {
            out.push(name);
        }
    }
    out.push(&p.key);
    out.join("-")
}

/// A key name as GPUI spells it.
fn gpui_key(key: &str) -> String {
    match key {
        "ArrowUp" => "up".into(),
        "ArrowDown" => "down".into(),
        "ArrowLeft" => "left".into(),
        "ArrowRight" => "right".into(),
        "PageUp" => "pageup".into(),
        "PageDown" => "pagedown".into(),
        _ => key.to_lowercase(),
    }
}

/// The GPUI keystrokes a binding means (`Shift-Mod-k` → `cmd-shift-k` on a Mac, `ctrl-shift-k`
/// elsewhere; keys pressed in turn are space separated), or `None` for `''` or one GPUI can't read.
pub fn to_keystrokes(binding: &str, mac: bool) -> Option<String> {
    let strokes: Option<Vec<String>> = binding
        .split(' ')
        .map(|one| {
            let p = parse(one, mac)?;
            let mut out = String::new();
            for (on, name) in [
                (p.ctrl, "ctrl-"),
                (p.alt, "alt-"),
                (p.shift, "shift-"),
                (p.command, if mac { "cmd-" } else { "ctrl-" }),
            ] {
                if on {
                    out.push_str(name);
                }
            }
            out.push_str(&gpui_key(&p.key));
            let valid = Keystroke::parse_with_os(&out, os(mac)).is_ok();
            valid.then_some(out)
        })
        .collect();
    strokes.filter(|s| !s.is_empty()).map(|s| s.join(" "))
}

/// 2.8's `shortcutFromEvent` for a GPUI keystroke: what a key press records in Settings, or
/// `None` for a lone modifier. Off a Mac a press with the Windows key is the system's.
pub fn from_keystroke(keystroke: &Keystroke, mac: bool) -> Option<String> {
    let m = keystroke.modifiers;
    if keystroke.is_modifier_key() || (!mac && m.platform) {
        return None;
    }
    let key = match keystroke.key.as_str() {
        "up" => "ArrowUp".to_owned(),
        "down" => "ArrowDown".to_owned(),
        "left" => "ArrowLeft".to_owned(),
        "right" => "ArrowRight".to_owned(),
        "pageup" => "PageUp".to_owned(),
        "pagedown" => "PageDown".to_owned(),
        k if k.chars().count() == 1 => k.to_owned(),
        k if k.starts_with('f') && k[1..].parse::<u8>().is_ok() => k.to_uppercase(),
        k => {
            let mut c = k.chars();
            c.next()
                .map(|first| first.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        }
    };
    let command = if mac { m.platform } else { m.control };
    let ctrl = mac && m.control;
    let mut out: Vec<&str> = Vec::new();
    for (on, name) in [
        (ctrl, "Ctrl"),
        (m.alt, "Alt"),
        (m.shift, "Shift"),
        (command, "Mod"),
    ] {
        if on {
            out.push(name);
        }
    }
    out.push(&key);
    Some(out.join("-"))
}

/// Shortcuts the system or the clipboard keep for themselves (2.8's `RESERVED`).
fn reserved(mac: bool) -> Vec<&'static str> {
    let mut keys: Vec<&str> = if mac {
        vec!["Mod-q", "Mod-w", "Mod-h", "Mod-m", "Mod-Tab"]
    } else {
        // Ctrl-Space switches some Windows input methods on and off
        vec!["Alt-F4", "Alt-Space"]
    };
    keys.extend(["Mod-Space", "Mod-c", "Mod-v", "Mod-x", "Mod-a"]);
    keys
}

/// Keys a canvas answers to itself, which a diagram shortcut can't take.
const CANVAS_KEYS: &[&str] = &[
    "r",
    "Shift-r",
    "x",
    "y",
    "Space",
    "Escape",
    "Enter",
    "Backspace",
    "Delete",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Shift-ArrowUp",
    "Shift-ArrowDown",
    "Shift-ArrowLeft",
    "Shift-ArrowRight",
    "Mod-a",
    "Mod-c",
    "Mod-x",
    "Mod-v",
    "Mod-d",
    "Mod-z",
    "Shift-Mod-z",
    "Mod-y",
];

/// Tool keys one canvas answers together, which can't share a key.
const SAME_CANVAS: [[&str; 2]; 2] = [
    ["diagramMember", "diagramTruss"],
    ["diagramPoint", "diagramVector"],
];

/// 2.8's `shortcutProblem`: why a recorded key can't be used for shortcut `id`, or `None`; in the UI's
/// language.
/// `overrides` are Settings' shortcuts, for the other tool keys on the same canvas.
pub fn shortcut_problem(
    binding: &str,
    id: &str,
    overrides: &BTreeMap<String, String>,
    mac: bool,
) -> Option<String> {
    let p = parse(binding, mac)?;
    let key = canonical(binding, mac);
    let shown = format_shortcut(binding, mac);
    let locale = notice_locale();
    if shortcut(id).is_some_and(|s| s.group == ShortcutGroup::Diagram) {
        if CANVAS_KEYS.iter().any(|k| canonical(k, mac) == key) {
            return Some(notice_fill(K::KeptByCanvas, &[("shortcut", &shown)]));
        }
        let other = SAME_CANVAS
            .iter()
            .find(|ids| ids.contains(&id))?
            .iter()
            .find(|o| **o != id && canonical(&shortcut_key(overrides, o, mac), mac) == key)?;
        let label = shortcut_label(shortcut(other)?, locale);
        // the tool after its studio ("Structures: draw a member")
        let what = label.rsplit([':', '：']).next().unwrap_or(label).trim();
        return Some(notice_fill(
            K::UsedOnCanvas,
            &[("shortcut", &shown), ("what", &what)],
        ));
    }
    let os = if mac { "macOS" } else { "Windows" };
    if reserved(mac).iter().any(|k| canonical(k, mac) == key) {
        return Some(notice_fill(
            K::KeptBySystem,
            &[("shortcut", &shown), ("system", &os)],
        ));
    }
    if let Some(i) = fixed_shortcuts(mac)
        .iter()
        .position(|(_, k)| canonical(k, mac) == key)
    {
        let what = FIXED_WORDS[i].text(locale).to_lowercase();
        return Some(notice_fill(
            K::KeptFor,
            &[("shortcut", &shown), ("what", &what)],
        ));
    }
    let function_key = p
        .key
        .strip_prefix('F')
        .is_some_and(|n| n.parse::<u8>().is_ok());
    if !p.command && !p.ctrl && !p.alt && !function_key {
        return Some(
            notice_text(if mac {
                K::NeedsModifierMac
            } else {
                K::NeedsModifierWindows
            })
            .to_owned(),
        );
    }
    None
}

/// 2.8's `formatShortcut`: ⌃⌥⇧⌘K on a Mac, Ctrl+Alt+Shift+K elsewhere; keys pressed in turn
/// (`Escape Tab`) as "⎋, then ⇥".
pub fn format_shortcut(binding: &str, mac: bool) -> String {
    if binding.contains(' ') {
        return binding
            .split(' ')
            .map(|b| format_shortcut(b, mac))
            .collect::<Vec<_>>()
            .join(notice_text(K::Then));
    }
    let Some(p) = parse(binding, mac) else {
        return String::new();
    };
    let symbol = match p.key.as_str() {
        "ArrowUp" => Some("↑"),
        "ArrowDown" => Some("↓"),
        "ArrowLeft" => Some("←"),
        "ArrowRight" => Some("→"),
        "Enter" => Some("↩"),
        "Backspace" => Some("⌫"),
        "Delete" => Some("⌦"),
        "Escape" => Some("⎋"),
        "Tab" => Some("⇥"),
        "Space" => Some("Space"),
        "PageUp" => Some("⇞"),
        "PageDown" => Some("⇟"),
        "Home" => Some("↖"),
        "End" => Some("↘"),
        _ => None,
    }
    .filter(|_| mac || p.key.starts_with("Arrow"));
    let key = symbol.map_or_else(
        || {
            if p.key.chars().count() == 1 {
                p.key.to_uppercase()
            } else {
                p.key.clone()
            }
        },
        str::to_owned,
    );
    if mac {
        let mut out = String::new();
        for (on, sign) in [
            (p.ctrl, '⌃'),
            (p.alt, '⌥'),
            (p.shift, '⇧'),
            (p.command, '⌘'),
        ] {
            if on {
                out.push(sign);
            }
        }
        return out + &key;
    }
    let mut out: Vec<&str> = Vec::new();
    for (on, name) in [(p.command, "Ctrl"), (p.alt, "Alt"), (p.shift, "Shift")] {
        if on {
            out.push(name);
        }
    }
    out.push(&key);
    out.join("+")
}
