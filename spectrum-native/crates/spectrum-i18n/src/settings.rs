//! The Settings window: its rail (bands and panes), search and every pane's rows.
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
    }
}
