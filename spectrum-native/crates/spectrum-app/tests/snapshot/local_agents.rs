// Session 6f: Settings › Agents' cards over fake install trees (a Mac's and a Windows layout, whose Node-based
// Gemini CLI shows the notice that it runs with the user's normal access), at the default size and the
// narrowest, light and dark. Nothing is started.

use std::collections::HashMap;

use spectrum_ai::agents::{Places, profile};

use super::{AppPaths, app_paths, ColourStyle, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save, set_theme, settle};

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755)).unwrap();
}

/// A Mac with Claude Agent and Gemini CLI in Homebrew, `OpenCode` in its own folder, and an old Codex adapter.
fn mac_tree(root: &Path, data: &Path) -> Places {
    let home = root.join("Users/me");
    put(&root.join("opt/homebrew/bin/claude-agent-acp"), "#!/bin/sh\n");
    put(&root.join("opt/homebrew/bin/gemini"), "#!/bin/sh\n");
    put(&home.join(".opencode/bin/opencode"), "#!/bin/sh\n");
    let node = root.join("node/bin/node");
    put(&node, "#!/bin/sh\n");
    let codex = profile("codex").unwrap().adapter.unwrap();
    let package = data
        .join("agents/adapters/codex/0.9.0/node_modules")
        .join(codex.package);
    put(&package.join("package.json"), r#"{ "version": "0.9.0" }"#);
    put(&package.join(codex.bin), "");
    // Gemini CLI's login copied into its own home, and a Test that opened a session
    let gemini = profile("gemini").unwrap();
    put(&data.join("agents/homes/gemini").join(gemini.login[0]), "{}");
    let program = std::fs::canonicalize(root.join("opt/homebrew/bin/gemini")).unwrap();
    let at = chrono_now();
    put(
        &data.join("agents/config.json"),
        &serde_json::json!({ "gemini": { "loginCopied": at, "test": { "ok": true, "code": "ready", "version": "0.21.0", "program": program, "at": at } } })
            .to_string(),
    );
    Places {
        home,
        system_root: root.to_path_buf(),
        path: std::ffi::OsString::new(),
        vars: HashMap::from([("SPECTRUM_NODE".to_owned(), node.to_string_lossy().into_owned())]),
        windows: false,
        bundled: None,
    }
}

fn chrono_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    // RFC 3339 by hand: the snapshot binary doesn't depend on chrono
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil(i64::try_from(days).unwrap());
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Days since 1970 as a date (Howard Hinnant's algorithm).
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Windows: Gemini CLI as npm's shim (Node), Antigravity's native program.
fn windows_tree(root: &Path, data: &Path) -> Places {
    let home = root.join("Users/me");
    let npm = home.join("AppData/Roaming/npm");
    put(
        &npm.join("gemini.cmd"),
        "\"%_prog%\"  \"%dp0%\\node_modules\\@google\\gemini-cli\\dist\\index.js\" %*\r\n",
    );
    put(&npm.join("node_modules/@google/gemini-cli/dist/index.js"), "");
    put(&npm.join("node.exe"), "");
    put(&home.join("AppData/Local/agy/bin/agy.exe"), "");
    // Gemini CLI chosen by its path: set up, so the Local agents tab lists it
    let shim = std::fs::canonicalize(npm.join("gemini.cmd")).unwrap();
    put(
        &data.join("agents/config.json"),
        &serde_json::json!({ "gemini": { "command": shim } }).to_string(),
    );
    Places {
        vars: HashMap::from([
            ("APPDATA".to_owned(), home.join("AppData/Roaming").to_string_lossy().into_owned()),
            ("LOCALAPPDATA".to_owned(), home.join("AppData/Local").to_string_lossy().into_owned()),
        ]),
        home,
        system_root: root.to_path_buf(),
        path: std::ffi::OsString::new(),
        windows: true,
        bundled: None,
    }
}

pub(super) fn screens(cx: &mut VisualTestAppContext, _: &AppPaths, dir: &Path) {
    use spectrum_app::settings::catalogue::Pane;
    for (layout, open) in [("mac", "codex"), ("windows", "gemini")] {
        let root = dir.join(format!("agents-{layout}"));
        let paths = app_paths(&root);
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        let places = if layout == "mac" {
            mac_tree(&root.join("disk"), &paths.data_dir)
        } else {
            windows_tree(&root.join("disk"), &paths.data_dir)
        };
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            for (name, width, height) in [("default", 1280., 800.), ("narrow", 860., 520.)] {
                let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
                cx.simulate_keystrokes(window.into(), "cmd-,");
                settle(cx);
                let view = cx.read(|cx| shell.read(cx).settings()).unwrap();
                cx.update_window(window.into(), |_, window, cx| {
                    view.update(cx, |v, cx| {
                        v.set_agent_places(places.clone(), Some(open), cx);
                        v.show(Pane::Agents, window, cx);
                    });
                })
                .unwrap();
                settle(cx);
                save(cx, window, &format!("settings-agents-{layout}-{name}-{suffix}"));
                local_tab(cx, &paths, &places, &root, layout, name, width, height, suffix);
            }
        }
    }
}

/// The Local agents tab beside a project: the agents row, a turn's messages, a tool card, a permission and
/// the changes; on Windows the notice for a Node-based agent.
#[allow(clippy::too_many_arguments)]
fn local_tab(
    cx: &mut VisualTestAppContext,
    paths: &AppPaths,
    places: &Places,
    root: &Path,
    layout: &str,
    name: &str,
    width: f32,
    height: f32,
    suffix: &str,
) {
    use spectrum_ai::acp::AcpEvent;
    use serde_json::json;
    let project = root.join("thesis");
    put(&project.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n");
    let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
    })
    .unwrap();
    settle(cx);
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        workspace.update(cx, |w, cx| {
            w.open(Path::new("main.tex"), window, cx);
            w.set_agent_open(true, window, cx);
            if name == "narrow" {
                w.set_sidebar_width(200., window, cx);
            }
        });
    })
    .unwrap();
    settle(cx);
    let panel = cx.read(|cx| workspace.read(cx).agent()).unwrap();
    if layout == "mac" {
        // AG32: an apply 2.8 left unfinished in one of this project's sessions
        let run = paths.data_dir.join("agents/runs/0123abcd-0123-4abc-8abc-0123456789ab");
        let root = std::fs::canonicalize(&project).unwrap();
        put(&run.join("history.json"), &json!({ "root": root }).to_string());
        put(
            &run.join("apply-1123abcd-0123-4abc-8abc-0123456789ab/journal.json"),
            &json!({ "state": "partial", "files": [
                { "path": "main.tex", "before": null, "after": null, "applied": true },
                { "path": "figures/plot.png", "before": null, "after": null, "applied": false },
            ] })
            .to_string(),
        );
    }
    cx.update(|cx| panel.update(cx, |p, cx| p.set_local_places(places.clone(), cx)));
    settle(cx);
    if layout == "mac" {
        let up = AcpEvent::Update;
        cx.update(|cx| {
            panel.update(cx, |p, cx| {
                p.show_local_events(
                    "Tighten the introduction.",
                    vec![
                        up(json!({ "sessionUpdate": "agent_thought_chunk", "content": { "text": "Read the introduction first." } })),
                        up(json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read main.tex", "kind": "read", "status": "completed" })),
                        up(json!({ "sessionUpdate": "agent_message_chunk", "content": { "text": "I shortened the opening paragraph and kept your citations." } })),
                        AcpEvent::Request {
                            request_id: "r1".into(),
                            kind: "permission",
                            params: json!({ "toolCall": { "title": "Run latexmk" }, "options": [{ "optionId": "once", "name": "Allow once" }, { "optionId": "no", "name": "Reject" }] }),
                        },
                    ],
                    cx,
                );
            });
        });
    }
    save(cx, window, &format!("agent-local-{layout}-{name}-{suffix}"));
    if layout == "mac" {
        review_binary(cx, &panel, window, name, suffix);
    }
}

/// AG32: an apply 2.8 left unfinished offered for recovery, and a turn's changes under review with a binary file
/// applied or rejected whole.
fn review_binary(
    cx: &mut VisualTestAppContext,
    panel: &gpui_kit::Entity<spectrum_app::agent::AgentPanel>,
    window: gpui_kit::WindowHandle<gpui_kit::base::Root>,
    name: &str,
    suffix: &str,
) {
    use spectrum_ai::workspace::{Change, ChangeKind};
    let text = |path: &str, kind, original: Option<&str>, proposed: Option<&str>| Change {
        path: path.into(),
        kind,
        binary: false,
        before_hash: None,
        after_hash: None,
        size: 0,
        original: original.map(str::to_owned),
        proposed: proposed.map(str::to_owned),
    };
    let changes = vec![
        text(
            "main.tex",
            ChangeKind::Modified,
            Some("\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n"),
            Some("\\documentclass{article}\n\\begin{document}\nHello, and welcome.\n\\end{document}\n"),
        ),
        Change {
            binary: true,
            size: 48_213,
            ..text("figures/results-plot-final-version.png", ChangeKind::Created, None, None)
        },
    ];
    cx.update(|cx| {
        panel.update(cx, |p, cx| p.show_local_review(changes, cx));
    });
    for _ in 0..5 {
        settle(cx);
    }
    save(cx, window, &format!("agent-local-review-{name}-{suffix}"));
}
