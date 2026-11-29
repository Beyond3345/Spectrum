use super::catalogue::{self, Kind, NOT_ROWS, Pane, fields, index, search};
use spectrum_core::settings::{load_app_settings, update_app_settings};
use std::collections::BTreeSet;

/// The keys of 2.8.1's `AppSettings` type in `apps/frontend/src/app/settings.ts`.
fn keys_of_2_8() -> Vec<String> {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../apps/frontend/src/app/settings.ts"
    );
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let start = text
        .find("export type AppSettings = {")
        .expect("2.8's settings.ts");
    let body = &text[start..];
    let end = body.find("\n};").expect("the type's end");
    body[..end]
        .lines()
        .skip(1)
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with("/*") || line.starts_with('*') || line.starts_with("//") {
                return None;
            }
            let (key, _) = line.split_once(':')?;
            key.chars()
                .all(|c| c.is_ascii_alphanumeric())
                .then(|| key.to_owned())
        })
        .collect()
}

#[test]
fn every_2_8_setting_has_a_row() {
    let keys = keys_of_2_8();
    assert!(keys.len() > 90, "read {} keys", keys.len());
    let covered: BTreeSet<&str> = Pane::ALL
        .into_iter()
        .flat_map(fields)
        .flat_map(|f| f.keys.iter().copied())
        .chain(NOT_ROWS.iter().copied())
        .collect();
    let missing: Vec<&String> = keys
        .iter()
        .filter(|k| !covered.contains(k.as_str()))
        .collect();
    assert!(missing.is_empty(), "no Settings row for {missing:?}");
    // and no row names a key 2.8 doesn't have, save 3.0's own
    let own = ["autoTidyAuxFiles"];
    let unknown: Vec<&&str> = covered
        .iter()
        .filter(|k| !keys.iter().any(|x| x == *k) && !own.contains(k))
        .collect();
    assert!(unknown.is_empty(), "rows name unknown keys {unknown:?}");
}

#[test]
fn the_search_finds_every_row_by_its_label() {
    for pane in Pane::ALL {
        for (ix, field) in fields(pane).iter().enumerate() {
            if matches!(field.kind, Kind::Heading) {
                continue;
            }
            let found = search(field.label);
            assert!(
                found
                    .iter()
                    .any(|(p, rows)| *p == pane && (rows.is_empty() || rows.contains(&ix))),
                "searching {:?} doesn't find {pane:?}",
                field.label
            );
        }
        assert_ne!(index(pane).len(), 0);
    }
}

#[test]
fn the_search_reads_choices_and_sections() {
    let panes = |q| search(q).into_iter().map(|(p, _)| p).collect::<Vec<_>>();
    assert!(panes("vim").contains(&Pane::Editor));
    assert!(panes("pdflatex").contains(&Pane::Engines));
    assert!(panes("anthropic").contains(&Pane::Providers));
    assert!(panes("uncomment lines").contains(&Pane::Shortcuts));
    assert!(panes("oxford").contains(&Pane::Language));
    assert!(panes("calm slate").contains(&Pane::Appearance));
    assert!(panes("general").starts_with(&[Pane::Appearance, Pane::Shortcuts, Pane::System]));
    assert_eq!(panes("no such setting at all"), []);
    // an empty search finds every pane
    assert_eq!(search("").len(), 18);
}

#[test]
fn eighteen_panes_in_five_bands_in_the_plans_order() {
    let names: Vec<&str> = Pane::ALL.iter().map(|p| p.name()).collect();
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
        for field in fields(pane) {
            match field.kind {
                Kind::Toggle(get, set) => {
                    let before = get(&load_app_settings(&file).unwrap());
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
                    for (value, _) in options() {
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
    assert_eq!(clash(&overrides, toggle.id, true), Some(other.label));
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
