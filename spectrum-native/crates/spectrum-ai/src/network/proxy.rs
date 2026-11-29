//! The tunnel through the user's proxy, which the gate goes on through (2.8's `throughProxy`): for a network that
//! reaches the internet only through one (a company proxy, or a proxy app). The proxy itself, and how it is
//! found, is `spectrum_core::net`'s.

use std::time::Duration;

use base64::Engine;
use spectrum_core::net::{ProxyScheme, ProxyServer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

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
    proxy: &ProxyServer,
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
    proxy: &ProxyServer,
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
pub async fn through_proxy(
    proxy: &ProxyServer,
    host: &str,
    port: u16,
) -> Result<TcpStream, String> {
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
