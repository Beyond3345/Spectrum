//! Settings › Shortcuts (and the composer's tool keys): 2e's table by group, each key a button that
//! records the next keys pressed. Escape cancels, Delete or Backspace removes; a key the system or a
//! fixed shortcut keeps is refused with 2.8's message, and two shortcuts on one key are marked.

use super::SettingsView;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px,
};
use spectrum_editor::keymap::{
    SHORTCUTS, ShortcutGroup, canonical, fixed_shortcuts, format_shortcut, from_keystroke,
    shortcut, shortcut_key, shortcut_problem,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, key_tag, setting_heading, setting_row};
use std::collections::BTreeMap;

const MAC: bool = cfg!(target_os = "macos");

/// What a recorded binding does to the overrides: `None` removes the override (back to the default).
pub(crate) fn record(
    overrides: &BTreeMap<String, String>,
    id: &str,
    binding: &str,
    mac: bool,
) -> Result<Option<String>, String> {
    if !binding.is_empty()
        && let Some(problem) = shortcut_problem(binding, id, overrides, mac)
    {
        return Err(problem);
    }
    let default = shortcut(id).map(|s| s.default_key(mac)).unwrap_or_default();
    Ok((canonical(binding, mac) != canonical(default, mac)
        || binding.is_empty() != default.is_empty())
    .then(|| binding.to_owned()))
}

/// The other shortcut on the same key as `id`, if any (the composer's keys apart from the rest).
pub(crate) fn clash(
    overrides: &BTreeMap<String, String>,
    id: &str,
    mac: bool,
) -> Option<&'static str> {
    let me = shortcut(id)?;
    let key = canonical(&shortcut_key(overrides, id, mac), mac);
    if key.is_empty() {
        return None;
    }
    SHORTCUTS
        .iter()
        .find(|s| {
            s.id != id
                && (s.group == ShortcutGroup::Diagram) == (me.group == ShortcutGroup::Diagram)
                && canonical(&shortcut_key(overrides, s.id, mac), mac) == key
        })
        .map(|s| s.label)
}

impl SettingsView {
    fn start_recording(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.state.recording = Some(id);
        self.state.record_problem = None;
        let this = cx.entity().downgrade();
        self.state.recorder = Some(cx.intercept_keystrokes(move |event, _, cx| {
            let keystroke = event.keystroke.clone();
            let plain = !keystroke.modifiers.modified();
            let handled = this
                .update(cx, |this, cx| {
                    let Some(id) = this.state.recording else {
                        return false;
                    };
                    let binding = match keystroke.key.as_str() {
                        "escape" if plain => {
                            this.stop_recording(cx);
                            return true;
                        }
                        "backspace" | "delete" if plain => Some(String::new()),
                        _ => from_keystroke(&keystroke, MAC),
                    };
                    let Some(binding) = binding else {
                        return true;
                    };
                    match record(&this.settings.shortcuts, id, &binding, MAC) {
                        Err(problem) => {
                            this.state.record_problem = Some((id.to_owned(), problem));
                            cx.notify();
                        }
                        Ok(value) => {
                            this.change(
                                move |s| match &value {
                                    Some(v) => {
                                        s.shortcuts.insert(id.to_owned(), v.clone());
                                    }
                                    None => {
                                        s.shortcuts.remove(id);
                                    }
                                },
                                cx,
                            );
                            this.stop_recording(cx);
                        }
                    }
                    true
                })
                .unwrap_or(false);
            if handled {
                cx.stop_propagation();
            }
        }));
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.state.recording = None;
        self.state.recorder = None;
        cx.notify();
    }

    pub(super) fn shortcuts_section(
        &mut self,
        tool_keys: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let groups: &[ShortcutGroup] = if tool_keys {
            &[ShortcutGroup::Diagram]
        } else {
            &[
                ShortcutGroup::Editing,
                ShortcutGroup::Selection,
                ShortcutGroup::Folding,
                ShortcutGroup::Pdf,
                ShortcutGroup::App,
            ]
        };
        let overrides = self.settings.shortcuts.clone();
        let mut out = div().flex().flex_col();
        if !tool_keys {
            out = out.child(setting_row(
                theme,
                "Keyboard shortcuts",
                "Click a shortcut and press the new keys. Delete removes it; Escape cancels.",
                false,
                PillButton::secondary("shortcuts-restore", "Restore all defaults")
                    .disabled(overrides.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change(|s| s.shortcuts.clear(), cx);
                    })),
            ));
        }
        for group in groups {
            if !tool_keys {
                out = out.child(setting_heading(theme, group.label()));
            }
            for s in SHORTCUTS.iter().filter(|s| s.group == *group) {
                let id = s.id;
                let key = shortcut_key(&overrides, id, MAC);
                let recording = self.state.recording == Some(id);
                let shown: SharedString = if recording {
                    "Press keys…".into()
                } else if key.is_empty() {
                    "None".into()
                } else {
                    format_shortcut(&key, MAC).into()
                };
                let note = match &self.state.record_problem {
                    Some((pid, problem)) if pid == id && recording => problem.clone(),
                    _ => clash(&overrides, id, MAC)
                        .map(|other| format!("Also used for {other}"))
                        .unwrap_or_default(),
                };
                let changed = overrides.contains_key(id);
                let hover = theme.bg_hover;
                let chip = div()
                    .id(SharedString::from(format!("shortcut-{id}")))
                    .min_w(px(72.))
                    .px(px(8.))
                    .py(px(3.))
                    .flex()
                    .justify_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if recording {
                        theme.accent
                    } else {
                        theme.border_strong
                    })
                    .bg(if recording {
                        theme.accent_soft
                    } else {
                        theme.bg_panel
                    })
                    .text_size(px(12.))
                    .text_color(if key.is_empty() {
                        theme.text_tertiary
                    } else {
                        theme.text
                    })
                    .font_weight(if changed {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .cursor_pointer()
                    .hover(move |st| st.bg(hover))
                    .child(shown)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.state.recording == Some(id) {
                            this.stop_recording(cx);
                        } else {
                            this.start_recording(id, cx);
                        }
                    }));
                let label = if tool_keys {
                    s.label.rsplit(": ").next().unwrap_or(s.label)
                } else {
                    s.label
                };
                // a clash or a refusal is said in words under the label, and the row is tinted
                let flagged = !note.is_empty();
                out = out.child(setting_row(theme, label, note, flagged, chip));
            }
        }
        if !tool_keys {
            out = out.child(setting_heading(theme, "Fixed"));
            for (label, key) in fixed_shortcuts(MAC) {
                out = out.child(setting_row(
                    theme,
                    label,
                    "",
                    false,
                    key_tag(theme, format_shortcut(key, MAC)),
                ));
            }
        }
        out.into_any_element()
    }
}
