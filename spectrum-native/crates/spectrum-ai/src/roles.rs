//! The four model roles, resolved from settings as 2.8's `llmConfigFor` does. Fast (autocomplete) and References
//! (splitting pasted references) share 2.8's one quick model, kept in the `references*` settings.

use serde_json::Value;
use spectrum_core::keystore::{KeyStore, SecretStore};
use spectrum_core::{AppSettings, CoreError};

use crate::LlmConfig;
use crate::endpoint::host_of;
use crate::presets::Effort;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelRole {
    Main,
    Fast,
    Vision,
    References,
    /// The model's own web search, and what Research asks a model (2.8's search model).
    Search,
}

impl ModelRole {
    /// The effort a role asks for: the main model at the user's setting, quick jobs as little thinking as the
    /// model allows, vision at the model's recommended level.
    pub fn effort(self, settings: &AppSettings) -> Effort {
        match self {
            Self::Main | Self::Search => settings.reasoning_effort.into(),
            Self::Fast | Self::References => Effort::Fast,
            Self::Vision => Effort::Default,
        }
    }
}

/// A preset id from a provider setting: '' and 'custom' leave it to the endpoint's host.
fn preset_id(provider: &str) -> Option<String> {
    (!provider.is_empty() && provider != "custom").then(|| provider.to_owned())
}

/// The models the main provider offers, as `(id, label)`, the chosen one first when its preset doesn't list it
/// (2.8's `turnChoice`): the agent's and the Assistant's model menu.
pub fn model_choices(settings: &AppSettings) -> Vec<(String, String)> {
    let preset = preset_id(&settings.llm_provider)
        .and_then(|id| crate::presets::preset(&id))
        .or_else(|| crate::presets::preset_for_endpoint(&settings.llm_endpoint));
    let mut models: Vec<(String, String)> = preset
        .map(|p| {
            p.models
                .iter()
                .map(|m| (m.id.clone(), m.label.clone()))
                .collect()
        })
        .unwrap_or_default();
    let chosen = settings.llm_model.trim();
    if !chosen.is_empty() && !models.iter().any(|(id, _)| id == chosen) {
        models.insert(0, (chosen.to_owned(), chosen.to_owned()));
    }
    models
}

/// `SPECTRUM_LLM_ENDPOINT`, `_API_KEY` and `_MODEL` from the environment, else from `.env` in the data folder
/// (2.8's `.env`): read once.
fn env_value(name: &str) -> Option<String> {
    static DOT_ENV: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    let file = DOT_ENV.get_or_init(|| {
        spectrum_core::paths::AppPaths::system()
            .ok()
            .and_then(|p| std::fs::read_to_string(p.data_dir.join(".env")).ok())
            .map(|text| parse_dot_env(&text))
            .unwrap_or_default()
    });
    std::env::var(name)
        .ok()
        .or_else(|| file.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()))
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// `KEY=value` lines (`export`, quotes and `#` comments allowed), as Node's `loadEnvFile` reads them.
fn parse_dot_env(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            if line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            let value = match value.chars().next() {
                Some(q @ ('"' | '\'')) => value[1..].split(q).next().unwrap_or_default(),
                _ => value.split(" #").next().unwrap_or_default().trim(),
            };
            Some((key.trim().to_owned(), value.to_owned()))
        })
        .collect()
}

/// The main model from settings, its empty parts filled from the `.env` model (S0d): settings always win, and the
/// `.env` key and model only go to the `.env` endpoint's host.
fn with_env(mut main: LlmConfig, env: impl Fn(&str) -> Option<String>) -> LlmConfig {
    let Some(env_endpoint) = env("SPECTRUM_LLM_ENDPOINT") else {
        return main;
    };
    if main.endpoint.trim().is_empty() {
        main.endpoint.clone_from(&env_endpoint);
    }
    if host_of(&main.endpoint) == host_of(&env_endpoint) {
        if main.api_key.trim().is_empty() {
            main.api_key = env("SPECTRUM_LLM_API_KEY").unwrap_or_default();
        }
        if main.model.trim().is_empty() {
            main.model = env("SPECTRUM_LLM_MODEL").unwrap_or_default();
        }
    }
    main
}

/// The endpoint, key reference, model and preset for a role, before the key is looked up.
pub fn role_config_refs(settings: &AppSettings, role: ModelRole) -> LlmConfig {
    let s = settings;
    let main = with_env(
        LlmConfig {
            endpoint: s.llm_endpoint.clone(),
            api_key: s.llm_api_key.clone(),
            model: s.llm_model.clone(),
            provider: preset_id(&s.llm_provider),
        },
        env_value,
    );
    let (provider, endpoint, key, model) = match role {
        ModelRole::Main => return main,
        ModelRole::Vision => (
            &s.vision_provider,
            &s.vision_endpoint,
            &s.vision_api_key,
            &s.vision_model,
        ),
        ModelRole::Fast | ModelRole::References => (
            &s.references_provider,
            &s.references_endpoint,
            &s.references_api_key,
            &s.references_model,
        ),
        // it has no provider setting: its address says which it is
        ModelRole::Search => (
            &String::new(),
            &s.search_endpoint,
            &s.search_api_key,
            &s.search_model,
        ),
    };
    if endpoint.is_empty() {
        // a role moved to Other that has no address yet stays on the main model until it has one
        if !provider.is_empty() {
            return main;
        }
        // otherwise the main model's provider and key, with its own model if it has one
        return LlmConfig {
            model: if model.is_empty() {
                main.model.clone()
            } else {
                model.clone()
            },
            ..main
        };
    }
    let host = host_of(endpoint);
    let same_host = host == host_of(&main.endpoint);
    // a key only ever goes to the host it was entered for
    let api_key = if !key.is_empty() {
        key.clone()
    } else if same_host {
        main.api_key.clone()
    } else {
        s.provider_saved
            .values()
            .find(|saved| !saved.key.is_empty() && host_of(&saved.endpoint) == host)
            .map(|saved| saved.key.clone())
            .unwrap_or_default()
    };
    LlmConfig {
        endpoint: endpoint.clone(),
        api_key,
        // another provider has no use for the main model's name; the client picks its recommended one
        model: if !model.is_empty() {
            model.clone()
        } else if same_host {
            main.model
        } else {
            String::new()
        },
        provider: preset_id(provider),
    }
}

/// A role's config with its key looked up in the keystore (settings keep only `spectrum-key:` references).
pub fn role_config<S: SecretStore>(
    settings: &AppSettings,
    role: ModelRole,
    keys: &KeyStore<S>,
) -> Result<LlmConfig, CoreError> {
    let mut config = role_config_refs(settings, role);
    if let Value::String(key) = keys.with_keys(Value::String(config.api_key.clone()))? {
        config.api_key = key;
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_core::settings::{ReasoningEffort, SavedProvider};

    fn settings() -> AppSettings {
        AppSettings {
            llm_provider: "anthropic".into(),
            llm_endpoint: "https://api.anthropic.com/v1/messages".into(),
            llm_api_key: "spectrum-key:main".into(),
            llm_model: "claude-opus-5-5".into(),
            references_model: "claude-haiku-5-5".into(),
            ..AppSettings::default()
        }
    }

    #[test]
    fn the_dot_env_model_fills_only_what_settings_leave_empty() {
        let env = |name: &str| match name {
            "SPECTRUM_LLM_ENDPOINT" => Some("https://api.deepseek.com/v1".to_owned()),
            "SPECTRUM_LLM_API_KEY" => Some("sk-env".to_owned()),
            "SPECTRUM_LLM_MODEL" => Some("deepseek-chat".to_owned()),
            _ => None,
        };
        let empty = with_env(LlmConfig::default(), env);
        assert_eq!(
            (
                empty.endpoint.as_str(),
                empty.api_key.as_str(),
                empty.model.as_str()
            ),
            ("https://api.deepseek.com/v1", "sk-env", "deepseek-chat")
        );
        // another provider never gets the .env key or model; settings always win
        let other = with_env(
            LlmConfig {
                endpoint: "https://api.anthropic.com/v1/messages".into(),
                ..LlmConfig::default()
            },
            env,
        );
        assert_eq!((other.api_key.as_str(), other.model.as_str()), ("", ""));
        let own = with_env(
            LlmConfig {
                model: "deepseek-reasoner".into(),
                ..LlmConfig::default()
            },
            env,
        );
        assert_eq!(own.model, "deepseek-reasoner");
        assert_eq!(
            parse_dot_env(
                "# a comment\nexport SPECTRUM_LLM_MODEL=\"m 1\"\nSPECTRUM_LLM_API_KEY=k # note\n"
            ),
            vec![
                ("SPECTRUM_LLM_MODEL".to_owned(), "m 1".to_owned()),
                ("SPECTRUM_LLM_API_KEY".to_owned(), "k".to_owned())
            ]
        );
    }

    #[test]
    fn the_model_menu_lists_the_presets_models_and_the_chosen_one() {
        let s = settings();
        let models = model_choices(&s);
        assert!(models.len() > 1);
        assert!(models.iter().any(|(id, _)| id == "claude-opus-5-5"));
        let custom = AppSettings {
            llm_model: "my-own".into(),
            ..s
        };
        assert_eq!(
            model_choices(&custom)[0],
            ("my-own".into(), "my-own".into())
        );
    }

    #[test]
    fn roles_follow_the_main_provider_until_moved() {
        let s = settings();
        let fast = role_config_refs(&s, ModelRole::Fast);
        assert_eq!(
            (fast.endpoint.as_str(), fast.model.as_str()),
            (s.llm_endpoint.as_str(), "claude-haiku-5-5")
        );
        assert_eq!(fast.provider.as_deref(), Some("anthropic"));
        let vision = role_config_refs(&s, ModelRole::Vision);
        assert_eq!(vision.model, "claude-opus-5-5");
        assert_eq!(ModelRole::Fast.effort(&s), Effort::Fast);
        let mut s2 = s.clone();
        s2.reasoning_effort = ReasoningEffort::Max;
        assert_eq!(
            ModelRole::Main.effort(&s2),
            Effort::Level(crate::EffortLevel::Max)
        );
    }

    #[test]
    fn the_search_model_is_the_main_one_until_it_is_set() {
        let mut s = settings();
        assert_eq!(
            role_config_refs(&s, ModelRole::Search),
            role_config_refs(&s, ModelRole::Main)
        );
        s.search_model = "claude-haiku-5-5".into();
        let search = role_config_refs(&s, ModelRole::Search);
        assert_eq!(
            (search.endpoint.as_str(), search.model.as_str()),
            (s.llm_endpoint.as_str(), "claude-haiku-5-5")
        );
        assert_eq!(search.api_key, "spectrum-key:main");
        // on another host: its own key, never the main one's
        s.search_endpoint = "https://api.openai.com/v1/responses".into();
        assert_eq!(role_config_refs(&s, ModelRole::Search).api_key, "");
        s.search_api_key = "spectrum-key:search".into();
        let search = role_config_refs(&s, ModelRole::Search);
        assert_eq!(search.endpoint, s.search_endpoint);
        assert_eq!(search.api_key, "spectrum-key:search");
        assert_eq!(search.provider, None);
    }

    #[test]
    fn a_moved_role_takes_only_keys_entered_for_its_host() {
        let mut s = settings();
        s.vision_provider = "gemini".into();
        s.vision_endpoint =
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions".into();
        let vision = role_config_refs(&s, ModelRole::Vision);
        assert_eq!((vision.api_key.as_str(), vision.model.as_str()), ("", ""));
        s.provider_saved.insert(
            "gemini".into(),
            SavedProvider {
                key: "spectrum-key:gem".into(),
                endpoint: s.vision_endpoint.clone(),
                ..SavedProvider::default()
            },
        );
        assert_eq!(
            role_config_refs(&s, ModelRole::Vision).api_key,
            "spectrum-key:gem"
        );
        // on Other with no address yet: the main model
        s.references_provider = "custom".into();
        assert_eq!(
            role_config_refs(&s, ModelRole::References).model,
            "claude-opus-5-5"
        );
    }
}
