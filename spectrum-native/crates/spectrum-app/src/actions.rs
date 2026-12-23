//! The app's actions (verb-noun) and their key bindings: Cmd on macOS, Ctrl on Windows.

use gpui_kit::{App, KeyBinding};
use spectrum_theme::ToolsTab;

gpui_kit::actions!(
    spectrum,
    [
        ShowCommandPalette,
        QuickOpen,
        ShowProjects,
        ShowThemePreview,
        ShowSetupPage,
        ShowSettings,
        NewProject,
        GoUpFolder,
        OpenProject,
        ToggleSidebar,
        NewFile,
        NewFolder,
        RenameFile,
        EditDiagram,
        DrawDiagram,
        MoveFileToBin,
        RefreshFiles,
        CompileProject,
        CompileOpenDocument,
        /// ⌘/Ctrl-Return in the edit box of the agent's review.
        ApplyHunkEdit,
        RecompileFromScratch,
        RecompileAll,
        StopCompile,
        SaveFile,
        SaveCheckpoint,
        CloseTab,
        NextTab,
        PreviousTab,
        ShowEditorOnly,
        ShowEditorAndPdf,
        ShowPdfOnly,
        ToggleTools,
        ToggleAssistant,
        ToggleAgent,
        InsertFigure,
        AddTodoHere,
        /// The editor's right-click menu (2.8): the selection in a `jyutpingscope`.
        WrapInJyutpingScope,
        /// The editor's right-click menu (2.8): the selection in `\xjyutping*{…}`.
        AddJyutpingToSelection,
        /// Better BibTeX's picker, its choices cited at the cursor.
        CiteFromZotero,
        InsertTable,
        ToggleReferences,
        ToggleInsights,
        SyncWithGitHub,
        CheckGrammar,
        UseLightAppearance,
        UseDarkAppearance,
        UseSystemAppearance,
        UseSpectrumColours,
        UseSimpleColours,
        QuitSpectrum,
        ShowAbout,
        CheckForUpdates,
        HideSpectrum,
        HideOtherApps,
        ShowAllApps,
        MinimizeWindow,
        ZoomWindow,
        ToggleFullScreen,
    ]
);

// AI autocomplete, named as the editor's shortcut table (2e) binds it (Alt-/ in the editor);
// the workspace answers it, as only it knows the models
gpui_kit::actions!(editor, [SuggestCompletion]);

/// Opens Settings on one of its panes (the Command Palette's "Settings: …" rows). The pane
/// travels with the action, so no global has to be set first.
#[derive(Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = spectrum, no_json, no_register)]
pub struct OpenSettingsPane {
    pub pane: crate::settings::catalogue::Pane,
}

/// Opens the Tools panel on one of its tabs (the Command Palette's "Tools: …" rows).
#[derive(Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = spectrum, no_json, no_register)]
pub struct OpenToolsTab {
    pub tab: ToolsTab,
}

/// `mod-…` with the platform's command key.
#[cfg(target_os = "macos")]
macro_rules! keys {
    ($rest:literal) => {
        concat!("cmd-", $rest)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! keys {
    ($rest:literal) => {
        concat!("ctrl-", $rest)
    };
}

/// Binds every shortcut. The global ones work wherever focus is; New, rename and Bin only
/// where they mean something (`Home`, `Workspace`, `FileTree` contexts).
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(keys!("shift-p"), ShowCommandPalette, None),
        KeyBinding::new(keys!("p"), QuickOpen, None),
        // 2.8's Settings key (fixed: `fixed_shortcuts` lists it)
        KeyBinding::new(keys!(","), ShowSettings, None),
        KeyBinding::new("escape", crate::settings::CloseSettings, Some("Settings")),
        // 2.8's sidebar shortcut
        KeyBinding::new(keys!("\\"), ToggleSidebar, Some("Workspace")),
        KeyBinding::new(keys!("enter"), CompileProject, Some("Workspace")),
        KeyBinding::new(keys!("shift-enter"), CompileOpenDocument, Some("Workspace")),
        // nearer the edit box than the workspace, so it comes before Compile there
        KeyBinding::new(keys!("enter"), ApplyHunkEdit, Some("AgentEdit")),
        // 2.8's Save and view keys
        KeyBinding::new(keys!("s"), SaveFile, Some("Workspace")),
        // 2.8's Save checkpoint (the shortcut table's saveVersion)
        KeyBinding::new(keys!("shift-s"), SaveCheckpoint, Some("Workspace")),
        // as browsers and editors do on both systems (fixed: `fixed_shortcuts` lists them)
        KeyBinding::new("ctrl-tab", NextTab, Some("Workspace")),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, Some("Workspace")),
        KeyBinding::new(keys!("1"), ShowEditorOnly, Some("Workspace")),
        KeyBinding::new(keys!("2"), ShowEditorAndPdf, Some("Workspace")),
        KeyBinding::new(keys!("3"), ShowPdfOnly, Some("Workspace")),
        KeyBinding::new(keys!("n"), NewProject, Some("Home")),
        // Finder's Enclosing Folder; 2.8's Home
        KeyBinding::new(keys!("up"), GoUpFolder, Some("Home")),
        KeyBinding::new(keys!("\\"), ToggleSidebar, Some("Home")),
        KeyBinding::new(keys!("n"), NewFile, Some("Workspace")),
        KeyBinding::new(keys!("shift-n"), NewFolder, Some("Workspace")),
        KeyBinding::new("f2", RenameFile, Some("FileTree")),
        // Finder's Move to Bin; Windows' Delete key sends to the Recycle Bin
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-backspace", MoveFileToBin, Some("FileTree")),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("delete", MoveFileToBin, Some("FileTree")),
        // the app menu's keys (Windows closes with Alt+F4 and the title bar's buttons)
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-q", QuitSpectrum, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-h", HideSpectrum, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("alt-cmd-h", HideOtherApps, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("f11", ToggleFullScreen, None),
    ]);
}
