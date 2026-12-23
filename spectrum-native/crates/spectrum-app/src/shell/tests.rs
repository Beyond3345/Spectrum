use super::*;

const EN: Locale = Locale::EnAu;

#[test]
fn each_screen_lists_only_its_commands() {
    let labels = |s| {
        commands_for(s, EN)
            .into_iter()
            .map(|c| c.label.into_owned())
            .collect::<Vec<_>>()
    };
    let home = labels(ScreenKind::Home);
    assert!(home.iter().any(|l| l == "New project…"));
    assert!(home.iter().any(|l| l == "Show theme preview"));
    assert!(!home.iter().any(|l| l == "New file…"));
    assert!(!home.iter().any(|l| l == "Show projects"));
    let workspace = labels(ScreenKind::Workspace);
    assert!(workspace.iter().any(|l| l == BIN_LABEL.text(EN)));
    assert!(workspace.iter().any(|l| l == "Show projects"));
    assert!(!workspace.iter().any(|l| l == "New project…"));
}

#[test]
fn every_settings_pane_has_a_palette_row() {
    let panes = crate::settings::catalogue::Pane::ALL;
    assert_eq!(panes.len(), 18, "the rail's 18 panes");
    for screen in [
        ScreenKind::Home,
        ScreenKind::Workspace,
        ScreenKind::ThemePreview,
    ] {
        let commands = commands_for(screen, EN);
        for pane in panes {
            let label = format!("Settings: {}", pane.name(spectrum_i18n::Locale::EnAu));
            assert!(
                commands.iter().any(|c| c.label.as_ref() == label),
                "{label} is missing on {screen:?}"
            );
        }
    }
    // the setup page has its own way in; CP1 puts panes on the app's other screens
    assert!(
        commands_for(ScreenKind::FirstRun, EN)
            .iter()
            .all(|c| !c.label.starts_with("Settings: "))
    );
}

#[test]
fn every_tools_tab_has_a_palette_row() {
    let commands = commands_for(ScreenKind::Workspace, EN);
    for tab in ToolsTab::ALL {
        let label = format!("Tools: {}", crate::locale::tools_tab(tab).text(EN));
        assert!(
            commands.iter().any(|c| c.label.as_ref() == label),
            "{label} is missing"
        );
    }
    // the Tools panel lives in a project only
    assert!(
        commands_for(ScreenKind::Home, EN)
            .iter()
            .all(|c| !c.label.starts_with("Tools: "))
    );
}

#[test]
fn save_checkpoint_is_a_workspace_command() {
    let workspace = commands_for(ScreenKind::Workspace, EN);
    assert!(
        workspace
            .iter()
            .any(|c| c.label.as_ref() == "Save checkpoint"),
        "the workspace lists Save checkpoint"
    );
    assert!(
        commands_for(ScreenKind::Home, EN)
            .iter()
            .all(|c| c.label.as_ref() != "Save checkpoint"),
        "Home has no project to checkpoint"
    );
    let labels: Vec<_> = workspace.iter().map(|c| c.label.as_ref()).collect();
    let found = spectrum_ui::fuzzy::rank("save checkpoint", &labels, false);
    assert_eq!(labels[found[0].index], "Save checkpoint");
}

#[test]
fn searching_a_settings_pane_or_tools_tab_ranks_it_first() {
    let commands = commands_for(ScreenKind::Workspace, EN);
    let labels: Vec<_> = commands.iter().map(|c| c.label.as_ref()).collect();
    for (query, first) in [
        ("zotero", "Settings: Zotero"),
        ("checkpoints", "Settings: Checkpoints"),
        ("models", "Settings: Models"),
        ("logs", "Tools: Logs"),
    ] {
        let found = spectrum_ui::fuzzy::rank(query, &labels, false);
        assert_eq!(labels[found[0].index], first, "“{query}”");
    }
}

#[test]
fn the_palette_ranks_commands_by_name() {
    let commands = commands_for(ScreenKind::Workspace, EN);
    let labels: Vec<_> = commands.iter().map(|c| c.label.as_ref()).collect();
    let found = spectrum_ui::fuzzy::rank("theme", &labels, false);
    assert_eq!(labels[found[0].index], "Show theme preview");
    let found = spectrum_ui::fuzzy::rank("bin", &labels, false);
    assert_eq!(labels[found[0].index], BIN_LABEL.text(EN));
    let found = spectrum_ui::fuzzy::rank("nf", &labels, false);
    assert_eq!(labels[found[0].index], "New file…");
}

/// visual-14: Stop compiling is listed only while something compiles.
#[gpui_kit::test]
fn stop_compiling_needs_a_compile(cx: &mut gpui_kit::TestAppContext) {
    let t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let shell = t.shell.clone();
    let mut listed = |compiling: bool| {
        t.workspace
            .update(t.cx, |w, cx| w.set_compiling(compiling, cx));
        t.cx.update(|window, cx| {
            let (_, actions, _) = shell.read(cx).commands(window, cx);
            actions.iter().any(|a| a.partial_eq(&StopCompile))
        })
    };
    assert!(!listed(false));
    assert!(listed(true));
}
