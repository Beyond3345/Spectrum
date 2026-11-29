//! The sources' keys on this computer: 2.8's research keys (OpenAlex, Semantic Scholar, NCBI) and the key
//! sources' (NASA ADS, CORE, IEEE Xplore, Springer Nature, Scopus). Settings hold keystore references; the keys
//! themselves live in the keystore (Keychain / DPAPI) and are never written to a session.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use spectrum_core::AppSettings;
use spectrum_core::keystore::{KeyStore, SecretStore, ref_id};

use crate::error::RefError;

/// Where settings keep the key sources' references: source id → `spectrum-key:…`.
pub const SOURCE_KEYS: &str = "researchSourceKeys";

/// This computer's keys for the sources (never stored in a session). Empty when not set.
#[derive(Debug, Clone, Default)]
pub struct ResearchKeys {
    pub openalex_key: String,
    /// OpenAlex's polite pool.
    pub openalex_email: String,
    pub semantic_scholar_key: String,
    pub ncbi_key: String,
    /// The key sources' keys by source id (`ads`, `core`, `ieee`, `springer`, `scopus`).
    pub source_keys: BTreeMap<String, String>,
}

impl ResearchKeys {
    pub fn source_key(&self, id: &str) -> &str {
        self.source_keys.get(id).map_or("", String::as_str)
    }

    /// From the app's settings, each key read from the keystore (2.8's `researchKeysFor`, and the key sources'
    /// references under [`SOURCE_KEYS`]). A reference whose key is gone counts as no key.
    pub fn from_settings<S: SecretStore>(settings: &AppSettings, keys: &KeyStore<S>) -> Self {
        let key = |value: &str| match keys.with_keys(Value::String(value.to_owned())) {
            Ok(Value::String(k)) => k,
            _ => String::new(),
        };
        let chosen = serde_json::to_value(settings.search_provider)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let provider = |id: &str| {
            let stored = settings
                .search_provider_keys
                .get(id)
                .filter(|k| !k.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    if chosen == id {
                        settings.search_provider_key.clone()
                    } else {
                        String::new()
                    }
                });
            key(&stored)
        };
        let source_keys = settings
            .extra
            .get(SOURCE_KEYS)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(id, v)| Some((id.clone(), key(v.as_str()?))))
            .filter(|(_, k)| !k.is_empty())
            .collect();
        Self {
            openalex_key: provider("openalex"),
            openalex_email: settings.openalex_email.clone(),
            semantic_scholar_key: provider("semanticscholar"),
            ncbi_key: key(&settings.ncbi_key),
            source_keys,
        }
    }

    /// An error as a session's log may keep it: no key in it, 300 characters at most.
    pub(crate) fn redact(&self, message: &str) -> String {
        let out = [
            &self.openalex_key,
            &self.openalex_email,
            &self.semantic_scholar_key,
            &self.ncbi_key,
        ]
        .into_iter()
        .chain(self.source_keys.values())
        .filter(|k| k.len() >= 6)
        .fold(message.to_owned(), |m, k| {
            m.replace(k.as_str(), "[redacted]")
        });
        out.chars().take(300).collect()
    }
}

/// Sets (or, with an empty `key`, forgets) a key source's key: the key into the keystore, its reference into the
/// settings file's [`SOURCE_KEYS`]. Blocking (the keychain and the file).
pub fn set_source_key<S: SecretStore>(
    settings_file: &Path,
    keys: &KeyStore<S>,
    id: &str,
    key: &str,
) -> Result<(), RefError> {
    if super::sources::source(id).is_none_or(|s| !s.needs_key()) {
        return Err(RefError::Invalid(format!("“{id}” doesn’t take a key.")));
    }
    let settings_error = |e: spectrum_core::CoreError| RefError::Invalid(e.to_string());
    let key = key.trim();
    let reference = if key.is_empty() {
        None
    } else {
        let current =
            spectrum_core::settings::load_app_settings(settings_file).map_err(settings_error)?;
        let mut held = Vec::new();
        collect_refs(
            &serde_json::to_value(&current).unwrap_or_default(),
            &mut held,
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        keys.store_keys(&[key.to_owned()], &held, now)
            .map_err(settings_error)?
            .pop()
    };
    spectrum_core::settings::update_app_settings(settings_file, |s| {
        let mut map = s
            .extra
            .get(SOURCE_KEYS)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        match &reference {
            Some(r) => {
                map.insert(id.to_owned(), Value::String(r.clone()));
            }
            None => {
                map.remove(id);
            }
        }
        if map.is_empty() {
            s.extra.remove(SOURCE_KEYS);
        } else {
            s.extra.insert(SOURCE_KEYS.into(), Value::Object(map));
        }
    })
    .map_err(settings_error)?;
    Ok(())
}

/// Every keystore reference in the settings, so storing a new key never drops one still in use.
fn collect_refs(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if ref_id(s).is_some() => out.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|x| collect_refs(x, out)),
        Value::Object(map) => map.values().for_each(|x| collect_refs(x, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Option<String>>);

    impl SecretStore for Fake {
        fn read(&self) -> Result<Option<String>, spectrum_core::CoreError> {
            Ok(self.0.lock().clone())
        }
        fn write(&self, text: &str) -> Result<(), spectrum_core::CoreError> {
            *self.0.lock() = Some(text.to_owned());
            Ok(())
        }
    }

    #[test]
    fn source_keys_live_in_the_keystore_and_settings_hold_references() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let keys = KeyStore::new(Fake::default());
        set_source_key(&file, &keys, "ieee", "  ieee-key-123  ").unwrap();
        set_source_key(&file, &keys, "ads", "ads-key-456").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("ieee-key-123") && text.contains("spectrum-key:"));
        let settings = spectrum_core::settings::load_app_settings(&file).unwrap();
        let read = ResearchKeys::from_settings(&settings, &keys);
        assert_eq!(read.source_key("ieee"), "ieee-key-123");
        assert_eq!(read.source_key("ads"), "ads-key-456");
        assert_eq!(read.source_key("core"), "");
        assert!(read.redact("bad key ieee-key-123").contains("[redacted]"));

        set_source_key(&file, &keys, "ieee", "").unwrap();
        let settings = spectrum_core::settings::load_app_settings(&file).unwrap();
        let read = ResearchKeys::from_settings(&settings, &keys);
        assert_eq!(read.source_key("ieee"), "");
        assert_eq!(read.source_key("ads"), "ads-key-456");
        assert!(set_source_key(&file, &keys, "openalex", "x").is_err());
    }
}
