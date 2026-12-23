use super::*;
use gpui::Keystroke;

/// A JavaScript single-quoted string starting at `s`, unescaped, and what follows it.
fn js_string(s: &str) -> (String, &str) {
    let mut out = String::new();
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                if let Some((_, next)) = chars.next() {
                    out.push(next);
                }
            }
            '\'' => return (out, &s[i + 1..]),
            _ => out.push(c),
        }
    }
    (out, "")
}

fn field<'a>(line: &'a str, name: &str) -> &'a str {
    let at = line.find(&format!("{name}: ")).unwrap() + name.len() + 2;
    &line[at..]
}

/// 2.8's `SHORTCUTS`, read from its snapshotted source: `(id, label, group, mac key, other key)`.
fn shortcuts_ts() -> Vec<(String, String, String, String, String)> {
    let source = include_str!("shortcuts_2_8.ts");
    let start = source.find("export const SHORTCUTS").unwrap();
    let end = start + source[start..].find("\n];").unwrap();
    source[start..end]
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("{ id: '"))
        .map(|line| {
            let (id, _) = js_string(field(line, "id"));
            let (label, _) = js_string(field(line, "label"));
            let (group, _) = js_string(field(line, "group"));
            let key = field(line, "key");
            let (mac, other) = if let Some(choice) = key.strip_prefix("IS_MAC ? ") {
                let (mac, rest) = js_string(choice);
                let (other, _) = js_string(rest.trim_start_matches(" : "));
                (mac, other)
            } else {
                let (key, _) = js_string(key);
                (key.clone(), key)
            };
            (id, label, group, mac, other)
        })
        .collect()
}

/// The table is 2.8's exactly: same ids in the same order, labels, groups and the default key on
/// each platform (2.8's Windows choices: ⇧⌥P to preview a figure, Ctrl-Shift-[ ] to fold).
#[test]
fn the_table_is_2_8s() {
    let theirs = shortcuts_ts();
    assert_eq!(theirs.len(), SHORTCUTS.len());
    for (s, (id, label, group, mac, other)) in SHORTCUTS.iter().zip(&theirs) {
        assert_eq!(s.id, id);
        assert_eq!(s.label, label, "{id}");
        assert_eq!(
            s.group.label(),
            if group == "PDF" { "PDF" } else { group },
            "{id}"
        );
        assert_eq!(s.mac, mac, "{id}");
        assert_eq!(s.other, other, "{id}");
        assert_eq!(
            s.action.is_none(),
            s.group == ShortcutGroup::Diagram,
            "{id}"
        );
    }
    assert_eq!(
        shortcut("previewFigure").unwrap().default_key(false),
        "Shift-Alt-p"
    );
}

/// Every default reads as GPUI keystrokes on both platforms, and the two never collide within a
/// context (the Diagram keys aren't bound: the canvas reads them).
#[test]
fn defaults_become_gpui_keys_without_clashes() {
    for mac in [true, false] {
        let mut seen = HashSet::new();
        for s in SHORTCUTS.iter().filter(|s| s.action.is_some()) {
            let keys = to_keystrokes(s.default_key(mac), mac)
                .unwrap_or_else(|| panic!("{} mac={mac}", s.id));
            for context in s.contexts {
                assert!(seen.insert((keys.clone(), *context)), "{} clashes", s.id);
            }
        }
    }
    let k = |b, mac| to_keystrokes(b, mac).unwrap();
    assert_eq!(k("Shift-Mod-k", true), "shift-cmd-k");
    assert_eq!(k("Shift-Mod-k", false), "shift-ctrl-k");
    assert_eq!(k("Mod--", true), "cmd--");
    assert_eq!(k("Alt-ArrowUp", false), "alt-up");
    assert_eq!(k("Ctrl-g", true), "ctrl-g");
    assert_eq!(
        k("Ctrl-Alt-[", false),
        "alt-ctrl-[",
        "off a Mac Ctrl is Mod"
    );
    assert_eq!(k("Mod-Enter", true), "cmd-enter");
    assert_eq!(k("Shift-Mod-\\", true), "shift-cmd-\\");
    assert_eq!(k("Escape Tab", true), "escape tab");
    assert_eq!(k("F3", false), "f3");
    assert_eq!(to_keystrokes("", true), None);
}

#[test]
fn canonical_spelling_and_labels_follow_2_8() {
    assert_eq!(canonical("Mod-Shift-K", true), "Shift-Mod-k");
    assert_eq!(canonical("Cmd-Alt-p", true), "Alt-Mod-p");
    assert_eq!(canonical("Ctrl-Shift-[", false), "Shift-Mod-[");
    assert_eq!(canonical("Ctrl-Shift-[", true), "Ctrl-Shift-[");
    assert_eq!(canonical("", true), "");
    assert_eq!(format_shortcut("Shift-Mod-Enter", true), "⇧⌘↩");
    assert_eq!(
        format_shortcut("Shift-Mod-Enter", false),
        "Ctrl+Shift+Enter"
    );
    assert_eq!(format_shortcut("Ctrl-Alt-[", true), "⌃⌥[");
    assert_eq!(format_shortcut("Alt-ArrowUp", false), "Alt+↑");
    assert_eq!(format_shortcut("Escape Tab", true), "⎋, then ⇥");
    assert_eq!(format_shortcut("Escape Tab", false), "Escape, then Tab");
    assert_eq!(format_shortcut(SHORTCUTS[0].mac, true), "⌘]");
}

/// 2.8's `shortcutProblem` messages.
#[test]
fn problems_are_explained_as_2_8_did() {
    let none = BTreeMap::new();
    let p = |b, id, mac| shortcut_problem(b, id, &none, mac);
    assert_eq!(p("Mod-q", "compile", true).unwrap(), "⌘Q is kept by macOS.");
    assert_eq!(
        p("Alt-F4", "compile", false).unwrap(),
        "Alt+F4 is kept by Windows."
    );
    assert_eq!(
        p("Mod-c", "compile", false).unwrap(),
        "Ctrl+C is kept by Windows."
    );
    assert_eq!(
        p("Mod-f", "compile", true).unwrap(),
        "⌘F is kept for find and replace."
    );
    assert_eq!(
        p("Mod-y", "compile", false).unwrap(),
        "Ctrl+Y is kept for redo."
    );
    assert_eq!(
        p("Shift-k", "compile", true).unwrap(),
        "Add ⌘, ⌃ or ⌥ so the key can still be typed."
    );
    assert_eq!(p("F5", "compile", false), None);
    assert_eq!(p("Mod-u", "compile", true), None);
    assert_eq!(p("", "compile", true), None);
    assert_eq!(
        p("x", "diagramWire", true).unwrap(),
        "X is kept by the canvas."
    );
    assert_eq!(
        p("t", "diagramMember", true).unwrap(),
        "T is used to draw a truss bar on the same canvas."
    );
    assert_eq!(
        p("q", "diagramWire", true),
        None,
        "a plain key is fine on a canvas"
    );
    let moved = BTreeMap::from([("diagramTruss".to_owned(), "k".to_owned())]);
    assert_eq!(shortcut_problem("t", "diagramMember", &moved, true), None);
}

#[test]
fn overrides_replace_or_remove_a_default() {
    let overrides = BTreeMap::from([
        ("compile".to_owned(), "Mod-r".to_owned()),
        ("bold".to_owned(), String::new()),
    ]);
    assert_eq!(shortcut_key(&overrides, "compile", true), "Mod-r");
    assert_eq!(shortcut_key(&overrides, "bold", true), "");
    assert_eq!(shortcut_key(&overrides, "save", false), "Mod-s");
    assert_eq!(shortcut_key(&overrides, "nonsense", false), "");
}

#[test]
fn a_key_press_records_as_2_8_wrote_it() {
    let rec = |k: &str, mac| {
        from_keystroke(
            &Keystroke::parse_with_os(k, notation::os(mac)).unwrap(),
            mac,
        )
    };
    assert_eq!(rec("cmd-shift-k", true).unwrap(), "Shift-Mod-k");
    assert_eq!(rec("ctrl-shift-k", false).unwrap(), "Shift-Mod-k");
    assert_eq!(rec("ctrl-alt-[", true).unwrap(), "Ctrl-Alt-[");
    assert_eq!(rec("alt-up", false).unwrap(), "Alt-ArrowUp");
    assert_eq!(rec("f3", false).unwrap(), "F3");
    assert_eq!(rec("cmd-enter", true).unwrap(), "Mod-Enter");
    assert_eq!(rec("cmd-k", false), None, "the Windows key is the system's");
    for s in SHORTCUTS {
        for mac in [true, false] {
            let key = s.default_key(mac);
            let gpui = to_keystrokes(key, mac).unwrap();
            let back = from_keystroke(
                &Keystroke::parse_with_os(&gpui, notation::os(mac)).unwrap(),
                mac,
            )
            .unwrap();
            assert_eq!(canonical(&back, mac), canonical(key, mac), "{}", s.id);
        }
    }
}

gpui::actions!(spectrum, [ToggleAssistant]);

/// The editor's own keys (⌃K, ⌃T…) answer nearer the cursor than the workspace's, so a key the person chose
/// for the workspace is bound in the editor as well.
#[gpui::test]
fn a_chosen_key_wins_over_the_editors_own(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        let in_editor = |overrides: &BTreeMap<String, String>| {
            shortcut_bindings(overrides, cx).iter().any(|b| {
                b.action().name() == "spectrum::ToggleAssistant"
                    && b.predicate().is_some_and(|p| p.to_string() == "Editor")
            })
        };
        assert!(!in_editor(&BTreeMap::new()));
        assert!(in_editor(&BTreeMap::from([(
            "assistant".to_owned(),
            "Ctrl-k".to_owned()
        )])));
    });
}
