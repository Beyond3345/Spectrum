//! Where an isolated process may connect (2.8's `agentNetwork.js`).
//!
//! A macOS sandbox profile filters by address and port, never by host name, and a provider's addresses change, so
//! a list of hosts cannot be written into the profile. Instead the profile of a process with a list opens one way
//! out, a port on this computer where Spectrum listens (the gate), and closes the rest. The gate is an HTTP proxy
//! that takes CONNECT only: the host must be on the list and the port 443, the name is looked up here, outside
//! isolation, an address of this computer is refused, and the first bytes through the tunnel must be a TLS hello
//! that names the same host. The process is told of the gate through the proxy variables most programs honour;
//! one that ignores them reaches nothing. On Windows the same gate serves `spectrum-win-sandbox`'s restricted
//! tier, where only the proxy variables hold a program to it.
//!
//! What it does not stop: anything sent to a host on the list.

mod proxy;
#[cfg(test)]
mod tests;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub use proxy::{
    Proxy, ProxyScheme, bypasses, no_proxy_list, parse_proxy, proxy_text, through_proxy,
};

/// The hosts Spectrum's own tools server reaches from inside an agent's isolation (`literature_search`,
/// `fetch_bibtex`, `check_references`).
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
/// With those, what its compile downloads on first use, as an agent's private home starts with neither: a Typst
/// package, and Tectonic's TeX files (the relay hands on to the data host).
pub const COMPILE_HOSTS: [&str; 3] = [
    "packages.typst.org",
    "relay.fullyjustified.net",
    "data1.fullyjustified.net",
];

/// Every host Spectrum's tools need: [`SCHOLARLY_HOSTS`] and [`COMPILE_HOSTS`].
pub fn tool_hosts() -> Vec<String> {
    SCHOLARLY_HOSTS
        .iter()
        .chain(&COMPILE_HOSTS)
        .map(|h| (*h).to_owned())
        .collect()
}

fn label(text: &str) -> bool {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let b = text.as_bytes();
    (1..=63).contains(&b.len())
        && ok(b[0])
        && ok(b[b.len() - 1])
        && b.iter().all(|&c| ok(c) || c == b'-')
}

/// A name with a dot, or `*.name` for every host below one; never an address.
fn is_host(host: &str) -> bool {
    let name = host.strip_prefix("*.").unwrap_or(host);
    let Some((rest, top)) = name.rsplit_once('.') else {
        return false;
    };
    let top = top.as_bytes();
    (1..=253).contains(&name.len())
        && rest.split('.').all(label)
        && (2..=63).contains(&top.len())
        && top[0].is_ascii_lowercase()
        && top
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// A host as the user typed it (a pasted link gives its host), or `None` when it is not a host name.
pub fn clean_host(value: &str) -> Option<String> {
    let lower = value.trim().to_lowercase();
    let scheme = lower
        .find("://")
        .filter(|&at| at > 0 && lower[..at].bytes().all(|b| b.is_ascii_lowercase()));
    let rest = scheme.map_or(lower.as_str(), |at| &lower[at + 3..]);
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or_default();
    let host = host.strip_suffix('.').unwrap_or(host);
    is_host(host).then(|| host.to_owned())
}

/// A saved list, as it is used: valid hosts only, each once, 100 at most.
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

/// Whether `host` is on the list: by its name, or below a `*.name`.
pub fn host_allowed<S: AsRef<str>>(host: &str, list: &[S]) -> bool {
    list.iter()
        .map(AsRef::as_ref)
        .any(|entry| entry == host || (entry.starts_with("*.") && host.ends_with(&entry[1..])))
}

/// What isolation refuses without a list too (a service on this computer), by any of the computer's own
/// addresses: loopback, the unspecified address, and every address a socket here can be bound to.
pub fn this_computer(address: IpAddr) -> bool {
    // an IPv4 address written as an IPv6 one is that IPv4 address
    let plain = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
        IpAddr::V4(_) => address,
    };
    let own = match plain {
        IpAddr::V4(v4) => v4.is_loopback() || v4.octets()[0] == 0,
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
    };
    // only an address of this computer can be bound
    own || std::net::UdpSocket::bind(SocketAddr::new(plain, 0)).is_ok()
}

/// What the first bytes of a tunnel are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hello {
    /// A TLS `ClientHello` and the server name it asks for ('' when it names none).
    Name(String),
    /// Not a TLS hello.
    Not,
    /// More bytes are needed to tell.
    More,
}

/// The server name a TLS `ClientHello` asks for.
pub fn hello_name(b: &[u8]) -> Hello {
    let u16_at = |at: usize| Some((usize::from(*b.get(at)?) << 8) | usize::from(*b.get(at + 1)?));
    if b.len() < 5 {
        return Hello::More;
    }
    if b[0] != 0x16 || b[1] != 3 {
        return Hello::Not;
    }
    let Some(end) = u16_at(3).map(|len| 5 + len) else {
        return Hello::Not;
    };
    if b.len() < end {
        return Hello::More;
    }
    // a hello in one record: type 1, its length, version, random, then session id, cipher suites, compression
    let name = || -> Option<String> {
        let length = (usize::from(*b.get(6)?) << 16) | u16_at(7)?;
        if *b.get(5)? != 1 || length > end.checked_sub(9)? {
            return None;
        }
        let mut at = 5 + 4 + 2 + 32;
        at += 1 + usize::from(*b.get(at)?);
        at += 2 + u16_at(at)?;
        at += 1 + usize::from(*b.get(at)?);
        let stop = end.min(at + 2 + u16_at(at)?);
        at += 2;
        while at + 4 <= stop {
            // server_name: a list whose first entry is a host name
            if u16_at(at)? == 0 {
                if *b.get(at + 6)? != 0 {
                    return Some(String::new());
                }
                let from = at + 9;
                let to = (from + u16_at(at + 7)?).min(b.len());
                let text: String = b.get(from..to)?.iter().map(|&c| char::from(c)).collect();
                return Some(text.to_lowercase());
            }
            at += 4 + u16_at(at + 2)?;
        }
        Some(String::new())
    };
    name().map_or(Hello::Not, Hello::Name)
}

const REFUSED: &str = "Spectrum’s isolation does not let this program reach that host. The user can allow it in Spectrum.";
const MAX_HEAD: usize = 16 * 1024;
const MAX_HELLO: usize = 32 * 1024;
const PATIENCE: Duration = Duration::from_secs(30);

/// The hosts a process may reach now, read at each connection so a host the user allows works at once.
pub type HostList = Arc<dyn Fn() -> Vec<String> + Send + Sync>;
/// Told each host that was asked for and is off the list.
pub type RefusedHook = Arc<dyn Fn(&str) + Send + Sync>;
/// The user's proxy as it is now.
pub type ProxySource = Arc<dyn Fn() -> Option<Proxy> + Send + Sync>;

/// How a gate is held.
#[derive(Clone, Default)]
pub struct GateOptions {
    /// `None`: any host (an agent on Any host that goes through a proxy).
    pub hosts: Option<HostList>,
    /// A host off the list was asked for.
    pub on_refused: Option<RefusedHook>,
    /// The user's proxy, given at each connection, which a host goes on through unless its `NO_PROXY` names it;
    /// without one the gate connects itself.
    pub proxy: Option<ProxySource>,
    /// A test names a stand-in server on this computer for a host (host → port on 127.0.0.1).
    #[cfg(test)]
    pub(crate) stand_ins: std::collections::HashMap<String, u16>,
}

/// An open gate. Dropping it closes the port and every tunnel through it.
#[derive(Debug)]
pub struct Gate {
    port: u16,
    asked: Arc<AtomicUsize>,
    tasks: tokio_util::task::AbortOnDropHandle<()>,
}

impl Gate {
    pub fn port(&self) -> u16 {
        self.port
    }

    /// How many times the gate was asked for anything.
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }

    /// What tells a program of this gate.
    pub fn env(&self) -> Vec<(String, String)> {
        proxy_env(self.port)
    }

    pub fn close(self) {
        self.tasks.abort();
    }
}

/// Opens a gate on a port of this computer the system picks.
pub async fn open_gate(options: GateOptions) -> std::io::Result<Gate> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = asked.clone();
    let tasks = tokio::spawn(async move {
        // the tunnels end with the gate
        let mut tunnels = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    let Ok((client, _)) = accepted else { continue };
                    counter.fetch_add(1, Ordering::Relaxed);
                    let options = options.clone();
                    tunnels.spawn(async move {
                        if let Err(e) = serve(client, &options).await {
                            tracing::debug!("gate connection ended: {e}");
                        }
                    });
                }
                Some(_) = tunnels.join_next() => {}
            }
        }
    });
    Ok(Gate {
        port,
        asked,
        tasks: tokio_util::task::AbortOnDropHandle::new(tasks),
    })
}

async fn refuse(client: &mut TcpStream, status: &str, why: &str) -> std::io::Result<()> {
    let answer = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{why}\n"
    );
    client.write_all(answer.as_bytes()).await?;
    client.shutdown().await
}

/// The request's head and whatever came after it.
async fn read_head(client: &mut TcpStream) -> std::io::Result<Option<(String, Vec<u8>)>> {
    let mut got = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&got[..end]).into_owned();
            return Ok(Some((head, got[end + 4..].to_vec())));
        }
        if got.len() > MAX_HEAD {
            return Ok(None);
        }
        let n = client.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        got.extend_from_slice(&chunk[..n]);
    }
}

async fn serve(mut client: TcpStream, options: &GateOptions) -> std::io::Result<()> {
    let Ok(Ok(Some((head, mut first)))) =
        tokio::time::timeout(PATIENCE, read_head(&mut client)).await
    else {
        return Ok(());
    };
    let mut words = head.lines().next().unwrap_or_default().split(' ');
    let (method, target) = (
        words.next().unwrap_or_default(),
        words.next().unwrap_or_default(),
    );
    if method != "CONNECT" {
        return refuse(
            &mut client,
            "403 Forbidden",
            "Spectrum’s isolation allows HTTPS only.",
        )
        .await;
    }
    let (name, port) = target.rsplit_once(':').unwrap_or_default();
    let host = name.to_lowercase();
    if port != "443" || !is_host(&host) || host.starts_with('*') {
        let why = "Spectrum’s isolation allows HTTPS to a named host on port 443 only.";
        return refuse(&mut client, "403 Forbidden", why).await;
    }
    // the list first: a host off it is never looked up, nor asked of the proxy
    if let Some(hosts) = &options.hosts
        && !host_allowed(&host, &clean_hosts(&hosts()))
    {
        if let Some(told) = &options.on_refused {
            told(&host);
        }
        return refuse(&mut client, "403 Forbidden", REFUSED).await;
    }
    let nowhere = "That host was not found, or is this computer.";
    let via = options.proxy.as_ref().and_then(|current| current());
    let connected = match via.filter(|p| !bypasses(&host, &p.no_proxy)) {
        Some(proxy) => {
            // a name this computer answers to is refused as below; one the lookup here can't answer is the
            // proxy's to look up
            if resolves_here(&host).await {
                return refuse(&mut client, "502 Bad Gateway", nowhere).await;
            }
            through_proxy(&proxy, &host, 443).await
        }
        None => match target_of(&host, options).await {
            Some(address) => TcpStream::connect(address)
                .await
                .map_err(|_| "That host could not be reached.".to_owned()),
            None => Err(nowhere.to_owned()),
        },
    };
    let mut upstream = match connected {
        Ok(upstream) => upstream,
        Err(why) => return refuse(&mut client, "502 Bad Gateway", &why).await,
    };
    client
        .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
        .await?;
    // nothing passes until the hello has named the host the list allowed, so the tunnel carries TLS to that host
    // and not, through an address two sites share, to another
    let named = tokio::time::timeout(PATIENCE, async {
        let mut chunk = [0u8; 4096];
        loop {
            match hello_name(&first) {
                Hello::More if first.len() <= MAX_HELLO => {}
                Hello::Name(name) => return Some(name),
                _ => return None,
            }
            match client.read(&mut chunk).await {
                Ok(n) if n > 0 => first.extend_from_slice(&chunk[..n]),
                _ => return None,
            }
        }
    })
    .await;
    if named.ok().flatten().as_deref() != Some(host.as_str()) {
        return Ok(());
    }
    upstream.write_all(&first).await?;
    tokio::io::copy_bidirectional(&mut client, &mut upstream).await?;
    Ok(())
}

/// The address to connect to for `host`: the first that is not this computer's.
async fn target_of(host: &str, options: &GateOptions) -> Option<SocketAddr> {
    #[cfg(test)]
    if let Some(port) = options.stand_ins.get(host) {
        return Some(SocketAddr::from((Ipv4Addr::LOCALHOST, *port)));
    }
    let _ = options;
    let found = tokio::net::lookup_host((host, 443)).await.ok()?;
    found.into_iter().find(|a| !this_computer(a.ip()))
}

/// Whether a name is this computer by the lookup here, given a moment, which a network that answers names only
/// through its proxy may not: then the proxy looks it up.
async fn resolves_here(host: &str) -> bool {
    let lookup = async {
        tokio::net::lookup_host((host, 443))
            .await
            .is_ok_and(|mut all| all.any(|a| this_computer(a.ip())))
    };
    tokio::time::timeout(Duration::from_millis(1500), lookup)
        .await
        .unwrap_or(false)
}

/// What tells a program of the gate: the proxy variables, and Node's own switch to honour them.
pub fn proxy_env(port: u16) -> Vec<(String, String)> {
    let url = format!("http://127.0.0.1:{port}");
    let direct = "localhost,127.0.0.1,::1";
    let mut env: Vec<(String, String)> = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"]
        .iter()
        .map(|name| ((*name).to_owned(), url.clone()))
        .collect();
    env.extend([
        ("NO_PROXY".to_owned(), direct.to_owned()),
        ("no_proxy".to_owned(), direct.to_owned()),
        ("NODE_USE_ENV_PROXY".to_owned(), "1".to_owned()),
    ]);
    env
}
