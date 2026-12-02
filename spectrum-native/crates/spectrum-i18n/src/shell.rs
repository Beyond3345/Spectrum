//! spectrum-app's frame: the menu bar, Projects Home, the workspace's title bar, tabs and
//! sidebar, the command palette, context menus, updates and toasts.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// Menu bar › Spectrum.
        AboutSpectrum,
        /// Menu bar › Spectrum.
        CheckForUpdates,
        /// Menu bar › Spectrum.
        Settings,
        /// Menu bar › Spectrum: macOS's Services submenu.
        Services,
        /// Menu bar › Spectrum.
        HideSpectrum,
        /// Menu bar › Spectrum.
        HideOthers,
        /// Menu bar › Spectrum.
        ShowAll,
        /// Menu bar › Spectrum.
        QuitSpectrum,
        /// The menu bar's File menu.
        FileMenu,
        /// Menu bar › File.
        NewProject,
        /// Menu bar › File.
        NewFile,
        /// Menu bar › File.
        Save,
        /// Menu bar › File.
        CloseTab,
        /// Menu bar › File: back to Projects Home.
        ShowProjects,
        /// The menu bar's Edit menu.
        EditMenu,
        /// Menu bar › Edit.
        Undo,
        /// Menu bar › Edit.
        Redo,
        /// Menu bar › Edit.
        Cut,
        /// Menu bar › Edit.
        Copy,
        /// Menu bar › Edit.
        Paste,
        /// Menu bar › Edit.
        SelectAll,
        /// The menu bar's View menu.
        ViewMenu,
        /// Menu bar › View.
        CommandPalette,
        /// Menu bar › View.
        ShowEditorOnly,
        /// Menu bar › View.
        ShowEditorAndPdf,
        /// Menu bar › View.
        ShowPdfOnly,
        /// Menu bar › View.
        ToggleSidebar,
        /// Menu bar › View.
        ToggleTools,
        /// Menu bar › View.
        ToggleFullScreen,
        /// The menu bar's Window menu.
        WindowMenu,
        /// Menu bar › Window.
        Minimise,
        /// Menu bar › Window.
        Zoom,
        /// The project switcher's first item: back to the folder (or Home) the project is in.
        BackTo,
    }
}
