//! The Settings window: its rail (bands and panes), search and every pane's rows.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// The window's title.
        Title,
        /// The title bar's button that closes Settings.
        Done,
        /// The search field's placeholder.
        SearchPanes,
        /// The rail when a search finds nothing.
        NoMatch,
        /// A band of the rail.
        BandGeneral,
        /// A band of the rail.
        BandWriting,
        /// A band of the rail.
        BandWorkspace,
        /// A band of the rail.
        BandAi,
        /// A band of the rail.
        BandResearch,
        /// A pane.
        PaneAppearance,
        /// A pane.
        PaneShortcuts,
        /// A pane.
        PaneSystem,
        /// A pane.
        PaneEditor,
        /// A pane: the compile engines.
        PaneEngines,
        /// A pane: spelling and grammar checking.
        PaneLanguage,
        /// A pane.
        PaneSnippets,
        /// A pane.
        PaneComposer,
        /// A pane.
        PaneProjects,
        /// A pane.
        PaneCheckpoints,
        /// A pane (a product name: the same everywhere).
        PaneGitHub,
        /// A pane: the AI providers.
        PaneProviders,
        /// A pane.
        PaneModels,
        /// A pane.
        PaneAgents,
        /// A pane.
        PanePersonas,
        /// A pane.
        PaneSkills,
        /// A pane.
        PaneSearch,
        /// A pane (a product name).
        PaneZotero,
        /// Appearance: the UI's language.
        UiLanguage,
        /// Appearance: the UI's language.
        UiLanguageHelp,
        /// Appearance › Language: follow the system.
        UiLanguageAuto,
        /// Appearance.
        Theme,
        /// Appearance › Theme.
        ThemeHelp,
        /// Appearance › Theme.
        ThemeSystem,
        /// Appearance › Theme.
        ThemeLight,
        /// Appearance › Theme.
        ThemeDark,
        /// Appearance.
        ColourStyle,
        /// Appearance › Colour style.
        ColourStyleHelp,
        /// Appearance › Colour style (the product's name).
        StyleSpectrum,
        /// Appearance › Colour style.
        StyleSimple,
        /// Appearance.
        Accent,
        /// Appearance › Accent colour.
        AccentHelp,
        /// An accent colour.
        AccentCalmSlate,
        /// An accent colour (the product's name).
        AccentSpectrum,
        /// An accent colour.
        AccentBlue,
        /// An accent colour.
        AccentPurple,
        /// An accent colour.
        AccentPink,
        /// An accent colour.
        AccentRed,
        /// An accent colour.
        AccentOrange,
        /// An accent colour.
        AccentYellow,
        /// An accent colour.
        AccentGreen,
        /// An accent colour.
        AccentGraphite,
        /// An accent colour: the one typed below.
        AccentCustom,
        /// Appearance.
        CustomAccent,
        /// Appearance › Custom accent colour.
        CustomAccentHelp,
        /// Appearance.
        Marks,
        /// Appearance › Provider & agent marks.
        MarksHelp,
        /// Appearance › Provider & agent marks.
        MarksLine,
        /// Appearance › Provider & agent marks.
        MarksFull,
        /// Appearance.
        Vibrancy,
        /// Appearance › Window vibrancy.
        VibrancyHelp,
        /// Appearance.
        Clarity,
        /// Appearance › Clarity.
        ClarityHelp,
        /// Appearance.
        PdfLight,
        /// Appearance › PDF page colour (Light).
        PdfLightHelp,
        /// Appearance.
        PdfDark,
        /// Appearance › PDF page colour (Dark).
        PdfDarkHelp,
        /// A PDF page colour.
        PageWhite,
        /// A PDF page colour.
        PageCream,
        /// A PDF page colour.
        PageSepia,
        /// A PDF page colour.
        PageGrey,
        /// A PDF page colour.
        PageDark,
        /// A PDF page colour.
        PageBlack,
        /// A PDF page colour.
        PageDimmed,
        /// System › a section.
        SysNetwork,
        /// System › Network.
        SysNetworkHelp,
        /// System.
        SysUpdateCheck,
        /// System › update check.
        SysUpdateCheckHelp,
        /// System › a section.
        SysTools,
        /// System › Tools.
        SysToolsHelp,
        /// System › a section.
        SysFolders,
        /// System › Folders.
        SysFoldersHelp,
        /// System › a section.
        SysAbout,
        /// System › About.
        SysAboutHelp,
        /// Shortcuts › the list.
        KeyboardShortcuts,
        /// Shortcuts › the list.
        KeyboardShortcutsHelp,
        /// Editor.
        EdInsertCite,
        /// Editor › a heading.
        EdTyping,
        /// Editor.
        EdContinueLists,
        /// Editor › Continue lists.
        EdContinueListsHelp,
        /// Editor.
        EdCloseMaths,
        /// Editor › Close maths delimiters.
        EdCloseMathsHelp,
        /// Editor.
        EdMathPreview,
        /// Editor › Show the maths at the cursor.
        EdMathPreviewHelp,
        /// Editor.
        EdTodoPlacement,
        /// Editor › New to-dos go.
        EdTodoPlacementHelp,
        /// Editor › New to-dos go.
        EdTodoAfter,
        /// Editor › New to-dos go.
        EdTodoByLine,
        /// Editor › a heading.
        EdJumpHeading,
        /// Editor.
        EdSyncDoubleClick,
        /// Editor › Double-click jumps.
        EdSyncDoubleClickHelp,
        /// Editor.
        EdHighlight,
        /// Editor › Highlight colour.
        EdHighlightHelp,
        /// Editor.
        EdHighlightCustom,
        /// Editor › Custom highlight colour.
        EdHighlightCustomHelp,
        /// Editor.
        EdHighlightLasts,
        /// Editor › Highlight lasts.
        EdHighlightLastsHelp,
        /// A number's unit: seconds.
        UnitSeconds,
        /// Editor.
        EdPdfFollows,
        /// Editor › PDF follows the open file.
        EdPdfFollowsHelp,
        /// Editor › a heading.
        EdLook,
        /// Editor.
        EdFont,
        /// Editor › Font.
        EdFontHelp,
        /// Editor.
        EdAnotherFont,
        /// Editor › Another font.
        EdAnotherFontHelp,
        /// Editor › Another font's placeholder.
        EdFontName,
        /// Editor.
        EdFontSize,
        /// Editor.
        EdKeymap,
        /// Editor › Editing keys.
        EdKeymapHelp,
        /// Editor › Editing keys.
        EdKeymapStandard,
        /// Editor › Editing keys (a product name).
        NameVim,
        /// Editor › Editing keys (a product name).
        NameEmacs,
        /// Editor.
        EdLightTheme,
        /// Editor › Light theme.
        EdLightThemeHelp,
        /// Editor.
        EdDarkTheme,
        /// Editor › Dark theme.
        EdDarkThemeHelp,
        /// Editor › a section.
        EdColours,
        /// Editor › Colours.
        EdColoursHelp,
        /// Engines.
        EnOpenLogs,
        /// Engines.
        EnUnderlineBoxes,
        /// Engines › Underline boxes.
        EnUnderlineBoxesHelp,
        /// Engines.
        EnInterpretErrors,
        /// Engines › Log error messages.
        EnInterpretErrorsHelp,
        /// Engines › Log error messages choice.
        EnInterpretErrorsInterpreted,
        /// Engines › Log error messages choice.
        EnInterpretErrorsOriginal,
        /// Engines.
        EnCompiler,
        /// Engines › Compiler.
        EnCompilerHelp,
        /// Engines.
        EnAutoCompile,
        /// Engines › Auto compile.
        EnAutoCompileHelp,
        /// A choice: off (Auto compile, LanguageTool).
        Off,
        /// Engines › Auto compile.
        EnAsYouType,
        /// Engines › Auto compile.
        EnAfterPause,
        /// Engines.
        EnErrors,
        /// Engines › Compile error handling.
        EnErrorsTry,
        /// Engines › Compile error handling.
        EnErrorsStop,
        /// Engines.
        EnBibTool,
        /// A choice: decided for you.
        Auto,
        /// Engines › Bibliography tool (a product name).
        NameBibTeX,
        /// Engines › Bibliography tool (a product name).
        NameBiber,
        /// Engines › Compiler (a product name).
        NamePdfLaTeX,
        /// Engines › Compiler (a product name).
        NameXeLaTeX,
        /// Engines › Compiler (a product name).
        NameLuaLaTeX,
        /// Engines › Compiler (a product name).
        NameLatexmk,
        /// Engines › Compiler.
        EnTectonicBuiltIn,
        /// Engines.
        EnDraft,
        /// Engines › Fast draft mode.
        EnDraftHelp,
        /// Engines.
        EnPrecompile,
        /// Engines › Precompile the preamble.
        EnPrecompileHelp,
        /// Engines.
        EnSyntaxCheck,
        /// Engines › Syntax check.
        EnSyntaxCheckHelp,
        /// Engines › a heading.
        EnLiveHeading,
        /// Engines.
        EnLiveTectonic,
        /// Engines › Live output: Tectonic.
        EnLiveTectonicHelp,
        /// Engines.
        EnLivePdfLaTeX,
        /// Engines.
        EnLiveXeLaTeX,
        /// Engines.
        EnLiveLuaLaTeX,
        /// Engines.
        EnLiveLatexmk,
        /// Engines.
        EnLiveMarkdown,
        /// Engines › a heading.
        EnTexInstall,
        /// Engines.
        EnTexFolder,
        /// Engines › TeX folder.
        EnTexFolderHelp,
        /// A field's placeholder: nothing set.
        None,
        /// Engines.
        EnXjyutping,
        /// Engines › xjyutping folder.
        EnXjyutpingHelp,
        /// Built into Spectrum (a placeholder, a version).
        BuiltIn,
        /// Engines › a section.
        EnBiber,
        /// Engines › Biber for Tectonic.
        EnBiberHelp,
        /// Engines › a section.
        EnTypstVersion,
        /// Engines › Typst version.
        EnTypstVersionHelp,
        /// Engines.
        EnMdEngine,
        /// Engines › Markdown PDF engine.
        EnMdEngineHelp,
        /// Engines › Markdown PDF engine.
        EnThroughLaTeX,
        /// Engines › Markdown PDF engine.
        EnThroughTypst,
        /// Engines › Pandoc.
        EnPandocHelp,
        /// Spelling & grammar.
        LaSpellCheck,
        /// Spelling & grammar › Check spelling.
        LaSpellCheckHelp,
        /// Spelling & grammar › a section.
        LaLanguages,
        /// Spelling & grammar › Languages.
        LaLanguagesHelp,
        /// Spelling & grammar › a heading.
        LaGrammar,
        /// Spelling & grammar.
        LaEnglishGrammar,
        /// Spelling & grammar › English grammar.
        LaEnglishGrammarHelp,
        /// Spelling & grammar › English grammar.
        LaHarper,
        /// Spelling & grammar › English grammar (a product name).
        NameLanguageTool,
        /// Spelling & grammar.
        LaStyle,
        /// Spelling & grammar › Include style suggestions.
        LaStyleHelp,
        /// Spelling & grammar.
        LaOxford,
        /// Spelling & grammar › Serial comma.
        LaOxfordFlag,
        /// Spelling & grammar › Serial comma.
        LaOxfordRequire,
        /// Spelling & grammar › Serial comma.
        LaOxfordLeave,
        /// Spelling & grammar › LanguageTool.
        LaLanguageToolHelp,
        /// Spelling & grammar › a section.
        LaDictionary,
        /// Spelling & grammar › Your dictionary.
        LaDictionaryHelp,
        /// Snippets › the list.
        SnSnippetsHelp,
        /// Diagram composer › a heading.
        CoCanvas,
        /// Diagram composer.
        CoBackground,
        /// Diagram composer › Background.
        CoBackgroundHelp,
        /// Diagram composer › Background.
        CoDots,
        /// Diagram composer › Background.
        CoMajorDots,
        /// Diagram composer › Background.
        CoDotsLines,
        /// Diagram composer › Background.
        CoLines,
        /// Diagram composer.
        CoGridEvery,
        /// Diagram composer › Grid every.
        CoGridEveryHelp,
        /// Diagram composer.
        CoDark,
        /// Diagram composer › Dark canvas.
        CoDarkHelp,
        /// Diagram composer.
        CoMinimap,
        /// Diagram composer › Minimap.
        CoMinimapHelp,
        /// Diagram composer › a section.
        CoToolKeys,
        /// Diagram composer › Tool keys.
        CoToolKeysHelp,
        /// Diagram composer › a heading.
        CoNewDrawings,
        /// Diagram composer.
        CoMixSets,
        /// Diagram composer › Symbols from other packages.
        CoMixSetsHelp,
        /// Diagram composer.
        CoMoments,
        /// Diagram composer › Bending moment diagrams.
        CoTensionSide,
        /// Diagram composer › Bending moment diagrams.
        CoPositiveUp,
        /// Diagram composer.
        CoMohr,
        /// Diagram composer › Mohr's circle.
        CoTauDown,
        /// Diagram composer › Mohr's circle.
        CoClockwiseAbove,
        /// Diagram composer › Mohr's circle.
        CoTauUp,
        /// Diagram composer.
        CoVectorNames,
        /// Diagram composer › Vector names.
        CoVectorNamesHelp,
        /// Diagram composer › Vector names.
        CoVecBold,
        /// Diagram composer › Vector names.
        CoVecArrow,
        /// Diagram composer › Vector names.
        CoVecLongArrow,
        /// Diagram composer › Vector names (a package's name).
        CoVecEsvect,
        /// Diagram composer.
        CoSiUnits,
        /// Diagram composer › Write units with siunitx.
        CoSiUnitsHelp,
        /// Diagram composer › a heading.
        CoStructures,
        /// Diagram composer › Structure diagrams.
        CoAxial,
        /// Diagram composer › Structure diagrams.
        CoAxialFill,
        /// Diagram composer › Structure diagrams.
        CoAxialOpacity,
        /// Diagram composer › Structure diagrams.
        CoShear,
        /// Diagram composer › Structure diagrams.
        CoShearFill,
        /// Diagram composer › Structure diagrams.
        CoShearOpacity,
        /// Diagram composer › Structure diagrams.
        CoMoment,
        /// Diagram composer › Structure diagrams.
        CoMomentFill,
        /// Diagram composer › Structure diagrams.
        CoMomentOpacity,
        /// Diagram composer › a structure diagram.
        CoDrawnOnNew,
        /// Diagram composer › a structure diagram's fill.
        CoFillHelp,
        /// Diagram composer › a heading.
        CoUniStyles,
        /// Diagram composer › MU Style.
        CoMuStyleHelp,
        /// Projects.
        PrOpenOn,
        /// A choice: Projects Home.
        Home,
        /// Projects › Open Spectrum on.
        PrAllProjects,
        /// Projects.
        PrSwitcherAt,
        /// Projects › Project switcher opens at.
        PrProjectFolder,
        /// Projects › a section.
        PrDefaultFolder,
        /// Projects › Default folder.
        PrDefaultFolderHelp,
        /// Projects.
        PrTidy,
        /// Projects › Tidy.
        PrTidyHelp,
        /// Projects › a section.
        PrOpeningFiles,
        /// Projects › Opening files.
        PrOpeningFilesHelp,
        /// Projects › a heading.
        PrOtherComputers,
        /// Projects.
        PrSyncSettings,
        /// Projects › Use the same settings.
        PrSyncSettingsHelp,
        /// Projects › a section.
        PrComputerName,
        /// Projects › This computer's name.
        PrComputerNameHelp,
        /// Checkpoints.
        CpOnCompile,
        /// Checkpoints.
        CpNotice,
        /// Checkpoints.
        CpEveryApply,
        /// Checkpoints › Save before every change.
        CpEveryApplyHelp,
        /// Checkpoints › a section.
        CpClearing,
        /// Checkpoints › Clearing out.
        CpClearingHelp,
        /// GitHub › a section.
        GhAccount,
        /// GitHub › Account.
        GhAccountHelp,
        /// Providers › the list.
        PvSectionHelp,
        /// Models › a section.
        MoDefaults,
        /// Models › Default models.
        MoDefaultsHelp,
        /// Models.
        MoAutoPrices,
        /// Models › Fill in prices.
        MoAutoPricesHelp,
        /// Models › a section.
        MoPrices,
        /// Models › Prices.
        MoPricesHelp,
        /// Agents › a section.
        AgLocal,
        /// Agents › Local agents.
        AgLocalHelp,
        /// Agents › a heading.
        AgAutomations,
        /// Agents.
        AgCompileAfter,
        /// Agents › Compile after applying.
        AgCompileAfterHelp,
        /// Agents.
        AgOfferFix,
        /// Agents › a section.
        AgMcp,
        /// Agents › MCP servers.
        AgMcpHelp,
        /// Personas.
        PeDefaultInstructions,
        /// Personas › Default instructions.
        PeDefaultInstructionsHelp,
        /// Personas › the list.
        PePickedPerChat,
        /// Skills › the list.
        SkSectionHelp,
        /// Search & Web.
        SeDefault,
        /// Search & Web › Default search.
        SeDefaultHelp,
        /// Search & Web › a heading.
        SeConnections,
        /// Search & Web › a search.
        SeModelSearch,
        /// Search & Web › Model's web search.
        SeModelSearchHelp,
        /// Search & Web › OpenAlex.
        SeOpenAlexHelp,
        /// Search & Web › Semantic Scholar.
        SeS2Help,
        /// Search & Web › `SerpApi`.
        SeSerpHelp,
        /// Search & Web › Exa.
        SeExaHelp,
        /// Search & Web › Tavily.
        SeTavilyHelp,
        /// Search & Web › Brave Search.
        SeBraveHelp,
        /// Search & Web › DDGS.
        SeDdgsHelp,
        /// Search & Web.
        SeOpenAlexKey,
        /// Search & Web › OpenAlex key.
        SeOpenAlexKeyHelp,
        /// Search & Web.
        SeS2Key,
        /// Search & Web › Semantic Scholar key.
        SeS2KeyHelp,
        /// Search & Web.
        SeSerpKey,
        /// Search & Web › `SerpApi` key.
        SeSerpKeyHelp,
        /// Search & Web.
        SeExaKey,
        /// Search & Web › Exa key.
        SeExaKeyHelp,
        /// Search & Web.
        SeTavilyKey,
        /// Search & Web › Tavily key.
        SeTavilyKeyHelp,
        /// Search & Web.
        SeBraveKey,
        /// Search & Web › Brave key.
        SeBraveKeyHelp,
        /// Search & Web.
        SeSerpEngine,
        /// Search & Web › `SerpApi` engine (a product name).
        NameGoogleScholar,
        /// Search & Web › `SerpApi` engine (a product name).
        NameGoogle,
        /// Search & Web › `SerpApi` engine (a product name).
        NameBaidu,
        /// Search & Web › a heading.
        SeResearchSources,
        /// Search & Web › a section.
        SePinned,
        /// Search & Web › Pinned sources.
        SePinnedHelp,
        /// Search & Web.
        SeOpenAlexEmail,
        /// Search & Web › OpenAlex email.
        SeOpenAlexEmailHelp,
        /// Search & Web.
        SeNcbiKey,
        /// Search & Web › NCBI key.
        SeNcbiKeyHelp,
        /// Search & Web.
        SeUnpaywallEmail,
        /// Search & Web › Unpaywall email.
        SeUnpaywallEmailHelp,
        /// Search & Web › a heading and its row.
        SeSearchModel,
        /// Search & Web › Search model.
        SeSearchModelHelp,
        /// Search & Web › Search model's placeholder.
        SeMainModel,
        /// Search & Web.
        SeEndpoint,
        /// Search & Web › Search model endpoint's placeholder.
        SeMainModels,
        /// Search & Web.
        SeKey,
        /// Zotero › a section.
        ZoOnComputer,
        /// Zotero › Zotero on this computer.
        ZoOnComputerHelp,
        /// Zotero.
        ZoCompletion,
        /// Zotero › Suggest items.
        ZoCompletionHelp,
        /// Search & Web › Default search (a product name).
        NameOpenAlex,
        /// Search & Web › Default search (a product name).
        NameSemanticScholar,
        /// Search & Web › Default search (a product name).
        NameSerpApi,
        /// Search & Web › Default search (a product name).
        NameExa,
        /// Search & Web › Default search (a product name).
        NameTavily,
        /// Search & Web › Default search (a product name).
        NameBraveSearch,
        /// Search & Web › Default search (a product name).
        NameDdgs,
        /// Editor › Font: the choice that asks for a name.
        EdAnotherFontChoice,
        /// A key field while no key is kept.
        KeyNotSet,
        /// A key field with a key kept (Windows).
        KeyKeptWindows,
        /// A key field with a key kept (macOS).
        KeyInKeychain,
        /// A key field's button that forgets the key.
        Forget,
        /// A row for something a later build brings.
        NotYet,
        /// System › Proxy: none in use.
        ProxyNone,
        /// System › Proxy: where the proxy in use came from.
        ProxyTyped,
        /// System › Proxy: where the proxy in use came from.
        ProxySystem,
        /// System › Proxy: where the proxy in use came from.
        ProxyShell,
        /// System › Proxy's row.
        Proxy,
        /// System › Proxy's help and the proxy in use.
        ProxyHelp,
        /// A button that empties a field.
        Clear,
        /// System › Tools: a tool found.
        ToolFound,
        /// System › Tools: a tool not found.
        ToolMissing,
        /// System › Tools: a tool that fails.
        ToolBroken,
        /// A check under way.
        Checking,
        /// System › Tools: no TeX.
        NoTex,
        /// System › Tools: the TeX found.
        CompilesUse,
        /// System › Tools' button.
        CheckAgain,
        /// Projects › Default folder: a folder in a sync app.
        FolderSynced,
        /// Projects › Default folder: a folder in a sync app.
        FolderSyncedDetail,
        /// A button that opens a folder picker.
        ChooseMore,
        /// A folder picker's button.
        Choose,
        /// System › Folders.
        AppData,
        /// System › Folders › App data.
        AppDataHelp,
        /// System › Folders.
        ProjectsFolder,
        /// System › Folders › Projects folder.
        ProjectsFolderHelp,
        /// System › Folders.
        Logs,
        /// System › Folders › Logs.
        LogsHelp,
        /// System › Folders: a folder's help and where it is.
        FolderAt,
        /// A button that shows a folder or a page.
        Show,
        /// System › About.
        AboutLine,
        /// System › About's button and the sheet it opens.
        Licences,
        /// System › About's button.
        CopyDiagnostics,
        /// System › About: after Copy diagnostics.
        CopiedDiagnostics,
        /// System › About.
        CheckUpdates,
        /// System › About › Check for updates.
        CheckUpdatesHelp,
        /// System › About › Check for updates' button.
        CheckNow,
        /// System › About.
        SetupAgain,
        /// System › About › Show the setup page again.
        SetupAgainHelp,
        /// Checkpoints › Clearing out: asks first.
        CpClearConfirmDetail,
        /// A button that deletes.
        Delete,
        /// Checkpoints › Clearing out: it failed.
        CpDeleteFailed,
        /// Checkpoints › Clearing out: done.
        CpDeletedOne,
        /// Checkpoints › Clearing out: done.
        CpDeletedMany,
        /// Checkpoints › Clearing out's menu: an age.
        CpOlderWeek,
        /// Checkpoints › Clearing out: asks first.
        CpConfirmWeek,
        /// Checkpoints › Clearing out: nothing to delete.
        CpNoneWeek,
        /// Checkpoints › Clearing out's menu: an age.
        CpOlderMonth,
        /// Checkpoints › Clearing out: asks first.
        CpConfirmMonth,
        /// Checkpoints › Clearing out: nothing to delete.
        CpNoneMonth,
        /// Checkpoints › Clearing out's menu: an age.
        CpOlderMonths3,
        /// Checkpoints › Clearing out: asks first.
        CpConfirmMonths3,
        /// Checkpoints › Clearing out: nothing to delete.
        CpNoneMonths3,
        /// Checkpoints › Clearing out's menu: an age.
        CpOlderYear,
        /// Checkpoints › Clearing out: asks first.
        CpConfirmYear,
        /// Checkpoints › Clearing out: nothing to delete.
        CpNoneYear,
        /// Checkpoints › Clearing out.
        CpClearHelp,
        /// Checkpoints › Clearing out's menu.
        CpClearMenu,
        /// Engines: a download failed before it began.
        EnginesUnreadable,
        /// A download finished.
        Downloaded,
        /// A download was removed.
        Removed,
        /// A download failed.
        DownloadFailed,
        /// Removing a download failed.
        RemoveFailed,
        /// Engines: while it looks.
        LookingForEngines,
        /// Engines › Typst version: the built-in one.
        BuiltInVersion,
        /// A button that removes something.
        Remove,
        /// A button that downloads something.
        Download,
        /// Engines › a Typst version to download (size: ' · 12 MB' or nothing).
        Released,
        /// Engines › Tinymist (download: its version).
        TinymistHelp,
        /// Engines › Tinymist.
        VersionDownloaded,
        /// Engines › Biber for Tectonic.
        BiberInstalled,
        /// Engines › Biber: asks first.
        RemoveBiber,
        /// Engines › Biber: asks first.
        RemoveBiberDetail,
        /// Engines › Biber for Tectonic, not downloaded.
        BiberMissing,
        /// Engines › Pandoc: found, its version unknown ('Pandoc found · path').
        PandocFound,
        /// A status chip: ready to use.
        Ready,
        /// Engines › Pandoc, not found (latex, typst: the versions needed).
        PandocMissing,
        /// A list's last two items (rest: the others, joined by `ListComma`).
        ListAnd,
        /// What joins a list's items but the last two.
        ListComma,
        /// Projects › Opening files: a kind's switch.
        OpenLatexDocs,
        /// Projects › Opening files: a kind of file.
        LatexDocs,
        /// Projects › Opening files: a kind given back.
        LatexDocsBack,
        /// Projects › Opening files: a kind's switch.
        OpenBibs,
        /// Projects › Opening files: a kind of file.
        Bibs,
        /// Projects › Opening files: a kind given back.
        BibsBack,
        /// Projects › Opening files: a kind's switch.
        OpenOtherTex,
        /// Projects › Opening files: a kind of file.
        OtherTex,
        /// Projects › Opening files: a kind given back.
        OtherTexBack,
        /// Projects › Opening files: a kind's switch.
        OpenTypstDocs,
        /// Projects › Opening files: a kind of file.
        TypstDocs,
        /// Projects › Opening files: a kind given back.
        TypstDocsBack,
        /// Projects › Opening files: a kind's switch.
        OpenMarkdownDocs,
        /// Projects › Opening files: a kind of file.
        MarkdownDocs,
        /// Projects › Opening files: a kind given back.
        MarkdownDocsBack,
        /// Projects › Opening files (macOS).
        OpeningHelpMac,
        /// Projects › Opening files (Windows).
        OpeningHelpWindows,
        /// Projects › Opening files (Windows): how to choose Spectrum.
        HowToOpen,
        /// Projects › Opening files (Windows): how to choose Spectrum.
        HowToOpenMore,
        /// Projects › Opening files (Windows): a kind's state.
        SpectrumOpensThese,
        /// Projects › Opening files (Windows): a kind's state.
        AnotherApp,
        /// Projects › Opening files: a kind taken.
        NowOpens,
        /// Projects › Opening files: taking a kind failed.
        CantTake,
        /// Projects › Opening files: giving a kind back failed.
        CantGiveBack,
        /// Projects › Opening files: a debug build changes no defaults.
        DefaultsDebugBuild,
        /// Projects › Opening files: the apps before couldn’t be kept (the system’s reason).
        CouldntNoteApps,
        /// Projects › Opening files: no app to give these kinds back to.
        AppBeforeUnknown,
        /// Projects › Opening files: macOS knows no type for the extension.
        NoTypeForExt,
        /// Projects › Opening files: macOS never answered.
        MacNoAnswer,
        /// Shortcuts: a group's heading.
        GroupEditing,
        /// Shortcuts: a group's heading.
        GroupSelection,
        /// Shortcuts: a group's heading.
        GroupFolding,
        /// Shortcuts: a group's heading (the same in every language).
        GroupPdf,
        /// Shortcuts: a group's heading (the same in every language).
        GroupApp,
        /// Shortcuts: a group's heading.
        GroupDiagram,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScIndent,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScUnindent,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScComment,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScMoveUp,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScMoveDown,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCopyUp,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCopyDown,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScDeleteLine,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScBold,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScItalic,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScEmph,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScPreviewFigure,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScNextMatch,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScAllMatches,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCursorAbove,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCursorBelow,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScMatchingBracket,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScGotoLine,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScFold,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScUnfold,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScFoldAll,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScUnfoldAll,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScZoomIn,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScZoomOut,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScZoomWidth,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScZoomPage,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScSave,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScSaveVersion,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCompile,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCompileOpen,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScAssistant,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScGrammar,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScSuggest,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScSidebar,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScViewEditor,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScViewSplit,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScViewPdf,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScCommandPalette,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScQuickOpen,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScDiagramWire,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScDiagramMember,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScDiagramTruss,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScDiagramPoint,
        /// Shortcuts: a shortcut (a tool key's words after the colon).
        ScDiagramVector,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixFind,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixFindNext,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixFindPrevious,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixUndo,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixRedo,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixFocusOut,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixDefinition,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixReferences,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixRename,
        /// Shortcuts › Fixed: a shortcut that can't be changed.
        FixFormatTypst,
        /// Shortcuts: a fixed one, in the workspace.
        FixNextTab,
        /// Shortcuts: a fixed one, in the workspace.
        FixPreviousTab,
        /// Shortcuts: the button that undoes every change.
        RestoreAll,
        /// Shortcuts: a shortcut waiting for its keys.
        PressKeys,
        /// Shortcuts: two shortcuts on one key.
        AlsoUsedFor,
        /// Shortcuts: the heading over shortcuts that can't be changed.
        Fixed,
        /// Spelling & grammar › a language's row.
        SpellBuiltIn,
        /// Spelling & grammar › a language's row.
        SpellDownloaded,
        /// Spelling & grammar › a language's row (size: '1.3 MB').
        SpellDownload,
        /// Spelling & grammar › a language's row.
        SpellNotDownloaded,
        /// Spelling & grammar › a language's row.
        SpellNone,
        /// Spelling & grammar › a language's row.
        GrammarNone,
        /// Spelling & grammar › a language's row.
        GrammarLt,
        /// Spelling & grammar › a language's row.
        GrammarLtOff,
        /// Spelling & grammar › a language's row.
        GrammarHarper,
        /// Spelling & grammar › Add a language's search field.
        SearchLanguages,
        /// Spelling & grammar › Languages.
        LanguagesHelp,
        /// Spelling & grammar › Languages: whose list is shown.
        ListFor,
        /// Spelling & grammar › Languages: your own list.
        You,
        /// Spelling & grammar › Languages, Skills: this project's own.
        ThisProject,
        /// Spelling & grammar › Languages.
        UsesYourList,
        /// Spelling & grammar › Languages' button.
        GiveOwnList,
        /// A button that tries again after a failure.
        TryAgain,
        /// A download under way (progress: '3 of 12 MB').
        DownloadingProgress,
        /// Spelling & grammar › a language's button.
        MakeFirst,
        /// Spelling & grammar › Languages' button.
        AddLanguage,
        /// Spelling & grammar › Languages' button.
        UseMyList,
        /// Spelling & grammar › Languages' button.
        RemoveUnused,
        /// Spelling & grammar › Add a language: nothing found.
        NoLanguageMatches,
        /// Spelling & grammar › Languages.
        ProjectListNote,
        /// Spelling & grammar › Languages.
        DictionariesNote,
        /// Spelling & grammar › LanguageTool.
        OnThisComputer,
        /// Spelling & grammar › LanguageTool: switching failed.
        CantChangeLt,
        /// Spelling & grammar › LanguageTool, on (size, java: '250 MB').
        LtOnHelp,
        /// Spelling & grammar › LanguageTool, off.
        LtOffHelp,
        /// Spelling & grammar › LanguageTool (progress: '3 of 250 MB').
        DownloadingLt,
        /// A button that cancels.
        Cancel,
        /// A server that is running.
        Running,
        /// Spelling & grammar › LanguageTool, not running yet.
        StartsWithFirstCheck,
        /// Spelling & grammar › LanguageTool.
        LtNotDownloaded,
        /// A download button with its size.
        DownloadSize,
        /// Editor › Colours: a colour of the editor's theme.
        RoleBackground,
        /// Editor › Colours: a colour of the editor's theme.
        RoleText,
        /// Editor › Colours: a colour of the editor's theme.
        RoleGutter,
        /// Editor › Colours: a colour of the editor's theme.
        RoleActiveLine,
        /// Editor › Colours: a colour of the editor's theme.
        RoleSelection,
        /// Editor › Colours: a colour of the editor's theme.
        RoleCursor,
        /// Editor › Colours: a colour of the editor's theme.
        RoleCommands,
        /// Editor › Colours: a colour of the editor's theme.
        RoleComments,
        /// Editor › Colours: a colour of the editor's theme.
        RoleBrackets,
        /// Editor › Colours: a colour of the editor's theme.
        RoleMaths,
        /// Editor › Colours: a colour of the editor's theme.
        RoleArguments,
        /// Editor › Colours: a colour of the editor's theme.
        RoleEnvironments,
        /// Personas › a persona's colour.
        Teal,
        /// Editor › Colours' button.
        ResetColours,
        /// Editor › Colours: a colour typed wrongly.
        NotAColour,
        /// Editor › Colours: a colour typed wrongly.
        NotAColourDetail,
        /// Spelling & grammar › Your dictionary: a change failed.
        CantChangeDictionary,
        /// Spelling & grammar › Your dictionary's field.
        AddWord,
        /// Spelling & grammar › Your dictionary: a word's screen-reader name.
        RemoveWord,
        /// Spelling & grammar › Your dictionary, with words in it.
        DictionaryHelp,
        /// Snippets: saving one with something missing.
        SnippetIncomplete,
        /// Snippets, Personas: the button that brings the starters back.
        ResetToDefaults,
        /// Snippets' button.
        CreateSnippet,
        /// A button that opens something for editing.
        Edit,
        /// A name field's placeholder.
        Name,
        /// Snippets › a snippet's trigger field.
        LettersDigits,
        /// Snippets › a snippet's body field.
        SnippetBodyHint,
        /// Snippets › a snippet's kinds of file.
        WorksIn,
        /// A button that saves.
        Save,
        /// Personas: saving one without a name.
        PersonaNeedsName,
        /// Personas › the list.
        PersonasHelp,
        /// Personas' button.
        CreatePersona,
        /// Personas › a persona's instructions field.
        Instructions,
        /// GitHub › signing in with a code.
        CodeExpired,
        /// GitHub › signing in with a code.
        CodeExpiredDetail,
        /// GitHub › signing in with a code.
        GitHubSaidNo,
        /// GitHub › signing in with a code.
        GitHubSaidNoDetail,
        /// GitHub › signing in with a code.
        CantSignIn,
        /// GitHub › Sync settings now failed.
        CantSync,
        /// Projects › This computer's name: the field's placeholder.
        ThisComputer,
        /// Projects › This computer's name.
        ComputerNameHelp,
        /// GitHub: while the account is looked up.
        Looking,
        /// GitHub › Account.
        SignedInAs,
        /// A status chip: an account or provider connected.
        Connected,
        /// GitHub › Account's button.
        SignOut,
        /// GitHub › the settings repository's switch.
        KeepSettingsRepo,
        /// GitHub › the settings repository.
        KeepSettingsRepoHelp,
        /// GitHub › Sync settings now, while it runs.
        Syncing,
        /// GitHub › Sync settings now.
        AlsoSyncs,
        /// GitHub › Sync settings now, after a sync.
        SyncedUpToDate,
        /// GitHub › Sync settings now, after a sync with Projects › Use the same settings off.
        SyncNotShared,
        /// GitHub.
        SyncSettingsNow,
        /// GitHub › Sync settings now's button.
        SyncNow,
        /// GitHub › Token's field.
        PasteToken,
        /// GitHub.
        SignInGitHub,
        /// GitHub › Sign in with GitHub.
        SignInGitHubHelp,
        /// GitHub › Sign in with GitHub's button.
        SignIn,
        /// GitHub › signing in: the code to type.
        EnterCode,
        /// GitHub › signing in: where to type the code.
        EnterCodeAt,
        /// GitHub › a token's row.
        Token,
        /// GitHub › Token.
        TokenHelp,
        /// Zotero: while it looks.
        LookingZotero,
        /// Zotero › 'Zotero 7.0 · without Better BibTeX'.
        WithoutBbt,
        /// Zotero's button.
        ForgetAccess,
        /// Zotero's button.
        AllowZotero,
        /// Zotero: not running.
        NotOpen,
        /// Providers: a model's job (a card's 'Main: gpt-5'; Vision is also a model's chip).
        UseMain,
        /// Providers: a job's model, in running text.
        UseMainModel,
        /// Providers: a model's job (a card's 'Main: gpt-5'; Vision is also a model's chip).
        UseQuick,
        /// Providers: a job's model, in running text.
        UseQuickModel,
        /// Providers: a model's job (a card's 'Main: gpt-5'; Vision is also a model's chip).
        UseVision,
        /// Providers: a job's model, in running text.
        UseVisionModel,
        /// Providers: a server Spectrum has no preset for.
        CustomEndpoint,
        /// Providers › Disconnect's tooltip: one job uses it (list: 'main model').
        DisconnectBlockOne,
        /// Providers › Disconnect's tooltip: several jobs use it (list: 'quick model and vision model').
        DisconnectBlockMany,
        /// Providers › a card: a server's kind of API.
        OpenAiCompatible,
        /// Models › Prices: a currency in the picker.
        CurrencyLabel,
        /// Models › Prices: a currency.
        CurUsd,
        /// Models › Prices: a currency.
        CurCny,
        /// Models › Prices: a currency.
        CurEur,
        /// Models › Prices: a currency.
        CurGbp,
        /// Models › Prices: a currency.
        CurAud,
        /// Models › Prices: a currency.
        CurNzd,
        /// Models › Prices: a currency.
        CurCad,
        /// Models › Prices: a currency.
        CurSgd,
        /// Models › Prices: a currency.
        CurHkd,
        /// Models › Prices: a currency.
        CurTwd,
        /// Models › Prices: a currency.
        CurJpy,
        /// Models › Prices: a currency.
        CurKrw,
        /// Models › Prices: a currency.
        CurInr,
        /// Models › Prices: a currency.
        CurChf,
        /// Models › Prices: a model's price (input, output: 'US$2.50').
        PriceInOut,
        /// Models › Prices: a model's input price.
        PriceIn,
        /// Models › Prices: a model's output price.
        PriceOut,
        /// Models › Prices: a price typed and models.dev's.
        PriceOwnAuto,
        /// Models › Prices: a price typed.
        PriceOwn,
        /// Models › Prices: no price typed.
        PriceAuto,
        /// Models › Prices: no price anywhere.
        PriceNone,
        /// Models › Models in the menus' filter.
        FilterModels,
        /// Providers › a card: a job that uses the main model.
        RoleSameAsMain,
        /// Providers › a card: a job and its model.
        RoleModel,
        /// Providers › a card's state.
        NoKeyNeeded,
        /// Providers › a card's state.
        NeedsKey,
        /// Providers › a card's state.
        NeedsAddress,
        /// Providers › a card's button.
        Disconnect,
        /// Providers › a card's key row.
        ApiKey,
        /// Providers › a card's key row.
        KeyKeptHere,
        /// Providers › a card's key row.
        GetKeyAt,
        /// Providers › a card's region.
        International,
        /// Providers › a card's region row.
        Region,
        /// Providers › a card's region row.
        RegionHelp,
        /// Providers › a card's address row.
        Endpoint,
        /// Providers › a custom endpoint's address row.
        EndpointHelp,
        /// Providers › a card's test row and button.
        TestConnection,
        /// Providers › Test connection.
        TestConnectionHelp,
        /// Providers › Test connection, while it runs.
        Testing,
        /// Models › a live server (Ollama) while it is asked.
        AskingModels,
        /// Providers: where keys are kept (Windows).
        KeysWindows,
        /// Providers: where keys are kept (macOS).
        KeysKeychain,
        /// Providers.
        ProvidersHelp,
        /// Providers: the heading over providers to connect.
        Available,
        /// Providers › Available: a custom endpoint.
        CustomEndpointNote,
        /// Providers › Available: a provider's button.
        Connect,
        /// Models › the quick and vision models' menus.
        SameAsMain,
        /// Models.
        MainModel,
        /// Models › Main model.
        MainModelHelp,
        /// Models.
        QuickModel,
        /// Models › Quick model.
        QuickModelHelp,
        /// Models.
        VisionModel,
        /// Models › Vision model.
        VisionModelHelp,
        /// Models › Reasoning effort: the model's own level.
        Recommended,
        /// Models.
        ReasoningEffort,
        /// Models › Reasoning effort.
        ReasoningEffortHelp,
        /// Models: a heading.
        ModelsInMenus,
        /// Models › a live server (Ollama).
        LiveModels,
        /// Models › a live server's button.
        Refresh,
        /// Models › a model a job uses.
        ModelInUse,
        /// Models › a model's context window (size: '128k').
        Context,
        /// Models › the filter found nothing.
        NoModelMatches,
        /// Models › Prices' button.
        UpdateNow,
        /// Models › Prices: Update now worked.
        TookPrices,
        /// Models › Prices: Update now failed.
        CantTakePrices,
        /// Models › Prices (currency: 'USD').
        PricesHelp,
        /// Models › Prices: a price typed wrongly.
        NotAPrice,
        /// Models › Prices: a price typed wrongly.
        NotAPriceDetail,
        /// Models › Prices: the input price's field.
        PriceInField,
        /// Models › Prices: the output price's field.
        PriceOutField,
        /// Agents › MCP servers. What a Check found.
        McpNoTools,
        /// Agents › MCP servers. What a Check found.
        McpOneTool,
        /// Agents › MCP servers. What a Check found (names: the first few).
        McpTools,
        /// Agents › MCP servers.
        McpCheckFailed,
        /// Agents › MCP servers.
        McpCantChange,
        /// Agents › MCP servers.
        McpOnCount,
        /// Agents › MCP servers.
        McpIntro,
        /// Agents › MCP servers. A tool's line: `read_file · only reads`.
        McpReadsOnly,
        /// Agents › MCP servers. A tool's line.
        McpAsksFirst,
        /// Agents › MCP servers. A server being checked.
        McpStarting,
        /// Agents › MCP servers. A Check that failed.
        McpStopped,
        /// Agents › MCP servers. A server switched on.
        McpOnHelp,
        /// Agents › MCP servers. A server checked, off.
        McpChecked,
        /// Agents › MCP servers. A server never checked.
        McpNotChecked,
        /// Agents › MCP servers. A server's state chip.
        McpChipOn,
        /// Agents › MCP servers. A server's state chip.
        McpChipOff,
        /// Agents › MCP servers. A server's state chip.
        McpChipUnchecked,
        /// Agents › MCP servers. A server's button that starts it and lists its tools.
        McpCheck,
        /// Agents › MCP servers. A server's switch (its screen-reader name).
        McpSwitch,
        /// Agents › MCP servers. A server's button that opens its hosts and variables.
        McpSetUp,
        /// Agents › MCP servers. Remove asks first.
        McpRemoveAsk,
        /// Agents › MCP servers. Remove asks first.
        McpRemoveDetail,
        /// Agents › MCP servers. A server started with npx or uvx (tool: 'npx').
        McpDownloads,
        /// Agents › MCP servers. Allow two hosts.
        AllowBoth,
        /// Agents › MCP servers. Allow a host.
        Allow,
        /// Agents › MCP servers. A Check stopped by the network gate.
        McpRefusedOne,
        /// Agents › MCP servers. A Check stopped by the network gate.
        McpRefusedMany,
        /// Agents › MCP servers.
        McpAllowed,
        /// Agents › MCP servers.
        McpAllowCheck,
        /// Agents › MCP servers. A failed Check's program output, shown.
        McpDetailsOpen,
        /// Agents › MCP servers. A failed Check's program output, hidden.
        McpDetailsClosed,
        /// Agents › MCP servers. Set up: may it reach every host.
        AnyHost,
        /// Agents › MCP servers. Set up › Any host.
        ReachesAny,
        /// Agents › MCP servers. Set up › Any host.
        ReachesNone,
        /// Agents › MCP servers. Set up › Any host.
        ReachesListed,
        /// Agents › MCP servers. Set up: the hosts it may reach.
        Hosts,
        /// Agents › MCP servers. Set up › Hosts' button.
        AddHost,
        /// Agents › MCP servers. Set up › Hosts: a host it was refused.
        AskedFor,
        /// Agents › MCP servers. Set up.
        LocalPorts,
        /// Agents › MCP servers. Set up › Ports.
        NoPorts,
        /// Agents › MCP servers. Set up › Ports.
        OnlyPorts,
        /// Agents › MCP servers. Set up › Ports' button.
        AddPort,
        /// Agents › MCP servers. Set up › a variable's value field.
        Value,
        /// Agents › MCP servers. Set up › Environment variables.
        VarsNone,
        /// Agents › MCP servers. Set up › Environment variables.
        VarsInFile,
        /// Agents › MCP servers. Set up › Environment variables (macOS).
        VarsKeychain,
        /// Agents › MCP servers. Set up › Environment variables (Windows).
        VarsWindows,
        /// Agents › MCP servers. Set up › a variable that exists.
        Replace,
        /// Agents › MCP servers. Set up › Environment variables' button.
        AddVariable,
        /// Agents › MCP servers. Set up.
        EnvVars,
        /// Agents › MCP servers. Set up › Environment variables kept in a file.
        VarsWhy,
        /// Agents › MCP servers. Add server's command field.
        McpCommandHint,
        /// Agents › MCP servers. Add server's hosts field.
        McpHostsHint,
        /// A button that adds what was typed.
        Add,
        /// Agents › MCP servers. Add server (Windows).
        McpFooterWindows,
        /// Agents › MCP servers. Add server (macOS).
        McpFooterMac,
        /// Agents › MCP servers.
        AddServer,
        /// Agents › MCP servers. Add server.
        AddServerHelp,
        /// Agents › a local agent. A change failed.
        DidntWork,
        /// Agents › a local agent. A change being saved.
        Saving,
        /// Agents › a local agent. Update adapter asks first.
        AdapterReplaces,
        /// Agents › a local agent. Install adapter asks first.
        AdapterInstalls,
        /// Agents › a local agent. Update adapter asks first.
        AdapterUpdateAsk,
        /// Agents › a local agent. Install adapter asks first.
        AdapterInstallAsk,
        /// A button that updates something.
        Update,
        /// A button that installs something.
        Install,
        /// Agents › a local agent. An adapter being updated.
        Updating,
        /// Agents › a local agent. An adapter being installed.
        Installing,
        /// Agents › a local agent. A login being copied.
        Copying,
        /// Agents › a local agent. Copy existing login worked.
        CopiedLogin,
        /// Agents › a local agent. Copy existing login worked.
        CopiedLogins,
        /// Agents › Sandbox (Windows; limits: what agents don't get there).
        SandboxWindows,
        /// Agents › Sandbox (macOS).
        SandboxMac,
        /// Agents › Sandbox.
        Sandbox,
        /// Agents › Sandbox's chip.
        Active,
        /// Agents › Sandbox's chip; an agent that can't run here.
        Unavailable,
        /// Agents: while it looks.
        LookingAgents,
        /// Agents › the set-up group.
        AgentsAppear,
        /// Agents › a local agent. Its kind, and the adapter's row.
        AcpAdapter,
        /// Agents › a local agent. Its kind.
        NativeAcp,
        /// Agents › a local agent. Its button that starts it and opens a session.
        Test,
        /// Agents › a local agent. Next step's button.
        CopyCommand,
        /// Agents › a local agent. A button.
        InstallAdapter,
        /// Agents › a local agent. A button.
        UpdateAdapter,
        /// Agents › a local agent. A button.
        CopyLogin,
        /// Agents › a local agent. Next step's button.
        ChooseProgram,
        /// Agents › a local agent. The one thing to do next.
        NextStep,
        /// Agents › a local agent. Heads the reason it is experimental.
        Experimental,
        /// Agents › a local agent. Its program.
        Program,
        /// Agents › a local agent. Program's button.
        UseFound,
        /// Agents › a local agent. What its last Test said.
        LastTest,
        /// Agents › a local agent. ACP adapter.
        InstalledBySpectrum,
        /// Agents › a local agent. ACP adapter.
        InstalledNeeds,
        /// Agents › a local agent. ACP adapter.
        NotInstalled,
        /// Agents › a local agent. ACP adapter: who makes it.
        Official,
        /// Agents › a local agent. ACP adapter: who makes it.
        Community,
        /// Agents › a local agent. An adapter being removed.
        Removing,
        /// Agents › a local agent. Login.
        LoginCopied,
        /// Agents › a local agent. Login.
        LoginFound,
        /// Agents › a local agent. Login.
        LoginMissing,
        /// Agents › a local agent. Login, with the agent's own sign-in command.
        SignInCommand,
        /// Agents › a local agent. Its sign-in.
        Login,
        /// Agents › a local agent. Sign in with: Codex's own login.
        ChatGptLogin,
        /// Agents › a local agent. Sign in with: the copied login.
        CopiedLoginChoice,
        /// Agents › a local agent. Sign in with.
        SignInWith,
        /// Agents › a local agent. Sign in with.
        SignInWithHelp,
        /// Agents › a local agent. Its key's field, with a key kept.
        SavedHere,
        /// Agents › a local agent. Its key (env: `ANTHROPIC_API_KEY`).
        KeptAsEnv,
        /// Agents › a local agent. Sign in with: an access token.
        PersonalAccessToken,
        /// Agents › a local agent. Its key's field.
        PasteApiKey,
        /// Agents › a local agent. Its token's field.
        PasteAccessToken,
        /// Agents › a local agent. Its token's row.
        AccessToken,
        /// Agents › a local agent. Network access.
        NetworkAccess,
        /// Agents › a local agent. Network access, held to its hosts.
        ListedHostsHelp,
        /// Agents › a local agent. Network access, any host.
        AnyHostSure,
        /// Agents › a local agent. Network access, any host.
        AnyHttpsHost,
        /// Agents › a local agent. Network access.
        ListedHostsOnly,
        /// Agents › a local agent. Network access › its hosts' field.
        AddHostHint,
        /// Agents › a local agent. Network access.
        HostsYouAdded,
        /// Agents › a local agent. Network access (Windows).
        WindowsAnyHost,
        /// Agents › a local agent. Its own server's port.
        OwnServer,
        /// Agents › a local agent. Its own server.
        OwnServerHelp,
        /// Agents › a local agent. Launcher arguments typed wrongly.
        NotSaved,
        /// Agents › a local agent. Launcher arguments typed wrongly.
        ArgsNotJson,
        /// Agents › a local agent. A heading.
        Advanced,
        /// Agents › a local agent. Advanced.
        LauncherArgs,
        /// Agents › a local agent. Advanced › Launcher arguments.
        LauncherArgsHelp,
        /// Agents › a local agent. Advanced.
        RuntimeFolders,
        /// Agents › a local agent. Advanced › Runtime folders.
        RuntimeFoldersHelp,
        /// Skills. A skill's card.
        SkOneFile,
        /// Skills. A skill's card.
        SkFiles,
        /// Skills. Creating one with something missing.
        SkIncomplete,
        /// Skills. Add folder's picker button.
        SkAdd,
        /// Skills. The search field.
        SkSearch,
        /// Skills.
        SkIntro,
        /// Skills. A button.
        SkAddFolder,
        /// Skills. A button.
        SkCreate,
        /// Skills. Switching for this project.
        SkScopeProject,
        /// Skills. Switching for every project.
        SkScopeAll,
        /// Skills. No project open.
        SkScopeNoProject,
        /// Skills. While the list is read.
        SkReading,
        /// Skills. The search found nothing.
        SkNoMatch,
        /// Skills. A skill's card.
        SkVersion,
        /// Skills. A skill's switch (its screen-reader name).
        SkUseHere,
        /// Skills. A skill's switch (its screen-reader name).
        SkUseAll,
        /// Skills. Your own skill's button.
        SkEditFiles,
        /// Skills. A built-in skill's button.
        SkFilesButton,
        /// Skills. A skill's button.
        SkDuplicate,
        /// Skills. Delete asks first.
        SkDeleteAsk,
        /// Skills. Delete asks first.
        SkDeleteDetail,
        /// Skills. A project's own choice: back to Settings'.
        SkFollow,
        /// Skills. A skill's chip.
        SkChangedHere,
        /// Skills. A skill's card: what it needs.
        SkNeeds,
        /// Skills. A heading (capitals in en-AU).
        SkShareHeading,
        /// Skills.
        SkShare,
        /// Skills. Sharing.
        SkShareHelp,
        /// Skills. Sharing's chip.
        SkLinkedCount,
        /// Skills. Sharing's switch (its screen-reader name).
        SkShareSwitch,
        /// Skills. Sharing: an agent's folder.
        SkLinked,
        /// Skills. Sharing: an agent's folder.
        SkNotLinked,
        /// Skills. Sharing: an agent's folder.
        SkNotHere,
        /// Skills. New skill's name field (an example).
        SkNameHint,
        /// Skills. New skill's description field.
        SkDescriptionHint,
        /// Skills. New skill's instructions field.
        SkBodyHint,
        /// Skills. New skill's title.
        SkNew,
        /// Skills. New skill's name.
        SkFolderNamed,
        /// Skills. New skill's name.
        SkSavedAs,
        /// Skills. New skill's description.
        SkDescription,
        /// Skills. New skill's description.
        SkDescriptionHelp,
        /// Skills. Leaving a file with changes asks first.
        SkDiscardAsk,
        /// Skills. Leaving a file with changes asks first.
        SkDiscardDetail,
        /// Skills. Leaving a file with changes: the button.
        SkDiscard,
        /// Skills. A built-in skill's files.
        SkBuiltIn,
        /// Skills. A skill's file.
        SkCantShow,
        /// Skills. A skill's file: back to the saved text.
        SkRevert,
        /// Asked before a Typst version is removed.
        RemoveTypst,
        /// Under the question.
        RemoveTypstDetail,
        /// A default folder that isn’t there.
        NoSuchFolder,
        /// Under it.
        NoSuchFolderDetail,
        /// The skills' groups.
        SkGroupResearch,
        /// See above.
        SkGroupWriting,
        /// See above.
        SkGroupReview,
        /// See above.
        SkGroupSubmission,
        /// The skills you made or imported.
        SkGroupYours,
    }
}
