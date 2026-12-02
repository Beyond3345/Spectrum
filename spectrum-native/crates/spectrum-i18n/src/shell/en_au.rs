//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::AboutSpectrum => "About Spectrum",
        Key::CheckForUpdates => "Check for Updates…",
        Key::Settings => "Settings…",
        Key::Services => "Services",
        Key::HideSpectrum => "Hide Spectrum",
        Key::HideOthers => "Hide Others",
        Key::ShowAll => "Show All",
        Key::QuitSpectrum => "Quit Spectrum",
        Key::FileMenu => "File",
        Key::NewProject => "New Project…",
        Key::NewFile => "New File…",
        Key::Save => "Save",
        Key::CloseTab => "Close Tab",
        Key::ShowProjects => "Show Projects",
        Key::EditMenu => "Edit",
        Key::Undo => "Undo",
        Key::Redo => "Redo",
        Key::Cut => "Cut",
        Key::Copy => "Copy",
        Key::Paste => "Paste",
        Key::SelectAll => "Select All",
        Key::ViewMenu => "View",
        Key::CommandPalette => "Command Palette…",
        Key::ShowEditorOnly => "Show Editor Only",
        Key::ShowEditorAndPdf => "Show Editor and PDF",
        Key::ShowPdfOnly => "Show PDF Only",
        Key::ToggleSidebar => "Show or Hide Sidebar",
        Key::ToggleTools => "Show or Hide Tools",
        Key::ToggleFullScreen => "Enter or Leave Full Screen",
        Key::WindowMenu => "Window",
        Key::Minimise => "Minimise",
        Key::Zoom => "Zoom",
        Key::BackTo => "Back to {name}",
    }
}
