// Session 8b's GitHub screens, at the default window and at its narrowest (860 × 520, sidebar 200 px),
// light and dark: Tools › GitHub for a linked project (how it stands, the shared-repository question, a
// backup that waits) and for one in a sync app's folder, the conflicted-copy banner with its rows in Files
// and the comparison sheet, Home's GitHub view, and Settings' rows (this computer's name, Sync settings
// now). Nothing asks GitHub: the engine says signed out and
// the screens are given what they show.

use super::{
    AppPaths, ColourStyle, LATEX, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};

const COPY: &str = "main (GitHub’s conflicted copy 2026-11-30 104233).tex";

fn project(dir: &Path, name: &str) -> std::path::PathBuf {
    let root = dir.join(name).join("thesis-2026");
    let theirs = LATEX.replace("\\begin{document}", "\\begin{document}\n% from the other computer");
    for (rel, text) in [
        ("main.tex", LATEX),
        (COPY, theirs.as_str()),
        ("refs.bib", "@book{knuth84, title={The TeXbook}}\n"),
        ("figures/plot.pdf", "%PDF-1.4\n"),
    ] {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    root
}

fn standing(linked: bool) -> spectrum_app::github::Standing {
    use spectrum_git::{ProjectStatus, RepoRef};
    let repo = RepoRef {
        owner: "beyond3345".into(),
        repo: "thesis-2026".into(),
    };
    spectrum_app::github::Standing {
        signed_in: true,
        url: linked.then(|| "https://github.com/beyond3345/thesis-2026".to_owned()),
        status: ProjectStatus {
            repo: linked,
            refusal: None,
            linked,
            link: linked.then_some(repo),
            copy_of: None,
            ahead: if linked { 2 } else { 0 },
            behind: usize::from(linked),
            last_backup: linked.then(|| "2026-11-27T22:10:00.000Z".to_owned()),
            sync_folder: (!linked).then(|| "OneDrive".to_owned()),
            personal: None,
            ask_personal: linked,
        },
    }
}

fn repos(root: &Path) -> Vec<spectrum_app::github::RepoRow> {
    use spectrum_app::github::RepoRow;
    use spectrum_git::RepoProject;
    let repo = |name: &str, repo: &str, private: bool, pushed: &str| RepoProject {
        owner: "beyond3345".into(),
        repo: repo.into(),
        url: format!("https://github.com/beyond3345/{repo}"),
        private,
        pushed_at: pushed.into(),
        id: repo.into(),
        name: name.into(),
    };
    vec![
        RepoRow {
            repo: repo("Thesis 2026", "thesis-2026", true, "2026-11-27T22:10:00Z"),
            local: Some(root.to_path_buf()),
            linked: true,
            ahead: 2,
            behind: 1,
        },
        RepoRow {
            repo: repo("Optics lab report", "optics-lab-report", true, "2026-11-21T09:00:00Z"),
            local: Some(root.to_path_buf()),
            linked: true,
            ahead: 0,
            behind: 0,
        },
        RepoRow {
            repo: repo(
                "Conference paper with a long working title",
                "conference-paper",
                false,
                "2026-10-02T09:00:00Z",
            ),
            local: Some(root.to_path_buf()),
            linked: false,
            ahead: 0,
            behind: 0,
        },
        RepoRow {
            repo: repo("ENGG1300 notes", "engg1300-notes", true, "2026-08-14T09:00:00Z"),
            local: None,
            linked: false,
            ahead: 0,
            behind: 0,
        },
    ]
}

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use spectrum_app::github::{self, EngineFn};
    use spectrum_app::home::Place;
    use spectrum_app::settings::catalogue::Pane;
    spectrum_app::runtime::init().unwrap();
    let nobody: EngineFn = std::sync::Arc::new(|| Err(spectrum_git::GitError::SignedOut));
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (narrow, width, height) in [(false, 1280., 800.), (true, 860., 520.)] {
            let size = if narrow { "narrow-" } else { "" };
            let root = project(dir, &format!("github-{suffix}-{narrow}"));
            cx.update(|cx| {
                github::set_engine(nobody.clone(), cx);
            });
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);

            // Home's GitHub view
            let home = cx.read(|cx| shell.read(cx).home()).unwrap();
            if !narrow && suffix == "light" {
                cx.update(|cx| {
                    home.update(cx, |h, cx| {
                        h.go(Place::GitHub, cx);
                        h.set_github_signed_out(cx);
                    });
                });
                save(cx, window, "home-github-signed-out-light");
            }
            let rows = repos(&root);
            cx.update(|cx| {
                home.update(cx, |h, cx| {
                    h.go(Place::GitHub, cx);
                    h.set_github_rows(rows, cx);
                });
            });
            save(cx, window, &format!("home-github-{size}{suffix}"));

            // the workspace: the banner over it, the copy marked in Files, Tools › GitHub
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    if narrow {
                        w.set_sidebar_width(200., window, cx);
                    }
                    w.set_tools_tab(spectrum_theme::ToolsTab::Github, window, cx);
                });
            })
            .unwrap();
            settle(cx);
            let panel = cx
                .read(|cx| workspace.read(cx).github_panel().cloned())
                .unwrap();
            if suffix == "light" {
                cx.update(|cx| panel.update(cx, |p, cx| p.set_standing(standing(false), cx)));
                save(cx, window, &format!("github-tab-sync-folder-{size}light"));
            }
            cx.update(|cx| {
                github::hub(cx).update(cx, |hub, cx| {
                    hub.note_problem(
                        &root,
                        "Couldn’t reach GitHub. Spectrum tries again when the connection is back.",
                        true,
                        cx,
                    );
                });
            });
            settle(cx);
            cx.update(|cx| panel.update(cx, |p, cx| p.set_standing(standing(true), cx)));
            save(cx, window, &format!("github-tab-{size}{suffix}"));

            // Compare, over the workspace
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.compare_copy(window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("github-compare-{size}{suffix}"));

            // Settings: this computer's name (Projects) and Sync settings now (GitHub)
            spectrum_git::set_machine_name(&paths.data_dir, "Study Mac").unwrap();
            for (pane, name) in [(Pane::Projects, "projects"), (Pane::GitHub, "github")] {
                cx.update_window(window.into(), |_, window, cx| {
                    shell.update(cx, |s, cx| s.show_settings(Some(pane), window, cx));
                })
                .unwrap();
                settle(cx);
                let view = cx.read(|cx| shell.read(cx).settings()).unwrap();
                cx.update(|cx| {
                    view.update(cx, |v, cx| {
                        v.set_github_status(
                            spectrum_git::github::AuthStatus {
                                signed_in: true,
                                login: "beyond3345".into(),
                                name: String::new(),
                                device_sign_in: true,
                                settings_repo: true,
                            },
                            cx,
                        );
                    });
                });
                save(cx, window, &format!("settings-{name}-8b-{size}{suffix}"));
            }
        }
    }
}
