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
fn windows_tree(root: &Path) -> Places {
    let home = root.join("Users/me");
    let npm = home.join("AppData/Roaming/npm");
    put(
        &npm.join("gemini.cmd"),
        "\"%_prog%\"  \"%dp0%\\node_modules\\@google\\gemini-cli\\dist\\index.js\" %*\r\n",
    );
    put(&npm.join("node_modules/@google/gemini-cli/dist/index.js"), "");
    put(&npm.join("node.exe"), "");
    put(&home.join("AppData/Local/agy/bin/agy.exe"), "");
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
            windows_tree(&root.join("disk"))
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
            }
        }
    }
}
