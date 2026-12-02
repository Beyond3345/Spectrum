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
        // Menu bar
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
        // Command Palette: its groups
        /// A palette group.
        SectionAppearance,
        /// A palette group.
        SectionFiles,
        /// A palette group.
        SectionInsert,
        /// A palette group.
        SectionProject,
        /// A palette group.
        SectionView,
        /// A palette group.
        SectionApp,
        /// A palette group.
        SectionProjects,
        /// A palette group: a row per Settings pane.
        SectionSettings,
        /// A palette group: a row per Tools tab.
        SectionTools,
        // Command Palette: its commands
        /// Palette command: Quick Open.
        CmdGoToFile,
        /// Palette command.
        CmdNewFile,
        /// Palette command.
        CmdNewFolder,
        /// Palette command: the diagram composer.
        CmdDrawDiagram,
        /// Palette command.
        CmdRenameFile,
        /// Palette command (macOS).
        CmdMoveToBin,
        /// Palette command (Windows).
        CmdMoveToRecycleBin,
        /// Palette command.
        CmdRefreshFiles,
        /// Palette command: compile the project.
        CmdCompile,
        /// Palette command.
        CmdCompileOpen,
        /// Palette command.
        CmdStopCompile,
        /// Palette command.
        CmdRecompileFromScratch,
        /// Palette command.
        CmdRecompileAll,
        /// Palette command.
        CmdSaveCheckpoint,
        /// Palette command.
        CmdCloseTab,
        /// Palette command.
        CmdShowEditorOnly,
        /// Palette command.
        CmdShowEditorAndPdf,
        /// Palette command.
        CmdShowPdfOnly,
        /// Palette command.
        CmdInsertFigure,
        /// Palette command.
        CmdInsertTable,
        /// Palette command.
        CmdToggleTools,
        /// Palette command.
        CmdToggleReferences,
        /// Palette command.
        CmdCheckGrammar,
        /// Palette command.
        CmdToggleInsights,
        /// Palette command.
        CmdSyncGithub,
        /// Palette command.
        CmdToggleSidebar,
        /// Palette command: back to Projects Home.
        CmdShowProjects,
        /// Palette command.
        CmdCheckUpdates,
        /// Palette command: the first-run setup page.
        CmdShowSetup,
        /// Palette command.
        CmdNewProject,
        /// Palette command.
        CmdLightAppearance,
        /// Palette command.
        CmdDarkAppearance,
        /// Palette command.
        CmdSystemAppearance,
        /// Palette command.
        CmdSpectrumColours,
        /// Palette command.
        CmdSimpleColours,
        /// Palette command.
        CmdThemePreview,
        /// Palette command opening Settings on a pane.
        CmdSettingsPane,
        /// Palette command opening the Tools panel on a tab.
        CmdToolsTab,
        /// The Command Palette's field.
        PaletteCommandPlaceholder,
        /// The Command Palette when nothing matches.
        PaletteCommandEmpty,
        /// Quick Open's field.
        QuickOpenPlaceholder,
        /// Quick Open when nothing matches.
        QuickOpenEmpty,
        // The Tools panel's tabs
        /// Tools panel tab.
        ToolsLogs,
        /// Tools panel tab.
        ToolsReview,
        /// Tools panel tab: checkpoints.
        ToolsVersions,
        /// Tools panel tab (a brand name: not translated).
        ToolsGithub,
    }
}
