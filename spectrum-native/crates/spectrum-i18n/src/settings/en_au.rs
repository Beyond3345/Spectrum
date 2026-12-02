//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::Title => "Settings",
        Key::Done => "Done",
        Key::SearchPanes => "Search 18 panes…",
        Key::NoMatch => "No setting has that name",
        Key::BandGeneral => "General",
        Key::BandWriting => "Writing & Editor",
        Key::BandWorkspace => "Workspace & Sync",
        Key::BandAi => "AI & Agents",
        Key::BandResearch => "Research & Search",
        Key::PaneAppearance => "Appearance",
        Key::PaneShortcuts => "Shortcuts",
        Key::PaneSystem => "System & Network",
        Key::PaneEditor => "Editor",
        Key::PaneEngines => "Engines",
        Key::PaneLanguage => "Spelling & grammar",
        Key::PaneSnippets => "Snippets",
        Key::PaneComposer => "Diagram composer",
        Key::PaneProjects => "Projects",
        Key::PaneCheckpoints => "Checkpoints",
        Key::PaneGitHub => "GitHub",
        Key::PaneProviders => "Providers",
        Key::PaneModels => "Models",
        Key::PaneAgents => "Agents",
        Key::PanePersonas => "Personas",
        Key::PaneSkills => "Skills",
        Key::PaneSearch => "Search & Web",
        Key::PaneZotero => "Zotero",
        Key::UiLanguage => "Language",
        Key::UiLanguageHelp => {
            "The language of Spectrum’s menus, buttons and messages. Auto follows your system."
        }
        Key::UiLanguageAuto => "Auto",
        Key::Theme => "Theme",
        Key::ThemeHelp => "Follow macOS or Windows appearance, or lock to Light or Dark",
        Key::ThemeSystem => "System",
        Key::ThemeLight => "Light",
        Key::ThemeDark => "Dark",
        Key::ColourStyle => "Colour style",
        Key::ColourStyleHelp => {
            "Calm pastel Spectrum hues across areas, or neutral Simple monochrome"
        }
        Key::StyleSpectrum => "Spectrum",
        Key::StyleSimple => "Simple",
        Key::Accent => "Accent colour",
        Key::AccentHelp => "Used for Compile, focus rings and active selections",
        Key::AccentCalmSlate => "Calm Slate",
        Key::AccentSpectrum => "Spectrum",
        Key::AccentBlue => "Blue",
        Key::AccentPurple => "Purple",
        Key::AccentPink => "Pink",
        Key::AccentRed => "Red",
        Key::AccentOrange => "Orange",
        Key::AccentYellow => "Yellow",
        Key::AccentGreen => "Green",
        Key::AccentGraphite => "Graphite",
        Key::AccentCustom => "Custom",
        Key::CustomAccent => "Custom accent colour",
        Key::CustomAccentHelp => "Used when Accent colour is Custom, as #rrggbb",
        Key::Marks => "Provider & agent marks",
        Key::MarksHelp => {
            "Uniform line marks in calm pastels, or each mark on a tile of its colour"
        }
        Key::MarksLine => "Line marks",
        Key::MarksFull => "Full",
        Key::Vibrancy => "Window vibrancy",
        Key::VibrancyHelp => {
            "macOS blur / Windows 11 Mica: the desktop shows faintly through the window’s edges"
        }
        Key::Clarity => "Clarity",
        Key::ClarityHelp => "How much shows through while Window vibrancy is on",
        Key::PdfLight => "PDF page colour (Light)",
        Key::PdfLightHelp => "Paper tint behind compiled pages in Light mode",
        Key::PdfDark => "PDF page colour (Dark)",
        Key::PdfDarkHelp => "Smart luminance inversion preserving figure hues in Dark mode",
        Key::PageWhite => "White",
        Key::PageCream => "Cream",
        Key::PageSepia => "Sepia",
        Key::PageGrey => "Grey",
        Key::PageDark => "Dark",
        Key::PageBlack => "Black",
        Key::PageDimmed => "Dimmed",
    }
}
