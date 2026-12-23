//! The proxy Spectrum reaches the internet through, for a network that reaches it only through one (a
//! company proxy, or a proxy app such as Clash), as 2.8's `networkProxy.js` finds it: the one typed in
//! Settings › System & Network (`DATA_DIR/network.json`), else this Mac's network settings (`scutil
//! --proxy`: HTTPS, else SOCKS; an automatic configuration (PAC) isn't read, as in 2.8), else the proxy
//! variables of the login shell, which an app started from the Finder doesn't have.
//!
//! Every crate builds its reqwest client from [`http_client`], which goes through the proxy found
//! ([`use_proxy`]). With none, reqwest connects as the system does: the proxy variables, and on Windows
//! the proxy in Windows' settings. The agents' host-allowlist gate is configured from [`gate`].

pub mod gate;
mod system;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::{Mutex, RwLock};
use serde_json::json;

use crate::{AppPaths, CoreError, json};

pub use system::{login_shell_variables, read_system_proxies};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyScheme {
    Http,
    /// The host's name is given to the proxy to look up (`socks5h`), as 2.8's tunnel did.
    Socks5,
}

/// A proxy as written: `http://host:port` or `socks5://host:port`, with a name and password if it needs
/// them (kept decoded, never shown).
#[derive(Clone, PartialEq, Eq)]
pub struct ProxyServer {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
}

impl std::fmt::Debug for ProxyServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl ProxyServer {
    /// As Spectrum shows it, the name and password masked: `http://•••@proxy:8080`.
    pub fn text(&self) -> String {
        let scheme = match self.scheme {
            ProxyScheme::Http => "http",
            ProxyScheme::Socks5 => "socks5",
        };
        let auth = if self.user.is_some() {
            "•••@"
        } else {
            ""
        };
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        format!("{scheme}://{auth}{host}:{}", self.port)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxySource {
    Typed,
    System,
    Shell,
}

impl ProxySource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Typed => "Set by you",
            Self::System => "From this Mac’s network settings",
            Self::Shell => "From your shell",
        }
    }
}

/// The proxy in use, the hosts it isn't used for, and where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proxy {
    pub server: ProxyServer,
    /// Names, `.names` and `*.names` (`NO_PROXY`, or the Mac's exceptions).
    pub no_proxy: Vec<String>,
    pub source: ProxySource,
}

impl Proxy {
    fn reqwest(&self) -> reqwest::Result<reqwest::Proxy> {
        let s = &self.server;
        let host = if s.host.contains(':') {
            format!("[{}]", s.host)
        } else {
            s.host.clone()
        };
        let scheme = match s.scheme {
            ProxyScheme::Http => "http",
            ProxyScheme::Socks5 => "socks5h",
        };
        let mut proxy = reqwest::Proxy::all(format!("{scheme}://{host}:{}", s.port))?;
        if let Some(user) = &s.user {
            proxy = proxy.basic_auth(user, s.pass.as_deref().unwrap_or_default());
        }
        // this computer is never reached through a proxy
        let direct: Vec<String> = ["localhost", "127.0.0.1", "::1"]
            .into_iter()
            .map(str::to_owned)
            .chain(self.no_proxy.iter().map(|h| h.replace("*.", ".")))
            .collect();
        Ok(proxy.no_proxy(reqwest::NoProxy::from_string(&direct.join(","))))
    }
}

/// A proxy as written: `http://host:port` or `socks5://host:port` (`socks5h` too), with `name:password@`
/// if it needs them. `bare`: a shell variable's value, which may leave out `http://`. An http proxy
/// without a port is on 80 (2.8 refused it, by accident of `URL.port`).
pub fn parse_proxy(value: &str, bare: bool) -> Option<ProxyServer> {
    let text = value.trim();
    if text.is_empty() || text.len() > 2048 || text.contains(char::is_whitespace) {
        return None;
    }
    let has_scheme = text.split_once("://").is_some_and(|(s, _)| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    });
    let url = if has_scheme {
        url::Url::parse(text)
    } else if bare {
        url::Url::parse(&format!("http://{text}"))
    } else {
        return None;
    }
    .ok()?;
    let scheme = match url.scheme() {
        "http" => ProxyScheme::Http,
        "socks5" | "socks5h" => ProxyScheme::Socks5,
        _ => return None,
    };
    let host = url
        .host_str()?
        .trim_start_matches('[')
        .trim_end_matches(']');
    let port = url.port_or_known_default().filter(|&p| p > 0)?;
    if host.is_empty()
        || !matches!(url.path(), "" | "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let user = (!url.username().is_empty()).then(|| decode(url.username()));
    let pass = user
        .as_ref()
        .map(|_| decode(url.password().unwrap_or_default()));
    Some(ProxyServer {
        scheme,
        host: host.to_owned(),
        port,
        user,
        pass,
    })
}

/// Percent-decoding of a URL's name or password, as `decodeURIComponent`.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The hosts a proxy isn't used for, from `NO_PROXY` or the Mac's exceptions: lower case, ports dropped.
pub fn no_proxy_list(value: &str) -> Vec<String> {
    value
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|h| {
            let h = h.trim().to_lowercase();
            match h.rsplit_once(':') {
                Some((name, port))
                    if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) =>
                {
                    name.to_owned()
                }
                _ => h,
            }
        })
        .filter(|h| !h.is_empty())
        .take(200)
        .collect()
}

/// Whether `host` is one of `list`'s: a name, everything below a `.name` or `*.name`, or `*`.
pub fn bypasses(host: &str, list: &[String]) -> bool {
    list.iter().any(|entry| {
        let name = entry.trim_start_matches('*').trim_start_matches('.');
        entry == "*" || host == name || host.ends_with(&format!(".{name}"))
    })
}

/// The proxy the shell's variables name for HTTPS: `HTTPS_PROXY`, else `ALL_PROXY`, else `HTTP_PROXY` (either
/// case), with `NO_PROXY`.
pub fn shell_proxy(
    vars: &std::collections::BTreeMap<String, String>,
) -> Option<(ProxyServer, Vec<String>)> {
    let var = |name: &str| {
        vars.get(name)
            .or_else(|| vars.get(&name.to_lowercase()))
            .map(String::as_str)
    };
    ["HTTPS_PROXY", "ALL_PROXY", "HTTP_PROXY"]
        .into_iter()
        .find_map(|name| parse_proxy(var(name)?, true))
        .map(|server| (server, no_proxy_list(var("NO_PROXY").unwrap_or_default())))
}

/// The proxy this Mac's network settings name, from `scutil --proxy`'s output: HTTPS, else SOCKS, with the
/// exceptions list.
pub fn system_proxy(scutil: &str) -> Option<(ProxyServer, Vec<String>)> {
    let top = |key: &str| {
        scutil.lines().find_map(|line| {
            let rest = line.strip_prefix("  ")?;
            if rest.starts_with(' ') {
                return None;
            }
            let (k, v) = rest.split_once(" : ")?;
            (k == key).then(|| v.trim())
        })
    };
    let mut exceptions = Vec::new();
    let mut lines = scutil
        .lines()
        .skip_while(|l| !l.starts_with("  ExceptionsList : <array> {"));
    lines.next();
    for line in lines.take_while(|l| !l.starts_with("  }")) {
        if let Some((_, host)) = line.trim().split_once(" : ") {
            exceptions.push(host.trim().to_owned());
        }
    }
    [("HTTPS", "http"), ("SOCKS", "socks5")]
        .into_iter()
        .find_map(|(kind, scheme)| {
            if top(&format!("{kind}Enable"))? != "1" {
                return None;
            }
            let host = top(&format!("{kind}Proxy"))?;
            let port = top(&format!("{kind}Port"))?;
            parse_proxy(&format!("{scheme}://{host}:{port}"), false)
        })
        .map(|server| (server, no_proxy_list(&exceptions.join(","))))
}

/// The proxy typed in Settings › System & Network, as saved: `""` for none.
pub fn typed_proxy(paths: &AppPaths) -> Result<String, CoreError> {
    match json::read_object(&paths.network_file()) {
        Ok(map) => Ok(map
            .and_then(|m| m.get("proxy").and_then(|p| p.as_str()).map(str::to_owned))
            .unwrap_or_default()),
        // 2.8 read a broken file as none
        Err(CoreError::Unreadable { .. }) => Ok(String::new()),
        Err(err) => Err(err),
    }
}

/// Saves the proxy typed in Settings (`""` for none), checked, readable by this user only.
pub fn save_typed_proxy(paths: &AppPaths, value: &str) -> Result<(), CoreError> {
    let text = value.trim();
    if !text.is_empty() && parse_proxy(text, false).is_none() {
        return Err(CoreError::BadProxy);
    }
    let file = paths.network_file();
    json::write_pretty(&file, &json!({ "proxy": text }))?;
    restrict(&file)
}

#[cfg(unix)]
fn restrict(file: &Path) -> Result<(), CoreError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| CoreError::io("couldn't protect", file, e))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // the same signature as the Unix one, which can fail
fn restrict(_: &Path) -> Result<(), CoreError> {
    // %APPDATA% is the user's own already
    Ok(())
}

/// The proxy to go through now, in 2.8's order: typed, this Mac's network settings, the login shell.
/// Blocking (it may run `scutil` and the login shell, up to 4 s): call it off the UI thread, then
/// [`use_proxy`]. On Windows only the typed proxy is looked for; reqwest reads Windows' own.
pub fn discover(paths: &AppPaths) -> Option<Proxy> {
    let found = |(server, no_proxy), source| Proxy {
        server,
        no_proxy,
        source,
    };
    let typed = typed_proxy(paths).unwrap_or_else(|err| {
        tracing::warn!(%err, "can't read the typed proxy");
        String::new()
    });
    if let Some(server) = parse_proxy(&typed, false) {
        return Some(found((server, Vec::new()), ProxySource::Typed));
    }
    if cfg!(target_os = "macos")
        && let Some(system) = system_proxy(&read_system_proxies())
    {
        return Some(found(system, ProxySource::System));
    }
    shell_proxy(&login_shell_variables()).map(|shell| found(shell, ProxySource::Shell))
}

static CURRENT: RwLock<Option<Proxy>> = RwLock::new(None);
/// Counts the changes of proxy, so a [`SharedClient`] knows to build its client again.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Sets the proxy [`http_client`] goes through from now on (`None`: connect as the system does).
pub fn use_proxy(proxy: Option<Proxy>) {
    if let Some(p) = &proxy {
        tracing::info!(proxy = %p.server.text(), from = p.source.label(), "going through a proxy");
    } else {
        tracing::info!("no proxy of Spectrum's own");
    }
    *CURRENT.write() = proxy;
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

/// The proxy [`http_client`] goes through now.
pub fn current_proxy() -> Option<Proxy> {
    CURRENT.read().clone()
}

/// The client builder every crate starts from: the proxy in use ([`use_proxy`]) already set. Clients built
/// before a change keep the proxy they had.
pub fn http_client() -> reqwest::ClientBuilder {
    client_builder(current_proxy().as_ref())
}

/// The client a crate's requests share (connections kept between them), built from [`http_client`] by
/// `make` and built again once the proxy in use changes: a client made before the proxy was found, or
/// kept while the user changes it in Settings, goes through the new one.
pub struct SharedClient {
    make: fn(reqwest::ClientBuilder) -> reqwest::ClientBuilder,
    built: Mutex<Option<(u64, reqwest::Client)>>,
}

impl SharedClient {
    pub const fn new(make: fn(reqwest::ClientBuilder) -> reqwest::ClientBuilder) -> Self {
        Self {
            make,
            built: Mutex::new(None),
        }
    }

    /// The client for the proxy in use now (cheap: a clone of the shared one).
    pub fn get(&self) -> reqwest::Client {
        let now = GENERATION.load(Ordering::Acquire);
        let mut built = self.built.lock();
        if let Some((at, client)) = built.as_ref()
            && *at == now
        {
            return client.clone();
        }
        let client = (self.make)(http_client()).build().unwrap_or_else(|err| {
            tracing::warn!(%err, "can't build the client; connecting directly");
            (self.make)(reqwest::Client::builder().no_proxy())
                .build()
                .unwrap_or_default()
        });
        *built = Some((now, client.clone()));
        client
    }
}

impl Default for SharedClient {
    fn default() -> Self {
        Self::new(|b| b)
    }
}

impl std::fmt::Debug for SharedClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SharedClient")
    }
}

static OWN_PORTS: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// A port of this computer Spectrum itself listens on (a gate, LanguageTool, the tools it offers other
/// agents), named in [`own_ports`] until this is dropped.
#[derive(Debug)]
pub struct OwnPort(u16);

/// Notes that Spectrum listens on `port`, so no isolated program is let reach it.
pub fn own_port(port: u16) -> OwnPort {
    OWN_PORTS.lock().push(port);
    OwnPort(port)
}

/// The ports Spectrum listens on now.
pub fn own_ports() -> Vec<u16> {
    OWN_PORTS.lock().clone()
}

impl Drop for OwnPort {
    fn drop(&mut self) {
        let mut ports = OWN_PORTS.lock();
        if let Some(at) = ports.iter().position(|p| *p == self.0) {
            ports.swap_remove(at);
        }
    }
}

/// A client builder going through `proxy`, or connecting as the system does with `None`.
pub fn client_builder(proxy: Option<&Proxy>) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder();
    match proxy.map(Proxy::reqwest) {
        Some(Ok(proxy)) => builder.proxy(proxy),
        Some(Err(err)) => {
            tracing::warn!(%err, "the proxy can't be used; connecting directly");
            builder.no_proxy()
        }
        None => builder,
    }
}

#[cfg(test)]
mod tests;
