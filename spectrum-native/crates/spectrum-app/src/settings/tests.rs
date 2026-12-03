use super::catalogue::{self, Kind, NOT_ROWS, Pane, fields, index, search};
use spectrum_core::settings::{load_app_settings, update_app_settings};
use spectrum_i18n::Locale;
use std::collections::{BTreeMap, BTreeSet};

/// The 97 keys of 2.8.1's `AppSettings` type (snapshotted from Spectrum 2.8.1's `settings.ts`
/// before the pre-3.0.0 Tauri/React tree was archived to `Spectrum-v2-archive`).
const KEYS_OF_2_8: &[&str] = &[
    "theme",
    "accent",
    "colourStyle",
    "logos",
    "accentCustom",
    "glass",
    "glassClarity",
    "pdfPageLight",
    "pdfPageDark",
    "editorFont",
    "editorFontCustom",
    "editorThemeLight",
    "editorThemeDark",
    "editorColours",
    "parser",
    "parserSaved",
    "parserProtocol",
    "llmProvider",
    "providerSaved",
    "llmEndpoint",
    "llmApiKey",
    "llmModel",
    "reasoningEffort",
    "modelPrices",
    "autoPrices",
    "hiddenModels",
    "searchEndpoint",
    "searchApiKey",
    "searchModel",
    "visionProvider",
    "visionEndpoint",
    "visionApiKey",
    "visionModel",
    "referencesProvider",
    "referencesEndpoint",
    "referencesApiKey",
    "referencesModel",
    "autoInsertCite",
    "continueLists",
    "todoPlacement",
    "closeMaths",
    "mathPreview",
    "snippets",
    "zoteroCompletion",
    "compileDefaults",
    "texFolder",
    "xjyutpingFolder",
    "openLogsOnFail",
    "underlineBoxWarnings",
    "liveOutput",
    "checkpointOnCompile",
    "checkpointNotice",
    "checkpointEveryApply",
    "compileAfterApply",
    "offerFixAfterApply",
    "pdfFollowsFile",
    "editorFontSize",
    "editorKeymap",
    "updateCheck",
    "projectsDir",
    "searchProvider",
    "searchProviderKey",
    "searchProviderKeys",
    "searchConnections",
    "serpEngine",
    "openalexEmail",
    "ncbiKey",
    "unpaywallEmail",
    "shortcuts",
    "spellCheck",
    "languages",
    "englishGrammar",
    "grammarStyle",
    "oxfordComma",
    "syncDoubleClick",
    "syncHighlightColour",
    "syncHighlightCustom",
    "syncHighlightSeconds",
    "syncSettings",
    "projectFolders",
    "openOn",
    "switcherOpensAt",
    "tagColours",
    "personas",
    "defaultInstructions",
    "composerMixSets",
    "composerStylesOff",
    "composerMoments",
    "composerMohrShear",
    "composerVectorNotation",
    "composerSiUnits",
    "composerGrid",
    "composerGridEvery",
    "composerDark",
    "composerMinimap",
    "composerDiagrams",
    "composerRecent",
];

fn keys_of_2_8() -> Vec<String> {
    KEYS_OF_2_8.iter().map(|k| (*k).to_owned()).collect()
}

#[test]
fn every_2_8_setting_has_a_row() {
    let keys = keys_of_2_8();
    assert!(keys.len() > 90, "read {} keys", keys.len());
    let covered: BTreeSet<&str> = Pane::ALL
        .into_iter()
        .flat_map(|p| fields(p, Locale::EnAu))
        .flat_map(|f| f.keys.iter().copied())
        .chain(NOT_ROWS.iter().copied())
        .collect();
    let missing: Vec<&String> = keys
        .iter()
        .filter(|k| !covered.contains(k.as_str()))
        .collect();
    assert!(missing.is_empty(), "no Settings row for {missing:?}");
    // and no row names a key 2.8 doesn't have, save 3.0's own
    let own = ["autoTidyAuxFiles", "interpretLogErrors", "uiLanguage"];
    let unknown: Vec<&&str> = covered
        .iter()
        .filter(|k| !keys.iter().any(|x| x == *k) && !own.contains(k))
        .collect();
    assert!(unknown.is_empty(), "rows name unknown keys {unknown:?}");
}

#[test]
fn the_search_finds_every_row_by_its_label() {
    for pane in Pane::ALL {
        for locale in Locale::ALL {
            for (ix, field) in fields(pane, locale).iter().enumerate() {
                if matches!(field.kind, Kind::Heading) {
                    continue;
                }
                let found = search(field.label, locale);
                assert!(
                    found
                        .iter()
                        .any(|(p, rows)| *p == pane && (rows.is_empty() || rows.contains(&ix))),
                    "searching {:?} doesn't find {pane:?}",
                    field.label
                );
            }
        }
        assert_ne!(index(pane, Locale::EnAu).len(), 0);
    }
}

#[test]
fn a_zh_tw_search_finds_rows_in_both_languages() {
    let panes = |q| {
        search(q, Locale::ZhTw)
            .into_iter()
            .map(|(p, _)| p)
            .collect::<Vec<_>>()
    };
    assert!(panes("介面語言").contains(&Pane::Appearance));
    assert!(panes("外觀").contains(&Pane::Appearance));
    assert!(panes("language").contains(&Pane::Appearance));
    assert!(panes("繁體中文").contains(&Pane::Appearance));
    assert!(panes("vim").contains(&Pane::Editor));
    // rows, choices and the sections' own labels in zh-TW
    assert!(panes("醒目提示").contains(&Pane::Editor));
    assert!(panes("牛津逗號").contains(&Pane::Language));
    assert!(panes("註解或取消註解").contains(&Pane::Shortcuts));
    assert!(panes("推理強度").contains(&Pane::Models));
    assert!(panes("共用技能").contains(&Pane::Skills));
    assert!(panes("行號").contains(&Pane::Editor));
    assert!(panes("代理伺服器").contains(&Pane::System));
}

#[test]
fn the_search_reads_choices_and_sections() {
    let panes = |q| {
        search(q, Locale::EnAu)
            .into_iter()
            .map(|(p, _)| p)
            .collect::<Vec<_>>()
    };
    assert!(panes("vim").contains(&Pane::Editor));
    assert!(panes("pdflatex").contains(&Pane::Engines));
    assert!(panes("anthropic").contains(&Pane::Providers));
    assert!(panes("uncomment lines").contains(&Pane::Shortcuts));
    assert!(panes("oxford").contains(&Pane::Language));
    assert!(panes("calm slate").contains(&Pane::Appearance));
    assert!(panes("general").starts_with(&[Pane::Appearance, Pane::Shortcuts, Pane::System]));
    assert_eq!(panes("no such setting at all"), []);
    // an empty search finds every pane
    assert_eq!(search("", Locale::EnAu).len(), 18);
}

#[test]
fn eighteen_panes_in_five_bands_in_the_plans_order() {
    let names: Vec<&str> = Pane::ALL.iter().map(|p| p.name(Locale::EnAu)).collect();
    assert_eq!(names.len(), 18);
    assert_eq!(names[0], "Appearance");
    assert_eq!(names[17], "Zotero");
    let bands: Vec<_> = Pane::ALL.iter().map(|p| p.band()).collect();
    assert!(
        bands.windows(2).all(|w| w[0] as u8 <= w[1] as u8),
        "bands stay together"
    );
}

/// Every row's setter writes what its getter reads back, and a saved file keeps a field it doesn't know.
#[test]
fn settings_round_trip_through_the_rows() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    std::fs::write(
        &file,
        r#"{ "futureSetting": { "kept": true }, "theme": "dark" }"#,
    )
    .unwrap();
    for pane in Pane::ALL {
        for field in fields(pane, Locale::EnAu) {
            match field.kind {
                Kind::Toggle(get, set) => {
                    let before = get(&load_app_settings(&file).unwrap());
                    // the default search connection stays on (its own test covers the switches)
                    if before && field.keys == ["searchConnections"] {
                        continue;
                    }
                    let after = update_app_settings(&file, |s| set(s, !before)).unwrap();
                    assert_eq!(get(&after), !before, "{}", field.label);
                    assert_eq!(
                        get(&load_app_settings(&file).unwrap()),
                        !before,
                        "{}",
                        field.label
                    );
                }
                Kind::Choice(options, get, set) => {
                    for (value, _) in options(Locale::EnAu) {
                        let after = update_app_settings(&file, |s| set(s, &value)).unwrap();
                        assert_eq!(get(&after), value, "{}", field.label);
                    }
                }
                Kind::Number {
                    get, set, min, max, ..
                } => {
                    let after = update_app_settings(&file, |s| set(s, max)).unwrap();
                    assert!((get(&after) - max).abs() < 1e-6, "{}", field.label);
                    update_app_settings(&file, |s| set(s, min)).unwrap();
                }
                Kind::Text { get, set, .. } | Kind::LongText { get, set, .. } => {
                    let after = update_app_settings(&file, |s| set(s, "#123456".into())).unwrap();
                    assert_eq!(get(&after), "#123456", "{}", field.label);
                }
                _ => {}
            }
        }
    }
    let back: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(back["futureSetting"]["kept"], true);
}

/// Each search connection's row keeps its own key in `searchProviderKeys`, and the default's is
/// mirrored into the older single `searchProviderKey` as 2.8.1's `providerKeyPatch` did.
#[test]
fn each_search_provider_key_row_keeps_its_own_entry() {
    let rows: Vec<catalogue::Field> = fields(Pane::Search, Locale::EnAu)
        .into_iter()
        .filter(|field| {
            matches!(field.kind, Kind::Secret(..)) && field.keys.contains(&"searchProviderKeys")
        })
        .collect();
    assert_eq!(rows.len(), catalogue::SEARCH_KEY_PROVIDERS.len());
    let mut settings = spectrum_core::AppSettings {
        search_provider: spectrum_core::settings::SearchProvider::Exa,
        ..Default::default()
    };
    let default = catalogue::stored(&settings.search_provider);
    let mut keys = BTreeMap::new();
    let mut mirrored = false;
    for (n, field) in rows.iter().enumerate() {
        let Kind::Secret(get, set) = field.kind else {
            continue;
        };
        assert_eq!(get(&settings), "", "{} starts empty", field.label);
        let value = format!("spectrum-key:{n:032x}");
        let before = settings.search_provider_key.clone();
        set(&mut settings, value.clone());
        assert_eq!(get(&settings), value, "{}", field.label);
        let written: Vec<String> = settings
            .search_provider_keys
            .iter()
            .filter(|(_, key)| **key == value)
            .map(|(provider, _)| provider.clone())
            .collect();
        assert_eq!(
            written.len(),
            1,
            "{} writes one connection's entry",
            field.label
        );
        let provider = written[0].clone();
        assert!(
            catalogue::SEARCH_KEY_PROVIDERS.contains(&provider.as_str()),
            "{} wrote {:?}",
            field.label,
            provider
        );
        assert!(
            settings.search_connections.contains(&provider),
            "{} turns its connection on",
            field.label
        );
        if provider == default {
            assert_eq!(
                settings.search_provider_key, value,
                "{} mirrors the default's key",
                field.label
            );
            mirrored = true;
        } else {
            assert_eq!(
                settings.search_provider_key, before,
                "{} leaves the default's key alone",
                field.label
            );
        }
        keys.insert(provider, value);
    }
    assert!(mirrored, "the default's row was one of them");
    assert_eq!(settings.search_provider_keys, keys);
    let expected: BTreeSet<String> = catalogue::SEARCH_KEY_PROVIDERS
        .iter()
        .map(|provider| (*provider).to_owned())
        .collect();
    assert_eq!(
        keys.keys().cloned().collect::<BTreeSet<_>>(),
        expected,
        "every provider 2.8 keys has exactly one row"
    );
    // the default's older single key still shows in its row until its own entry is set
    let legacy = spectrum_core::AppSettings {
        search_provider: spectrum_core::settings::SearchProvider::Exa,
        search_provider_key: "spectrum-key:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        ..Default::default()
    };
    let exa = rows
        .iter()
        .find(|field| field.label == "Exa API key")
        .expect("Exa's row");
    let Kind::Secret(get, _) = exa.kind else {
        panic!("Exa's row is a key");
    };
    assert_eq!(get(&legacy), legacy.search_provider_key);
}

#[test]
fn shortcuts_record_refuse_and_clash() {
    use super::shortcuts::{clash, record};
    use std::collections::BTreeMap;
    let none = BTreeMap::new();
    // the default again removes the override
    let toggle = spectrum_editor::keymap::SHORTCUTS[0];
    assert_eq!(record(&none, toggle.id, toggle.mac, true), Ok(None));
    // a key kept for Settings is refused with 2.8's message
    assert!(
        record(&none, toggle.id, "Mod-,", true).is_err_and(|e| e.contains("kept for settings"))
    );
    // removed
    assert_eq!(record(&none, toggle.id, "", true), Ok(Some(String::new())));
    // two shortcuts on one key are marked
    let other = spectrum_editor::keymap::SHORTCUTS[1];
    let mut overrides = BTreeMap::new();
    overrides.insert(other.id.to_owned(), toggle.mac.to_owned());
    assert_eq!(
        clash(&overrides, toggle.id, true).map(|s| s.label),
        Some(other.label)
    );
}

#[test]
fn keys_are_found_wherever_the_settings_hold_them() {
    let mut s = spectrum_core::AppSettings {
        llm_api_key: "spectrum-key:0123456789abcdef0123456789abcdef".into(),
        ..Default::default()
    };
    s.search_provider_keys.insert(
        "exa".into(),
        "spectrum-key:fedcba9876543210fedcba9876543210".into(),
    );
    assert_eq!(super::rows::key_refs(&s).len(), 2);
}

#[test]
fn stored_choices_read_back() {
    use spectrum_core::settings::PdfPageDark;
    assert_eq!(catalogue::stored(&PdfPageDark::Dimmed), "dimmed");
    assert_eq!(
        catalogue::parsed::<PdfPageDark>("dimmed"),
        Some(PdfPageDark::Dimmed)
    );
    assert_eq!(catalogue::parsed::<PdfPageDark>("mauve"), None);
}

/// WS2: each connection has its switch; the default stays on, the others go in and out of
/// `searchConnections` in the order they're switched on.
#[test]
fn each_search_connection_switches_on_and_off_but_the_default_stays() {
    let switches: Vec<catalogue::Field> = fields(Pane::Search, Locale::EnAu)
        .into_iter()
        .filter(|f| matches!(f.kind, Kind::Toggle(..)) && f.keys == ["searchConnections"])
        .collect();
    assert_eq!(switches.len(), 8);
    let switch = |label: &str| match switches.iter().find(|f| f.label == label).map(|f| f.kind) {
        Some(Kind::Toggle(get, set)) => (get, set),
        _ => panic!("{label}"),
    };
    let mut settings = spectrum_core::AppSettings {
        search_provider: spectrum_core::settings::SearchProvider::Exa,
        search_connections: Vec::new(),
        ..Default::default()
    };
    let (exa_on, exa_set) = switch("Exa");
    assert!(exa_on(&settings), "the default is on");
    exa_set(&mut settings, false);
    assert!(exa_on(&settings), "and stays on");
    let (ddgs_on, ddgs_set) = switch("DDGS");
    let (brave_on, brave_set) = switch("Brave Search");
    assert!(!ddgs_on(&settings));
    ddgs_set(&mut settings, true);
    brave_set(&mut settings, true);
    assert!(ddgs_on(&settings) && brave_on(&settings));
    assert_eq!(settings.search_connections, ["ddgs", "brave"]);
    ddgs_set(&mut settings, false);
    assert_eq!(settings.search_connections, ["brave"]);
}

/// Settings' words for the editor's shortcuts and the opening kinds are the libraries' own in en-AU,
/// so a label changed there is noticed here.
#[test]
fn shortcut_and_kind_words_match_their_labels() {
    use spectrum_i18n::Message as _;
    for s in spectrum_editor::keymap::SHORTCUTS {
        let words = super::shortcuts::shortcut_words(s.id).expect(s.id);
        assert_eq!(words.text(Locale::EnAu), s.label);
    }
    for ((label, _), words) in spectrum_editor::keymap::fixed_shortcuts(true)
        .into_iter()
        .zip(super::shortcuts::FIXED_WORDS)
    {
        assert_eq!(words.text(Locale::EnAu), label);
    }
    for ((_, label), words) in spectrum_theme::EditorTheme::ROLES
        .iter()
        .zip(super::lists::ROLE_WORDS)
    {
        assert_eq!(words.text(Locale::EnAu), *label);
    }
    assert_eq!(
        spectrum_theme::EditorTheme::ROLES.len(),
        super::lists::ROLE_WORDS.len()
    );
    for (kind, (switch, _, _)) in crate::default_apps::KINDS
        .iter()
        .zip(super::opening::KIND_WORDS)
    {
        assert_eq!(
            switch.text(Locale::EnAu),
            format!("Open {} with Spectrum", kind.name)
        );
    }
    let dotted = super::opening::dotted;
    assert_eq!(dotted(&["bib"], Locale::EnAu), ".bib");
    assert_eq!(dotted(&["tex", "ltx"], Locale::EnAu), ".tex and .ltx");
    assert_eq!(
        dotted(&["sty", "cls", "clo"], Locale::EnAu),
        ".sty, .cls and .clo"
    );
    assert_eq!(
        dotted(&["sty", "cls", "clo"], Locale::ZhTw),
        ".sty、.cls 與 .clo"
    );
}
