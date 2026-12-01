//! The macOS menu bar (Windows has none: its title bar holds the controls) and the app-wide actions
//! behind it: About, Check for Updates, Settings, Hide, Quit (which saves first: [`crate::quit`]),
//! the Edit commands of the focused editor, View and Window.

use gpui_kit::{App, Menu, MenuItem, OsAction, SystemMenuType};

use crate::actions::{
    CheckForUpdates, CloseTab, HideOtherApps, HideSpectrum, MinimizeWindow, NewFile, NewProject,
    QuitSpectrum, SaveFile, ShowAbout, ShowAllApps, ShowCommandPalette, ShowEditorAndPdf,
    ShowEditorOnly, ShowPdfOnly, ShowProjects, ShowSettings, ToggleFullScreen, ToggleSidebar,
    ToggleTools, ZoomWindow,
};

/// The global actions behind the menu bar; [`show`] puts the menus up.
pub fn init(cx: &mut App) {
    // deferred: a menu's action arrives inside the window's update, and quitting updates every window
    cx.on_action(|_: &QuitSpectrum, cx| cx.defer(crate::quit::quit));
    cx.on_action(|_: &HideSpectrum, cx| cx.hide());
    cx.on_action(|_: &HideOtherApps, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
    cx.on_action(|_: &MinimizeWindow, cx| on_window(cx, |w| w.minimize_window()));
    cx.on_action(|_: &ZoomWindow, cx| on_window(cx, |w| w.zoom_window()));
    cx.on_action(|_: &ToggleFullScreen, cx| on_window(cx, |w| w.toggle_fullscreen()));
    cx.on_action(|_: &CheckForUpdates, cx| {
        cx.defer(|cx| {
            if let Some(window) = cx.active_window() {
                let _ = window.update(cx, |_, window, cx| crate::update::check_now(window, cx));
            }
        });
    });
    cx.on_action(|_: &ShowAbout, cx| {
        // Settings › System & Network, where About is
        cx.set_global(crate::settings::OpenAt(
            crate::settings::catalogue::Pane::System,
        ));
        cx.defer(|cx| {
            if let Some(window) = cx.active_window() {
                let _ = window.update(cx, |_, window, cx| {
                    window.dispatch_action(Box::new(ShowSettings), cx);
                });
            }
        });
    });
}

/// Puts the menu bar up (about 10 ms of `AppKit` menus). `main` calls it once the first frame is drawn.
pub fn show(cx: &mut App) {
    cx.set_menus(menus(cx));
}

fn on_window(cx: &mut App, f: impl FnOnce(&mut gpui_kit::Window) + 'static) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            let _ = window.update(cx, |_, window, _| f(window));
        }
    });
}

/// An editor command by name (the editor's actions aren't exported; the menu only names them).
fn editor_item(cx: &App, label: &'static str, name: &str, os: OsAction) -> Option<MenuItem> {
    let action = cx.build_action(name, None).ok()?;
    Some(MenuItem::Action {
        name: label.into(),
        action,
        os_action: Some(os),
        checked: false,
        disabled: false,
    })
}

fn menus(cx: &App) -> Vec<Menu> {
    let edit = [
        ("Undo", "editor::Undo", OsAction::Undo),
        ("Redo", "editor::Redo", OsAction::Redo),
        ("Cut", "editor::Cut", OsAction::Cut),
        ("Copy", "editor::Copy", OsAction::Copy),
        ("Paste", "editor::Paste", OsAction::Paste),
        ("Select All", "editor::SelectAll", OsAction::SelectAll),
    ];
    let mut edit_items: Vec<MenuItem> = Vec::new();
    for (i, (label, name, os)) in edit.into_iter().enumerate() {
        if i == 2 {
            edit_items.push(MenuItem::separator());
        }
        edit_items.extend(editor_item(cx, label, name, os));
    }
    vec![
        Menu::new("Spectrum").items([
            MenuItem::action("About Spectrum", ShowAbout),
            MenuItem::action("Check for Updates…", CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action("Settings…", ShowSettings),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Spectrum", HideSpectrum),
            MenuItem::action("Hide Others", HideOtherApps),
            MenuItem::action("Show All", ShowAllApps),
            MenuItem::separator(),
            MenuItem::action("Quit Spectrum", QuitSpectrum),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Project…", NewProject),
            MenuItem::action("New File…", NewFile),
            MenuItem::separator(),
            MenuItem::action("Save", SaveFile),
            MenuItem::action("Close Tab", CloseTab),
            MenuItem::separator(),
            MenuItem::action("Show Projects", ShowProjects),
        ]),
        Menu::new("Edit").items(edit_items),
        Menu::new("View").items([
            MenuItem::action("Command Palette…", ShowCommandPalette),
            MenuItem::separator(),
            MenuItem::action("Show Editor Only", ShowEditorOnly),
            MenuItem::action("Show Editor and PDF", ShowEditorAndPdf),
            MenuItem::action("Show PDF Only", ShowPdfOnly),
            MenuItem::separator(),
            MenuItem::action("Show or Hide Sidebar", ToggleSidebar),
            MenuItem::action("Show or Hide Tools", ToggleTools),
            MenuItem::separator(),
            MenuItem::action("Enter or Leave Full Screen", ToggleFullScreen),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimise", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
        ]),
    ]
}
