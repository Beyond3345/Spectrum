// Session fin-d: the Assistant's History popover with its search (A7), Use from another agent's card in the Local
// agents tab (AG39), and Settings › Agents › MCP servers with a stopped Check and Set up open (AG48–AG50), at
// the default size and the narrowest, light and dark. Nothing is started but the outside tools' local listener.

use super::{AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, app_paths, open_shell_sized, save, set_theme, settle};

const SIZES: [(&str, f32, f32); 2] = [("default", 1280., 800.), ("narrow", 860., 520.)];

fn chat(root: &Path, id: &str, title: &str, mode: &str, at: &str) {
    let dir = root.join(".spectrum/chats");
    std::fs::create_dir_all(&dir).unwrap();
    let chat = serde_json::json!({
        "id": id, "title": title, "mode": mode, "createdAt": at, "updatedAt": at,
        "messages": [{ "role": "user", "content": title, "createdAt": at }, { "role": "assistant", "content": "Done.", "createdAt": at }],
    });
    std::fs::write(dir.join(format!("{id}.json")), chat.to_string()).unwrap();
}

pub(super) fn screens(cx: &mut VisualTestAppContext, _: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, width, height) in SIZES {
            let root = dir.join(format!("fin-d-{suffix}-{name}"));
            let paths = app_paths(&root);
            std::fs::create_dir_all(&paths.data_dir).unwrap();
            history(cx, &paths, &root, name, width, height, suffix);
            outside(cx, &paths, &root, name, width, height, suffix);
            mcp(cx, &paths, name, width, height, suffix);
        }
    }
}

fn history(cx: &mut VisualTestAppContext, paths: &AppPaths, root: &Path, name: &str, width: f32, height: f32, suffix: &str) {
    let project = root.join("thesis");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n").unwrap();
    chat(&project, "c1", "Tighten the introduction so it leads with the result", "assistant", "2026-11-30T10:00:00.000Z");
    chat(&project, "c2", "Find a source for the Hebbian learning claim", "references", "2026-11-29T10:00:00.000Z");
    chat(&project, "c3", "Explain the compile error on page 4", "assistant", "2026-11-20T10:00:00.000Z");
    let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
    })
    .unwrap();
    settle(cx);
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        workspace.update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    })
    .unwrap();
    settle(cx);
    let panel = cx.read(|cx| workspace.read(cx).assistant()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        panel.update(cx, |p, cx| p.set_history_open(true, window, cx));
    })
    .unwrap();
    settle(cx);
    save(cx, window, &format!("assistant-history-{name}-{suffix}"));
    cx.update_window(window.into(), |_, window, cx| {
        panel.update(cx, |p, cx| p.search_history("intro", window, cx));
    })
    .unwrap();
    settle(cx);
    save(cx, window, &format!("assistant-history-search-{name}-{suffix}"));
}

fn outside(cx: &mut VisualTestAppContext, paths: &AppPaths, root: &Path, name: &str, width: f32, height: f32, suffix: &str) {
    let project = root.join("thesis");
    let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
    })
    .unwrap();
    settle(cx);
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        workspace.update(cx, |w, cx| {
            w.set_agent_open(true, window, cx);
            if name == "narrow" {
                w.set_sidebar_width(200., window, cx);
            }
        });
    })
    .unwrap();
    settle(cx);
    let panel = cx.read(|cx| workspace.read(cx).agent()).unwrap();
    // no local agent on this computer: the empty tab still offers the tools (looking for agents would read the
    // keychain, which a fresh test binary waits on)
    cx.update(|cx| {
        panel.update(cx, |p, cx| {
            p.show_outside_alone(cx);
            p.show_outside_offer(
                spectrum_ai::mcp::Offer {
                    url: "http://127.0.0.1:52144/mcp".into(),
                    token: "9f2c4e1ab07d3c58e6f1a2b4c8d0e7f35a9b1c2d4e6f80719a2b3c4d5e6f7a8b".into(),
                },
                cx,
            );
        });
    });
    for _ in 0..5 {
        settle(cx);
    }
    save(cx, window, &format!("agent-outside-{name}-{suffix}"));
}

fn mcp(cx: &mut VisualTestAppContext, paths: &AppPaths, name: &str, width: f32, height: f32, suffix: &str) {
    std::fs::write(
        paths.data_dir.join("mcp-servers.json"),
        serde_json::json!({ "servers": [
            { "name": "search", "command": "uvx", "args": ["web-search-mcp"], "tools": "pinned", "on": true, "hosts": ["api.example.com"] },
            { "name": "zotero", "command": "npx", "args": ["-y", "zotero-mcp"], "hosts": [], "env": ["ZOTERO_API_KEY"], "ports": [23119] },
        ] })
        .to_string(),
    )
    .unwrap();
    let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
    cx.simulate_keystrokes(window.into(), "cmd-,");
    settle(cx);
    let view = cx.read(|cx| shell.read(cx).settings()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        view.update(cx, |v, cx| {
            // the search shows the pane without looking for local agents (which reads the keychain)
            v.search_for("MCP servers", window, cx);
            v.show_mcp_check(
                "zotero",
                Some((
                    "Check stopped.".into(),
                    vec!["registry.npmjs.org".into(), "api.zotero.org".into()],
                    "npm error code ECONNREFUSED\nnpm error request to https://registry.npmjs.org/zotero-mcp failed".into(),
                )),
                true,
                cx,
            );
        });
    })
    .unwrap();
    settle(cx);
    cx.update(|cx| view.update(cx, |v, cx| v.scroll_pane_from_bottom(0., cx)));
    settle(cx);
    save(cx, window, &format!("settings-mcp-{name}-{suffix}"));
    cx.update(|cx| view.update(cx, |v, cx| v.scroll_pane_from_bottom(if name == "narrow" { 640. } else { 520. }, cx)));
    settle(cx);
    save(cx, window, &format!("settings-mcp-top-{name}-{suffix}"));
}
