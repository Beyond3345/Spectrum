//! What Research and the Reference Helper need for a lookup, read fresh for each one (settings and the
//! keystore, off the UI thread): the resolver, the search connections, the sources' keys and the quick
//! `references` model.

use std::sync::Arc;

use spectrum_ai::{LlmClient, ModelRole};
use spectrum_core::keystore::{KeyStore, SystemSecretStore};
use spectrum_core::{AppPaths, AppSettings};
use spectrum_references::research::ResearchKeys;
use spectrum_references::{Http, Model, Resolver, SearchConfig, Zotero};

pub(crate) struct Loaded {
    pub settings: AppSettings,
    pub resolver: Resolver,
    pub search: Option<SearchConfig>,
    pub keys: ResearchKeys,
    pub model: Option<Model>,
    /// What sorts Research's results and suggests papers, as in 2.8: the search model, which is the main one
    /// until it is set.
    pub search_model: Option<Model>,
}

/// Blocking: the settings file and the keychain. Without paths (a test), the defaults and no keys.
pub(crate) fn load(paths: Option<&AppPaths>) -> Loaded {
    let Some(paths) = paths else {
        return Loaded {
            settings: AppSettings::default(),
            resolver: Resolver::new(Http::default()),
            search: None,
            keys: ResearchKeys::default(),
            model: None,
            search_model: None,
        };
    };
    let settings =
        spectrum_core::settings::load_app_settings(&paths.settings_file()).unwrap_or_default();
    let keys = KeyStore::new(SystemSecretStore::new(paths));
    let search = SearchConfig::from_settings(&settings, &keys)
        .inspect_err(|err| tracing::warn!(%err, "can't read the search connections' keys"))
        .ok()
        .filter(|c| !c.connections.is_empty());
    let of = |role| {
        spectrum_ai::role_config(&settings, role, &keys)
            .ok()
            .map(|config| Model {
                client: LlmClient::new(),
                config,
            })
            .filter(Model::configured)
    };
    let model = of(ModelRole::References);
    let search_model = of(ModelRole::Search);
    Loaded {
        resolver: Resolver {
            http: Http::default(),
            search: search.clone(),
        },
        keys: ResearchKeys::from_settings(&settings, &keys),
        search,
        model,
        search_model,
        settings,
    }
}

/// The Zotero client, its key in the keystore (decision 122).
pub(crate) fn zotero(paths: Option<&AppPaths>) -> Zotero {
    match paths {
        Some(p) => Zotero::new(Http::default(), &p.data_dir)
            .with_keys(Arc::new(KeyStore::new(SystemSecretStore::new(p)))),
        None => Zotero::new(
            Http::default(),
            &std::env::temp_dir().join("spectrum-no-data"),
        ),
    }
}
