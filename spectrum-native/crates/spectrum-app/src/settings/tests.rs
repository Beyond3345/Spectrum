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

/// Settings open over a project in a temporary folder. Never the GitHub, Agents, Zotero or a key field here:
/// those read the real keychain.
fn settings_view(
    pane: Pane,
    t: &mut crate::workspace::tests::Loop<'_>,
) -> gpui_kit::Entity<super::SettingsView> {
    let shell = t.shell.clone();
    t.cx.update(|window, cx| shell.update(cx, |s, cx| s.show_settings(Some(pane), window, cx)));
    t.cx.run_until_parked();
    t.cx.read(|cx| shell.read(cx).settings()).unwrap()
}

/// settings-08
#[gpui_kit::test]
fn a_pane_found_by_search_loads(cx: &mut gpui_kit::TestAppContext) {
    use spectrum_compile::{EngineManifest, Engines, Toolchain};
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let data = t.root.with_file_name("data");
    let paths = spectrum_core::AppPaths::new(data.clone(), data.join("logs"), data.join("s"));
    let engines = Engines::new(
        &paths,
        None,
        "/usr/bin".into(),
        &EngineManifest::bundled().unwrap(),
    );
    t.cx.update(|_, cx| crate::workspace::set_toolchain(Toolchain::new(engines, &data), cx));
    let mut loaded = Vec::new();
    for by_search in [false, true] {
        let view = settings_view(Pane::Appearance, &mut t);
        t.cx.update(|window, cx| {
            view.update(cx, |v, cx| {
                v.state.engines = None;
                if by_search {
                    v.search_for("pandoc", window, cx);
                } else {
                    v.show(Pane::Engines, window, cx);
                }
                assert_eq!(v.pane(), Pane::Engines);
            });
        });
        for _ in 0..200 {
            t.cx.run_until_parked();
            if t.cx.read(|cx| view.read(cx).state.engines.is_some()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        loaded.push(t.cx.read(|cx| view.read(cx).state.engines.is_some()));
        // back to the start for the search
        t.cx.update(|window, cx| {
            view.update(cx, |v, cx| v.show(Pane::Appearance, window, cx));
        });
    }
    assert_eq!(loaded, [true, true], "from the rail, from the search");
}

/// settings-11: typed, then `leave`.
fn instructions_kept(
    cx: &mut gpui_kit::TestAppContext,
    leave: impl Fn(&mut gpui_kit::VisualTestContext, &gpui_kit::WeakEntity<super::SettingsView>),
) {
    use gpui_kit::Focusable as _;
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::Personas, &mut t);
    let area =
        t.cx.read(|cx| view.read(cx).areas.values().next().cloned())
            .unwrap();
    t.cx.update(|window, cx| {
        // only the front window's fields hear that they lost the focus
        window.activate_window();
        let focus = area.read(cx).focus_handle(cx);
        focus.focus(window, cx);
    });
    t.cx.run_until_parked();
    t.cx.simulate_input("Write plainly.");
    let typed = t.cx.read(|cx| area.read(cx).value().to_string());
    assert_eq!(typed, "Write plainly.");
    // no handle of the test's keeps the view, which hears the field
    drop(area);
    let view = {
        let weak = view.downgrade();
        drop(view);
        weak
    };
    leave(t.cx, &view);
    t.pause();
    let file = t.root.with_file_name("data").join("settings.json");
    let saved = load_app_settings(&file).unwrap().default_instructions;
    assert_eq!(saved, "Write plainly.", "the typed text is gone");
}

/// The control: leaving the field alone saves it.
#[gpui_kit::test]
fn leaving_the_field_keeps_its_text(cx: &mut gpui_kit::TestAppContext) {
    instructions_kept(cx, |cx, view| {
        cx.update(|window, cx| {
            let focus = view.upgrade().unwrap().read(cx).focus_handle.clone();
            focus.focus(window, cx);
        });
    });
}

#[gpui_kit::test]
fn done_keeps_the_text_still_being_typed(cx: &mut gpui_kit::TestAppContext) {
    instructions_kept(cx, |cx, _| {
        // Done, at the right of the title bar
        let at = gpui_kit::point(
            gpui_kit::px(1280. - 30.),
            gpui_kit::px(spectrum_ui::TITLE_BAR_HEIGHT / 2.),
        );
        cx.simulate_click(at, gpui_kit::Modifiers::default());
    });
}

#[gpui_kit::test]
fn escape_keeps_the_text_still_being_typed(cx: &mut gpui_kit::TestAppContext) {
    instructions_kept(cx, |cx, _| cx.dispatch_action(super::CloseSettings));
}

/// settings-11, quitting: the text is in the file before the quit goes on, with nothing waited for.
#[gpui_kit::test]
fn quitting_keeps_the_text_still_being_typed(cx: &mut gpui_kit::TestAppContext) {
    instructions_kept(cx, |cx, view| {
        let file = cx.read(|cx| view.upgrade().unwrap().read(cx).paths.settings_file());
        let failed = cx.cx.update(crate::quit::flush_all);
        assert_eq!(failed, Vec::new());
        let saved = load_app_settings(&file).unwrap().default_instructions;
        assert_eq!(
            saved, "Write plainly.",
            "not written by the time the app quits"
        );
    });
}

/// A skill of the user's own with a text file and a picture, its files open in Settings.
fn own_skill(
    t: &mut crate::workspace::tests::Loop<'_>,
) -> (gpui_kit::Entity<super::SettingsView>, std::path::PathBuf) {
    let view = settings_view(Pane::Appearance, t);
    let dir = t.root.with_file_name("data").join("skills/own/my-skill");
    std::fs::create_dir_all(&dir).unwrap();
    let skill = "---\nname: my-skill\ndescription: Mine.\n---\nDo it.\n";
    std::fs::write(dir.join("SKILL.md"), skill).unwrap();
    std::fs::write(dir.join("notes.md"), "Notes.\n").unwrap();
    std::fs::write(dir.join("logo.png"), [0x89, b'P', b'N', b'G', 0xff, 0]).unwrap();
    t.cx.update(|window, cx| view.update(cx, |v, cx| v.show(Pane::Skills, window, cx)));
    for _ in 0..200 {
        t.cx.run_until_parked();
        if t.cx.read(|cx| {
            view.read(cx)
                .skills()
                .is_some_and(|l| l.iter().any(|s| s.id == "my-skill"))
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    t.cx.update(|window, cx| view.update(cx, |v, cx| v.open_skill("my-skill", window, cx)));
    t.pause();
    (view, dir)
}

/// settings-12 (a): Back asks about unsaved text; choosing another file should too.
#[gpui_kit::test]
fn another_file_of_a_skill_never_drops_unsaved_text(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let (view, dir) = own_skill(&mut t);
    t.cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            let area = v.areas.get("skill-file").cloned().unwrap();
            area.update(cx, |a, cx| a.set_value("typed", window, cx));
            assert_eq!(v.typed("skill-file", cx), "typed");
            v.open_skill_file("notes.md".into(), window, cx);
        });
    });
    t.pause();
    let still = t.cx.read(|cx| view.read(cx).typed("skill-file", cx));
    let on_disk = std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
    assert!(
        t.cx.has_pending_prompt() || still == "typed" || on_disk == "typed",
        "the edits went without a question; the field holds {still:?}"
    );
}

/// settings-12 (b)
#[gpui_kit::test]
fn save_never_empties_a_file_it_could_not_show(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let (view, dir) = own_skill(&mut t);
    let before = std::fs::read(dir.join("logo.png")).unwrap();
    t.cx.update(|window, cx| {
        view.update(cx, |v, cx| v.open_skill_file("logo.png".into(), window, cx));
    });
    t.pause();
    t.cx.update(|window, cx| view.update(cx, |v, cx| v.save_skill_file(window, cx)));
    t.pause();
    assert_eq!(std::fs::read(dir.join("logo.png")).unwrap(), before);
}

/// settings-12 (a): another pane and back, and another computer's settings arriving.
#[gpui_kit::test]
fn a_forms_text_stays_when_the_other_fields_are_made_afresh(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let (view, _) = own_skill(&mut t);
    t.cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            let area = v.areas.get("skill-file").cloned().unwrap();
            area.update(cx, |a, cx| a.set_value("typed", window, cx));
            v.show(Pane::Appearance, window, cx);
            v.show(Pane::Skills, window, cx);
            let arrived = v.settings().clone();
            v.take_settings(arrived, cx);
        });
    });
    t.pause();
    let still = t.cx.read(|cx| view.read(cx).typed("skill-file", cx));
    assert_eq!(still, "typed");
    let unsaved = t.cx.read(|cx| view.read(cx).unsaved_skill_file(cx));
    assert_eq!(unsaved, Some("my-skill/SKILL.md".into()));
    // quitting stops and names it
    let failed = t.cx.cx.update(crate::quit::flush_all);
    assert_eq!(
        failed,
        [("my-skill/SKILL.md".into(), "Not saved".to_owned())]
    );
}

/// settings-17: a shortcut waiting for its keys stops as soon as something else is used.
#[gpui_kit::test]
fn recording_a_shortcut_ends_when_the_focus_goes_elsewhere(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::Shortcuts, &mut t);
    let id = spectrum_editor::keymap::SHORTCUTS[0].id;
    let record = |t: &mut crate::workspace::tests::Loop<'_>| {
        t.cx.update(|window, cx| {
            view.update(cx, |v, cx| v.start_recording(id, window, cx));
        });
        t.cx.run_until_parked();
        assert_eq!(t.cx.read(|cx| view.read(cx).state.recording), Some(id));
    };
    // the search box, then what is typed there
    record(&mut t);
    t.cx.update(|window, cx| {
        let search = view.read(cx).search.clone();
        search.update(cx, |s, cx| s.focus(window, cx));
    });
    t.cx.simulate_input("pdf");
    let typed =
        t.cx.read(|cx| view.read(cx).search.read(cx).value().to_string());
    assert_eq!(typed, "pdf", "the keys never reached the search box");
    // another pane
    t.cx.update(|window, cx| view.update(cx, |v, cx| v.search_for("", window, cx)));
    record(&mut t);
    t.cx.update(|window, cx| view.update(cx, |v, cx| v.show(Pane::Editor, window, cx)));
    let (recording, shortcuts) = t.cx.read(|cx| {
        let v = view.read(cx);
        (v.state.recording, v.settings.shortcuts.clone())
    });
    assert_eq!((recording, shortcuts), (None, BTreeMap::new()));
}

/// settings-18 and -19: what was started in Settings goes on, and shows, when Settings opens again.
#[gpui_kit::test]
fn settings_that_are_still_working_come_back(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::GitHub, &mut t);
    let code = (
        "ABCD-1234".to_owned(),
        "https://github.com/login/device".into(),
    );
    t.cx.update(|_, cx| {
        view.update(cx, |v, _| {
            v.state.device_cancel = Some(std::sync::Arc::default());
            v.state.device = Some(code.clone());
        });
    });
    t.cx.dispatch_action(super::CloseSettings);
    // changed meanwhile, from elsewhere
    let file = t.cx.read(|cx| view.read(cx).paths.settings_file());
    update_app_settings(&file, |s| s.openalex_email = "me@example.org".into()).unwrap();
    let again = settings_view(Pane::GitHub, &mut t);
    let (device, email) = t.cx.read(|cx| {
        let v = again.read(cx);
        (v.state.device.clone(), v.settings.openalex_email.clone())
    });
    assert_eq!(
        device,
        Some(code),
        "the sign-in was dropped with the old view"
    );
    assert_eq!(email, "me@example.org");
    // nothing under way: made afresh
    t.cx.update(|_, cx| again.update(cx, |v, _| v.state.device_cancel = None));
    t.cx.dispatch_action(super::CloseSettings);
    let fresh = settings_view(Pane::GitHub, &mut t);
    assert_ne!(fresh.entity_id(), again.entity_id());
    t.cx.update(|_, cx| {
        fresh.update(cx, |v, _| {
            v.state.downloading = Some(("Pandoc".into(), 1, Some(2)));
        });
    });
    t.cx.dispatch_action(super::CloseSettings);
    let working = settings_view(Pane::Engines, &mut t);
    assert_eq!(working.entity_id(), fresh.entity_id(), "the download too");
}

/// settings-20
#[gpui_kit::test]
fn prices_just_fetched_are_the_ones_shown(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::Models, &mut t);
    let list = |synced_at| spectrum_ai::PriceList {
        synced_at: Some(synced_at),
        ..spectrum_ai::PriceList::default()
    };
    for at in [1, 2] {
        super::providers_view::use_prices(&list(at));
        let shown =
            t.cx.update(|_, cx| view.update(cx, |_, cx| super::SettingsView::kept_prices(cx)));
        assert_eq!(shown.and_then(|l| l.synced_at), Some(at));
    }
}

/// settings-21: only a folder that is there is kept as the place for new projects, in full.
#[gpui_kit::test]
fn a_default_folder_that_is_not_there_is_refused(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::System, &mut t);
    let there = t.root.with_file_name("papers");
    std::fs::create_dir(&there).unwrap();
    let missing = t.root.with_file_name("gone");
    for typed in [&there, &missing] {
        let typed = typed.to_string_lossy().into_owned();
        t.cx.update(|window, cx| {
            view.update(cx, |v, cx| v.set_projects_dir(&typed, window, cx));
        });
        for _ in 0..40 {
            t.cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let kept = t.cx.read(|cx| view.read(cx).settings.projects_dir.clone());
    assert_eq!(kept, there.to_string_lossy());
}

/// settings-21: a key entered while another agent's change runs waits for it, and is not dropped.
#[gpui_kit::test]
fn an_agents_change_waits_for_the_one_under_way(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::Appearance, &mut t);
    let (tx, rx) = std::sync::mpsc::channel();
    t.cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            for id in ["claude", "codex"] {
                let tx = tx.clone();
                let job: super::agents::Job = Box::new(move |_| {
                    let _ = tx.send(id);
                    Ok(None)
                });
                v.agent_job(id, "Saving", job, window, cx);
            }
            assert_eq!(v.state.agents.waiting.len(), 1);
        });
    });
    for _ in 0..200 {
        t.cx.run_until_parked();
        if t.cx
            .read(|cx| view.read(cx).state.agents.waiting.is_empty())
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    t.cx.run_until_parked();
    let wait = std::time::Duration::from_secs(5);
    assert_eq!(rx.recv_timeout(wait), Ok("claude"));
    assert_eq!(rx.recv_timeout(wait), Ok("codex"));
}

/// settings-21: removing the default Typst goes back to the built-in one; removing another doesn't.
#[gpui_kit::test]
fn removing_the_default_typst_resets_the_default(cx: &mut gpui_kit::TestAppContext) {
    let mut t = crate::workspace::tests::open(&[("one.tex", "one\n")], cx);
    let view = settings_view(Pane::Appearance, &mut t);
    let after = t.cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.change(|s| s.compile_defaults.typst_version = "0.13.1".into(), cx);
            ["0.12.0", "0.13.1"].map(|removed| {
                v.typst_removed(removed, cx);
                v.settings.compile_defaults.typst_version.clone()
            })
        })
    });
    assert_eq!(after, ["0.13.1", ""]);
}

/// settings-21: a colour is taken in any of its usual forms, and anything else refused.
#[test]
fn a_typed_colour_is_read_or_refused() {
    use super::rows::typed_colour;
    for (typed, kept) in [
        ("0A84FF", Some("#0a84ff")),
        (" #0a84ff ", Some("#0a84ff")),
        ("#fff", Some("#ffffff")),
        ("#0a84ff80", Some("#0a84ff80")),
        ("blue", None),
        ("#12345", None),
        ("", None),
    ] {
        assert_eq!(typed_colour(typed).as_deref(), kept, "{typed}");
    }
}

/// visual-12
#[test]
fn a_tool_key_is_named_without_its_kind_of_drawing() {
    use super::shortcuts::without_kind;
    assert_eq!(without_kind("Structures: arrow tool"), "Arrow tool");
    assert_eq!(without_kind("結構式：箭號"), "箭號");
    assert_eq!(without_kind(""), "");
}
