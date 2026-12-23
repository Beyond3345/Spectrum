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
    ($label:expr, $help:expr, $key:literal, $placeholder:expr, $($f:ident).+) => {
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
const HIGHLIGHTS: &[(&str, S)] = &[
    ("accent", S::Accent),
    ("yellow", S::AccentYellow),
    ("green", S::AccentGreen),
    ("pink", S::AccentPink),
    ("blue", S::AccentBlue),
    ("custom", S::AccentCustom),
];
const COMPILERS: &[(&str, S)] = &[
    ("auto", S::Auto),
    ("pdflatex", S::NamePdfLaTeX),
    ("xelatex", S::NameXeLaTeX),
    ("lualatex", S::NameLuaLaTeX),
    ("latexmk", S::NameLatexmk),
    ("tectonic", S::EnTectonicBuiltIn),
];
const SEARCHES: &[(&str, S)] = &[
    ("llm", S::SeModelSearch),
    ("openalex", S::NameOpenAlex),
    ("semanticscholar", S::NameSemanticScholar),
    ("serpapi", S::NameSerpApi),
    ("exa", S::NameExa),
    ("tavily", S::NameTavily),
    ("brave", S::NameBraveSearch),
    ("ddgs", S::NameDdgs),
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
                UiLanguage::ZhHk => Locale::ZhHk.native_name(),
                UiLanguage::ZhCn => Locale::ZhCn.native_name(),
            };
            (stored(lang), label.to_owned())
        })
        .collect()
}

fn log_error_modes(locale: Locale) -> Vec<(String, String)> {
    vec![
        (
            "interpreted".to_owned(),
            S::EnInterpretErrorsInterpreted.text(locale).to_owned(),
        ),
        (
            "original".to_owned(),
            S::EnInterpretErrorsOriginal.text(locale).to_owned(),
        ),
    ]
}

fn fonts(locale: Locale) -> Vec<(String, String)> {
    spectrum_theme::EDITOR_FONTS
        .iter()
        .map(|(id, label, _)| ((*id).to_owned(), (*label).to_owned()))
        .chain([(
            "custom".to_owned(),
            S::EdAnotherFontChoice.text(locale).to_owned(),
        )])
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
fn auto_compile(locale: Locale) -> Vec<(String, String)> {
    [0.0, 0.3, 1.0, 2.0, 3.0, 5.0, 10.0]
        .into_iter()
        .map(|s: f64| {
            let label = if s == 0.0 {
                S::Off.text(locale).to_owned()
            } else if (s - 0.3).abs() < 1e-9 {
                S::EnAsYouType.text(locale).to_owned()
            } else {
                S::EnAfterPause.fill(locale, &[("seconds", &s)])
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
    ($locale:expr, $on:ident, $fill:ident, $opacity:ident, $which:literal) => {
        [
            Field {
                label: S::$on.text($locale),
                help: S::CoDrawnOnNew.text($locale),
                keys: &["composerDiagrams"],
                kind: Kind::Toggle(
                    |s| look(s, $which).0,
                    |s, v| set_look(s, $which, "on", Value::Bool(v)),
                ),
            },
            Field {
                label: S::$fill.text($locale),
                help: S::CoFillHelp.text($locale),
                keys: &["composerDiagrams"],
                kind: Kind::Text {
                    get: |s| look(s, $which).1,
                    set: |s, v| set_look(s, $which, "fill", Value::String(v)),
                    placeholder: "blue!15",
                },
            },
            Field {
                label: S::$opacity.text($locale),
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
            S::KeyboardShortcuts.text(locale),
            S::KeyboardShortcutsHelp.text(locale),
            &["shortcuts"],
            Section::Shortcuts,
        )],
        Pane::System => vec![
            section(
                S::SysNetwork.text(locale),
                S::SysNetworkHelp.text(locale),
                &[],
                Section::Proxy,
            ),
            toggle!(
                S::SysUpdateCheck.text(locale),
                S::SysUpdateCheckHelp.text(locale),
                "updateCheck",
                update_check
            ),
            section(
                S::SysTools.text(locale),
                S::SysToolsHelp.text(locale),
                &[],
                Section::Tools,
            ),
            section(
                S::SysFolders.text(locale),
                S::SysFoldersHelp.text(locale),
                &[],
                Section::Folders,
            ),
            section(
                S::SysAbout.text(locale),
                S::SysAboutHelp.text(locale),
                &[],
                Section::About,
            ),
        ],
        Pane::Editor => vec![
            toggle!(
                S::EdInsertCite.text(locale),
                "",
                "autoInsertCite",
                auto_insert_cite
            ),
            heading(S::EdTyping.text(locale)),
            toggle!(
                S::EdContinueLists.text(locale),
                S::EdContinueListsHelp.text(locale),
                "continueLists",
                continue_lists
            ),
            toggle!(
                S::EdCloseMaths.text(locale),
                S::EdCloseMathsHelp.text(locale),
                "closeMaths",
                close_maths
            ),
            toggle!(
                S::EdMathPreview.text(locale),
                S::EdMathPreviewHelp.text(locale),
                "mathPreview",
                math_preview
            ),
            choice!(
                S::EdTodoPlacement.text(locale),
                S::EdTodoPlacementHelp.text(locale),
                "todoPlacement",
                &[("added", S::EdTodoAfter), ("line", S::EdTodoByLine)],
                todo_placement
            ),
            heading(S::EdJumpHeading.text(locale)),
            toggle!(
                S::EdSyncDoubleClick.text(locale),
                S::EdSyncDoubleClickHelp.text(locale),
                "syncDoubleClick",
                sync_double_click
            ),
            choice!(
                S::EdHighlight.text(locale),
                S::EdHighlightHelp.text(locale),
                "syncHighlightColour",
                HIGHLIGHTS,
                sync_highlight_colour
            ),
            text!(
                S::EdHighlightCustom.text(locale),
                S::EdHighlightCustomHelp.text(locale),
                "syncHighlightCustom",
                "#ffd60a",
                sync_highlight_custom
            ),
            Field {
                label: S::EdHighlightLasts.text(locale),
                help: S::EdHighlightLastsHelp.text(locale),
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
                    unit: S::UnitSeconds.text(locale),
                },
            },
            toggle!(
                S::EdPdfFollows.text(locale),
                S::EdPdfFollowsHelp.text(locale),
                "pdfFollowsFile",
                pdf_follows_file
            ),
            heading(S::EdLook.text(locale)),
            Field {
                label: S::EdFont.text(locale),
                help: S::EdFontHelp.text(locale),
                keys: &["editorFont"],
                kind: Kind::Choice(
                    fonts,
                    |s| s.editor_font.clone(),
                    |s, v| v.clone_into(&mut s.editor_font),
                ),
            },
            text!(
                S::EdAnotherFont.text(locale),
                S::EdAnotherFontHelp.text(locale),
                "editorFontCustom",
                S::EdFontName.text(locale),
                editor_font_custom
            ),
            Field {
                label: S::EdFontSize.text(locale),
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
                S::EdKeymap.text(locale),
                S::EdKeymapHelp.text(locale),
                "editorKeymap",
                &[
                    ("default", S::EdKeymapStandard),
                    ("vim", S::NameVim),
                    ("emacs", S::NameEmacs)
                ],
                editor_keymap
            ),
            Field {
                label: S::EdLightTheme.text(locale),
                help: S::EdLightThemeHelp.text(locale),
                keys: &["editorThemeLight"],
                kind: Kind::Choice(
                    |_| editor_themes(false),
                    |s| s.editor_theme_light.clone(),
                    |s, v| v.clone_into(&mut s.editor_theme_light),
                ),
            },
            Field {
                label: S::EdDarkTheme.text(locale),
                help: S::EdDarkThemeHelp.text(locale),
                keys: &["editorThemeDark"],
                kind: Kind::Choice(
                    |_| editor_themes(true),
                    |s| s.editor_theme_dark.clone(),
                    |s, v| v.clone_into(&mut s.editor_theme_dark),
                ),
            },
            section(
                S::EdColours.text(locale),
                S::EdColoursHelp.text(locale),
                &["editorColours"],
                Section::EditorColours,
            ),
        ],
        Pane::Engines => vec![
            toggle!(
                S::EnOpenLogs.text(locale),
                "",
                "openLogsOnFail",
                open_logs_on_fail
            ),
            toggle!(
                S::EnUnderlineBoxes.text(locale),
                S::EnUnderlineBoxesHelp.text(locale),
                "underlineBoxWarnings",
                underline_box_warnings
            ),
            Field {
                label: S::EnInterpretErrors.text(locale),
                help: S::EnInterpretErrorsHelp.text(locale),
                keys: &["interpretLogErrors"],
                kind: Kind::Choice(
                    log_error_modes,
                    |s| {
                        if s.interpret_log_errors {
                            "interpreted".to_owned()
                        } else {
                            "original".to_owned()
                        }
                    },
                    |s, v| s.interpret_log_errors = v != "original",
                ),
            },
            heading("LaTeX"),
            choice!(
                S::EnCompiler.text(locale),
                S::EnCompilerHelp.text(locale),
                "compileDefaults",
                COMPILERS,
                compile_defaults.engine
            ),
            Field {
                label: S::EnAutoCompile.text(locale),
                help: S::EnAutoCompileHelp.text(locale),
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
                label: S::EnErrors.text(locale),
                help: "",
                keys: &["compileDefaults"],
                kind: Kind::Choice(
                    |locale| {
                        fixed(
                            locale,
                            &[("false", S::EnErrorsTry), ("true", S::EnErrorsStop)],
                        )
                    },
                    |s| s.compile_defaults.halt_on_error.to_string(),
                    |s, v| s.compile_defaults.halt_on_error = v == "true",
                ),
            },
            choice!(
                S::EnBibTool.text(locale),
                "",
                "compileDefaults",
                &[
                    ("auto", S::Auto),
                    ("bibtex", S::NameBibTeX),
                    ("biber", S::NameBiber)
                ],
                compile_defaults.bib_tool
            ),
            toggle!(
                S::EnDraft.text(locale),
                S::EnDraftHelp.text(locale),
                "compileDefaults",
                compile_defaults.draft
            ),
            toggle!(
                S::EnPrecompile.text(locale),
                S::EnPrecompileHelp.text(locale),
                "compileDefaults",
                compile_defaults.precompile
            ),
            toggle!(
                S::EnSyntaxCheck.text(locale),
                S::EnSyntaxCheckHelp.text(locale),
                "compileDefaults",
                compile_defaults.syntax_check
            ),
            heading(S::EnLiveHeading.text(locale)),
            toggle!(
                S::EnLiveTectonic.text(locale),
                S::EnLiveTectonicHelp.text(locale),
                "liveOutput",
                live_output.tectonic
            ),
            toggle!(
                S::EnLivePdfLaTeX.text(locale),
                "",
                "liveOutput",
                live_output.pdflatex
            ),
            toggle!(
                S::EnLiveXeLaTeX.text(locale),
                "",
                "liveOutput",
                live_output.xelatex
            ),
            toggle!(
                S::EnLiveLuaLaTeX.text(locale),
                "",
                "liveOutput",
                live_output.lualatex
            ),
            toggle!(
                S::EnLiveLatexmk.text(locale),
                "",
                "liveOutput",
                live_output.latexmk
            ),
            toggle!(
                S::EnLiveMarkdown.text(locale),
                "",
                "liveOutput",
                live_output.markdown
            ),
            heading(S::EnTexInstall.text(locale)),
            text!(
                S::EnTexFolder.text(locale),
                S::EnTexFolderHelp.text(locale),
                "texFolder",
                S::None.text(locale),
                tex_folder
            ),
            text!(
                S::EnXjyutping.text(locale),
                S::EnXjyutpingHelp.text(locale),
                "xjyutpingFolder",
                S::BuiltIn.text(locale),
                xjyutping_folder
            ),
            section(
                S::EnBiber.text(locale),
                S::EnBiberHelp.text(locale),
                &[],
                Section::Biber,
            ),
            heading("Typst"),
            section(
                S::EnTypstVersion.text(locale),
                S::EnTypstVersionHelp.text(locale),
                &["compileDefaults"],
                Section::Typst,
            ),
            heading("Markdown"),
            choice!(
                S::EnMdEngine.text(locale),
                S::EnMdEngineHelp.text(locale),
                "compileDefaults",
                &[("latex", S::EnThroughLaTeX), ("typst", S::EnThroughTypst)],
                compile_defaults.markdown_engine
            ),
            section("Pandoc", S::EnPandocHelp.text(locale), &[], Section::Pandoc),
        ],
        Pane::Language => vec![
            toggle!(
                S::LaSpellCheck.text(locale),
                S::LaSpellCheckHelp.text(locale),
                "spellCheck",
                spell_check
            ),
            section(
                S::LaLanguages.text(locale),
                S::LaLanguagesHelp.text(locale),
                &["languages"],
                Section::Languages,
            ),
            heading(S::LaGrammar.text(locale)),
            choice!(
                S::LaEnglishGrammar.text(locale),
                S::LaEnglishGrammarHelp.text(locale),
                "englishGrammar",
                &[
                    ("harper", S::LaHarper),
                    ("languagetool", S::NameLanguageTool)
                ],
                english_grammar
            ),
            toggle!(
                S::LaStyle.text(locale),
                S::LaStyleHelp.text(locale),
                "grammarStyle",
                grammar_style
            ),
            choice!(
                S::LaOxford.text(locale),
                "",
                "oxfordComma",
                &[
                    ("avoid", S::LaOxfordFlag),
                    ("require", S::LaOxfordRequire),
                    ("off", S::LaOxfordLeave)
                ],
                oxford_comma
            ),
            section(
                "LanguageTool",
                S::LaLanguageToolHelp.text(locale),
                &[],
                Section::LanguageTool,
            ),
            section(
                S::LaDictionary.text(locale),
                S::LaDictionaryHelp.text(locale),
                &[],
                Section::Dictionary,
            ),
        ],
        Pane::Snippets => vec![section(
            S::PaneSnippets.text(locale),
            S::SnSnippetsHelp.text(locale),
            &["snippets"],
            Section::Snippets,
        )],
        Pane::Composer => {
            let mut rows = vec![
                heading(S::CoCanvas.text(locale)),
                choice!(
                    S::CoBackground.text(locale),
                    S::CoBackgroundHelp.text(locale),
                    "composerGrid",
                    &[
                        ("dots", S::CoDots),
                        ("major-dots", S::CoMajorDots),
                        ("major-lines", S::CoDotsLines),
                        ("lines", S::CoLines)
                    ],
                    composer_grid
                ),
                Field {
                    label: S::CoGridEvery.text(locale),
                    help: S::CoGridEveryHelp.text(locale),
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
                    S::CoDark.text(locale),
                    S::CoDarkHelp.text(locale),
                    "composerDark",
                    composer_dark
                ),
                toggle!(
                    S::CoMinimap.text(locale),
                    S::CoMinimapHelp.text(locale),
                    "composerMinimap",
                    composer_minimap
                ),
                section(
                    S::CoToolKeys.text(locale),
                    S::CoToolKeysHelp.text(locale),
                    &[],
                    Section::ToolKeys,
                ),
                heading(S::CoNewDrawings.text(locale)),
                toggle!(
                    S::CoMixSets.text(locale),
                    S::CoMixSetsHelp.text(locale),
                    "composerMixSets",
                    composer_mix_sets
                ),
                choice!(
                    S::CoMoments.text(locale),
                    "",
                    "composerMoments",
                    &[("tension", S::CoTensionSide), ("positive", S::CoPositiveUp)],
                    composer_moments
                ),
                choice!(
                    S::CoMohr.text(locale),
                    "",
                    "composerMohrShear",
                    &[
                        ("down", S::CoTauDown),
                        ("clockwise-above", S::CoClockwiseAbove),
                        ("up", S::CoTauUp)
                    ],
                    composer_mohr_shear
                ),
                choice!(
                    S::CoVectorNames.text(locale),
                    S::CoVectorNamesHelp.text(locale),
                    "composerVectorNotation",
                    &[
                        ("bold", S::CoVecBold),
                        ("vec", S::CoVecArrow),
                        ("arrow", S::CoVecLongArrow),
                        ("vv", S::CoVecEsvect)
                    ],
                    composer_vector_notation
                ),
                toggle!(
                    S::CoSiUnits.text(locale),
                    S::CoSiUnitsHelp.text(locale),
                    "composerSiUnits",
                    composer_si_units
                ),
                heading(S::CoStructures.text(locale)),
            ];
            rows.extend(diagram_look!(
                locale,
                CoAxial,
                CoAxialFill,
                CoAxialOpacity,
                "axial"
            ));
            rows.extend(diagram_look!(
                locale,
                CoShear,
                CoShearFill,
                CoShearOpacity,
                "shear"
            ));
            rows.extend(diagram_look!(
                locale,
                CoMoment,
                CoMomentFill,
                CoMomentOpacity,
                "moment"
            ));
            rows.push(heading(S::CoUniStyles.text(locale)));
            rows.push(Field {
                label: "MU Style",
                help: S::CoMuStyleHelp.text(locale),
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
                S::PrOpenOn.text(locale),
                "",
                "openOn",
                &[("home", S::Home), ("all", S::PrAllProjects)],
                open_on
            ),
            choice!(
                S::PrSwitcherAt.text(locale),
                "",
                "switcherOpensAt",
                &[("home", S::Home), ("folder", S::PrProjectFolder)],
                switcher_opens_at
            ),
            section(
                S::PrDefaultFolder.text(locale),
                S::PrDefaultFolderHelp.text(locale),
                &["projectsDir"],
                Section::ProjectsFolder,
            ),
            toggle!(
                S::PrTidy.text(locale),
                S::PrTidyHelp.text(locale),
                "autoTidyAuxFiles",
                auto_tidy_aux_files
            ),
            section(
                S::PrOpeningFiles.text(locale),
                S::PrOpeningFilesHelp.text(locale),
                &[],
                Section::OpeningFiles,
            ),
            heading(S::PrOtherComputers.text(locale)),
            toggle!(
                S::PrSyncSettings.text(locale),
                S::PrSyncSettingsHelp.text(locale),
                "syncSettings",
                sync_settings
            ),
            section(
                S::PrComputerName.text(locale),
                S::PrComputerNameHelp.text(locale),
                &[],
                Section::ComputerName,
            ),
        ],
        Pane::Checkpoints => vec![
            toggle!(
                S::CpOnCompile.text(locale),
                "",
                "checkpointOnCompile",
                checkpoint_on_compile
            ),
            toggle!(
                S::CpNotice.text(locale),
                "",
                "checkpointNotice",
                checkpoint_notice
            ),
            toggle!(
                S::CpEveryApply.text(locale),
                S::CpEveryApplyHelp.text(locale),
                "checkpointEveryApply",
                checkpoint_every_apply
            ),
            section(
                S::CpClearing.text(locale),
                S::CpClearingHelp.text(locale),
                &[],
                Section::ClearCheckpoints,
            ),
        ],
        Pane::GitHub => vec![section(
            S::GhAccount.text(locale),
            S::GhAccountHelp.text(locale),
            &[],
            Section::GitHub,
        )],
        Pane::Providers => vec![section(
            S::PaneProviders.text(locale),
            S::PvSectionHelp.text(locale),
            &["llmProvider", "providerSaved", "llmEndpoint", "llmApiKey"],
            Section::Providers,
        )],
        Pane::Models => vec![
            section(
                S::MoDefaults.text(locale),
                S::MoDefaultsHelp.text(locale),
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
                S::MoAutoPrices.text(locale),
                S::MoAutoPricesHelp.text(locale),
                "autoPrices",
                auto_prices
            ),
            section(
                S::MoPrices.text(locale),
                S::MoPricesHelp.text(locale),
                &["modelPrices"],
                Section::Prices,
            ),
        ],
        Pane::Agents => vec![
            section(
                S::AgLocal.text(locale),
                S::AgLocalHelp.text(locale),
                &[],
                Section::LocalAgents,
            ),
            heading(S::AgAutomations.text(locale)),
            toggle!(
                S::AgCompileAfter.text(locale),
                S::AgCompileAfterHelp.text(locale),
                "compileAfterApply",
                compile_after_apply
            ),
            toggle!(
                S::AgOfferFix.text(locale),
                "",
                "offerFixAfterApply",
                offer_fix_after_apply
            ),
            section(
                S::AgMcp.text(locale),
                S::AgMcpHelp.text(locale),
                &[],
                Section::Mcp,
            ),
        ],
        Pane::Personas => vec![
            Field {
                label: S::PeDefaultInstructions.text(locale),
                help: S::PeDefaultInstructionsHelp.text(locale),
                keys: &["defaultInstructions"],
                kind: Kind::LongText {
                    get: |s| s.default_instructions.clone(),
                    set: |s, v| s.default_instructions = v,
                    placeholder: S::None.text(locale),
                },
            },
            section(
                S::PanePersonas.text(locale),
                S::PePickedPerChat.text(locale),
                &["personas"],
                Section::Personas,
            ),
        ],
        Pane::Skills => vec![section(
            S::PaneSkills.text(locale),
            S::SkSectionHelp.text(locale),
            &[],
            Section::Skills,
        )],
        Pane::Search => vec![
            choice!(
                S::SeDefault.text(locale),
                S::SeDefaultHelp.text(locale),
                "searchProvider",
                SEARCHES,
                search_provider
            ),
            heading(S::SeConnections.text(locale)),
            search_switch!(
                S::SeModelSearch.text(locale),
                S::SeModelSearchHelp.text(locale),
                "llm"
            ),
            search_switch!("OpenAlex", S::SeOpenAlexHelp.text(locale), "openalex"),
            search_switch!(
                "Semantic Scholar",
                S::SeS2Help.text(locale),
                "semanticscholar"
            ),
            search_switch!("SerpApi", S::SeSerpHelp.text(locale), "serpapi"),
            search_switch!("Exa", S::SeExaHelp.text(locale), "exa"),
            search_switch!("Tavily", S::SeTavilyHelp.text(locale), "tavily"),
            search_switch!("Brave Search", S::SeBraveHelp.text(locale), "brave"),
            search_switch!("DDGS", S::SeDdgsHelp.text(locale), "ddgs"),
            search_key_row!(
                S::SeOpenAlexKey.text(locale),
                S::SeOpenAlexKeyHelp.text(locale),
                "openalex"
            ),
            search_key_row!(
                S::SeS2Key.text(locale),
                S::SeS2KeyHelp.text(locale),
                "semanticscholar"
            ),
            search_key_row!(
                S::SeSerpKey.text(locale),
                S::SeSerpKeyHelp.text(locale),
                "serpapi"
            ),
            search_key_row!(
                S::SeExaKey.text(locale),
                S::SeExaKeyHelp.text(locale),
                "exa"
            ),
            search_key_row!(
                S::SeTavilyKey.text(locale),
                S::SeTavilyKeyHelp.text(locale),
                "tavily"
            ),
            search_key_row!(
                S::SeBraveKey.text(locale),
                S::SeBraveKeyHelp.text(locale),
                "brave"
            ),
            choice!(
                S::SeSerpEngine.text(locale),
                "",
                "serpEngine",
                &[
                    ("google_scholar", S::NameGoogleScholar),
                    ("google", S::NameGoogle),
                    ("baidu", S::NameBaidu)
                ],
                serp_engine
            ),
            heading(S::SeResearchSources.text(locale)),
            section(
                S::SePinned.text(locale),
                S::SePinnedHelp.text(locale),
                &[],
                Section::PinnedSources,
            ),
            text!(
                S::SeOpenAlexEmail.text(locale),
                S::SeOpenAlexEmailHelp.text(locale),
                "openalexEmail",
                "you@example.org",
                openalex_email
            ),
            secret!(
                S::SeNcbiKey.text(locale),
                S::SeNcbiKeyHelp.text(locale),
                "ncbiKey",
                ncbi_key
            ),
            text!(
                S::SeUnpaywallEmail.text(locale),
                S::SeUnpaywallEmailHelp.text(locale),
                "unpaywallEmail",
                "you@example.org",
                unpaywall_email
            ),
            heading(S::SeSearchModel.text(locale)),
            text!(
                S::SeSearchModel.text(locale),
                S::SeSearchModelHelp.text(locale),
                "searchModel",
                S::SeMainModel.text(locale),
                search_model
            ),
            Field {
                label: S::SeEndpoint.text(locale),
                help: "",
                keys: &["searchEndpoint"],
                kind: Kind::Text {
                    get: |s| s.search_endpoint.clone(),
                    set: |s, v| super::providers::set_search_endpoint(s, &v),
                    placeholder: S::SeMainModels.text(locale),
                },
            },
            secret!(S::SeKey.text(locale), "", "searchApiKey", search_api_key),
        ],
        Pane::Zotero => vec![
            section(
                S::ZoOnComputer.text(locale),
                S::ZoOnComputerHelp.text(locale),
                &[],
                Section::Zotero,
            ),
            toggle!(
                S::ZoCompletion.text(locale),
                S::ZoCompletionHelp.text(locale),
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

/// The labels a section shows, for the search, in `locale`'s words; names that are the same in
/// every language (and a few en-AU words the search has always found) besides.
#[allow(clippy::too_many_lines)] // one list a section
pub fn section_labels(section: Section, locale: Locale) -> Vec<String> {
    let words = |keys: &[S], names: &[&str]| {
        keys.iter()
            .map(|k| k.text(locale).to_owned())
            .chain(names.iter().map(|n| (*n).to_owned()))
            .collect::<Vec<_>>()
    };
    match section {
        Section::Shortcuts | Section::ToolKeys => {
            use super::shortcuts::{FIXED_WORDS, group_words, shortcut_label};
            let mut labels = words(&[S::RestoreAll, S::Fixed], &[]);
            let diagram = section == Section::ToolKeys;
            for s in spectrum_editor::keymap::SHORTCUTS {
                if (s.group == spectrum_editor::keymap::ShortcutGroup::Diagram) == diagram {
                    labels.push(shortcut_label(s, locale).to_owned());
                    labels.push(group_words(s.group).text(locale).to_owned());
                }
            }
            if !diagram {
                labels.extend(FIXED_WORDS.iter().map(|k| k.text(locale).to_owned()));
            }
            labels
        }
        Section::Proxy => words(&[S::Proxy, S::ProxyNone], &[]),
        Section::Tools => words(&[S::CheckAgain], &["TeX", "Biber", "Python"]),
        Section::Folders => words(&[S::AppData, S::ProjectsFolder, S::Logs], &[]),
        Section::ProjectsFolder => words(&[S::ChooseMore], &[]),
        Section::About => words(
            &[
                S::Licences,
                S::CopyDiagnostics,
                S::CheckUpdates,
                S::SetupAgain,
            ],
            &["Version"],
        ),
        Section::OpeningFiles => super::opening::KIND_WORDS
            .iter()
            .map(|(switch, _, _)| switch.text(locale).to_owned())
            .chain(["Default app".to_owned()])
            .collect(),
        Section::EditorColours => super::lists::ROLE_WORDS
            .iter()
            .chain([&S::ResetColours])
            .map(|k| k.text(locale).to_owned())
            .collect(),
        Section::Typst => words(
            &[S::Download, S::Remove, S::BuiltIn],
            &["Typst", "Tinymist"],
        ),
        Section::Pandoc => words(&[S::Download], &["Pandoc"]),
        Section::Biber => words(
            &[S::Download, S::Remove],
            &["Biber", "Tectonic", "biblatex"],
        ),
        Section::Languages => words(
            &[
                S::AddLanguage,
                S::PaneLanguage,
                S::Download,
                S::GiveOwnList,
                S::UseMyList,
                S::RemoveUnused,
            ],
            &["Spelling", "Remove unused dictionaries"],
        ),
        Section::LanguageTool => words(&[S::Off, S::OnThisComputer, S::Download, S::Remove], &[]),
        Section::Dictionary => words(&[S::AddWord, S::Remove], &[]),
        Section::Snippets => words(
            &[S::CreateSnippet, S::WorksIn, S::ResetToDefaults],
            &["Trigger"],
        ),
        Section::ClearCheckpoints => words(&[S::CpClearMenu], &[]),
        Section::GitHub => words(
            &[
                S::SignInGitHub,
                S::Token,
                S::SignOut,
                S::KeepSettingsRepo,
                S::SyncSettingsNow,
            ],
            &["Your settings on GitHub"],
        ),
        Section::Providers => {
            let mut labels = words(
                &[
                    S::Connected,
                    S::Available,
                    S::ApiKey,
                    S::Endpoint,
                    S::Region,
                    S::TestConnection,
                    S::Connect,
                    S::Disconnect,
                    S::CustomEndpoint,
                    S::OpenAiCompatible,
                ],
                &["Keychain"],
            );
            labels.extend(spectrum_ai::presets().iter().map(|p| p.name.to_owned()));
            labels
        }
        Section::Models => words(
            &[
                S::MainModel,
                S::QuickModel,
                S::VisionModel,
                S::ReasoningEffort,
                S::ModelsInMenus,
            ],
            &["Context"],
        ),
        Section::Prices => words(&[S::UpdateNow], &["Your price for"]),
        Section::LocalAgents => words(
            &[S::Sandbox, S::NetworkAccess],
            &["Claude Code", "Codex", "OpenCode"],
        ),
        Section::Mcp => words(&[S::AddServer, S::Remove], &["Command"]),
        Section::Personas => words(&[S::CreatePersona, S::ResetToDefaults], &[]),
        Section::Skills => words(
            &[
                S::SkCreate,
                S::SkAddFolder,
                S::SkShare,
                S::ThisProject,
                S::PrAllProjects,
            ],
            &[],
        ),
        Section::PinnedSources => spectrum_references::research::sources::all_sources()
            .iter()
            .map(|s| s.name().to_owned())
            .collect(),
        Section::Zotero => words(
            &[S::AllowZotero],
            &["Better BibTeX", "Project collections", "Citing"],
        ),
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
                out.extend(section_labels(section, locale).into_iter().map(|l| (ix, l)));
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
