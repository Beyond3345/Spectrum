//! What Settings shows: the five bands, the 18 panes (Blueprint 3) and every pane's rows, each row
//! naming the `settings.json` keys it edits. The search box's index is collected from these rows
//! (labels, choices and each section's own labels), so a row added here is found without a hand-kept
//! list (2.8's `SECTION_LABELS`).

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use spectrum_core::AppSettings;
use spectrum_core::settings::UiLanguage;
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::{Locale, Message};
use spectrum_theme::ToolbarSlot;
use spectrum_ui::SpectrumIcon;

/// A band of the rail: its heading and its calm pastel (the plan's 5-band spectrum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    General,
    Writing,
    Workspace,
    Ai,
    Research,
}

impl Band {
    pub const ALL: [Band; 5] = [
        Band::General,
        Band::Writing,
        Band::Workspace,
        Band::Ai,
        Band::Research,
    ];

    pub fn name(self, locale: Locale) -> &'static str {
        match self {
            Band::General => S::BandGeneral,
            Band::Writing => S::BandWriting,
            Band::Workspace => S::BandWorkspace,
            Band::Ai => S::BandAi,
            Band::Research => S::BandResearch,
        }
        .text(locale)
    }

    /// The pastel the plan gives the band (Dusty Coral, Soft Apricot, Sage, Slate Blue, Lavender).
    pub fn slot(self) -> ToolbarSlot {
        match self {
            Band::General => ToolbarSlot::Insert,
            Band::Writing => ToolbarSlot::Figure,
            Band::Workspace => ToolbarSlot::Diagram,
            Band::Ai => ToolbarSlot::Grammar,
            Band::Research => ToolbarSlot::Assistant,
        }
    }
}

/// One pane of the rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pane {
    Appearance,
    Shortcuts,
    System,
    Editor,
    Engines,
    Language,
    Snippets,
    Composer,
    Projects,
    Checkpoints,
    GitHub,
    Providers,
    Models,
    Agents,
    Personas,
    Skills,
    Search,
    Zotero,
}

impl Pane {
    pub const ALL: [Pane; 18] = [
        Pane::Appearance,
        Pane::Shortcuts,
        Pane::System,
        Pane::Editor,
        Pane::Engines,
        Pane::Language,
        Pane::Snippets,
        Pane::Composer,
        Pane::Projects,
        Pane::Checkpoints,
        Pane::GitHub,
        Pane::Providers,
        Pane::Models,
        Pane::Agents,
        Pane::Personas,
        Pane::Skills,
        Pane::Search,
        Pane::Zotero,
    ];

    pub fn name(self, locale: Locale) -> &'static str {
        match self {
            Pane::Appearance => S::PaneAppearance,
            Pane::Shortcuts => S::PaneShortcuts,
            Pane::System => S::PaneSystem,
            Pane::Editor => S::PaneEditor,
            Pane::Engines => S::PaneEngines,
            Pane::Language => S::PaneLanguage,
            Pane::Snippets => S::PaneSnippets,
            Pane::Composer => S::PaneComposer,
            Pane::Projects => S::PaneProjects,
            Pane::Checkpoints => S::PaneCheckpoints,
            Pane::GitHub => S::PaneGitHub,
            Pane::Providers => S::PaneProviders,
            Pane::Models => S::PaneModels,
            Pane::Agents => S::PaneAgents,
            Pane::Personas => S::PanePersonas,
            Pane::Skills => S::PaneSkills,
            Pane::Search => S::PaneSearch,
            Pane::Zotero => S::PaneZotero,
        }
        .text(locale)
    }

    pub fn band(self) -> Band {
        match self {
            Pane::Appearance | Pane::Shortcuts | Pane::System => Band::General,
            Pane::Editor | Pane::Engines | Pane::Language | Pane::Snippets | Pane::Composer => {
                Band::Writing
            }
            Pane::Projects | Pane::Checkpoints | Pane::GitHub => Band::Workspace,
            Pane::Providers | Pane::Models | Pane::Agents | Pane::Personas | Pane::Skills => {
                Band::Ai
            }
            Pane::Search | Pane::Zotero => Band::Research,
        }
    }

    pub fn icon(self) -> SpectrumIcon {
        match self {
            Pane::Appearance => SpectrumIcon::Appearance,
            Pane::Shortcuts => SpectrumIcon::Shortcuts,
            Pane::System => SpectrumIcon::System,
            Pane::Editor => SpectrumIcon::Editor,
            Pane::Engines => SpectrumIcon::Engines,
            Pane::Language => SpectrumIcon::Grammar,
            Pane::Snippets => SpectrumIcon::Snippets,
            Pane::Composer => SpectrumIcon::Diagram,
            Pane::Projects => SpectrumIcon::Folder,
            Pane::Checkpoints => SpectrumIcon::Checkpoint,
            Pane::GitHub => SpectrumIcon::Github,
            Pane::Providers => SpectrumIcon::Providers,
            Pane::Models => SpectrumIcon::Models,
            Pane::Agents => SpectrumIcon::Agent,
            Pane::Personas => SpectrumIcon::Personas,
            Pane::Skills => SpectrumIcon::Skills,
            Pane::Search => SpectrumIcon::Search,
            Pane::Zotero => SpectrumIcon::Zotero,
        }
    }
}

/// A block a pane draws itself (lists, accounts, downloads), with the labels it shows for the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Shortcuts,
    ToolKeys,
    Proxy,
    Tools,
    Folders,
    ProjectsFolder,
    About,
    EditorColours,
    Typst,
    Pandoc,
    /// Biber for the built-in Tectonic, downloaded on request.
    Biber,
    Languages,
    LanguageTool,
    Dictionary,
    Snippets,
    ClearCheckpoints,
    GitHub,
    Providers,
    Models,
    Prices,
    LocalAgents,
    Mcp,
    Personas,
    Skills,
    PinnedSources,
    Zotero,
    /// This computer's name, kept in `computer.json` (session 8b).
    ComputerName,
    /// Projects › Opening files: the default app per kind (session 10a).
    OpeningFiles,
    /// Something a later piece of 3.0 brings; the row says it isn't in this build yet.
    NotYet,
}

/// A choice's `(value, label)` options, the labels in the UI's locale.
pub type Options = fn(Locale) -> Vec<(String, String)>;

/// How a row edits its setting.
#[derive(Clone, Copy)]
pub enum Kind {
    Heading,
    Toggle(fn(&AppSettings) -> bool, fn(&mut AppSettings, bool)),
    /// `(value, label)` options; four or fewer short ones show as a segmented control.
    Choice(
        Options,
        fn(&AppSettings) -> String,
        fn(&mut AppSettings, &str),
    ),
    Text {
        get: fn(&AppSettings) -> String,
        set: fn(&mut AppSettings, String),
        placeholder: &'static str,
    },
    /// Several lines of text (instructions).
    LongText {
        get: fn(&AppSettings) -> String,
        set: fn(&mut AppSettings, String),
        placeholder: &'static str,
    },
    /// A key: the setting holds a `spectrum-key:` reference into the keystore, never the key.
    Secret(fn(&AppSettings) -> String, fn(&mut AppSettings, String)),
    Number {
        get: fn(&AppSettings) -> f64,
        set: fn(&mut AppSettings, f64),
        min: f64,
        max: f64,
        step: f64,
        unit: &'static str,
    },
    Section(Section),
}

/// One row: what it is called, a line of help, the keys of 2.8's `settings.ts` it edits.
#[derive(Clone, Copy)]
pub struct Field {
    pub label: &'static str,
    pub help: &'static str,
    pub keys: &'static [&'static str],
    pub kind: Kind,
}

/// A settings value as it is stored (a choice's serde name).
pub fn stored<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

/// A stored value read back, `None` when it isn't one of the type's.
pub fn parsed<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_value(Value::String(text.to_owned())).ok()
}

/// A choice's label: words not yet in spectrum-i18n, or a key there.
trait Label {
    fn label(&self, locale: Locale) -> String;
}

impl Label for &str {
    fn label(&self, _: Locale) -> String {
        (*self).to_owned()
    }
}

impl Label for S {
    fn label(&self, locale: Locale) -> String {
        self.text(locale).to_owned()
    }
}

fn fixed<L: Label>(locale: Locale, list: &[(&str, L)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(v, l)| ((*v).to_owned(), l.label(locale)))
        .collect()
}

macro_rules! toggle {
    ($label:expr, $help:expr, $key:literal, $($f:ident).+) => {
        Field {
            label: $label,
            help: $help,
            keys: &[$key],
            kind: Kind::Toggle(|s| s.$($f).+, |s, v| s.$($f).+ = v),
        }
    };
}

macro_rules! choice {
    ($label:expr, $help:expr, $key:literal, $options:expr, $($f:ident).+) => {
        Field {
            label: $label,
            help: $help,
            keys: &[$key],
            kind: Kind::Choice(
                |locale| fixed(locale, $options),
                |s| stored(&s.$($f).+),
                |s, v| {
                    if let Some(x) = parsed(v) {
                        s.$($f).+ = x;
                    }
                },
            ),
        }
    };
}

macro_rules! text {
    ($label:expr, $help:expr, $key:literal, $placeholder:literal, $($f:ident).+) => {
        Field {
            label: $label,
            help: $help,
            keys: &[$key],
            kind: Kind::Text {
                get: |s| s.$($f).+.clone(),
                set: |s, v| s.$($f).+ = v,
                placeholder: $placeholder,
            },
        }
    };
}

macro_rules! secret {
    ($label:expr, $help:expr, $key:literal, $($f:ident).+) => {
        Field {
            label: $label,
            help: $help,
            keys: &[$key],
            kind: Kind::Secret(|s| s.$($f).+.clone(), |s, v| s.$($f).+ = v),
        }
    };
}

const fn heading(label: &'static str) -> Field {
    Field {
        label,
        help: "",
        keys: &[],
        kind: Kind::Heading,
    }
}

const fn section(
    label: &'static str,
    help: &'static str,
    keys: &'static [&'static str],
    section: Section,
) -> Field {
    Field {
        label,
        help,
        keys,
        kind: Kind::Section(section),
    }
}

const PDF_LIGHT: &[(&str, S)] = &[
    ("white", S::PageWhite),
    ("cream", S::PageCream),
    ("sepia", S::PageSepia),
    ("grey", S::PageGrey),
];
const PDF_DARK: &[(&str, S)] = &[
    ("dark", S::PageDark),
    ("black", S::PageBlack),
    ("dimmed", S::PageDimmed),
    ("white", S::PageWhite),
];
const HIGHLIGHTS: &[(&str, &str)] = &[
    ("accent", "Accent colour"),
    ("yellow", "Yellow"),
    ("green", "Green"),
    ("pink", "Pink"),
    ("blue", "Blue"),
    ("custom", "Custom"),
];
const COMPILERS: &[(&str, &str)] = &[
    ("auto", "Auto"),
    ("pdflatex", "pdfLaTeX"),
    ("xelatex", "XeLaTeX"),
    ("lualatex", "LuaLaTeX"),
    ("latexmk", "Latexmk"),
    ("tectonic", "Tectonic (built in)"),
];
const SEARCHES: &[(&str, &str)] = &[
    ("llm", "Model’s built-in web search"),
    ("openalex", "OpenAlex"),
    ("semanticscholar", "Semantic Scholar"),
    ("serpapi", "SerpApi"),
    ("exa", "Exa"),
    ("tavily", "Tavily"),
    ("brave", "Brave Search"),
    ("ddgs", "DDGS"),
];

/// The search providers 2.8 keeps a key for, in its order: every connection but the model's own web
/// search and DDGS, which needs none. OpenAlex's and Semantic Scholar's keys are optional.
pub const SEARCH_KEY_PROVIDERS: [&str; 6] = [
    "openalex",
    "semanticscholar",
    "serpapi",
    "exa",
    "tavily",
    "brave",
];

/// What a per-provider search key row edits: its own entry in `searchProviderKeys` (and the older
/// single `searchProviderKey` while it is the default), and its connection, which a key turns on.
const SEARCH_KEY_KEYS: &[&str] = &[
    "searchProviderKey",
    "searchProviderKeys",
    "searchConnections",
];

/// A connection's key as its row shows it: its own entry, else the default's older single key (2.8's
/// `providerKey`).
fn search_key(settings: &AppSettings, provider: &str) -> String {
    let chosen = settings
        .search_provider_keys
        .get(provider)
        .filter(|key| !key.is_empty())
        .cloned()
        .unwrap_or_default();
    if !chosen.is_empty() || stored(&settings.search_provider) != provider {
        return chosen;
    }
    settings.search_provider_key.clone()
}

/// Sets a connection's key where its row and 2.8 read it, keeping the default's older single key in
/// step, and turns the connection on so the key is used (2.8's `providerKeyPatch`).
fn set_search_key(settings: &mut AppSettings, provider: &str, key: String) {
    if stored(&settings.search_provider) == provider {
        settings.search_provider_key.clone_from(&key);
    }
    settings
        .search_provider_keys
        .insert(provider.to_owned(), key);
    if !settings.search_connections.iter().any(|p| p == provider) {
        settings.search_connections.push(provider.to_owned());
    }
}

/// A connection is on when it is the default (which can't be switched off) or in `searchConnections`.
fn search_on(settings: &AppSettings, provider: &str) -> bool {
    stored(&settings.search_provider) == provider
        || settings.search_connections.iter().any(|p| p == provider)
}

/// 2.8's connection switch: on adds it to `searchConnections`, off takes it out; the default stays on.
fn set_search_on(settings: &mut AppSettings, provider: &str, on: bool) {
    if stored(&settings.search_provider) == provider {
        return;
    }
    settings.search_connections.retain(|p| p != provider);
    if on {
        settings.search_connections.push(provider.to_owned());
    }
}

/// A connection's switch (WS2): several kept on at once, tried after the default in this order.
macro_rules! search_switch {
    ($label:expr, $help:expr, $provider:literal) => {
        Field {
            label: $label,
            help: $help,
            keys: &["searchConnections"],
            kind: Kind::Toggle(
                |s| search_on(s, $provider),
                |s, v| set_search_on(s, $provider, v),
            ),
        }
    };
}

macro_rules! search_key_row {
    ($label:expr, $help:expr, $provider:literal) => {
        Field {
            label: $label,
            help: $help,
            keys: SEARCH_KEY_KEYS,
            kind: Kind::Secret(
                |s| search_key(s, $provider),
                |s, v| set_search_key(s, $provider, v),
            ),
        }
    };
}

fn accents(locale: Locale) -> Vec<(String, String)> {
    spectrum_theme::ACCENTS
        .iter()
        .map(|(v, l, _)| {
            let key = match *v {
                "system" => Some(S::AccentCalmSlate),
                "spectrum" => Some(S::AccentSpectrum),
                "blue" => Some(S::AccentBlue),
                "purple" => Some(S::AccentPurple),
                "pink" => Some(S::AccentPink),
                "red" => Some(S::AccentRed),
                "orange" => Some(S::AccentOrange),
                "yellow" => Some(S::AccentYellow),
                "green" => Some(S::AccentGreen),
                "graphite" => Some(S::AccentGraphite),
                "custom" => Some(S::AccentCustom),
                _ => None,
            };
            let label = key.map_or(*l, |k| k.text(locale));
            ((*v).to_owned(), label.to_owned())
        })
        .collect()
}

/// The UI's languages, each but Auto in its own words (what its reader looks for).
fn ui_languages(locale: Locale) -> Vec<(String, String)> {
    UiLanguage::ALL
        .iter()
        .map(|lang| {
            let label = match lang {
                UiLanguage::Auto => S::UiLanguageAuto.text(locale),
                UiLanguage::EnAu => Locale::EnAu.native_name(),
                UiLanguage::ZhTw => Locale::ZhTw.native_name(),
            };
            (stored(lang), label.to_owned())
        })
        .collect()
}

fn fonts(_: Locale) -> Vec<(String, String)> {
    spectrum_theme::EDITOR_FONTS
        .iter()
        .map(|(id, label, _)| ((*id).to_owned(), (*label).to_owned()))
        .chain([("custom".to_owned(), "Another font…".to_owned())])
        .collect()
}

fn editor_themes(dark: bool) -> Vec<(String, String)> {
    spectrum_theme::EDITOR_THEMES
        .iter()
        .filter(|t| t.dark == dark)
        .map(|t| (t.id.to_owned(), t.name.to_owned()))
        .collect()
}

/// Auto compile's pauses: 2.8's 0 (off), 0.3 (as you type) and whole seconds.
fn auto_compile(_: Locale) -> Vec<(String, String)> {
    [0.0, 0.3, 1.0, 2.0, 3.0, 5.0, 10.0]
        .into_iter()
        .map(|s: f64| {
            let label = if s == 0.0 {
                "Off".to_owned()
            } else if (s - 0.3).abs() < 1e-9 {
                "As you type (Typst; 1 s for others)".to_owned()
            } else {
                format!("After a pause of {s} s")
            };
            (s.to_string(), label)
        })
        .collect()
}

/// A structure diagram's look in `composerDiagrams` (2.8's `DIAGRAM_LOOKS` where unset).
fn look(s: &AppSettings, which: &str) -> (bool, String, f64) {
    let default = match which {
        "axial" => "green!15",
        "shear" => "blue!12",
        _ => "red!12",
    };
    let kept = s.composer_diagrams.get(which);
    (
        kept.and_then(|k| k.get("on"))
            .and_then(Value::as_bool)
            .unwrap_or(true),
        kept.and_then(|k| k.get("fill"))
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_owned(),
        kept.and_then(|k| k.get("opacity"))
            .and_then(Value::as_f64)
            .filter(|o| (0.0..=1.0).contains(o))
            .unwrap_or(1.0),
    )
}

fn set_look(s: &mut AppSettings, which: &str, key: &str, value: Value) {
    if !s.composer_diagrams.is_object() {
        s.composer_diagrams = Value::Object(serde_json::Map::new());
    }
    if let Some(map) = s.composer_diagrams.as_object_mut() {
        let entry = map
            .entry(which.to_owned())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Some(entry) = entry.as_object_mut() {
            entry.insert(key.to_owned(), value);
        }
    }
}

macro_rules! diagram_look {
    ($name:literal, $which:literal) => {
        [
            Field {
                label: concat!($name, " diagram"),
                help: "Drawn on a new structure.",
                keys: &["composerDiagrams"],
                kind: Kind::Toggle(
                    |s| look(s, $which).0,
                    |s, v| set_look(s, $which, "on", Value::Bool(v)),
                ),
            },
            Field {
                label: concat!($name, " diagram fill"),
                help: "Any xcolor name or mix, such as blue!15.",
                keys: &["composerDiagrams"],
                kind: Kind::Text {
                    get: |s| look(s, $which).1,
                    set: |s, v| set_look(s, $which, "fill", Value::String(v)),
                    placeholder: "blue!15",
                },
            },
            Field {
                label: concat!($name, " diagram opacity"),
                help: "",
                keys: &["composerDiagrams"],
                kind: Kind::Number {
                    get: |s| look(s, $which).2 * 100.0,
                    set: |s, v| set_look(s, $which, "opacity", Value::from(v / 100.0)),
                    min: 0.0,
                    max: 100.0,
                    step: 10.0,
                    unit: "%",
                },
            },
        ]
    };
}

#[allow(clippy::too_many_lines)] // one row a setting, as the panes list them
pub fn fields(pane: Pane, locale: Locale) -> Vec<Field> {
    match pane {
        Pane::Appearance => vec![
            Field {
                label: S::UiLanguage.text(locale),
                help: S::UiLanguageHelp.text(locale),
                keys: &["uiLanguage"],
                kind: Kind::Choice(
                    ui_languages,
                    |s| stored(&s.ui_language),
                    |s, v| {
                        if let Some(x) = parsed(v) {
                            s.ui_language = x;
                        }
                    },
                ),
            },
            choice!(
                S::Theme.text(locale),
                S::ThemeHelp.text(locale),
                "theme",
                &[
                    ("system", S::ThemeSystem),
                    ("light", S::ThemeLight),
                    ("dark", S::ThemeDark)
                ],
                theme
            ),
            choice!(
                S::ColourStyle.text(locale),
                S::ColourStyleHelp.text(locale),
                "colourStyle",
                &[("spectrum", S::StyleSpectrum), ("simple", S::StyleSimple)],
                colour_style
            ),
            Field {
                label: S::Accent.text(locale),
                help: S::AccentHelp.text(locale),
                keys: &["accent"],
                kind: Kind::Choice(
                    accents,
                    |s| stored(&s.accent),
                    |s, v| {
                        if let Some(x) = parsed(v) {
                            s.accent = x;
                        }
                    },
                ),
            },
            text!(
                S::CustomAccent.text(locale),
                S::CustomAccentHelp.text(locale),
                "accentCustom",
                "#0a84ff",
                accent_custom
            ),
            choice!(
                S::Marks.text(locale),
                S::MarksHelp.text(locale),
                "logos",
                &[("line", S::MarksLine), ("full", S::MarksFull)],
                logos
            ),
            toggle!(
                S::Vibrancy.text(locale),
                S::VibrancyHelp.text(locale),
                "glass",
                glass
            ),
            Field {
                label: S::Clarity.text(locale),
                help: S::ClarityHelp.text(locale),
                keys: &["glassClarity"],
                kind: Kind::Number {
                    get: |s| s.glass_clarity,
                    set: |s, v| s.glass_clarity = v,
                    min: 0.0,
                    max: 100.0,
                    step: 10.0,
                    unit: "%",
                },
            },
            choice!(
                S::PdfLight.text(locale),
                S::PdfLightHelp.text(locale),
                "pdfPageLight",
                PDF_LIGHT,
                pdf_page_light
            ),
            choice!(
                S::PdfDark.text(locale),
                S::PdfDarkHelp.text(locale),
                "pdfPageDark",
                PDF_DARK,
                pdf_page_dark
            ),
        ],
        Pane::Shortcuts => vec![section(
            "Keyboard shortcuts",
            "Click a shortcut and press the new keys. Delete removes it; Escape cancels.",
            &["shortcuts"],
            Section::Shortcuts,
        )],
        Pane::System => vec![
            section(
                "Network",
                "The proxy Spectrum goes through",
                &[],
                Section::Proxy,
            ),
            toggle!(
                "Tell me when a newer Spectrum is out",
                "Asks GitHub’s release page at start and every 6 hours, and says so in the title bar and on Home",
                "updateCheck",
                update_check
            ),
            section(
                "Tools",
                "What this computer has for compiling",
                &[],
                Section::Tools,
            ),
            section(
                "Folders",
                "Where Spectrum keeps its data and your projects",
                &[],
                Section::Folders,
            ),
            section(
                "About",
                "Version, licences and diagnostics",
                &[],
                Section::About,
            ),
        ],
        Pane::Editor => vec![
            toggle!(
                "Insert \\cite at the cursor after adding a reference",
                "",
                "autoInsertCite",
                auto_insert_cite
            ),
            heading("Typing"),
            toggle!(
                "Continue lists",
                "Return after an \\item or a Typst list item starts the next one",
                "continueLists",
                continue_lists
            ),
            toggle!(
                "Close maths delimiters",
                "$, \\( and \\[ bring their closers in LaTeX and Typst",
                "closeMaths",
                close_maths
            ),
            toggle!(
                "Show the maths at the cursor",
                "The maths under the cursor rendered beneath it, in LaTeX and Markdown",
                "mathPreview",
                math_preview
            ),
            choice!(
                "New to-dos go",
                "Where a new to-do goes in its list",
                "todoPlacement",
                &[
                    ("added", "After the others"),
                    ("line", "By their line in the file")
                ],
                todo_placement
            ),
            heading("Jump between source and PDF"),
            toggle!(
                "Double-click jumps between the source and the PDF",
                "SyncTeX for LaTeX; words for Typst and Markdown",
                "syncDoubleClick",
                sync_double_click
            ),
            choice!(
                "Highlight colour",
                "The mark left where a jump lands",
                "syncHighlightColour",
                HIGHLIGHTS,
                sync_highlight_colour
            ),
            text!(
                "Custom highlight colour",
                "Used when Highlight colour is Custom, as #rrggbb",
                "syncHighlightCustom",
                "#ffd60a",
                sync_highlight_custom
            ),
            Field {
                label: "Highlight lasts",
                help: "Seconds before the highlight fades",
                keys: &["syncHighlightSeconds"],
                kind: Kind::Number {
                    get: |s| f64::from(s.sync_highlight_seconds),
                    set: |s, v| {
                        // a whole number of seconds from 1 to 10
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let secs = v.round().clamp(1.0, 10.0) as u32;
                        s.sync_highlight_seconds = secs;
                    },
                    min: 1.0,
                    max: 10.0,
                    step: 1.0,
                    unit: "s",
                },
            },
            toggle!(
                "PDF follows the open file",
                "Switching to another document’s .tex shows that document’s PDF",
                "pdfFollowsFile",
                pdf_follows_file
            ),
            heading("Look"),
            Field {
                label: "Font",
                help: "The editor’s typeface",
                keys: &["editorFont"],
                kind: Kind::Choice(
                    fonts,
                    |s| s.editor_font.clone(),
                    |s, v| v.clone_into(&mut s.editor_font),
                ),
            },
            text!(
                "Another font",
                "An installed font’s name, used when Font is Another font",
                "editorFontCustom",
                "Font name",
                editor_font_custom
            ),
            Field {
                label: "Font size",
                help: "",
                keys: &["editorFontSize"],
                kind: Kind::Number {
                    get: |s| s.editor_font_size,
                    set: |s, v| s.editor_font_size = v.clamp(8.0, 32.0),
                    min: 8.0,
                    max: 32.0,
                    step: 1.0,
                    unit: "pt",
                },
            },
            choice!(
                "Editing keys",
                "The standard keys, Vim’s or Emacs’s",
                "editorKeymap",
                &[("default", "Standard"), ("vim", "Vim"), ("emacs", "Emacs")],
                editor_keymap
            ),
            Field {
                label: "Light theme",
                help: "The editor’s colours in Light mode",
                keys: &["editorThemeLight"],
                kind: Kind::Choice(
                    |_| editor_themes(false),
                    |s| s.editor_theme_light.clone(),
                    |s, v| v.clone_into(&mut s.editor_theme_light),
                ),
            },
            Field {
                label: "Dark theme",
                help: "The editor’s colours in Dark mode",
                keys: &["editorThemeDark"],
                kind: Kind::Choice(
                    |_| editor_themes(true),
                    |s| s.editor_theme_dark.clone(),
                    |s, v| v.clone_into(&mut s.editor_theme_dark),
                ),
            },
            section(
                "Colours",
                "Change any of the theme’s colours on its own",
                &["editorColours"],
                Section::EditorColours,
            ),
        ],
        Pane::Engines => vec![
            toggle!(
                "Open Logs when a compile fails",
                "",
                "openLogsOnFail",
                open_logs_on_fail
            ),
            toggle!(
                "Underline overfull and underfull boxes",
                "In the source too, not only listed in Logs",
                "underlineBoxWarnings",
                underline_box_warnings
            ),
            heading("LaTeX"),
            choice!(
                "Compiler",
                "What a project compiles with until it chooses its own",
                "compileDefaults",
                COMPILERS,
                compile_defaults.engine
            ),
            Field {
                label: "Auto compile",
                help: "Compile after a pause in typing",
                keys: &["compileDefaults"],
                kind: Kind::Choice(
                    auto_compile,
                    |s| s.compile_defaults.auto_compile.to_string(),
                    |s, v| {
                        if let Ok(secs) = v.parse() {
                            s.compile_defaults.auto_compile = secs;
                        }
                    },
                ),
            },
            Field {
                label: "Compile error handling",
                help: "",
                keys: &["compileDefaults"],
                kind: Kind::Choice(
                    |locale| {
                        fixed(
                            locale,
                            &[
                                ("false", "Try to compile despite errors"),
                                ("true", "Stop on first error"),
                            ],
                        )
                    },
                    |s| s.compile_defaults.halt_on_error.to_string(),
                    |s, v| s.compile_defaults.halt_on_error = v == "true",
                ),
            },
            choice!(
                "Bibliography tool",
                "",
                "compileDefaults",
                &[("auto", "Auto"), ("bibtex", "BibTeX"), ("biber", "Biber")],
                compile_defaults.bib_tool
            ),
            toggle!(
                "Fast draft mode",
                "Images as boxes, for quicker compiles",
                "compileDefaults",
                compile_defaults.draft
            ),
            toggle!(
                "Precompile the preamble",
                "pdfLaTeX keeps the preamble ready between compiles",
                "compileDefaults",
                compile_defaults.precompile
            ),
            toggle!(
                "Syntax check before compiling",
                "TeXLab’s first error is shown before a compile starts",
                "compileDefaults",
                compile_defaults.syntax_check
            ),
            heading("Show live output while compiling"),
            toggle!(
                "Live output: Tectonic",
                "The compile’s output in the PDF’s place while it runs",
                "liveOutput",
                live_output.tectonic
            ),
            toggle!(
                "Live output: pdfLaTeX",
                "",
                "liveOutput",
                live_output.pdflatex
            ),
            toggle!(
                "Live output: XeLaTeX",
                "",
                "liveOutput",
                live_output.xelatex
            ),
            toggle!(
                "Live output: LuaLaTeX",
                "",
                "liveOutput",
                live_output.lualatex
            ),
            toggle!(
                "Live output: Latexmk",
                "",
                "liveOutput",
                live_output.latexmk
            ),
            toggle!(
                "Live output: Markdown through LaTeX",
                "",
                "liveOutput",
                live_output.markdown
            ),
            heading("TeX installation"),
            text!(
                "TeX folder",
                "A second TeX installation’s folder, tried first by every compile",
                "texFolder",
                "None",
                tex_folder
            ),
            text!(
                "xjyutping folder",
                "Your own copy of the xjyutping package, used in place of the built-in one",
                "xjyutpingFolder",
                "Built in",
                xjyutping_folder
            ),
            section(
                "Biber for Tectonic",
                "The built-in Tectonic runs it for biblatex with Biber",
                &[],
                Section::Biber,
            ),
            heading("Typst"),
            section(
                "Typst version",
                "The built-in Typst, or one you downloaded",
                &["compileDefaults"],
                Section::Typst,
            ),
            heading("Markdown"),
            choice!(
                "Markdown PDF engine",
                "How Markdown becomes a PDF",
                "compileDefaults",
                &[("latex", "Through LaTeX"), ("typst", "Through Typst")],
                compile_defaults.markdown_engine
            ),
            section("Pandoc", "Markdown’s converter", &[], Section::Pandoc),
        ],
        Pane::Language => vec![
            toggle!(
                "Check spelling as you type",
                "In the languages listed below",
                "spellCheck",
                spell_check
            ),
            section(
                "Languages",
                "The first is the fallback for text in no other",
                &["languages"],
                Section::Languages,
            ),
            heading("Grammar"),
            choice!(
                "English grammar",
                "What checks English grammar",
                "englishGrammar",
                &[
                    ("harper", "Harper (on this computer)"),
                    ("languagetool", "LanguageTool")
                ],
                english_grammar
            ),
            toggle!(
                "Include style suggestions",
                "Long sentences, wordiness and readability besides grammar",
                "grammarStyle",
                grammar_style
            ),
            choice!(
                "Serial (Oxford) comma",
                "",
                "oxfordComma",
                &[
                    ("avoid", "Flag it"),
                    ("require", "Require it"),
                    ("off", "Leave it")
                ],
                oxford_comma
            ),
            section(
                "LanguageTool",
                "A LanguageTool server on this computer",
                &[],
                Section::LanguageTool,
            ),
            section(
                "Your dictionary",
                "Words never marked as misspelt",
                &[],
                Section::Dictionary,
            ),
        ],
        Pane::Snippets => vec![section(
            "Snippets",
            "Type a trigger then Tab, or pick one from Insert",
            &["snippets"],
            Section::Snippets,
        )],
        Pane::Composer => {
            let mut rows = vec![
                heading("Canvas"),
                choice!(
                    "Background",
                    "Every canvas’s grid",
                    "composerGrid",
                    &[
                        ("dots", "Dots"),
                        ("major-dots", "Dots, every Nth larger"),
                        ("major-lines", "Dots and lines"),
                        ("lines", "Lines")
                    ],
                    composer_grid
                ),
                Field {
                    label: "Grid every",
                    help: "Every Nth dot is larger or joined by a line",
                    keys: &["composerGridEvery"],
                    kind: Kind::Number {
                        get: |s| f64::from(s.composer_grid_every),
                        set: |s, v| {
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            let every = v.round().clamp(2.0, 20.0) as u32;
                            s.composer_grid_every = every;
                        },
                        min: 2.0,
                        max: 20.0,
                        step: 1.0,
                        unit: "",
                    },
                },
                toggle!(
                    "Dark canvas",
                    "Every canvas is dark whatever the app’s theme; the PDF prints the same",
                    "composerDark",
                    composer_dark
                ),
                toggle!(
                    "Minimap",
                    "A small overview of the whole drawing in a corner",
                    "composerMinimap",
                    composer_minimap
                ),
                section(
                    "Tool keys",
                    "Work while the pointer is over the drawing",
                    &[],
                    Section::ToolKeys,
                ),
                heading("New drawings"),
                toggle!(
                    "Symbols from other packages",
                    "A Symbol sets… button for other kinds of symbol in a drawing",
                    "composerMixSets",
                    composer_mix_sets
                ),
                choice!(
                    "Bending moment diagrams",
                    "",
                    "composerMoments",
                    &[
                        ("tension", "Tension side (sagging below)"),
                        ("positive", "Positive up")
                    ],
                    composer_moments
                ),
                choice!(
                    "Mohr’s circle shear axis",
                    "",
                    "composerMohrShear",
                    &[
                        ("down", "τ positive downward"),
                        ("clockwise-above", "Clockwise shear plotted above"),
                        ("up", "τ positive upward")
                    ],
                    composer_mohr_shear
                ),
                choice!(
                    "Vector names",
                    "How a new vector diagram writes a vector’s name",
                    "composerVectorNotation",
                    &[
                        ("bold", "Bold, \\mathbf{a}"),
                        ("vec", "Arrow, \\vec{a}"),
                        ("arrow", "Long arrow, \\overrightarrow{OA}"),
                        ("vv", "esvect, \\vv{a}")
                    ],
                    composer_vector_notation
                ),
                toggle!(
                    "Write units with siunitx",
                    "10 kN as \\qty{10}{\\kilo\\newton}; not in Typst or Mermaid drawings",
                    "composerSiUnits",
                    composer_si_units
                ),
                heading("Structure diagrams"),
            ];
            rows.extend(diagram_look!("Axial force", "axial"));
            rows.extend(diagram_look!("Shear force", "shear"));
            rows.extend(diagram_look!("Bending moment", "moment"));
            rows.push(heading("University styles"));
            rows.push(Field {
                label: "MU Style",
                help: "Hong Kong Metropolitan University’s symbols in the parts list",
                keys: &["composerStylesOff"],
                kind: Kind::Toggle(
                    |s| !s.composer_styles_off.iter().any(|id| id == "mu"),
                    |s, on| {
                        s.composer_styles_off.retain(|id| id != "mu");
                        if !on {
                            s.composer_styles_off.push("mu".into());
                        }
                    },
                ),
            });
            rows
        }
        Pane::Projects => vec![
            choice!(
                "Open Spectrum on",
                "",
                "openOn",
                &[("home", "Home"), ("all", "All projects")],
                open_on
            ),
            choice!(
                "Project switcher opens at",
                "",
                "switcherOpensAt",
                &[("home", "Home"), ("folder", "The project’s folder")],
                switcher_opens_at
            ),
            section(
                "Default folder for new projects",
                "Empty for Documents/Spectrum; sync folders such as iCloud or OneDrive aren’t allowed",
                &["projectsDir"],
                Section::ProjectsFolder,
            ),
            toggle!(
                "Tidy other compilers’ working files",
                "Moves .aux, .log and the like into .spectrum/tex-build when a project opens",
                "autoTidyAuxFiles",
                auto_tidy_aux_files
            ),
            section(
                "Opening files",
                "The default app for each kind of file",
                &[],
                Section::OpeningFiles,
            ),
            heading("Your other computers"),
            toggle!(
                "Use the same settings on each computer",
                "Through your settings repository on GitHub",
                "syncSettings",
                sync_settings
            ),
            section(
                "This computer’s name",
                "How your other computers name this one",
                &[],
                Section::ComputerName,
            ),
        ],
        Pane::Checkpoints => vec![
            toggle!(
                "Save a checkpoint when a compile succeeds",
                "",
                "checkpointOnCompile",
                checkpoint_on_compile
            ),
            toggle!(
                "Warn me when a checkpoint fails to save",
                "",
                "checkpointNotice",
                checkpoint_notice
            ),
            toggle!(
                "Save a checkpoint before every change I apply",
                "Not one per review",
                "checkpointEveryApply",
                checkpoint_every_apply
            ),
            section(
                "Clearing out",
                "Delete automatic checkpoints from the open project",
                &[],
                Section::ClearCheckpoints,
            ),
        ],
        Pane::GitHub => vec![section(
            "Account",
            "Back up projects and keep your settings on GitHub",
            &[],
            Section::GitHub,
        )],
        Pane::Providers => vec![section(
            "Providers",
            "Connect once with a key; keys stay in your keychain",
            &["llmProvider", "providerSaved", "llmEndpoint", "llmApiKey"],
            Section::Providers,
        )],
        Pane::Models => vec![
            section(
                "Default models",
                "The models each job uses; each may use another provider",
                &[
                    "llmModel",
                    "reasoningEffort",
                    "referencesProvider",
                    "referencesEndpoint",
                    "referencesApiKey",
                    "referencesModel",
                    "visionProvider",
                    "visionEndpoint",
                    "visionApiKey",
                    "visionModel",
                    "hiddenModels",
                ],
                Section::Models,
            ),
            toggle!(
                "Fill in prices from models.dev",
                "Taken again every six hours; local models are never priced",
                "autoPrices",
                auto_prices
            ),
            section(
                "Prices",
                "What you pay per million tokens, for the agent’s meter",
                &["modelPrices"],
                Section::Prices,
            ),
        ],
        Pane::Agents => vec![
            section(
                "Local agents",
                "Claude Code, Codex and the other agents on this computer",
                &[],
                Section::LocalAgents,
            ),
            heading("Automations"),
            toggle!(
                "Compile after applying changes",
                "Once an agent’s changes are applied",
                "compileAfterApply",
                compile_after_apply
            ),
            toggle!(
                "Offer a fix when that compile fails",
                "",
                "offerFixAfterApply",
                offer_fix_after_apply
            ),
            section(
                "MCP servers",
                "Tools the agents may call",
                &[],
                Section::Mcp,
            ),
        ],
        Pane::Personas => vec![
            Field {
                label: "Default instructions",
                help: "What the assistant and the Spectrum agent are told while a chat has no persona",
                keys: &["defaultInstructions"],
                kind: Kind::LongText {
                    get: |s| s.default_instructions.clone(),
                    set: |s, v| s.default_instructions = v,
                    placeholder: "None",
                },
            },
            section(
                "Personas",
                "Picked per chat",
                &["personas"],
                Section::Personas,
            ),
        ],
        Pane::Skills => vec![section(
            "Skills",
            "What the agents know how to do",
            &[],
            Section::Skills,
        )],
        Pane::Search => vec![
            choice!(
                "Default search",
                "What the agents and the Research panel search the web with",
                "searchProvider",
                SEARCHES,
                search_provider
            ),
            heading("Search connections"),
            search_switch!(
                "Model’s built-in web search",
                "Native web search on supported OpenAI or Claude APIs; others use the connections below",
                "llm"
            ),
            search_switch!(
                "OpenAlex",
                "Papers, preprints, books and theses with full details for BibTeX",
                "openalex"
            ),
            search_switch!(
                "Semantic Scholar",
                "Papers in every field with authors, venue and DOI",
                "semanticscholar"
            ),
            search_switch!(
                "SerpApi",
                "Google Scholar, Google or Baidu results",
                "serpapi"
            ),
            search_switch!(
                "Exa",
                "Publication details for references, the web for chat",
                "exa"
            ),
            search_switch!("Tavily", "Citable sources first, with dates", "tavily"),
            search_switch!(
                "Brave Search",
                "Citable sources first for references",
                "brave"
            ),
            search_switch!(
                "DDGS",
                "Google, Bing, DuckDuckGo and others through Python’s ddgs; no key",
                "ddgs"
            ),
            search_key_row!(
                "OpenAlex API key (optional)",
                "Raises the daily limit; the Research panel uses it too",
                "openalex"
            ),
            search_key_row!(
                "Semantic Scholar API key (optional)",
                "Avoids the queue when Semantic Scholar is busy",
                "semanticscholar"
            ),
            search_key_row!(
                "SerpApi API key",
                "For Google Scholar, Google and Baidu results",
                "serpapi"
            ),
            search_key_row!(
                "Exa API key",
                "Publication details for references, the whole web for chat",
                "exa"
            ),
            search_key_row!(
                "Tavily API key",
                "Citable sources first for references, ordinary web search for chat",
                "tavily"
            ),
            search_key_row!(
                "Brave Search API key",
                "Citable sources first for references, ordinary web results for chat",
                "brave"
            ),
            choice!(
                "SerpApi engine",
                "",
                "serpEngine",
                &[
                    ("google_scholar", "Google Scholar"),
                    ("google", "Google"),
                    ("baidu", "Baidu")
                ],
                serp_engine
            ),
            heading("Research sources"),
            section(
                "Pinned sources",
                "The sources shown as pills in the Research panel",
                &[],
                Section::PinnedSources,
            ),
            text!(
                "OpenAlex email",
                "OpenAlex answers faster with an email",
                "openalexEmail",
                "you@example.org",
                openalex_email
            ),
            secret!(
                "NCBI API key",
                "For PubMed, more searches a second",
                "ncbiKey",
                ncbi_key
            ),
            text!(
                "Unpaywall email",
                "Unpaywall needs an email to find free copies",
                "unpaywallEmail",
                "you@example.org",
                unpaywall_email
            ),
            heading("Search model"),
            text!(
                "Search model",
                "Empty for the main model",
                "searchModel",
                "The main model",
                search_model
            ),
            text!(
                "Search model endpoint",
                "",
                "searchEndpoint",
                "The main model’s",
                search_endpoint
            ),
            secret!("Search model key", "", "searchApiKey", search_api_key),
        ],
        Pane::Zotero => vec![
            section(
                "Zotero on this computer",
                "Zotero 7 or later with Better BibTeX",
                &[],
                Section::Zotero,
            ),
            toggle!(
                "Suggest items from your Zotero library in \\cite completion",
                "After the project’s own keys",
                "zoteroCompletion",
                zotero_completion
            ),
        ],
    }
}

/// The settings.ts keys Settings deliberately doesn't show as rows: kept by other screens (folders,
/// tags, the composer's recent list, the main model's saved form), or removed from 3.0 (the parsers).
pub const NOT_ROWS: &[&str] = &[
    "projectFolders",
    "tagColours",
    "composerRecent",
    "parser",
    "parserSaved",
    "parserProtocol",
];

/// The labels a section shows, for the search.
pub fn section_labels(section: Section) -> Vec<String> {
    let owned = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    match section {
        Section::Shortcuts | Section::ToolKeys => {
            let mut labels = owned(&["Restore all defaults", "Fixed"]);
            let diagram = section == Section::ToolKeys;
            for s in spectrum_editor::keymap::SHORTCUTS {
                if (s.group == spectrum_editor::keymap::ShortcutGroup::Diagram) == diagram {
                    labels.push(s.label.to_owned());
                    labels.push(s.group.label().to_owned());
                }
            }
            if !diagram {
                labels.extend(
                    spectrum_editor::keymap::fixed_shortcuts(cfg!(target_os = "macos"))
                        .iter()
                        .map(|(l, _)| (*l).to_owned()),
                );
            }
            labels
        }
        Section::Proxy => owned(&["Proxy", "No proxy"]),
        Section::Tools => owned(&["Check again", "TeX", "Biber", "Python"]),
        Section::Folders => owned(&["App data", "Projects folder", "Logs"]),
        Section::ProjectsFolder => owned(&["Choose…"]),
        Section::About => owned(&[
            "Version",
            "Licences",
            "Copy diagnostics",
            "Check for updates",
            "Show the setup page again",
        ]),
        Section::OpeningFiles => crate::default_apps::KINDS
            .iter()
            .map(|k| format!("Open {} with Spectrum", k.name))
            .chain(["Default app".to_owned()])
            .collect(),
        Section::EditorColours => spectrum_theme::EditorTheme::ROLES
            .iter()
            .map(|(_, label)| (*label).to_owned())
            .chain(["Reset colours".to_owned()])
            .collect(),
        Section::Typst => owned(&["Typst", "Download", "Remove", "Tinymist", "Built in"]),
        Section::Pandoc => owned(&["Pandoc", "Download"]),
        Section::Biber => owned(&["Biber", "Tectonic", "biblatex", "Download", "Remove"]),
        Section::Languages => owned(&[
            "Add a language",
            "Spelling",
            "Download",
            "Give this project its own list",
            "Use my list",
            "Remove unused dictionaries",
        ]),
        Section::LanguageTool => owned(&["Off", "On this computer", "Download", "Remove"]),
        Section::Dictionary => owned(&["Add word", "Remove"]),
        Section::Snippets => owned(&["Create snippet", "Trigger", "Works in", "Reset to defaults"]),
        Section::ClearCheckpoints => owned(&["Delete automatic checkpoints"]),
        Section::GitHub => owned(&[
            "Sign in with GitHub",
            "Token",
            "Sign out",
            "Your settings on GitHub",
            "Keep my settings in a private repository",
            "Sync settings now",
        ]),
        Section::Providers => {
            let mut labels = owned(&[
                "Connected",
                "Available",
                "API key",
                "Endpoint",
                "Region",
                "Test connection",
                "Connect",
                "Disconnect",
                "Custom endpoint",
                "OpenAI-compatible",
                "Keychain",
            ]);
            labels.extend(spectrum_ai::presets().iter().map(|p| p.name.to_owned()));
            labels
        }
        Section::Models => owned(&[
            "Main model",
            "Quick model",
            "Vision model",
            "Reasoning effort",
            "Models in the menus",
            "Context",
        ]),
        Section::Prices => owned(&["Your price for", "Update now"]),
        Section::LocalAgents => owned(&[
            "Claude Code",
            "Codex",
            "OpenCode",
            "Sandbox",
            "Network access",
        ]),
        Section::Mcp => owned(&["Add server", "Command", "Remove"]),
        Section::Personas => owned(&["Create persona", "Reset to defaults"]),
        Section::Skills => owned(&[
            "Create skill",
            "Add folder",
            "Share skills with other agents on this computer",
            "This project",
            "All projects",
        ]),
        Section::PinnedSources => spectrum_references::research::sources::all_sources()
            .iter()
            .map(|s| s.name().to_owned())
            .collect(),
        Section::Zotero => owned(&[
            "Better BibTeX",
            "Allow in Zotero",
            "Project collections",
            "Citing",
        ]),
        Section::ComputerName | Section::NotYet => Vec::new(),
    }
}

/// Everything the search box looks through in a pane: each row's label and choices, and each
/// section's labels. Paired with the row it belongs to (its index in [`fields`]).
pub fn index(pane: Pane, locale: Locale) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (ix, field) in fields(pane, locale).iter().enumerate() {
        out.push((ix, field.label.to_owned()));
        match field.kind {
            Kind::Choice(options, _, _) => {
                out.extend(options(locale).into_iter().map(|(_, label)| (ix, label)));
            }
            Kind::Section(section) => {
                out.extend(section_labels(section).into_iter().map(|l| (ix, l)));
            }
            _ => {}
        }
    }
    out
}

fn fold(text: &str) -> String {
    text.to_lowercase().replace(['’', '\''], "")
}

/// What a search finds, as 2.8's `findSections`: every word typed is in the pane's name, its band's, or
/// its labels, in `locale`'s words or en-AU's. Each found pane with the rows that matched (empty when its
/// name did). An empty search finds every pane.
pub fn search(query: &str, locale: Locale) -> Vec<(Pane, Vec<usize>)> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    let locales = [locale, Locale::EnAu];
    let mut found = Vec::new();
    for pane in Pane::ALL {
        let title = fold(
            &locales
                .map(|l| format!("{} {}", pane.name(l), pane.band().name(l)))
                .join(" "),
        );
        if words.iter().all(|w| title.contains(w.as_str())) {
            found.push((pane, Vec::new()));
            continue;
        }
        let rest: Vec<&String> = words
            .iter()
            .filter(|w| !title.contains(w.as_str()))
            .collect();
        let labels: Vec<(usize, String)> = locales
            .into_iter()
            .flat_map(|l| index(pane, l))
            .map(|(ix, l)| (ix, fold(&l)))
            .collect();
        // one label with every word left over, else the words spread over the pane's labels
        let mut rows: Vec<usize> = labels
            .iter()
            .filter(|(_, l)| rest.iter().all(|w| l.contains(w.as_str())))
            .map(|(ix, _)| *ix)
            .collect();
        if rows.is_empty()
            && rest
                .iter()
                .all(|w| labels.iter().any(|(_, l)| l.contains(w.as_str())))
        {
            rows = labels
                .iter()
                .filter(|(_, l)| rest.iter().any(|w| l.contains(w.as_str())))
                .map(|(ix, _)| *ix)
                .collect();
        }
        if !rows.is_empty() {
            rows.sort_unstable();
            rows.dedup();
            found.push((pane, rows));
        }
    }
    found
}
