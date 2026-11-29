// Session 6g: the Assistant's persona picker, `AGENTS.md` chip and `/` skills menu, the Project instructions
// sheet, and Settings › Skills (list, files, new skill), at the default window and its smallest (860 × 520).
// `SPECTRUM_SNAPSHOT=told` renders these alone. (Included by `snapshot.rs` into `mod mac::told`.)

use super::{
    AppContext, AppPaths, ColourStyle, Entity, LATEX, Path, Root, ShellView, ThemeMode,
    VisualTestAppContext, WindowHandle, app_paths, px, save, set_theme, settle, size,
};
use spectrum_ai::instructions::{Choice, Instructions};
use spectrum_ai::memory::Memory;
use spectrum_ai::personas::starter_personas;

fn project(root: &Path) {
    std::fs::create_dir_all(root.join(".cursor/rules")).unwrap();
    for (rel, text) in [
        ("main.tex", LATEX),
        (
            "AGENTS.md",
            "# Instructions for agents\n\n- Spelling: Australian English.\n",
        ),
        ("CLAUDE.md", "Always answer in French.\n"),
        ("GEMINI.md", "Use British spelling.\n"),
        (".cursor/rules/style.mdc", "Prefer short sentences.\n"),
    ] {
        std::fs::write(root.join(rel), text).unwrap();
    }
}

fn open(
    cx: &mut VisualTestAppContext,
    paths: &AppPaths,
    root: &Path,
    window_size: (f32, f32),
) -> (
    WindowHandle<Root>,
    Entity<ShellView>,
    Entity<super::Workspace>,
) {
    let mut shell = None;
    let window = cx
        .open_offscreen_window(size(px(window_size.0), px(window_size.1)), |window, cx| {
            let view = cx.new(|cx| ShellView::new(paths.clone(), window, cx));
            shell = Some(view.clone());
            cx.new(|cx| Root::new(view, window, cx))
        })
        .unwrap();
    let shell = shell.unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |s, cx| s.open_project(root.to_path_buf(), window, cx));
    })
    .unwrap();
    settle(cx);
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        workspace.update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    })
    .unwrap();
    settle(cx);
    (window, shell, workspace)
}

#[allow(clippy::too_many_lines)] // two themes, each at two sizes
pub(super) fn told(cx: &mut VisualTestAppContext, dir: &Path) {
    let paths = app_paths(&dir.join("told"));
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        let root = dir.join(format!("told-{suffix}")).join("thesis-2026");
        project(&root);
        let (window, shell, workspace) = open(cx, &paths, &root, (1280., 800.));
        let link = cx.read(|cx| workspace.read(cx).project_link());
        let memory = Memory::new(&paths.data_dir, &link.id);
        for line in [
            "Cite with \\parencite, never \\cite.",
            "Figures live in figures/ as PDFs; never change them.",
            "The supervisor prefers the passive voice in the Method.",
        ] {
            memory.add(line).unwrap();
        }
        // GEMINI.md allowed as it is, CLAUDE.md left out; the rest ask
        let rules = Instructions::new(&link.root, &link.cache_dir);
        let hash = |rel: &str| {
            rules
                .files()
                .into_iter()
                .find(|f| f.path == rel)
                .unwrap()
                .hash
        };
        rules
            .choose(Choice::Allow, &[("GEMINI.md".into(), hash("GEMINI.md"))])
            .unwrap();
        rules
            .choose(Choice::Leave, &[("CLAUDE.md".into(), hash("CLAUDE.md"))])
            .unwrap();

        let panel = cx.read(|cx| workspace.read(cx).assistant()).unwrap();
        let reviewer = starter_personas().into_iter().nth(2);
        cx.update_window(window.into(), |_, window, cx| {
            panel.update(cx, |p, cx| {
                p.set_persona(reviewer.clone(), cx);
                p.refresh_told(cx);
                p.set_message("/s", window, cx);
            });
        })
        .unwrap();
        settle(cx);
        save(cx, window, &format!("assistant-told-{suffix}"));

        // a skill picked: its chip goes with the next message
        cx.update_window(window.into(), |_, window, cx| {
            panel.update(cx, |p, cx| {
                p.pick_skill("spectrum-latex".into(), window, cx);
            });
        })
        .unwrap();
        settle(cx);
        assert_eq!(
            cx.read(|cx| panel.read(cx).picked_skill().map(str::to_owned)),
            Some("spectrum-latex".into())
        );
        save(cx, window, &format!("assistant-skill-{suffix}"));

        cx.update_window(window.into(), |_, window, cx| {
            workspace.update(cx, |w, cx| w.show_instructions(window, cx));
        })
        .unwrap();
        settle(cx);
        save(cx, window, &format!("instructions-sheet-{suffix}"));

        // Settings › Skills from this project: the list, This project's switches, a skill's files, a new one
        cx.update_window(window.into(), |_, window, cx| {
            shell.update(cx, |s, cx| {
                s.show_settings(
                    Some(spectrum_app::settings::catalogue::Pane::Skills),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
        settle(cx);
        let settings = cx.read(|cx| shell.read(cx).settings()).unwrap();
        assert_eq!(
            cx.read(|cx| settings.read(cx).skills().map(<[_]>::len)),
            Some(19)
        );
        save(cx, window, &format!("settings-skills-{suffix}"));
        cx.update_window(window.into(), |_, window, cx| {
            settings.update(cx, |v, cx| v.open_skill("spectrum-latex", window, cx));
        })
        .unwrap();
        settle(cx);
        save(cx, window, &format!("settings-skill-files-{suffix}"));
        cx.update(|cx| settings.update(cx, spectrum_app::settings::SettingsView::new_skill));
        settle(cx);
        save(cx, window, &format!("settings-skill-new-{suffix}"));

        // the window's smallest size
        let (small, small_shell, small_workspace) = open(cx, &paths, &root, (860., 520.));
        let small_panel = cx.read(|cx| small_workspace.read(cx).assistant()).unwrap();
        cx.update_window(small.into(), |_, window, cx| {
            small_panel.update(cx, |p, cx| {
                p.set_persona(reviewer.clone(), cx);
                p.set_message("/", window, cx);
            });
        })
        .unwrap();
        settle(cx);
        save(cx, small, &format!("assistant-told-narrow-{suffix}"));
        cx.update_window(small.into(), |_, window, cx| {
            small_workspace.update(cx, |w, cx| w.show_instructions(window, cx));
        })
        .unwrap();
        settle(cx);
        save(cx, small, &format!("instructions-sheet-narrow-{suffix}"));
        cx.update_window(small.into(), |_, window, cx| {
            small_shell.update(cx, |s, cx| {
                s.show_settings(
                    Some(spectrum_app::settings::catalogue::Pane::Skills),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
        settle(cx);
        save(cx, small, &format!("settings-skills-narrow-{suffix}"));
        let small_settings = cx.read(|cx| small_shell.read(cx).settings()).unwrap();
        cx.update_window(small.into(), |_, window, cx| {
            small_settings.update(cx, |v, cx| v.open_skill("scientific-writing", window, cx));
        })
        .unwrap();
        settle(cx);
        save(cx, small, &format!("settings-skill-files-narrow-{suffix}"));
    }
}
