// Session 11f's plan audit: each audited screen at its narrowest (the 860 × 520 window, the sidebar
// at 200 px, the editor pane at 280 px), light and dark, to look for anything clipped or overlapping.

use super::{
    AppPaths, ColourStyle, EDITOR_WIDTH, LATEX, Path, ThemeMode, VisualTestAppContext,
    editor_input_snapshots, language_snapshots, open_shell, open_shell_sized, save, set_theme,
    settle,
};

/// The audit alone (`SPECTRUM_SNAPSHOT_ONLY=audit`): the default-width pictures the full run takes in
/// its first loop, then the narrow sweep.
pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path, project: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        editor_input_snapshots(cx, suffix);
        language_snapshots(cx, suffix);
        let (window, _) = open_shell(cx, paths.clone());
        save(cx, window, &format!("home-{suffix}"));
        let (window, shell) = open_shell(cx, paths.clone());
        cx.update_window(window.into(), |_, window, cx| {
            shell.update(cx, |s, cx| s.open_project(project.to_path_buf(), window, cx));
        })
        .unwrap();
        save(cx, window, &format!("workspace-{suffix}"));
        cx.simulate_keystrokes(window.into(), "cmd-shift-p");
        save(cx, window, &format!("palette-{suffix}"));
    }
    narrow(cx, paths, dir);
}

/// The workspace, its Tools panel and Assistant, and the palette at the smallest window with the
/// sidebar at its minimum; the editor's popovers at the editor pane's minimum.
pub(super) fn narrow(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use futures::StreamExt as _;
    use spectrum_ai::StreamEvent;
    use spectrum_ai::assistant::{Ask, QuickAction};
    spectrum_app::runtime::init().unwrap();
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        let root = dir.join(format!("narrow-{suffix}")).join("thesis-2026");
        for (rel, text) in [
            ("main.tex", LATEX),
            ("refs.bib", "@book{knuth84, title={The TeXbook}}\n"),
            ("chapters/a-rather-long-chapter-name-for-the-sweep.tex", "Text.\n"),
        ] {
            let file = root.join(rel);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let (window, shell) = open_shell_sized(cx, paths.clone(), 860., 520.);
        cx.update_window(window.into(), |_, window, cx| {
            shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
        })
        .unwrap();
        settle(cx);
        let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
        cx.update_window(window.into(), |_, window, cx| {
            workspace.update(cx, |w, cx| {
                w.open(Path::new("main.tex"), window, cx);
                w.set_expanded(Path::new("chapters"), true, cx);
                w.set_sidebar_width(200., window, cx);
            });
        })
        .unwrap();
        save(cx, window, &format!("workspace-narrow-{suffix}"));

        cx.update(|cx| workspace.update(cx, |w, cx| w.set_tools_open(true, cx)));
        save(cx, window, &format!("tools-narrow-{suffix}"));
        cx.update(|cx| workspace.update(cx, |w, cx| w.set_tools_open(false, cx)));

        // the Assistant with a question and a short answer
        let sender = std::rc::Rc::new(std::cell::RefCell::new(None));
        let keep = sender.clone();
        cx.update(|cx| {
            workspace.update(cx, |w, _| {
                w.set_assistant_source(std::rc::Rc::new(move |_, _| {
                    let (tx, rx) = futures::channel::mpsc::unbounded();
                    *keep.borrow_mut() = Some(tx);
                    rx.boxed()
                }));
            });
        });
        cx.update_window(window.into(), |_, window, cx| {
            workspace.update(cx, |w, cx| w.set_assistant_open(true, window, cx));
        })
        .unwrap();
        let panel = cx.read(|cx| workspace.read(cx).assistant()).unwrap();
        cx.update(|cx| {
            panel.update(cx, |p, cx| {
                p.send(
                    Ask::Quick {
                        action: QuickAction::Polish,
                        note: String::new(),
                    },
                    cx,
                );
            });
        });
        settle(cx);
        if let Some(tx) = sender.borrow_mut().take() {
            tx.unbounded_send(StreamEvent::TextDelta(
                "The paragraph reads well; *sends* matches the course notes.".into(),
            ))
            .unwrap();
        }
        save(cx, window, &format!("assistant-narrow-{suffix}"));
        cx.update_window(window.into(), |_, window, cx| {
            workspace.update(cx, |w, cx| w.set_assistant_open(false, window, cx));
        })
        .unwrap();

        cx.simulate_keystrokes(window.into(), "cmd-shift-p");
        save(cx, window, &format!("palette-narrow-{suffix}"));
        cx.simulate_keystrokes(window.into(), "escape");

        // Research's "Pin in Settings" opens Settings on Search & Web (Research sources)
        cx.update_window(window.into(), |_, window, cx| {
            spectrum_app::research::pin_in_settings(window, cx);
        })
        .unwrap();
        settle(cx);
        let pane = cx.read(|cx| shell.read(cx).settings().map(|s| s.read(cx).pane()));
        assert_eq!(
            pane,
            Some(spectrum_app::settings::catalogue::Pane::Search),
            "Pin in Settings opens Search & Web"
        );
        save(cx, window, &format!("settings-from-research-{suffix}"));

        // the editor's popovers in the narrowest editor pane
        EDITOR_WIDTH.set(280.);
        editor_input_snapshots(cx, &format!("narrow-{suffix}"));
        language_snapshots(cx, &format!("narrow-{suffix}"));
        EDITOR_WIDTH.set(820.);
    }
}
