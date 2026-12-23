//! Settings › Providers and › Models worked out from the settings as 2.8 stores them (`providerCards.ts`
//! and the provider helpers of `settings.ts`): the main model's provider, endpoint and key (`llm*`), the
//! quick and vision models' own (`references*`, `vision*`), and what each other provider had when last
//! used (`providerSaved`). Nothing here changes that format. A key only ever goes to the host it was
//! entered for.

use spectrum_ai::{Preset, preset, preset_for_endpoint};
use spectrum_core::AppSettings;
use spectrum_core::settings::{ReasoningEffort, SavedProvider};
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::{Locale, Message as _};

pub const CUSTOM: &str = "custom";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Main,
    Quick,
    Vision,
}

impl Use {
    /// Its name in the UI (`Main`), and the model it picks (`main model`).
    pub fn words(self) -> (S, S) {
        match self {
            Use::Main => (S::UseMain, S::UseMainModel),
            Use::Quick => (S::UseQuick, S::UseQuickModel),
            Use::Vision => (S::UseVision, S::UseVisionModel),
        }
    }

    /// Its id in element ids.
    pub fn label(self) -> &'static str {
        match self {
            Use::Main => "Main",
            Use::Quick => "Quick",
            Use::Vision => "Vision",
        }
    }
}

const ROLES: [Use; 2] = [Use::Quick, Use::Vision];

/// A provider set up at one host, with the key entered for that host.
#[derive(Debug, Clone, PartialEq)]
pub struct Connection {
    /// The first place that holds it: `main`, `quick`, `vision` or `saved:<id>`.
    pub at: String,
    /// A preset's id, or `custom`.
    pub id: String,
    pub endpoint: String,
    pub key: String,
    pub uses: Vec<Use>,
}

impl Connection {
    pub fn preset(&self) -> Option<&'static Preset> {
        preset(&self.id)
    }
}

/// `URL.host`: the name with its port, lower case; '' for no address.
pub fn host_of(url: &str) -> String {
    let Some((scheme, rest)) = url.trim().split_once("://") else {
        return String::new();
    };
    if scheme.is_empty() {
        return String::new();
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    // the default port is left out, as URL.host does
    match (scheme, host.rsplit_once(':')) {
        ("https", Some((name, "443"))) | ("http", Some((name, "80"))) => name.to_owned(),
        _ => host,
    }
}

fn fields(s: &AppSettings, role: Use) -> (&str, &str, &str, &str) {
    match role {
        Use::Main => (
            &s.llm_provider,
            &s.llm_endpoint,
            &s.llm_api_key,
            &s.llm_model,
        ),
        Use::Quick => (
            &s.references_provider,
            &s.references_endpoint,
            &s.references_api_key,
            &s.references_model,
        ),
        Use::Vision => (
            &s.vision_provider,
            &s.vision_endpoint,
            &s.vision_api_key,
            &s.vision_model,
        ),
    }
}

fn fields_mut(s: &mut AppSettings, role: Use) -> [&mut String; 4] {
    match role {
        Use::Main => [
            &mut s.llm_provider,
            &mut s.llm_endpoint,
            &mut s.llm_api_key,
            &mut s.llm_model,
        ],
        Use::Quick => [
            &mut s.references_provider,
            &mut s.references_endpoint,
            &mut s.references_api_key,
            &mut s.references_model,
        ],
        Use::Vision => [
            &mut s.vision_provider,
            &mut s.vision_endpoint,
            &mut s.vision_api_key,
            &mut s.vision_model,
        ],
    }
}

/// The main model's preset, or `None` for a server of the user's own.
pub fn preset_of(s: &AppSettings) -> Option<&'static Preset> {
    if s.llm_provider.is_empty() {
        preset_for_endpoint(&s.llm_endpoint)
    } else {
        preset(&s.llm_provider)
    }
}

fn main_id(s: &AppSettings) -> String {
    preset_of(s).map_or(CUSTOM, |p| p.id).to_owned()
}

/// A role that uses the main model's provider follows it when that changes.
pub fn follows_main(s: &AppSettings, role: Use) -> bool {
    let (provider, endpoint, _, _) = fields(s, role);
    provider.is_empty() && endpoint.is_empty()
}

fn role_preset_of(s: &AppSettings, role: Use) -> Option<&'static Preset> {
    if follows_main(s, role) {
        return preset_of(s);
    }
    let (provider, endpoint, _, _) = fields(s, role);
    if provider.is_empty() {
        preset_for_endpoint(endpoint)
    } else {
        preset(provider)
    }
}

fn role_id(s: &AppSettings, role: Use) -> String {
    role_preset_of(s, role).map_or(CUSTOM, |p| p.id).to_owned()
}

/// The connections, the main model's first.
pub fn connections(s: &AppSettings) -> Vec<Connection> {
    let main = main_id(s);
    let mut places: Vec<(String, String, String, String, Option<Use>)> = vec![(
        "main".into(),
        main.clone(),
        s.llm_endpoint.clone(),
        s.llm_api_key.clone(),
        Some(Use::Main),
    )];
    for role in ROLES {
        if !follows_main(s, role) {
            let (_, endpoint, key, _) = fields(s, role);
            let at = if role == Use::Quick {
                "quick"
            } else {
                "vision"
            };
            places.push((
                at.into(),
                role_id(s, role),
                endpoint.into(),
                key.into(),
                Some(role),
            ));
        }
    }
    for (id, saved) in &s.provider_saved {
        if *id == main {
            continue;
        }
        let p = preset(id);
        // a provider this Spectrum doesn't know stays stored, unshown
        if p.is_none() && id != CUSTOM {
            continue;
        }
        let endpoint = if saved.endpoint.is_empty() {
            p.map(|p| p.endpoint.to_owned()).unwrap_or_default()
        } else {
            saved.endpoint.clone()
        };
        let local = p.is_some_and(|p| p.local);
        if !saved.key.is_empty() || ((local || id == CUSTOM) && !saved.endpoint.is_empty()) {
            let key = if local {
                String::new()
            } else {
                saved.key.clone()
            };
            places.push((format!("saved:{id}"), id.clone(), endpoint, key, None));
        }
    }
    let mut list: Vec<Connection> = Vec::new();
    for (at, id, endpoint, key, use_) in places {
        if let Some(same) = list
            .iter_mut()
            .find(|c| c.id == id && host_of(&c.endpoint) == host_of(&endpoint))
        {
            if same.key.is_empty() {
                same.key = key;
            }
            same.uses.extend(use_);
        } else {
            list.push(Connection {
                at,
                id,
                endpoint,
                key,
                uses: use_.into_iter().collect(),
            });
        }
    }
    for role in ROLES {
        if follows_main(s, role) {
            list[0].uses.push(role);
        }
    }
    list
}

/// Whether a connection can answer: a key, a local server, or plain http that takes none.
pub fn ready(conn: &Connection) -> bool {
    conn.preset().is_some_and(|p| p.local)
        || conn.endpoint.to_lowercase().starts_with("http://")
        || (!conn.key.is_empty() && (conn.preset().is_some() || !conn.endpoint.is_empty()))
}

/// A connection's name: its provider's, with the region, or for another server its host.
pub fn connection_name(conn: &Connection, locale: Locale) -> String {
    let Some(p) = conn.preset() else {
        let host = host_of(&conn.endpoint);
        return if host.is_empty() {
            S::CustomEndpoint.text(locale).to_owned()
        } else {
            host
        };
    };
    match p.regions.iter().find(|r| r.endpoint == conn.endpoint) {
        Some(r) => format!("{} ({})", p.name, spectrum_ai::note_words(r.label)),
        None => p.name.to_owned(),
    }
}

/// The model a preset recommends for a role; for vision always one that reads images.
pub fn recommended_for(p: Option<&Preset>, role: Use) -> String {
    let Some(p) = p else { return String::new() };
    let id = match role {
        Use::Main => p.recommended.main,
        Use::Quick => p.recommended.references,
        Use::Vision => p.recommended.vision,
    };
    if role != Use::Vision || p.model(id).is_some_and(|m| m.vision) {
        return id.to_owned();
    }
    p.models
        .iter()
        .find(|m| m.vision)
        .map(|m| m.id.clone())
        .unwrap_or_default()
}

/// Every key known for a provider, each with the endpoint it was entered for.
fn known_keys(
    s: &AppSettings,
    saved: &std::collections::BTreeMap<String, SavedProvider>,
    id: &str,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(k) = saved.get(id) {
        out.push((k.key.clone(), k.endpoint.clone()));
    }
    for role in ROLES {
        let (provider, endpoint, key, _) = fields(s, role);
        if provider == id {
            out.push((key.to_owned(), endpoint.to_owned()));
        }
    }
    out.retain(|(k, e)| !k.is_empty() && !e.is_empty());
    out
}

/// 2.8's `presetPatch`: the main model moves to `next` (`None` for Other), its old provider's key,
/// address and model kept in `providerSaved`.
pub fn use_preset(s: &mut AppSettings, next: Option<&'static Preset>, typed: Option<&str>) {
    let id = next.map_or(CUSTOM, |p| p.id).to_owned();
    let mut saved = s.provider_saved.clone();
    saved.insert(
        main_id(s),
        SavedProvider {
            key: s.llm_api_key.clone(),
            endpoint: s.llm_endpoint.clone(),
            model: s.llm_model.clone(),
            ..SavedProvider::default()
        },
    );
    let known = known_keys(s, &saved, &id);
    let own: Vec<&str> = next
        .map(|p| {
            std::iter::once(p.endpoint)
                .chain(p.regions.iter().map(|r| r.endpoint))
                .collect()
        })
        .unwrap_or_default();
    let endpoint = typed.map_or_else(
        || match next {
            Some(p) => known
                .iter()
                .find(|(_, e)| own.contains(&e.as_str()))
                .map_or_else(|| p.endpoint.to_owned(), |(_, e)| e.clone()),
            None => known.first().map(|(_, e)| e.clone()).unwrap_or_default(),
        },
        str::to_owned,
    );
    let key = if next.is_some_and(|p| p.local) {
        String::new()
    } else {
        known
            .iter()
            .find(|(_, e)| host_of(e) == host_of(&endpoint))
            .map(|(k, _)| k.clone())
            .unwrap_or_default()
    };
    let model = saved
        .get(&id)
        .map(|k| k.model.clone())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| {
            next.map(|p| p.recommended.main.to_owned())
                .unwrap_or_default()
        });
    let (quick, vision) = (follows_main(s, Use::Quick), follows_main(s, Use::Vision));
    s.llm_provider = id;
    s.provider_saved = saved;
    s.llm_api_key = key;
    let from = std::mem::replace(&mut s.llm_endpoint, endpoint);
    search_key_stays(s, &from);
    s.llm_model = model;
    s.reasoning_effort = ReasoningEffort::Default;
    if quick {
        s.references_model = recommended_for(next, Use::Quick);
        s.references_api_key.clear();
    }
    if vision {
        s.vision_model = recommended_for(next, Use::Vision);
        s.vision_api_key.clear();
    }
}

/// Connect: while the main model has no provider that can answer, this one takes it; a server that
/// takes no key is kept with its address; any other is stored once its key is typed ([`set_creds`]).
pub fn connect(s: &mut AppSettings, next: Option<&'static Preset>) {
    if !connections(s).first().is_some_and(ready) {
        use_preset(s, next, None);
        return;
    }
    let Some(p) = next.filter(|p| p.local) else {
        return;
    };
    let kept = s.provider_saved.get(p.id).cloned().unwrap_or_default();
    s.provider_saved.insert(
        p.id.to_owned(),
        SavedProvider {
            key: String::new(),
            endpoint: if kept.endpoint.is_empty() {
                p.endpoint.to_owned()
            } else {
                kept.endpoint
            },
            model: kept.model,
            ..SavedProvider::default()
        },
    );
}

/// The card a provider gets while it is being connected, before it has a key.
pub fn draft(s: &AppSettings, next: Option<&'static Preset>) -> Connection {
    let id = next.map_or(CUSTOM, |p| p.id).to_owned();
    // the address already typed (another server's too), else the provider's own
    let endpoint = s
        .provider_saved
        .get(&id)
        .map(|k| k.endpoint.clone())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| next.map_or_else(String::new, |p| p.endpoint.to_owned()));
    Connection {
        at: format!("saved:{id}"),
        id,
        endpoint,
        key: String::new(),
        uses: Vec::new(),
    }
}

/// A card's connection as the settings have it now. A field keeps the one it was drawn with, and its address or
/// region may have changed since: what is typed next goes with the address the card shows.
pub fn now(s: &AppSettings, drawn: &Connection) -> Connection {
    connections(s)
        .into_iter()
        .find(|c| c.at == drawn.at)
        .unwrap_or_else(|| {
            if drawn.at.starts_with("saved:") {
                draft(s, drawn.preset())
            } else {
                drawn.clone()
            }
        })
}

/// Whether a key entered for the address `from` must stay behind when the address becomes `to`:
/// another host, or the same host without https. A provider's own regions are one place, so the
/// Region menu can try a key in each, and a key typed before any address goes with the first.
fn leaves_host(p: Option<&Preset>, from: &str, to: &str) -> bool {
    let own =
        |e: &str| p.is_some_and(|p| p.endpoint == e || p.regions.iter().any(|r| r.endpoint == e));
    let https = |e: &str| e.trim().to_lowercase().starts_with("https:");
    let from_host = host_of(from);
    if from_host.is_empty() || (own(from) && own(to)) {
        return false;
    }
    host_of(to) != from_host || (https(from) && !https(to))
}

/// The search model's endpoint as typed. Without one it is the main model's, so its key is tied to that.
pub fn set_search_endpoint(s: &mut AppSettings, value: &str) {
    let or_main = |e: &str| {
        let e = if e.trim().is_empty() {
            &s.llm_endpoint
        } else {
            e
        };
        e.to_owned()
    };
    let (from, to) = (or_main(&s.search_endpoint), or_main(value));
    if leaves_host(preset_for_endpoint(&from), &from, &to) {
        s.search_api_key.clear();
    }
    value.trim().clone_into(&mut s.search_endpoint);
}

/// The main model's address changed from `from`: a search key with no endpoint of its own was tied to it.
fn search_key_stays(s: &mut AppSettings, from: &str) {
    if s.search_endpoint.trim().is_empty()
        && leaves_host(preset_for_endpoint(from), from, &s.llm_endpoint)
    {
        s.search_api_key.clear();
    }
}

/// The main model's endpoint as typed: another provider's address switches to that provider.
fn main_endpoint(s: &mut AppSettings, value: &str) {
    let current = preset_of(s);
    let next = preset_for_endpoint(value);
    let trimmed = value.trim();
    let same = next.map(|p| p.id) == current.map(|p| p.id)
        || (next.is_none()
            && current.is_some_and(|p| p.local)
            && !trimmed.is_empty()
            && !trimmed.to_lowercase().starts_with("https:"));
    if same {
        if leaves_host(current, &s.llm_endpoint, value) {
            s.llm_api_key.clear();
        }
        let from = std::mem::replace(&mut s.llm_endpoint, value.to_owned());
        search_key_stays(s, &from);
    } else {
        use_preset(s, next, Some(value));
    }
}

/// A connection's endpoint or key as typed, written wherever the settings hold that connection.
pub fn set_creds(
    s: &mut AppSettings,
    conn: &Connection,
    endpoint: Option<&str>,
    key: Option<&str>,
) {
    let host = host_of(&conn.endpoint);
    let within = |id: &str, e: &str| id == conn.id && host_of(e) == host;
    let main = main_id(s);
    let on_main = within(&main, &s.llm_endpoint);
    let before = s.clone();
    // the key stays behind when the address moves to another host and no key came with it
    let moved =
        key.is_none() && endpoint.is_some_and(|e| leaves_host(conn.preset(), &conn.endpoint, e));
    if on_main {
        if let Some(e) = endpoint {
            main_endpoint(s, e);
        }
        if let Some(k) = key {
            k.clone_into(&mut s.llm_api_key);
        }
    }
    for role in ROLES {
        let id = role_id(&before, role);
        let (provider, role_endpoint, _, _) = fields(&before, role);
        if follows_main(&before, role) || !within(&id, role_endpoint) {
            continue;
        }
        let provider = if provider.is_empty() {
            conn.id.clone()
        } else {
            provider.to_owned()
        };
        let [provider_f, endpoint_f, key_f, _] = fields_mut(s, role);
        if let Some(new) = endpoint {
            new.clone_into(endpoint_f);
            *provider_f = provider;
        }
        if let Some(new) = key {
            new.clone_into(key_f);
        } else if moved {
            key_f.clear();
        }
    }
    let kept = before
        .provider_saved
        .get(&conn.id)
        .filter(|k| host_of(&k.endpoint) == host)
        .cloned();
    if !on_main && conn.id != main && (conn.at.starts_with("saved:") || kept.is_some()) {
        let kept = kept.unwrap_or_default();
        s.provider_saved.insert(
            conn.id.clone(),
            SavedProvider {
                model: kept.model.clone(),
                key: key.map_or_else(
                    || {
                        if moved {
                            String::new()
                        } else if kept.key.is_empty() {
                            conn.key.clone()
                        } else {
                            kept.key.clone()
                        }
                    },
                    str::to_owned,
                ),
                endpoint: endpoint.map_or_else(
                    || {
                        if kept.endpoint.is_empty() {
                            conn.endpoint.clone()
                        } else {
                            kept.endpoint.clone()
                        }
                    },
                    str::to_owned,
                ),
                ..SavedProvider::default()
            },
        );
    }
}

/// Why a connection can't be disconnected yet: a model runs on it.
pub fn disconnect_block(conn: &Connection, locale: Locale) -> Option<String> {
    if conn.uses.is_empty() {
        return None;
    }
    let roles: Vec<String> = conn
        .uses
        .iter()
        .map(|u| u.words().1.text(locale).to_owned())
        .collect();
    let list = super::opening::and_list(&roles, locale);
    let block = if roles.len() > 1 {
        S::DisconnectBlockMany
    } else {
        S::DisconnectBlockOne
    };
    Some(block.fill(locale, &[("list", &list)]))
}

/// Disconnect: the connection's key is forgotten wherever the settings hold it.
pub fn disconnect(s: &mut AppSettings, conn: &Connection) {
    let host = host_of(&conn.endpoint);
    let within = |id: &str, e: &str| id == conn.id && host_of(e) == host;
    if s.provider_saved
        .get(&conn.id)
        .is_some_and(|k| k.endpoint.is_empty() || host_of(&k.endpoint) == host)
    {
        s.provider_saved.remove(&conn.id);
    }
    let main_preset = preset_of(s);
    for role in ROLES {
        let id = role_id(s, role);
        let endpoint = fields(s, role).1.to_owned();
        if follows_main(s, role) || !within(&id, &endpoint) {
            continue;
        }
        let model = recommended_for(main_preset, role);
        let [provider_f, endpoint_f, key_f, model_f] = fields_mut(s, role);
        provider_f.clear();
        endpoint_f.clear();
        key_f.clear();
        *model_f = model;
    }
    if within(&main_id(s), &s.llm_endpoint.clone()) {
        s.llm_api_key.clear();
    }
}

pub fn is_hidden(s: &AppSettings, provider: &str, model: &str) -> bool {
    s.hidden_models
        .get(provider)
        .is_some_and(|m| m.iter().any(|x| x == model))
}

/// Switches a model off (hidden) or back on in the model menus.
pub fn set_hidden(s: &mut AppSettings, provider: &str, model: &str, hidden: bool) {
    let mut list = s.hidden_models.remove(provider).unwrap_or_default();
    list.retain(|m| m != model);
    if hidden {
        list.push(model.to_owned());
    }
    if !list.is_empty() {
        s.hidden_models.insert(provider.to_owned(), list);
    }
}

/// The key a role leaves behind is kept for its provider.
fn keep_role_key(s: &mut AppSettings, role: Use) {
    let (_, endpoint, key, _) = fields(s, role);
    if follows_main(s, role) || key.is_empty() || endpoint.is_empty() {
        return;
    }
    let (endpoint, key) = (endpoint.to_owned(), key.to_owned());
    let id = role_id(s, role);
    let model = s
        .provider_saved
        .get(&id)
        .map(|k| k.model.clone())
        .unwrap_or_default();
    s.provider_saved.insert(
        id,
        SavedProvider {
            model,
            key,
            endpoint,
            ..SavedProvider::default()
        },
    );
}

/// The main model moved to a model of a connection (that provider's key and address back when it
/// is another); a model chosen is switched on in the menus.
pub fn set_main_model(s: &mut AppSettings, conn: &Connection, model: &str) {
    if !conn.uses.contains(&Use::Main) {
        use_preset(s, conn.preset(), Some(&conn.endpoint));
    }
    let picked = conn.preset().and_then(|p| p.model(model));
    model.clone_into(&mut s.llm_model);
    s.reasoning_effort = ReasoningEffort::Default;
    if picked.is_some_and(|m| !m.vision)
        && follows_main(s, Use::Vision)
        && s.vision_model.is_empty()
    {
        s.vision_model = recommended_for(conn.preset(), Use::Vision);
    }
    set_hidden(s, &conn.id, model, false);
}

/// The quick or vision model moved to a model of a connection: on the main model's connection (or
/// none) it follows the main provider; on another it takes that connection's address and key.
pub fn set_role_model(s: &mut AppSettings, role: Use, conn: Option<&Connection>, model: &str) {
    keep_role_key(s, role);
    if let Some(c) = conn {
        set_hidden(s, &c.id, model, false);
    }
    let (provider, endpoint, key) = match conn {
        Some(c) if !c.uses.contains(&Use::Main) => {
            (c.id.clone(), c.endpoint.clone(), c.key.clone())
        }
        _ => (String::new(), String::new(), String::new()),
    };
    let [provider_f, endpoint_f, key_f, model_f] = fields_mut(s, role);
    *provider_f = provider;
    *endpoint_f = endpoint;
    *key_f = key;
    model.clone_into(model_f);
}

/// Where a role's model runs: its connection (the main one while it follows it) and the model ('' =
/// the main model).
pub fn role_at(s: &AppSettings, conns: &[Connection], role: Use) -> (usize, String) {
    let ix = conns
        .iter()
        .position(|c| c.uses.contains(&role))
        .unwrap_or(0);
    (ix, fields(s, role).3.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openai_key() -> AppSettings {
        AppSettings {
            llm_provider: "openai".into(),
            llm_api_key: "spectrum-key:a".into(),
            ..AppSettings::default()
        }
    }

    #[test]
    fn hosts_as_url_host() {
        assert_eq!(host_of("https://api.openai.com/v1/chat"), "api.openai.com");
        assert_eq!(host_of("http://localhost:11434/api"), "localhost:11434");
        assert_eq!(host_of("https://x.org:443/"), "x.org");
        assert_eq!(host_of("nonsense"), "");
    }

    #[test]
    fn the_first_provider_takes_the_main_model() {
        let mut s = AppSettings {
            llm_api_key: String::new(),
            ..AppSettings::default()
        };
        let anthropic = preset("anthropic");
        assert!(anthropic.is_some());
        connect(&mut s, anthropic);
        assert_eq!(s.llm_provider, "anthropic");
        assert_eq!(
            s.llm_endpoint,
            anthropic.map(|p| p.endpoint).unwrap_or_default()
        );
        // the old main provider's place is kept
        assert!(s.provider_saved.contains_key("openai"));
    }

    #[test]
    fn a_second_provider_is_kept_once_its_key_is_typed() {
        let mut s = openai_key();
        let anthropic = preset("anthropic");
        connect(&mut s, anthropic);
        assert_eq!(s.llm_provider, "openai", "the main model stays");
        let card = draft(&s, anthropic);
        set_creds(&mut s, &card, None, Some("spectrum-key:b"));
        let conns = connections(&s);
        assert_eq!(conns.len(), 2);
        assert_eq!(conns[1].id, "anthropic");
        assert_eq!(conns[1].key, "spectrum-key:b");
        assert!(disconnect_block(&conns[1], Locale::EnAu).is_none());
        assert!(
            disconnect_block(&conns[0], Locale::EnAu).is_some_and(|w| w.contains("main model"))
        );
        disconnect(&mut s, &conns[1].clone());
        assert_eq!(connections(&s).len(), 1);
    }

    #[test]
    fn a_quick_model_elsewhere_and_back() {
        let mut s = openai_key();
        let card = draft(&s, preset("anthropic"));
        set_creds(&mut s, &card, None, Some("spectrum-key:b"));
        let conns = connections(&s);
        set_role_model(&mut s, Use::Quick, Some(&conns[1]), "claude-haiku");
        assert_eq!(s.references_provider, "anthropic");
        assert_eq!(s.references_api_key, "spectrum-key:b");
        assert_eq!(role_at(&s, &connections(&s), Use::Quick).0, 1);
        let conns = connections(&s);
        set_role_model(&mut s, Use::Quick, Some(&conns[0]), "gpt-x");
        assert!(follows_main(&s, Use::Quick));
        assert_eq!(s.references_model, "gpt-x");
    }

    #[test]
    fn hiding_models() {
        let mut s = AppSettings::default();
        set_hidden(&mut s, "openai", "a", true);
        assert!(is_hidden(&s, "openai", "a"));
        set_hidden(&mut s, "openai", "a", false);
        assert!(s.hidden_models.is_empty());
    }

    /// settings-13: the search model's key goes only to the host it was entered for.
    #[test]
    fn a_new_search_endpoint_never_gets_the_old_ones_key() {
        let at = |endpoint: &str| AppSettings {
            llm_endpoint: "https://main.host/v1".into(),
            search_endpoint: endpoint.into(),
            search_api_key: "spectrum-key:a".into(),
            ..AppSettings::default()
        };
        let left = |from: &str, to: &str| {
            let mut s = at(from);
            set_search_endpoint(&mut s, to);
            assert_eq!(s.search_endpoint, to);
            s.search_api_key
        };
        for (from, to) in [
            ("https://a.host/v1", "https://b.host/v1"),
            ("https://a.host/v1", "http://a.host/v1"),
            // empty is the main model's
            ("", "https://b.host/v1"),
            ("https://a.host/v1", ""),
        ] {
            assert_eq!(left(from, to), "", "{from} to {to}");
        }
        for (from, to) in [
            ("https://a.host/v1", "https://a.host/v1/responses"),
            ("", "https://main.host/v1/responses"),
        ] {
            assert_eq!(left(from, to), "spectrum-key:a", "{from} to {to}");
        }
    }

    /// B-332: with no search endpoint the key was entered for the main model's host, and stays with it.
    #[test]
    fn a_search_key_without_an_endpoint_stays_with_the_main_host() {
        let start = |search: &str| AppSettings {
            llm_provider: "openai".into(),
            llm_endpoint: preset("openai").unwrap().endpoint.into(),
            search_endpoint: search.into(),
            search_api_key: "spectrum-key:search".into(),
            ..AppSettings::default()
        };
        let after = |search: &str, change: &dyn Fn(&mut AppSettings)| {
            let mut s = start(search);
            change(&mut s);
            s.search_api_key
        };
        let other = |s: &mut AppSettings| use_preset(s, preset("deepseek"), None);
        let typed = |s: &mut AppSettings| main_endpoint(s, "https://b.host/v1");
        assert_eq!(after("", &other), "");
        assert_eq!(after("", &typed), "");
        // a key with an endpoint of its own doesn't follow the main model
        assert_eq!(after("https://s.host/v1", &other), "spectrum-key:search");
        // the same host keeps it
        let same = |s: &mut AppSettings| {
            let at = s.llm_endpoint.clone();
            main_endpoint(s, &at);
        };
        assert_eq!(after("", &same), "spectrum-key:search");
    }

    /// settings-09: a key goes only to the host it was entered for.
    #[test]
    fn a_new_host_never_gets_the_old_hosts_key() {
        let mut sent = Vec::new();
        for (from, to) in [
            ("https://a.host/v1", "https://b.host/v1"),
            ("https://a.host/v1", "http://a.host/v1"),
        ] {
            let mut s = AppSettings {
                llm_provider: CUSTOM.into(),
                llm_endpoint: from.into(),
                llm_api_key: "spectrum-key:a".into(),
                ..AppSettings::default()
            };
            let conn = connections(&s)[0].clone();
            assert_eq!(conn.id, CUSTOM);
            set_creds(&mut s, &conn, Some(to), None);
            assert_eq!(s.llm_endpoint, to);
            if !s.llm_api_key.is_empty() {
                sent.push(to);
            }
        }
        assert!(sent.is_empty(), "A's key goes to {sent:?}");
    }

    /// settings-09, the other places a connection is held, and what may keep its key.
    #[test]
    fn a_key_stays_with_its_host_in_every_place() {
        // a quick model on its own server
        let mut s = AppSettings {
            references_provider: CUSTOM.into(),
            references_endpoint: "https://a.host/v1".into(),
            references_api_key: "spectrum-key:a".into(),
            ..openai_key()
        };
        let conn = connections(&s)
            .into_iter()
            .find(|c| c.id == CUSTOM)
            .unwrap_or_else(|| draft(&s, None));
        set_creds(&mut s, &conn, Some("https://b.host/v1"), None);
        assert_eq!(s.references_endpoint, "https://b.host/v1");
        assert_eq!(s.references_api_key, "", "the quick model's key");
        // a connection kept for later
        let mut s = openai_key();
        let card = draft(&s, None);
        set_creds(
            &mut s,
            &card,
            Some("https://a.host/v1"),
            Some("spectrum-key:a"),
        );
        let conn = connections(&s)
            .into_iter()
            .find(|c| c.id == CUSTOM)
            .unwrap_or_else(|| draft(&s, None));
        assert_eq!(conn.key, "spectrum-key:a");
        set_creds(&mut s, &conn, Some("https://b.host/v1"), None);
        assert_eq!(
            s.provider_saved[CUSTOM].key, "",
            "the kept connection's key"
        );
        // kept: another path on the host, http to https, a key typed before the address, a region
        assert!(!leaves_host(None, "https://a.host/v1", "https://a.host/v2"));
        assert!(!leaves_host(None, "http://a.host/v1", "https://a.host/v1"));
        assert!(!leaves_host(None, "", "https://a.host/v1"));
        let regional = spectrum_ai::presets()
            .iter()
            .find(|p| !p.regions.is_empty());
        let region = regional.and_then(|p| p.regions.first());
        assert!(region.is_some(), "a provider with regions");
        if let (Some(p), Some(r)) = (regional, region) {
            assert!(!leaves_host(Some(p), p.endpoint, r.endpoint));
            assert!(leaves_host(Some(p), p.endpoint, "https://b.host/v1"));
        }
    }

    /// settings-10: the key field's commit keeps the connection as it was when the field was drawn.
    #[test]
    fn a_key_typed_after_the_address_goes_with_it() {
        // 1: a new install
        let mut s = AppSettings {
            llm_api_key: String::new(),
            ..AppSettings::default()
        };
        connect(&mut s, None);
        let drawn = connections(&s)[0].clone();
        set_creds(&mut s, &drawn, Some("https://a.host/v1"), None);
        let card = now(&s, &drawn);
        set_creds(&mut s, &card, None, Some("spectrum-key:a"));
        let first = connections(&s)[0].clone();
        // 2: a second provider
        let mut s = openai_key();
        let drawn = draft(&s, None);
        set_creds(&mut s, &drawn, Some("https://a.host/v1"), None);
        let card = now(&s, &drawn);
        set_creds(&mut s, &card, None, Some("spectrum-key:a"));
        let second = connections(&s)
            .into_iter()
            .find(|c| c.id == CUSTOM)
            .unwrap_or_else(|| draft(&s, None));
        assert_eq!(
            [
                (first.endpoint.as_str(), first.key.as_str()),
                (second.endpoint.as_str(), second.key.as_str())
            ],
            [("https://a.host/v1", "spectrum-key:a"); 2]
        );
        // 3: a region chosen, then the key
        let regional = spectrum_ai::presets()
            .iter()
            .find(|p| !p.regions.is_empty() && p.id != "openai");
        assert!(regional.is_some(), "a provider with regions");
        let Some(p) = regional else { return };
        let region = p.regions[0].endpoint;
        let mut s = openai_key();
        let drawn = draft(&s, Some(p));
        set_creds(&mut s, &drawn, Some(region), None);
        let card = now(&s, &drawn);
        set_creds(&mut s, &card, None, Some("spectrum-key:a"));
        let saved = &s.provider_saved[p.id];
        assert_eq!(
            (saved.endpoint.as_str(), saved.key.as_str()),
            (region, "spectrum-key:a")
        );
    }
}
