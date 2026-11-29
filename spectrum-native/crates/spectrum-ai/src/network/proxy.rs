//! The user's proxy, which the gate goes on through (2.8's `networkProxy.js`): for a network that reaches the
//! internet only through one (a company proxy, or a proxy app). Finding it (Settings, the system's network
//! settings, the login shell) is the app's part; here are its form and the tunnel through it.

use std::time::Duration;

use base64::Engine;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyScheme {
    Http,
    Socks5,
}

/// A proxy: `http://host:port` or `socks5://host:port`, with a name and password if it needs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proxy {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
    /// The hosts it is not used for ([`no_proxy_list`]).
    pub no_proxy: Vec<String>,
}

/// `%41` as the byte it stands for.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        if let Some(byte) = hex {
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A proxy as written; a variable's value (`bare`) may leave out `http://`. `None` when it is none of these: no
/// port, another scheme, a path or a query.
pub fn parse_proxy(value: &str, bare: bool) -> Option<Proxy> {
    let text = value.trim();
    if text.is_empty() || text.len() > 2048 || text.chars().any(char::is_whitespace) {
        return None;
    }
    let (scheme, rest) = match text.split_once("://") {
        Some((scheme, rest)) => (scheme.to_lowercase(), rest),
        None if bare => ("http".to_owned(), text),
        None => return None,
    };
    let scheme = match scheme.as_str() {
        "http" => ProxyScheme::Http,
        "socks5" | "socks5h" => ProxyScheme::Socks5,
        _ => return None,
    };
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    if rest.contains(['/', '?', '#']) {
        return None;
    }
    let (login, address) = match rest.rsplit_once('@') {
        Some((login, address)) => (Some(login), address),
        None => (None, rest),
    };
    let (host, port) = address.rsplit_once(':')?;
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    if host.is_empty() {
        return None;
    }
    let (user, pass) = match login.filter(|l| !l.is_empty()) {
        Some(login) => {
            let (user, pass) = login.split_once(':').unwrap_or((login, ""));
            (Some(percent_decoded(user)), Some(percent_decoded(pass)))
        }
        None => (None, None),
    };
    Some(Proxy {
        scheme,
        host: host.to_owned(),
        port,
        user,
        pass,
        no_proxy: Vec::new(),
    })
}

/// A proxy as Spectrum shows it, its name and password masked.
pub fn proxy_text(p: &Proxy) -> String {
    let scheme = match p.scheme {
        ProxyScheme::Http => "http",
        ProxyScheme::Socks5 => "socks5",
    };
    let login = if p.user.is_some() { "•••@" } else { "" };
    let host = if p.host.contains(':') {
        format!("[{}]", p.host)
    } else {
        p.host.clone()
    };
    format!("{scheme}://{login}{host}:{}", p.port)
}

/// The hosts a proxy is not used for, from `NO_PROXY` or the system's exceptions: names, .names and *.names.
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

/// Whether `host` is one the proxy is not used for.
pub fn bypasses(host: &str, list: &[String]) -> bool {
    list.iter().any(|entry| {
        let name = entry
            .strip_prefix("*.")
            .or_else(|| entry.strip_prefix('.'))
            .unwrap_or(entry);
        entry == "*" || host == name || host.ends_with(&format!(".{name}"))
    })
}

async fn read_some(socket: &mut TcpStream, got: &mut Vec<u8>) -> Result<(), String> {
    let mut chunk = [0u8; 1024];
    match socket.read(&mut chunk).await {
        Ok(n) if n > 0 => got.extend_from_slice(&chunk[..n]),
        _ => return Err("The proxy closed the connection.".into()),
    }
    if got.len() > 16384 {
        return Err("The proxy’s answer was too long.".into());
    }
    Ok(())
}

/// Reads until `got` holds `n` bytes.
async fn need(socket: &mut TcpStream, got: &mut Vec<u8>, n: usize) -> Result<(), String> {
    while got.len() < n {
        read_some(socket, got).await?;
    }
    Ok(())
}

async fn send(socket: &mut TcpStream, bytes: &[u8]) -> Result<(), String> {
    socket
        .write_all(bytes)
        .await
        .map_err(|e| format!("The proxy could not be reached ({e})."))
}

async fn http_connect(
    socket: &mut TcpStream,
    proxy: &Proxy,
    host: &str,
    port: u16,
) -> Result<(), String> {
    let auth = proxy.user.as_ref().map_or(String::new(), |user| {
        let login = format!("{user}:{}", proxy.pass.as_deref().unwrap_or_default());
        let encoded = base64::engine::general_purpose::STANDARD.encode(login);
        format!("Proxy-Authorization: Basic {encoded}\r\n")
    });
    let request = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n{auth}\r\n");
    send(socket, request.as_bytes()).await?;
    // a byte at a time past the head would be the tunnel's: the head is read exactly
    let mut got = Vec::new();
    while !got.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        match socket.read(&mut byte).await {
            Ok(1) => got.push(byte[0]),
            _ => return Err("The proxy closed the connection.".into()),
        }
        if got.len() > 16384 {
            return Err("The proxy’s answer was too long.".into());
        }
    }
    let head = String::from_utf8_lossy(&got);
    let status = head
        .strip_prefix("HTTP/1.")
        .and_then(|rest| rest.get(2..5))
        .and_then(|code| code.parse::<u16>().ok());
    match status {
        Some(200) => Ok(()),
        Some(code) => Err(format!("The proxy refused the connection ({code}).")),
        None => Err("The proxy refused the connection.".into()),
    }
}

async fn socks5_connect(
    socket: &mut TcpStream,
    proxy: &Proxy,
    host: &str,
    port: u16,
) -> Result<(), String> {
    let name = host.as_bytes();
    let Ok(name_len) = u8::try_from(name.len()) else {
        return Err("That host name is too long for the proxy.".into());
    };
    let greeting: &[u8] = if proxy.user.is_some() {
        &[5, 2, 0, 2]
    } else {
        &[5, 1, 0]
    };
    send(socket, greeting).await?;
    // the method it chose, its answer to the name and password, then to the connection
    let mut got = Vec::new();
    need(socket, &mut got, 2).await?;
    match (got[1], &proxy.user) {
        (0, _) => {}
        (2, Some(user)) => {
            let pass = proxy.pass.as_deref().unwrap_or_default();
            let (Ok(user_len), Ok(pass_len)) = (u8::try_from(user.len()), u8::try_from(pass.len()))
            else {
                return Err("The proxy’s name or password is too long.".into());
            };
            let mut login = vec![1, user_len];
            login.extend_from_slice(user.as_bytes());
            login.push(pass_len);
            login.extend_from_slice(pass.as_bytes());
            send(socket, &login).await?;
            got.clear();
            need(socket, &mut got, 2).await?;
            if got[1] != 0 {
                return Err("The proxy refused the name and password.".into());
            }
        }
        _ => return Err("The proxy wants a sign-in Spectrum does not have.".into()),
    }
    let mut request = vec![5, 1, 0, 3, name_len];
    request.extend_from_slice(name);
    request.extend_from_slice(&port.to_be_bytes());
    send(socket, &request).await?;
    got.clear();
    need(socket, &mut got, 5).await?;
    if got[1] != 0 {
        return Err(format!(
            "The proxy refused the connection (SOCKS {}).",
            got[1]
        ));
    }
    let length = 6 + match got[3] {
        1 => 4,
        4 => 16,
        _ => 1 + usize::from(got[4]),
    };
    // the answer is read exactly, so nothing of the tunnel is taken with it
    let mut rest = vec![0u8; length.saturating_sub(got.len())];
    socket
        .read_exact(&mut rest)
        .await
        .map(|_| ())
        .map_err(|_| "The proxy closed the connection.".to_owned())
}

/// A tunnel to host:port through the user's proxy: HTTP CONNECT for an `http://` proxy, SOCKS5 CONNECT for a
/// `socks5://` one, the name given to the proxy to look up. The error is words for the user.
pub async fn through_proxy(proxy: &Proxy, host: &str, port: u16) -> Result<TcpStream, String> {
    let tunnel = async {
        let mut socket = TcpStream::connect((proxy.host.as_str(), proxy.port))
            .await
            .map_err(|e| format!("The proxy could not be reached ({e})."))?;
        match proxy.scheme {
            ProxyScheme::Http => http_connect(&mut socket, proxy, host, port).await?,
            ProxyScheme::Socks5 => socks5_connect(&mut socket, proxy, host, port).await?,
        }
        Ok(socket)
    };
    tokio::time::timeout(Duration::from_secs(15), tunnel)
        .await
        .unwrap_or_else(|_| Err("The proxy did not answer.".into()))
}
