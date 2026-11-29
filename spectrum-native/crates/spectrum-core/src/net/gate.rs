//! The gate's configuration (2.8's `agentNetwork.js`): an isolated agent, MCP server or compile reaches
//! the internet only through a port on this computer where Spectrum listens, an HTTPS-only CONNECT proxy
//! that allows the hosts on the agent's list. The gate itself runs with the agents (session 6c); this is
//! what it and Settings › Agents share: the lists, how a typed host is cleaned, how a host is matched, and
//! the variables that point a program at the gate.

use std::sync::LazyLock;

use regex::Regex;

/// The hosts Spectrum's own tools server reaches from inside an agent's isolation (literature search,
/// BibTeX, reference checks).
pub const SCHOLARLY_HOSTS: [&str; 9] = [
    "api.openalex.org",
    "api.crossref.org",
    "doi.org",
    "data.crossref.org",
    "api.datacite.org",
    "data.crosscite.org",
    "export.arxiv.org",
    "arxiv.org",
    "api.semanticscholar.org",
];

/// With those, what a compile downloads on first use inside an agent's private home: Typst packages and
/// Tectonic's TeX files.
pub const TOOL_HOSTS: [&str; 12] = [
    "api.openalex.org",
    "api.crossref.org",
    "doi.org",
    "data.crossref.org",
    "api.datacite.org",
    "data.crosscite.org",
    "export.arxiv.org",
    "arxiv.org",
    "api.semanticscholar.org",
    "packages.typst.org",
    "relay.fullyjustified.net",
    "data1.fullyjustified.net",
];

/// A name with a dot, or `*.name` for every host below one; never an address.
// the expression is a constant; it can't fail to build
#[allow(clippy::expect_used)]
static HOST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\*\.)?([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]{1,62}$")
        .expect("constant regex")
});

fn is_host(host: &str) -> bool {
    let name = host.strip_prefix("*.").unwrap_or(host);
    (1..=253).contains(&name.len()) && HOST.is_match(host)
}

/// A host as the user typed it (a pasted link gives its host), or `None` when it isn't a host name.
pub fn clean_host(value: &str) -> Option<String> {
    let lower = value.trim().to_lowercase();
    let rest = match lower.split_once("://") {
        Some((scheme, rest))
            if !scheme.is_empty() && scheme.bytes().all(|b| b.is_ascii_lowercase()) =>
        {
            rest
        }
        _ => lower.as_str(),
    };
    let host = rest
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('.');
    is_host(host).then(|| host.to_owned())
}

/// A saved list as it is used: valid hosts only, each once, 100 at most.
pub fn clean_hosts<S: AsRef<str>>(list: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for host in list.iter().filter_map(|h| clean_host(h.as_ref())) {
        if !out.contains(&host) {
            out.push(host);
        }
    }
    out.truncate(100);
    out
}

/// Whether the list allows `host`: listed, or below a listed `*.name`.
pub fn host_allowed<S: AsRef<str>>(host: &str, list: &[S]) -> bool {
    list.iter().map(AsRef::as_ref).any(|entry| {
        entry == host
            || entry
                .strip_prefix('*')
                .is_some_and(|dot| host.ends_with(dot))
    })
}

/// What tells a program of the gate on `port`: the proxy variables, and Node's switch to honour them.
pub fn gate_env(port: u16) -> Vec<(&'static str, String)> {
    let url = format!("http://127.0.0.1:{port}");
    let direct = "localhost,127.0.0.1,::1".to_owned();
    vec![
        ("HTTPS_PROXY", url.clone()),
        ("https_proxy", url.clone()),
        ("HTTP_PROXY", url.clone()),
        ("http_proxy", url),
        ("NO_PROXY", direct.clone()),
        ("no_proxy", direct),
        ("NODE_USE_ENV_PROXY", "1".to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_hosts_are_cleaned_as_2_8_does() {
        assert_eq!(
            clean_host(" HTTPS://API.Example.com:443/v1?x "),
            Some("api.example.com".into())
        );
        assert_eq!(clean_host("*.example.com"), Some("*.example.com".into()));
        assert_eq!(clean_host("example.com."), Some("example.com".into()));
        assert_eq!(clean_host("localhost"), None, "a name needs a dot");
        assert_eq!(clean_host("10.0.0.1"), None, "never an address");
        assert_eq!(clean_host("bad_host.com"), None);
        let list = clean_hosts(&["a.com", "A.com", "nope", "b.org"]);
        assert_eq!(list, ["a.com", "b.org"]);
    }

    #[test]
    fn hosts_match_exactly_or_below_a_wildcard() {
        let list = ["api.openai.com", "*.example.com"];
        assert!(host_allowed("api.openai.com", &list));
        assert!(host_allowed("x.example.com", &list));
        assert!(!host_allowed("example.com", &list));
        assert!(!host_allowed("evilexample.com", &list));
        assert!(!host_allowed("openai.com", &list));
        assert!(TOOL_HOSTS.starts_with(&SCHOLARLY_HOSTS));
    }

    #[test]
    fn programs_find_the_gate_through_the_proxy_variables() {
        let env = gate_env(4100);
        assert!(env.contains(&("HTTPS_PROXY", "http://127.0.0.1:4100".into())));
        assert!(env.contains(&("NODE_USE_ENV_PROXY", "1".into())));
    }
}
