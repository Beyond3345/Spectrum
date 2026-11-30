use super::*;

#[test]
fn each_screen_lists_only_its_commands() {
    let labels = |s| commands_for(s).iter().map(|c| c.label).collect::<Vec<_>>();
    let home = labels(ScreenKind::Home);
    assert!(home.contains(&"New project…"));
    assert!(home.contains(&"Show theme preview"));
    assert!(!home.contains(&"New file…"));
    assert!(!home.contains(&"Show projects"));
    let workspace = labels(ScreenKind::Workspace);
    assert!(workspace.contains(&BIN_LABEL));
    assert!(workspace.contains(&"Show projects"));
    assert!(!workspace.contains(&"New project…"));
}

#[test]
fn the_palette_ranks_commands_by_name() {
    let commands = commands_for(ScreenKind::Workspace);
    let labels: Vec<_> = commands.iter().map(|c| c.label).collect();
    let found = spectrum_ui::fuzzy::rank("theme", &labels, false);
    assert_eq!(labels[found[0].index], "Show theme preview");
    let found = spectrum_ui::fuzzy::rank("bin", &labels, false);
    assert_eq!(labels[found[0].index], BIN_LABEL);
    let found = spectrum_ui::fuzzy::rank("nf", &labels, false);
    assert_eq!(labels[found[0].index], "New file…");
}
