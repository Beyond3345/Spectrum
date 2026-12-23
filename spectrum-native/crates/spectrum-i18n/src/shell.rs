//! spectrum-app's frame: the menu bar, Projects Home, the workspace's title bar, tabs and
//! sidebar, the command palette, context menus, updates and toasts.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod templates;
mod zh_cn;
mod zh_hk;
mod zh_tw;

pub use templates::{category_label, tag_label, template_description, template_label};

crate::area! {
    zh_hk;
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
        // The sidebar: the Files tree, its menus, the Outline dock
        /// A file's or project's menu (macOS).
        ShowInFinder,
        /// A file's or project's menu (Windows).
        ShowInFileExplorer,
        /// The Files tree's menu on a diagram.
        EditDiagram,
        /// The Files tree's menu: a new bibliography file.
        NewBib,
        /// The Files tree's menus: copy files in.
        UploadFiles,
        /// The Files tree's menus: copy a folder in.
        UploadFolder,
        /// The Files tree's menu on a document.
        SetAsMainFile,
        /// The Files tree's menu on a file.
        RenameMenu,
        /// The Files tree's menu on a file (macOS).
        MoveToBinMenu,
        /// The Files tree's menu on a file (Windows).
        MoveToRecycleBinMenu,
        /// The Files tree's menu and its header button's tooltip.
        Refresh,
        /// Notice: an upload copied nothing.
        NothingUploaded,
        /// Notice: why an upload copied nothing.
        NothingUploadedDetail,
        /// Toast: one file uploaded.
        UploadedOne,
        /// Toast: several files uploaded.
        UploadedMany,
        /// The Files tree's badge on the main document.
        BadgeMain,
        /// The Files tree's badge on a conflicted copy.
        BadgeCopy,
        /// The Files tree when its filter matches nothing.
        NoFileMatches,
        /// The Files tree of an empty project.
        NoFilesYet,
        /// The Files header's button tooltip.
        TipNewFile,
        /// The Files header's button tooltip.
        TipNewFolder,
        /// The Files header's ⋯ menu, named for screen readers.
        FilesActions,
        /// The Files header's ⋯ menu.
        ExpandAll,
        /// The Files header's ⋯ menu.
        CollapseAll,
        /// The Outline dock's title with no file open.
        Outline,
        /// The Outline dock's title: the open file's name after it.
        OutlineOf,
        /// The Outline dock: a float, its kind (`OutlineFigure` …) and caption.
        OutlineFloat,
        /// The Outline dock: a float numbered by the compile (Typst), its kind, number and caption.
        OutlineFloatNumbered,
        /// The Outline dock: a float's kind.
        OutlineFigure,
        /// The Outline dock: a float's kind.
        OutlineTable,
        /// The Outline dock: a float's kind.
        OutlineAlgorithm,
        /// The Outline dock: a float's kind (a code listing).
        OutlineListing,
        /// The Outline dock when the file has no headings.
        NoHeadings,
        /// The Outline dock with no document open.
        OpenForHeadings,
        /// The Settings row at the sidebar's foot.
        SidebarSettings,
        /// The Research tab while it loads.
        OpeningResearch,
        // File actions' notices (file_ops, the tree's drag and drop)
        /// Notice detail: a name Windows or a sync app can't hold.
        FileUnfit,
        /// Notice: a path outside what may be changed.
        PathCantChange,
        /// Notice detail.
        PathThroughLink,
        /// Notice: a name that can't be used.
        CantUseName,
        /// Notice: a new file or folder failed.
        CouldntCreate,
        /// Notice detail.
        NameTaken,
        /// Notice: writing a new file failed.
        CouldntWrite,
        /// Notice: a rename or move failed.
        CouldntRename,
        /// Notice: a move whose paths in other files weren't rewritten.
        RefsNotUpdated,
        /// Notice detail: the reason, then how to undo (the checkpoint's name stays English: it is saved in the project).
        RefsNotUpdatedDetail,
        /// Notice: a checkpoint before a change failed.
        CouldntSaveCheckpoint,
        /// Notice (macOS).
        CouldntMoveToBin,
        /// Notice (Windows).
        CouldntMoveToRecycleBin,
        /// Notice detail.
        NoLongerThere,
        /// Notice detail: the Bin left it where it was.
        StillInProject,
        /// Notice: Undo of a move to the Bin failed.
        CouldntPutBack,
        /// Notice detail.
        NoCopyToPutBack,
        /// Notice detail.
        SomethingThereNow,
        /// Notice action (macOS).
        PutBackFromBin,
        /// Notice action (Windows).
        PutBackFromRecycleBin,
        /// Notice: a permanent delete failed.
        CouldntDelete,
        /// Upload notice detail: a name inside an uploaded folder.
        UnfitInside,
        /// Notice: an upload failed.
        CouldntUpload,
        /// Upload notice detail.
        FolderReserved,
        /// Upload notice detail.
        NotAFolder,
        /// Upload notice: a name that can't be used.
        CantUpload,
        /// Upload notice.
        CantUploadIntoItself,
        /// Upload notice detail.
        CantUploadIntoItselfDetail,
        /// Upload notice detail.
        OutsideProject,
        /// Upload notice: copying one item failed.
        CouldntUploadName,
        /// Notice: a drop onto a folder holding that name already (the project's top).
        AlreadyInProjectFolder,
        /// Notice: a drop onto a folder holding that name already.
        AlreadyInFolder,
        /// Notice detail.
        RenameOneFirst,
        // The workspace: title bar, toolbar, tabs, template bar, editor menu
        /// The editor toolbar's button tooltip.
        ToolbarInsert,
        /// The editor toolbar's button tooltip.
        ToolbarFigure,
        /// The editor toolbar's button tooltip.
        ToolbarTable,
        /// The editor toolbar's button tooltip.
        ToolbarDiagram,
        /// The editor toolbar's button tooltip.
        ToolbarJyutping,
        /// The editor toolbar's button tooltip.
        ToolbarInsights,
        /// The editor toolbar's button tooltip.
        ToolbarGrammar,
        /// The editor toolbar's button tooltip.
        ToolbarTools,
        /// The editor toolbar's button tooltip.
        ToolbarAssistant,
        /// The editor toolbar's button tooltip.
        ToolbarAgent,
        /// The title bar's Home button tooltip.
        TipProjects,
        /// The title bar's search pill.
        SearchPill,
        /// The title bar's view switcher, named for screen readers.
        ViewEditorOnly,
        /// The title bar's view switcher, named for screen readers.
        ViewEditorAndPdf,
        /// The title bar's view switcher, named for screen readers.
        ViewPdfOnly,
        /// The title bar's checkpoint button tooltip with its shortcut.
        TipSaveCheckpointKeys,
        /// The title bar's Compile button while a build runs.
        CompileStop,
        /// The template bar's button: keep the changes in the template.
        SaveTemplate,
        /// Toast: a template saved.
        SavedTemplate,
        /// The template bar's button.
        SaveAsNewTemplate,
        /// The template bar's button: close the copy.
        Done,
        /// Dialog: closing a template copy with unsaved changes.
        CloseTemplateUnsaved,
        /// Dialog detail.
        CloseTemplateUnsavedDetail,
        /// A dialog's button.
        Close,
        /// The template bar's line.
        EditingTemplateCopy,
        /// The project switcher while it loads.
        ReadingProjects,
        /// The project switcher's item.
        SaveAsTemplate,
        /// A tab's mark for a file that was deleted.
        TabDeleted,
        /// The editor's place for a file that isn't text.
        NotText,
        /// The editor's right-click menu (LaTeX).
        WrapJyutping,
        /// The editor's right-click menu (LaTeX).
        AddJyutping,
        /// The editor's right-click menu (LaTeX).
        PreviewFigure,
        /// The editor's right-click menu.
        CiteFromZotero,
        /// The editor's right-click menu (Typst).
        FormatDocument,
        /// The editor's right-click menu.
        AddTodoHere,
        /// The editor's place with no file open.
        NoFileOpen,
        /// The editor's place while a file opens.
        Opening,
        /// The editor's place with no file open.
        ChooseAFile,
        // The workspace: naming, Quick Open's rows, the Bin
        /// The Files tree's filter field.
        FilterFiles,
        /// Save as template: the suggested name for a template copy's template.
        NameCopy,
        /// Quick Open: a row's kind.
        KindSource,
        /// Quick Open: a row's kind.
        KindBibliography,
        /// Quick Open: a row's kind.
        KindDiagram,
        /// Quick Open: a row's kind.
        KindImage,
        /// Quick Open: a row's kind.
        KindFile,
        /// Quick Open: where a heading is.
        HeadingAt,
        /// The Files tree's name field for a new file.
        FileNamePlaceholder,
        /// The Files tree's name field for a new folder.
        FolderNamePlaceholder,
        /// The Files tree's name field when renaming.
        NewNamePlaceholder,
        /// Dialog detail (macOS).
        FolderToBin,
        /// Dialog detail (Windows).
        FolderToRecycleBin,
        /// Dialog detail (macOS).
        PutBackFromBinLater,
        /// Dialog detail (Windows).
        PutBackFromRecycleBinLater,
        /// Dialog (macOS).
        MoveToBinAsk,
        /// Dialog (Windows).
        MoveToRecycleBinAsk,
        /// Dialog button (macOS).
        MoveToBinButton,
        /// Dialog button (Windows).
        MoveToRecycleBinButton,
        /// Toast (macOS).
        MovedToBin,
        /// Toast (Windows).
        MovedToRecycleBin,
        /// Toast: an item deleted for good.
        Deleted,
        /// Dialog: the Bin refused an item.
        DeletePermanentlyAsk,
        /// Dialog detail (macOS).
        CantBinDeleteDetail,
        /// Dialog detail (Windows).
        CantRecycleDeleteDetail,
        /// Dialog button.
        DeletePermanently,
        /// Toast: Undo put an item back.
        PutBack,
        // Projects Home: title bar, places, sidebar
        /// Home's search field.
        SearchProjects,
        /// Notice: a project whose folder went.
        CantOpenProject,
        /// Notice detail.
        FolderNotAt,
        /// Notice action.
        ChooseLocate,
        /// Home's title bar trail, first part.
        CrumbProjects,
        /// Home's top folder: the sidebar and the trail.
        PlaceHome,
        /// Home's sidebar and trail.
        PlaceAll,
        /// Home's sidebar and trail.
        PlaceArchived,
        /// Home's sidebar and title.
        PlaceGithub,
        /// Home's title bar pill.
        SearchCommandsPill,
        /// Home's sidebar: a folder's arrow, named for screen readers.
        CollapseFolder,
        /// Home's sidebar: a folder's arrow, named for screen readers.
        ExpandFolder,
        /// Home's sidebar heading (small capitals).
        HeadingTags,
        /// Home's sidebar heading (small capitals).
        HeadingSources,
        /// Home's sidebar with no tags.
        TagsHint,
        /// Home's sidebar link to the template gallery.
        Templates,
        /// A tag colour (Finder's names).
        TagGreen,
        /// A tag colour.
        TagOrange,
        /// A tag colour.
        TagRed,
        /// A tag colour.
        TagYellow,
        /// A tag colour.
        TagPurple,
        /// A tag colour.
        TagTeal,
        /// A tag colour.
        TagBlue,
        // Projects Home: menus and what they do
        /// A missing project's menu: point it at its folder.
        Locate,
        /// A project's menu.
        RemoveFromList,
        /// A project's or folder's menu.
        Open,
        /// A project's menu.
        Duplicate,
        /// A project's menu.
        TagsMenu,
        /// A project's or folder's menu.
        MoveToFolderMenu,
        /// A project's menu.
        Archive,
        /// An archived project's menu.
        Unarchive,
        /// A folder's menu.
        CustomiseFolderMenu,
        /// A folder's menu.
        DeleteMenu,
        /// A tag's menu: its colours' heading.
        Colour,
        /// A tag's menu: a colour from its name.
        Automatic,
        /// Home's + New button.
        NewButton,
        /// + New's menu.
        BlankProject,
        /// + New's menu.
        FromTemplate,
        /// + New's menu.
        FromUniverse,
        /// + New's menu.
        UploadZip,
        /// + New's menu.
        FromArxiv,
        /// + New's menu.
        OpenExistingFolder,
        /// Notice: a folder dropped into itself.
        CantMoveFolder,
        /// Notice detail.
        CantMoveFolderDetail,
        /// Dialog detail: deleting a folder inside another.
        DeleteFolderInto,
        /// Dialog detail: deleting a top folder.
        DeleteFolderTop,
        /// Dialog.
        DeleteFolderAsk,
        /// A dialog's button.
        Delete,
        /// Toast.
        Archived,
        /// Toast.
        Unarchived,
        /// Dialog.
        RemoveAsk,
        /// Dialog detail.
        RemoveAskDetail,
        /// A dialog's button.
        Remove,
        /// Dialog detail's last line: the project is in a sync folder (iCloud Drive, OneDrive…).
        GoesFromOtherComputers,
        /// Dialog detail (macOS): the path, then the sync line.
        ProjectToBin,
        /// Dialog detail (Windows): the path, then the sync line.
        ProjectToRecycleBin,
        /// Notice (macOS).
        CouldntBinProject,
        /// Notice (Windows).
        CouldntRecycleProject,
        /// Toast (macOS).
        MovedProjectToBin,
        /// Toast (Windows).
        MovedProjectToRecycleBin,
        /// Toast: a missing project located.
        Found,
        // The project switcher
        /// The project switcher.
        GoToHome,
        /// The project switcher: the folder above, as a submenu.
        UpTo,
        /// The project switcher: every folder from the top, as a submenu.
        BrowseAllFolders,
        /// The project switcher: an empty folder.
        NoProjectsHere,
        // Projects Home: the grid and list
        /// Home's count of what a place holds, and a drag's label: one.
        ItemsOne,
        /// Home's count of what a place holds, and a drag's label: several.
        ItemsMany,
        /// A folder tile's count: one.
        ProjectsOne,
        /// A folder tile's count: several.
        ProjectsMany,
        /// Home's sort button.
        SortBy,
        /// Home's sort menu.
        SortName,
        /// Home's sort menu (a folder).
        SortDateChanged,
        /// Home's sort menu (a folder).
        SortDateCreated,
        /// Home's sort menu (All Projects, a tag, Archived).
        SortModified,
        /// Home's sort menu (All Projects, a tag, Archived).
        SortCreated,
        /// Home's sort menu.
        NewestFirst,
        /// Home's sort menu.
        OldestFirst,
        /// Home's layout switch, named for screen readers.
        LayoutGrid,
        /// Home's layout switch, named for screen readers.
        LayoutList,
        /// Home's button when its sidebar is hidden.
        ShowTheSidebar,
        /// A project tile: when it was made ({when} is "3 days ago").
        CreatedWhen,
        /// A project tile: when it last changed.
        UpdatedWhen,
        /// A project tile whose folder went.
        FolderMissing,
        /// A project tile while searching: its date, then its folder.
        MetaIn,
        /// A folder tile while searching: the folder it is in.
        InPlace,
        /// A folder tile's line.
        Folder,
        /// A project tile's ⋯ menu, named for screen readers.
        ProjectActions,
        /// A folder tile's ⋯ menu, named for screen readers.
        FolderActions,
        /// Home's search when nothing matches.
        NothingHasName,
        /// Home's search when nothing matches.
        NothingHasNameHint,
        /// Home with no projects.
        NoProjectsYet,
        /// Home with no projects.
        NoProjectsYetHint,
        /// All Projects with none.
        NoProjectsYetShort,
        /// An empty Home folder.
        FolderEmpty,
        /// An empty Home folder.
        FolderEmptyHint,
        /// Archived with none.
        NothingArchived,
        /// Archived with none.
        NothingArchivedHint,
        /// A tag with no projects.
        NoTaggedProject,
        /// A tag with no projects.
        NoTaggedProjectHint,
        // How long ago (Home, Research, Versions and others)
        /// Under a minute ago.
        JustNow,
        /// One minute ago.
        MinuteAgo,
        /// Minutes ago.
        MinutesAgo,
        /// One hour ago.
        HourAgo,
        /// Hours ago.
        HoursAgo,
        /// One day ago.
        DayAgo,
        /// Days ago.
        DaysAgo,
        /// One week ago.
        WeekAgo,
        /// Weeks ago.
        WeeksAgo,
        /// One month ago.
        MonthAgo,
        /// Months ago.
        MonthsAgo,
        /// One year ago.
        YearAgo,
        /// Years ago.
        YearsAgo,
        // Projects Home: Customise Folder
        /// Customise Folder: how to open the emoji viewer (macOS; the keys stay as they are).
        EmojiViewerMac,
        /// Customise Folder: how to open the emoji viewer (Windows).
        EmojiViewerWindows,
        /// Customise Folder: the plain folder colour, named for screen readers.
        NoColour,
        /// A folder colour.
        TagGrey,
        /// Customise Folder's emoji field.
        TypeEmoji,
        /// Customise Folder: the field holds more than one emoji.
        NotOneEmoji,
        /// The Customise Folder sheet's title.
        CustomiseFolder,
        /// Customise Folder's button: no symbol or emoji.
        Clear,
        /// Customise Folder's switch to the symbols.
        Symbols,
        /// Customise Folder's switch to the emoji.
        Emoji,
        // Projects Home: the template gallery
        /// The gallery's search field.
        SearchTemplates,
        /// Dialog.
        RestoreTemplateAsk,
        /// Dialog detail.
        RestoreTemplateDetail,
        /// Dialog button.
        Restore,
        /// Toast.
        RestoredTemplate,
        /// Dialog.
        DeleteTemplateAsk,
        /// Dialog detail.
        DeleteTemplateDetail,
        /// Toast: an uploaded template.
        AddedTemplate,
        /// A template card's badge: one the user added.
        BadgeYours,
        /// A template card's badge: a built-in one the user changed.
        BadgeEdited,
        /// A template card's ⋯ menu, named for screen readers.
        TemplateActions,
        /// A template card's menu.
        ContinueEditing,
        /// A template card's menu.
        EditTemplate,
        /// A template card's menu.
        RestoreOriginal,
        /// The gallery's first section chip.
        ChipAll,
        /// The gallery's chip.
        ChipFeatured,
        /// The gallery when nothing matches.
        NoMatchingTemplates,
        /// The gallery when nothing matches.
        NoMatchingTemplatesHint,
        /// The gallery sheet's title.
        ChooseTemplate,
        /// The gallery's button.
        UploadTemplate,
        // Projects Home: the GitHub view
        /// Toast: a repository fetched to this computer.
        RepoHereNow,
        /// A repository's button and menu: link it to a local project.
        Link,
        /// A repository's button and menu.
        GetFromGithub,
        /// A repository's menu.
        OpenOnGithub,
        /// A repository row's path line.
        RepoNotHere,
        /// A linked repository row's path line, then how it stands.
        RepoStanding,
        /// A linked repository row.
        UpToDateWhenChecked,
        /// A repository row's ⋯ menu, named for screen readers.
        RepoActions,
        /// A repository row's badge.
        BadgePublic,
        /// The GitHub view when signed out.
        SignInGithub,
        /// The GitHub view when signed out.
        SignInGithubDetail,
        /// The GitHub view's button.
        SettingsGithub,
        /// The GitHub view when the request failed.
        CouldntReachGithub,
        /// A button.
        TryAgain,
        /// A language server stopped for good; `{language}` is LaTeX or Typst.
        CheckingStopped,
        /// Its button.
        StartAgain,
        /// The GitHub view while it loads.
        AskingGithub,
        /// The GitHub view with no repositories.
        NoGithubProjects,
        /// The GitHub view with no repositories.
        NoGithubProjectsDetail,
        /// The GitHub view's search with no results.
        NoResultsFor,
        // Projects Home: sheets
        /// The name sheet's title.
        RenameFolder,
        /// The name sheet's title.
        RenameProject,
        /// The name sheet's title.
        RenameTag,
        /// The name sheet's button.
        Rename,
        /// A sheet's button: make the folder or project.
        Create,
        /// The tags sheet's title.
        TagsFor,
        /// The tags sheet's line.
        TypeNewTag,
        /// The move sheet's title.
        MoveToFolder,
        /// New project: a Typst Universe template.
        UniverseTemplate,
        /// New project: no template chosen.
        BlankProjectName,
        /// The New project sheet's title.
        NewProjectTitle,
        /// New project: the language row's label.
        WriteIn,
        /// New project: the template row's label.
        TemplateRow,
        /// New project: the location row's label.
        Where,
        /// New project: change the location.
        Change,
        /// The arXiv sheet's title.
        FromArxivTitle,
        /// The arXiv sheet's line.
        ArxivHint,
        /// The arXiv sheet's button.
        Import,
        /// A name field.
        ProjectNamePlaceholder,
        /// The tag name field.
        TagPlaceholder,
        /// The tags sheet's field.
        NewTagPlaceholder,
        /// Notice.
        CouldntMakeProject,
        /// The arXiv sheet's field.
        ArxivPlaceholder,
        /// The arXiv sheet's line for a bad ID.
        NotArxiv,
        /// The arXiv sheet's line.
        Downloading,
        /// The arXiv sheet's line with progress.
        DownloadingPercent,
        /// The arXiv sheet's line.
        Unpacking,
        /// Notice.
        CouldntImportArxiv,
        // Projects Home: Typst Universe
        /// Typst Universe's search field.
        SearchUniverse,
        /// A Typst Universe row whose licence isn't MIT-compatible.
        LicenceNote,
        /// Typst Universe while it loads.
        LoadingUniverse,
        /// Typst Universe when the list failed.
        CouldntLoadUniverse,
        /// Typst Universe's search with no results.
        NoTemplateNamed,
        /// Typst Universe offline.
        UniverseOffline,
        // Updates: the check, the pill, Home's banner, the Update sheet
        /// Notice: a newer version.
        UpdateOut,
        /// Notice detail.
        UpdateOutDetail,
        /// Notice.
        CouldntCheckUpdates,
        /// Notice.
        UpToDate,
        /// Notice detail.
        UpToDateDetail,
        /// The title bar's update pill tooltip.
        NewerSpectrumOut,
        /// Home's update banner: the version you have and the download's size.
        YouHaveVerified,
        /// Home's update banner without a signed release.
        YouHaveReleasePage,
        /// Home's update banner.
        UpdateReady,
        /// Home's update banner: hide it.
        Later,
        /// Home's update banner: Later's tooltip.
        HideForADay,
        /// Home's update banner: open the sheet.
        UpdateButton,
        /// The Update sheet's title.
        UpdateSpectrum,
        /// The Update sheet's badge (the algorithms stay as they are).
        VerifiedBadge,
        /// The Update sheet without notes.
        ReleasePageListsNew,
        /// The Update sheet's notes heading (small capitals).
        WhatsNewIn,
        /// The Update sheet's note while downloading and before restart.
        SavedBeforeRestart,
        /// The Update sheet's card.
        CheckingRelease,
        /// The Update sheet's card.
        ReadyToDownload,
        /// The Update sheet's card note.
        VerifiedBySpectrum,
        /// The Update sheet's card.
        DownloadingUpdate,
        /// The Update sheet's card.
        ReadyToInstall,
        /// The Update sheet's card.
        UpdateDidntFinish,
        /// The Update sheet's card.
        CantUpdateInPlace,
        /// The Update sheet's card.
        InstallFromPage,
        /// The Update sheet's button.
        DownloadAndUpdate,
        /// The Update sheet's button.
        RestartToUpdate,
        /// The Update sheet's link.
        ReleasePage,
        /// The Update sheet's link.
        SkipVersion,
        /// The Update sheet: the signed manifest names another version.
        SignedUpdateFor,
        /// The Update sheet: the installer couldn't start.
        CouldntStartUpdate,
        /// A notice at the start after a silent update failed on Windows; the setup's reason stands under it.
        UpdateNotInstalled,
        // Quitting, updating or leaving with unsaved changes
        /// The not-saved dialog: a file and why.
        FailedFile,
        /// The not-saved dialog (quitting): the files, then what to do.
        StillOpenQuitting,
        /// The not-saved dialog (updating).
        StillOpenUpdating,
        /// The not-saved dialog (leaving the project).
        StillOpenLeaving,
        /// The not-saved dialog's title.
        ChangesNotSaved,
        /// A dialog's button.
        Ok,
        // The setup page (first run)
        /// The setup page's LaTeX card while it looks.
        LookingTex,
        /// The setup page's Typst card while it looks.
        LookingTypst,
        /// The setup page's Markdown card while it looks.
        LookingPandoc,
        /// A setup card's state.
        StateReady,
        /// A setup card's state.
        StateBuiltIn,
        /// A setup card's state.
        StateNotFound,
        /// A setup card's state: a model is chosen.
        StateSetUp,
        /// The setup page's AI step tag.
        TagOptional,
        /// The LaTeX card: the TeX found ("TeX Live 2026", "MiKTeX").
        TexFound,
        /// The LaTeX card: a TeX found that it can't name.
        TexFoundUnnamed,
        /// The LaTeX card with no TeX installed.
        TectonicBuiltIn,
        /// The LaTeX card with nothing to compile.
        InstallTex,
        /// The Typst card.
        TypstBuiltIn,
        /// The Typst card.
        NoTypst,
        /// The Markdown card with Pandoc.
        MarkdownPandoc,
        /// The Markdown card.
        MarkdownNoPandoc,
        /// The setup page's first step.
        StepEngines,
        /// The setup page's link.
        SettingsEngines,
        /// The setup page's link.
        SettingsProviders,
        /// The setup page's link.
        SettingsAgents,
        /// The setup page's second step.
        StepAi,
        /// The setup page's AI card.
        ModelsProviders,
        /// The setup page's AI card.
        ModelsProvidersText,
        /// The setup page's agents card.
        LocalAgentsMcp,
        /// The setup page's agents card.
        LocalAgentsText,
        /// The setup page's third step.
        FirstProject,
        /// The setup page's third step.
        FirstProjectText,
        /// The setup page's link to the gallery.
        TemplatesLink,
        /// The setup page's link.
        OpenAFolder,
        /// The setup page's button.
        Continue,
        /// The setup page's title bar button.
        Skip,
        /// The setup page's heading.
        Welcome,
        /// The setup page's line.
        WelcomeText,
        // Save as template
        /// Save as template: the name field.
        TemplateName,
        /// Save as template: the description field.
        TemplateLine,
        /// Notice.
        CouldntSaveTemplate,
        /// Save as template sheet's title (from a template copy).
        SaveAsNewTemplateTitle,
        /// Save as template sheet's title.
        SaveAsTemplateTitle,
        /// Save as template: a field's label.
        FieldName,
        /// Save as template: a field's label.
        FieldSection,
        /// Save as template: a field's label.
        FieldDescription,
        /// Save as template while the sections load.
        ReadingSections,
        /// Save as template's button while it saves.
        Saving,
        // A file changed or deleted outside Spectrum; opening a file
        /// The changed-on-disk sheet's line.
        DiskChangedDetail,
        /// The changed-on-disk comparison's legend: lines only here.
        DiskYours,
        /// The changed-on-disk comparison's legend: lines only on disk.
        DiskOnDisk,
        /// The changed-on-disk sheet's button.
        Compare,
        /// The changed-on-disk sheet's button.
        UseTheirs,
        /// The changed-on-disk sheet's button.
        KeepMine,
        /// The changed-on-disk sheet's title.
        ChangedOnDisk,
        /// Notice.
        CouldntOpenFile,
        /// Notice: an opened file isn't UTF-8.
        OldEncoding,
        /// Notice: which encoding it is read and saved in.
        OldEncodingDetail,
        /// Notice: a save made a file in an old encoding UTF-8.
        NowUtf8,
        /// Notice: why, and what to change.
        NowUtf8Detail,
        /// Dialog: saving a file deleted outside Spectrum.
        DeletedOutside,
        /// Dialog detail.
        DeletedOutsideDetail,
        /// Dialog button.
        SaveAnyway,
        // The import offer
        /// The banner after an import.
        ImportedTidy,
        /// The banner after an import.
        ImportedTidyDetail,
        /// A banner's button.
        NotNow,
        /// The import banner's button.
        TidyWithAgent,
        // The Files tree's In text search
        /// In text's Aa switch, named for screen readers and its tooltip.
        MatchCase,
        /// In text's ab switch.
        WholeWords,
        /// In text's .* switch.
        RegularExpression,
        /// A switch's tooltip while it's on.
        SwitchOn,
        /// In text's heading before a search finishes.
        InText,
        /// In text's heading: how many lines match.
        InTextCount,
        /// In text's heading: more lines match than are listed.
        InTextCountMore,
        /// In text while it searches.
        Searching,
        /// In text with no matches.
        NoTextMatches,
        /// In text when the list is cut off.
        First100Matches,
        // Customise Folder: the symbol groups (shown in capitals)
        /// Customise Folder: a symbol group's heading.
        GroupPeople,
        /// Customise Folder: a symbol group's heading.
        GroupNature,
        /// Customise Folder: a symbol group's heading.
        GroupFood,
        /// Customise Folder: a symbol group's heading.
        GroupActivities,
        /// Customise Folder: a symbol group's heading.
        GroupTravel,
        /// Customise Folder: a symbol group's heading.
        GroupObjects,
        // The syntax check before a LaTeX compile
        /// The syntax-check sheet's title.
        SyntaxTitle,
        /// The syntax-check sheet's lead, one mistake.
        SyntaxLeadOne,
        /// The syntax-check sheet's lead, more than one.
        SyntaxLeadMany,
        /// The syntax-check sheet: where a mistake is.
        SyntaxWhere,
        /// The syntax-check sheet: the mistakes not listed.
        SyntaxMore,
        /// The syntax-check sheet's button.
        SyntaxCompileAnyway,
        // Compile's menu (the chevron beside Compile) and its notices
        /// Compile's menu: the heading over the other documents.
        CmCompile,
        /// Compile's menu: a Markdown project's heading.
        CmPdfEngine,
        /// Compile's menu: a LaTeX project's heading.
        CmCompiler,
        /// Compile's menu: a Typst project's heading.
        CmTypstVersion,
        /// Compile's menu: the default Typst, with the built-in one's version.
        CmTypstDefaultBuiltIn,
        /// Compile's menu: the default Typst.
        CmDefault,
        /// Compile's menu: a project's own choice back to the app's.
        CmUseDefault,
        /// Compile's menu: a project's own choice made the app's.
        CmUseForAll,
        /// Compile's menu: a heading.
        CmAutoCompile,
        /// Compile's menu: Auto compile.
        CmOff,
        /// Compile's menu: Auto compile.
        CmOn,
        /// Compile's menu: Auto compile (Typst).
        CmAsYouType,
        /// Compile's menu: a heading.
        CmBibTool,
        /// Compile's menu: a heading.
        CmDraft,
        /// Compile's menu: Fast draft mode.
        CmDraftOn,
        /// Compile's menu: a heading.
        CmOptions,
        /// Compile's menu.
        CmChapterOnly,
        /// Compile's menu.
        CmTrust,
        /// Compile's menu.
        CmPageColour,
        /// Compile's menu.
        CmSyntaxCheck,
        /// Compile's menu.
        CmPrecompile,
        /// Compile's menu: the project's latexmkrc recipe.
        CmRecipe,
        /// Compile's menu.
        CmStop,
        /// Compile's menu.
        CmFresh,
        /// Compile's menu.
        CmRecompileAll,
        /// Compile's menu: Typst's exports' heading.
        CmExport,
        /// Compile's menu: an export.
        CmExportPdfA,
        /// Compile's menu: an export.
        CmExportPdfUa,
        /// Compile's menu: an export.
        CmExportPng,
        /// Compile's menu: an export.
        CmExportSvg,
        /// Compile's menu: an export.
        CmExportHtml,
        /// Trust this project's question.
        CmTrustTitle,
        /// Trust this project's question: what it means.
        CmTrustMessage,
        /// Trust this project's question: the button.
        CmTrustButton,
        /// A notice: Use for all projects failed.
        CmCouldntSaveDefault,
        /// A notice: Trust this project failed.
        CmCouldntChangeTrust,
        /// A notice: Compile with no document.
        CmNoDocument,
        /// …: what to do.
        CmNoDocumentDetail,
        /// A notice: the engines couldn't be read.
        CmCouldntCompile,
        /// A notice after a compile that stopped with an error the log doesn't explain.
        CmNotClean,
        /// The compile notice's detail: one error.
        CmOneErrorInLog,
        /// The compile notice's detail: the errors.
        CmErrorsInLog,
        /// A notice: an export with no Typst document.
        CmNoTypstDocument,
        /// …: what to do.
        CmNoTypstDocumentDetail,
        /// The export's folder picker's button.
        CmExportHere,
        /// A notice: the export's format.
        CmExported,
        /// A failed export with no message from Typst.
        CmTypstMadeNoFile,
        /// A notice: an export failed.
        CmCouldntExport,
        /// A notice: Logs' Download Biber.
        CmDownloadedBiber,
        /// A notice: Logs' Download Biber failed.
        CmCouldntDownloadBiber,
        /// The bar over a chapter compiled alone: the chapter.
        CmOnlyChapter,
        /// The bar over a chapter compiled alone: its button.
        CmWholeDocument,
        /// The mark on an update whose signed release was read, before its download.
        SignedBadge,
        /// On the card of a project whose folder is there but whose project file is damaged or gone.
        NeedsRepair,
        /// That card's menu: writes the project file again and opens the project.
        RepairAndOpen,
    }
}
