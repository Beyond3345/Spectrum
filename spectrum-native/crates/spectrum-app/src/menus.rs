//! The macOS menu bar (Windows has none: its title bar holds the controls) and the app-wide actions
//! behind it: About, Check for Updates, Settings, Hide, Quit (which saves first: [`crate::quit`]),
//! the Edit commands of the focused editor, View and Window. Its words are the UI's language
//! (`spectrum_i18n::shell`); [`crate::locale::apply`] puts it up again when that changes.

use gpui_kit::{App, Menu, MenuItem, OsAction, SystemMenuType};
use spectrum_i18n::shell::Key;
use spectrum_ui::tr;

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

/// Puts the menu bar up (about 10 ms of `AppKit` menus), in the UI's language. `main` calls it once the
/// first frame is drawn, and a change of language again.
pub fn show(cx: &mut App) {
    let menus = menus(cx);
    let window_menu = menus.len() - 1;
    cx.set_menus(menus);
    #[cfg(target_os = "macos")]
    mac::mark_window_menu(window_menu);
    #[cfg(not(target_os = "macos"))]
    let _ = window_menu;
}

fn on_window(cx: &mut App, f: impl FnOnce(&mut gpui_kit::Window) + 'static) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            let _ = window.update(cx, |_, window, _| f(window));
        }
    });
}

/// An editor command by name (the editor's actions aren't exported; the menu only names them).
fn editor_item(cx: &App, label: Key, name: &str, os: OsAction) -> Option<MenuItem> {
    let action = cx.build_action(name, None).ok()?;
    Some(MenuItem::Action {
        name: tr(cx, label).into(),
        action,
        os_action: Some(os),
        checked: false,
        disabled: false,
    })
}

fn menus(cx: &App) -> Vec<Menu> {
    let edit = [
        (Key::Undo, "editor::Undo", OsAction::Undo),
        (Key::Redo, "editor::Redo", OsAction::Redo),
        (Key::Cut, "editor::Cut", OsAction::Cut),
        (Key::Copy, "editor::Copy", OsAction::Copy),
        (Key::Paste, "editor::Paste", OsAction::Paste),
        (Key::SelectAll, "editor::SelectAll", OsAction::SelectAll),
    ];
    let mut edit_items: Vec<MenuItem> = Vec::new();
    for (i, (label, name, os)) in edit.into_iter().enumerate() {
        if i == 2 {
            edit_items.push(MenuItem::separator());
        }
        edit_items.extend(editor_item(cx, label, name, os));
    }
    let t = |key| tr(cx, key);
    vec![
        // the app menu: macOS shows the app's name, whatever this says
        Menu::new("Spectrum").items([
            MenuItem::action(t(Key::AboutSpectrum), ShowAbout),
            MenuItem::action(t(Key::CheckForUpdates), CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action(t(Key::Settings), ShowSettings),
            MenuItem::separator(),
            MenuItem::os_submenu(t(Key::Services), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(t(Key::HideSpectrum), HideSpectrum),
            MenuItem::action(t(Key::HideOthers), HideOtherApps),
            MenuItem::action(t(Key::ShowAll), ShowAllApps),
            MenuItem::separator(),
            MenuItem::action(t(Key::QuitSpectrum), QuitSpectrum),
        ]),
        Menu::new(t(Key::FileMenu)).items([
            MenuItem::action(t(Key::NewProject), NewProject),
            MenuItem::action(t(Key::NewFile), NewFile),
            MenuItem::separator(),
            MenuItem::action(t(Key::Save), SaveFile),
            MenuItem::action(t(Key::CloseTab), CloseTab),
            MenuItem::separator(),
            MenuItem::action(t(Key::ShowProjects), ShowProjects),
        ]),
        Menu::new(t(Key::EditMenu)).items(edit_items),
        Menu::new(t(Key::ViewMenu)).items([
            MenuItem::action(t(Key::CommandPalette), ShowCommandPalette),
            MenuItem::separator(),
            MenuItem::action(t(Key::ShowEditorOnly), ShowEditorOnly),
            MenuItem::action(t(Key::ShowEditorAndPdf), ShowEditorAndPdf),
            MenuItem::action(t(Key::ShowPdfOnly), ShowPdfOnly),
            MenuItem::separator(),
            MenuItem::action(t(Key::ToggleSidebar), ToggleSidebar),
            MenuItem::action(t(Key::ToggleTools), ToggleTools),
            MenuItem::separator(),
            MenuItem::action(t(Key::ToggleFullScreen), ToggleFullScreen),
        ]),
        // last: `show` marks it as macOS's Window menu
        Menu::new(t(Key::WindowMenu)).items([
            MenuItem::action(t(Key::Minimise), MinimizeWindow),
            MenuItem::action(t(Key::Zoom), ZoomWindow),
        ]),
    ]
}

/// GPUI marks the Window menu (where macOS lists the open windows) only when it is named "Window";
/// any language's is marked here by its place.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac {
    use objc2::runtime::AnyObject;

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        static NSApp: *mut AnyObject;
    }

    pub(super) fn mark_window_menu(index: usize) {
        let Ok(index) = isize::try_from(index) else {
            return;
        };
        // SAFETY: `NSApp` is AppKit's application object (nil before one is made, as in tests); every
        // object below is checked for nil, and the menu messages run on the main thread, where GPUI
        // has just set the menu bar.
        unsafe {
            let app = NSApp;
            if app.is_null() {
                return;
            }
            let main: *mut AnyObject = objc2::msg_send![app, mainMenu];
            if main.is_null() {
                return;
            }
            let count: isize = objc2::msg_send![main, numberOfItems];
            if index >= count {
                return;
            }
            let item: *mut AnyObject = objc2::msg_send![main, itemAtIndex: index];
            let menu: *mut AnyObject = if item.is_null() {
                return;
            } else {
                objc2::msg_send![item, submenu]
            };
            if !menu.is_null() {
                let () = objc2::msg_send![app, setWindowsMenu: menu];
            }
        }
    }
}
