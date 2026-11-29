//! 2.8's `agent-network.test.js` and the gate's part of `network-proxy.test.js`.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::*;

/// A TLS `ClientHello` naming `host` (none when empty), with another extension before the name.
pub(crate) fn client_hello(host: &str) -> Vec<u8> {
    let be = |n: usize| u16::try_from(n).unwrap().to_be_bytes();
    let name = host.as_bytes();
    let mut extensions = vec![0, 10, 0, 2, 0, 29];
    if !host.is_empty() {
        extensions.extend([0, 0]);
        extensions.extend(be(name.len() + 5));
        extensions.extend(be(name.len() + 3));
        extensions.push(0);
        extensions.extend(be(name.len()));
        extensions.extend(name);
    }
    let mut body = vec![3, 3];
    body.extend([7u8; 32]);
    body.extend([0, 0, 2, 0x13, 0x01, 1, 0]);
    body.extend(be(extensions.len()));
    body.extend(extensions);
    let mut hello = vec![0x16, 3, 1];
    hello.extend(be(body.len() + 4));
    hello.extend([1, 0]);
    hello.extend(be(body.len()));
    hello.extend(body);
    hello
}

#[test]
fn a_host_is_a_name_as_typed_or_pasted_and_a_list_matches_a_name_or_everything_below_one() {
    for (typed, host) in [
        ("api.example.com", "api.example.com"),
        ("  API.Example.COM. ", "api.example.com"),
        ("https://api.example.com/v1/chat?x=1#top", "api.example.com"),
        ("api.example.com:443", "api.example.com"),
        ("*.example.com", "*.example.com"),
        ("xn--bcher-kva.example", "xn--bcher-kva.example"),
    ] {
        assert_eq!(clean_host(typed).as_deref(), Some(host), "{typed}");
    }
    for bad in [
        "",
        "localhost",
        "127.0.0.1",
        "10.0.0.1:8080",
        "[::1]",
        "example",
        "*",
        "*.com",
        "a..b.com",
        "-a.example.com",
        "a-.example.com",
        "exa mple.com",
        "example.c",
        "*.*.example.com",
        "é.example.com",
    ] {
        assert_eq!(clean_host(bad), None, "{bad}");
    }
    assert_eq!(clean_host(&format!("{}.com", "a".repeat(64))), None);
    let many: Vec<String> = (0..150).map(|i| format!("h{i}.example.com")).collect();
    assert_eq!(clean_hosts(&many).len(), 100);
    assert_eq!(
        clean_hosts(&["a.example.com", "nope", "A.example.com"]),
        ["a.example.com"]
    );

    let list = ["api.example.com", "*.cdn.example.org"];
    assert!(host_allowed("api.example.com", &list));
    assert!(host_allowed("eu.cdn.example.org", &list));
    assert!(host_allowed("a.b.cdn.example.org", &list));
    assert!(!host_allowed("cdn.example.org", &list));
    assert!(!host_allowed("evilcdn.example.org", &list));
    assert!(!host_allowed("api.example.com.evil.net", &list));
    assert!(!host_allowed("example.com", &list));
    assert_eq!(tool_hosts().len(), 12);
    assert_eq!(clean_hosts(&tool_hosts()), tool_hosts());
}

#[test]
fn an_address_of_this_computer_is_never_a_way_out() {
    for own in [
        "127.0.0.1",
        "127.8.9.1",
        "0.0.0.0",
        "0.1.2.3",
        "::1",
        "::",
        "::ffff:127.0.0.1",
    ] {
        assert!(this_computer(own.parse::<IpAddr>().unwrap()), "{own}");
    }
    // the address this computer goes out by, when it has a network
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0")
        && socket.connect("192.0.2.1:9").is_ok()
        && let Ok(local) = socket.local_addr()
        && !local.ip().is_unspecified()
    {
        assert!(this_computer(local.ip()), "{local}");
    }
    for other in [
        "192.0.2.1",
        "203.0.113.9",
        "2001:db8::1",
        "::ffff:192.0.2.1",
    ] {
        assert!(!this_computer(other.parse::<IpAddr>().unwrap()), "{other}");
    }
}

#[test]
fn the_host_a_tls_hello_names_is_read_whole_or_in_pieces_and_other_bytes_are_not_one() {
    let hello = client_hello("Api.Example.com");
    assert_eq!(hello_name(&hello), Hello::Name("api.example.com".into()));
    for cut in 0..hello.len() {
        assert_eq!(hello_name(&hello[..cut]), Hello::More, "{cut} bytes");
    }
    let mut more = hello.clone();
    more.extend(b"what follows the hello");
    assert_eq!(hello_name(&more), Hello::Name("api.example.com".into()));
    assert_eq!(hello_name(&client_hello("")), Hello::Name(String::new()));
    assert_eq!(
        hello_name(b"GET / HTTP/1.1\r\nHost: api.example.com\r\n\r\n"),
        Hello::Not
    );
    assert_eq!(hello_name(b"SSH-2.0-OpenSSH_9.6\r\n"), Hello::Not);
    // a record that is no ClientHello, and one whose lengths lie
    let mut other = hello.clone();
    other[5] = 2;
    assert_eq!(hello_name(&other), Hello::Not);
    let mut lying = hello.clone();
    lying[43] = 255;
    assert_eq!(hello_name(&lying), Hello::Not);
    let mut long = hello;
    long[6] = 1;
    assert_eq!(hello_name(&long), Hello::Not);
}

/// A server on this computer that sends back what it is sent.
async fn echo() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut r, mut w) = socket.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    port
}

/// Asks the gate for a tunnel; the status line and the rest of what it answered.
async fn connect(gate: u16, request: &str) -> (String, TcpStream) {
    let mut socket = TcpStream::connect(("127.0.0.1", gate)).await.unwrap();
    socket.write_all(request.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    while !got.windows(4).any(|w| w == b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        if socket.read(&mut byte).await.unwrap_or(0) == 0 {
            break;
        }
        got.push(byte[0]);
    }
    let status = String::from_utf8_lossy(&got)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned();
    (status, socket)
}

async fn tunnel(gate: u16, host: &str, port: u16) -> (String, TcpStream) {
    connect(
        gate,
        &format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n"),
    )
    .await
}

/// What comes back through a tunnel after `sent`, or nothing when the gate closed it.
async fn echoed(socket: &mut TcpStream, sent: &[u8]) -> Vec<u8> {
    socket.write_all(sent).await.unwrap();
    let mut back = vec![0u8; sent.len()];
    let read = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        socket.read_exact(&mut back),
    )
    .await;
    if matches!(read, Ok(Ok(_))) {
        back
    } else {
        Vec::new()
    }
}

async fn rest(mut socket: TcpStream) -> String {
    let mut text = String::new();
    let _ = socket.read_to_string(&mut text).await;
    text
}

#[tokio::test]
async fn the_gate_opens_a_tunnel_to_a_listed_host_on_port_443_only_and_only_for_a_hello_that_names_it()
 {
    let upstream = echo().await;
    let refused = Arc::new(Mutex::new(Vec::new()));
    let seen = refused.clone();
    let allowed = Arc::new(Mutex::new(vec![
        "api.example.com".to_owned(),
        "*.cdn.example.org".to_owned(),
    ]));
    let list = allowed.clone();
    let gate = open_gate(GateOptions {
        hosts: Some(Arc::new(move || list.lock().unwrap().clone())),
        on_refused: Some(Arc::new(move |host| {
            seen.lock().unwrap().push(host.to_owned());
        })),
        proxy: None,
        stand_ins: HashMap::from([
            ("api.example.com".to_owned(), upstream),
            ("eu.cdn.example.org".to_owned(), upstream),
            ("later.example.net".to_owned(), upstream),
        ]),
    })
    .await
    .unwrap();
    let port = gate.port();

    // a listed host, and one below a listed name: the hello goes through and the answer comes back
    for host in ["api.example.com", "eu.cdn.example.org"] {
        let (status, mut socket) = tunnel(port, host, 443).await;
        assert_eq!(status, "HTTP/1.1 200 Connection Established", "{host}");
        let mut sent = client_hello(host);
        sent.extend(b"application data");
        assert_eq!(echoed(&mut socket, &sent).await, sent, "{host}");
    }
    // the hello in pieces
    let (_, mut socket) = tunnel(port, "API.example.com", 443).await;
    let hello = client_hello("api.example.com");
    socket.write_all(&hello[..20]).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(
        echoed(&mut socket, &hello[20..]).await.len(),
        hello.len() - 20
    );

    // a host off the list is refused, told once to the caller, and never looked up
    let (status, socket) = tunnel(port, "evil.example.net", 443).await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
    assert!(
        rest(socket)
            .await
            .contains("does not let this program reach that host")
    );
    assert_eq!(*refused.lock().unwrap(), ["evil.example.net"]);
    // another port, an address, this computer by name, a wildcard: refused whatever the list says
    for (host, port_asked) in [
        ("api.example.com", 80),
        ("api.example.com", 8443),
        ("127.0.0.1", 443),
        ("localhost", 443),
        ("[::1]", 443),
        ("*.cdn.example.org", 443),
    ] {
        let (status, socket) = tunnel(port, host, port_asked).await;
        assert_eq!(status, "HTTP/1.1 403 Forbidden", "{host}:{port_asked}");
        assert!(
            rest(socket).await.contains("a named host on port 443 only"),
            "{host}"
        );
    }
    assert_eq!(refused.lock().unwrap().len(), 1);
    // plain HTTP through the gate
    let (status, socket) = connect(
        port,
        "GET http://api.example.com/ HTTP/1.1\r\nHost: api.example.com\r\n\r\n",
    )
    .await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
    assert!(rest(socket).await.contains("allows HTTPS only"));

    // a tunnel carries only TLS to the host it was opened for: another name, no name, or bytes that are no hello
    for first in [
        client_hello("evil.example.net"),
        client_hello(""),
        b"GET / HTTP/1.1\r\n\r\n".to_vec(),
    ] {
        let (status, mut socket) = tunnel(port, "api.example.com", 443).await;
        assert_eq!(status, "HTTP/1.1 200 Connection Established");
        assert_eq!(echoed(&mut socket, &first).await, b"");
    }
    // a host the user allows works at the next connection
    let (status, _) = tunnel(port, "later.example.net", 443).await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
    allowed.lock().unwrap().push("later.example.net".to_owned());
    let (status, _) = tunnel(port, "later.example.net", 443).await;
    assert_eq!(status, "HTTP/1.1 200 Connection Established");
    assert!(gate.asked() >= 12);

    // closed, the port answers no more
    gate.close();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
}

#[test]
fn what_tells_a_program_of_the_gate() {
    let env: HashMap<String, String> = proxy_env(41234).into_iter().collect();
    for name in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        assert_eq!(env[name], "http://127.0.0.1:41234");
    }
    assert_eq!(env["NO_PROXY"], "localhost,127.0.0.1,::1");
    assert_eq!(env["no_proxy"], env["NO_PROXY"]);
    assert_eq!(env["NODE_USE_ENV_PROXY"], "1");
}

#[test]
fn a_proxy_is_written_http_or_socks5_with_a_port_and_its_name_and_password_are_never_shown() {
    let p = parse_proxy("http://proxy.corp.example:8080", false).unwrap();
    assert_eq!(
        (p.scheme, p.host.as_str(), p.port, p.user.clone()),
        (ProxyScheme::Http, "proxy.corp.example", 8080, None)
    );
    let p = parse_proxy(" socks5h://me:p%40ss@127.0.0.1:1080/ ", false).unwrap();
    assert_eq!(
        (p.scheme, p.host.as_str(), p.port),
        (ProxyScheme::Socks5, "127.0.0.1", 1080)
    );
    assert_eq!(
        (p.user.as_deref(), p.pass.as_deref()),
        (Some("me"), Some("p@ss"))
    );
    assert_eq!(proxy_text(&p), "socks5://•••@127.0.0.1:1080");
    assert_eq!(
        proxy_text(&parse_proxy("http://[::1]:3128", false).unwrap()),
        "http://[::1]:3128"
    );
    assert_eq!(
        parse_proxy("proxy.example:3128", true).unwrap().host,
        "proxy.example"
    );
    for bad in [
        "",
        "proxy.example:3128",
        "http://proxy.example",
        "https://proxy.example:443",
        "ftp://x:21",
        "http://proxy.example:0",
        "http://proxy.example:99999",
        "http://proxy.example:8080/path",
        "http://proxy.example:8080?x=1",
        "http://pro xy:8080",
        "http://:8080",
    ] {
        assert_eq!(parse_proxy(bad, false), None, "{bad}");
    }
    let list = no_proxy_list("localhost, .corp.example  *.intra.example:8080,,10.0.0.1");
    assert_eq!(
        list,
        ["localhost", ".corp.example", "*.intra.example", "10.0.0.1"]
    );
    assert!(bypasses("git.corp.example", &list));
    assert!(bypasses("corp.example", &list));
    assert!(bypasses("a.intra.example", &list));
    assert!(!bypasses("corp.example.org", &list));
    assert!(!bypasses("notcorp.example", &list));
    assert!(bypasses("anything.example", &["*".to_owned()]));
}

/// A proxy on this computer that tunnels everything to `upstream`, asking for `login` when given, and says
/// what it was asked for.
async fn fake_proxy(
    socks: bool,
    login: Option<(&'static str, &'static str)>,
    upstream: u16,
) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let log = log.clone();
            tokio::spawn(async move {
                let target = if socks {
                    let mut head = [0u8; 2];
                    client.read_exact(&mut head).await.ok()?;
                    let mut methods = vec![0u8; usize::from(head[1])];
                    client.read_exact(&mut methods).await.ok()?;
                    if let Some((user, pass)) = login {
                        client.write_all(&[5, 2]).await.ok()?;
                        let mut b = [0u8; 2];
                        client.read_exact(&mut b).await.ok()?;
                        let mut name = vec![0u8; usize::from(b[1])];
                        client.read_exact(&mut name).await.ok()?;
                        client.read_exact(&mut b[..1]).await.ok()?;
                        let mut word = vec![0u8; usize::from(b[0])];
                        client.read_exact(&mut word).await.ok()?;
                        let ok = name == user.as_bytes() && word == pass.as_bytes();
                        client.write_all(&[1, u8::from(!ok)]).await.ok()?;
                    } else {
                        client.write_all(&[5, 0]).await.ok()?;
                    }
                    let mut request = [0u8; 5];
                    client.read_exact(&mut request).await.ok()?;
                    let mut name = vec![0u8; usize::from(request[4]) + 2];
                    client.read_exact(&mut name).await.ok()?;
                    client
                        .write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
                        .await
                        .ok()?;
                    let port = u16::from_be_bytes([name[name.len() - 2], name[name.len() - 1]]);
                    format!(
                        "{}:{port}",
                        String::from_utf8_lossy(&name[..name.len() - 2])
                    )
                } else {
                    let mut got = Vec::new();
                    while !got.ends_with(b"\r\n\r\n") {
                        let mut byte = [0u8; 1];
                        client.read_exact(&mut byte).await.ok()?;
                        got.push(byte[0]);
                    }
                    let head = String::from_utf8_lossy(&got).into_owned();
                    let wanted = login.map(|(user, pass)| {
                        use base64::Engine;
                        format!(
                            "Proxy-Authorization: Basic {}",
                            base64::engine::general_purpose::STANDARD
                                .encode(format!("{user}:{pass}"))
                        )
                    });
                    if wanted.is_some_and(|line| !head.contains(&line)) {
                        client
                            .write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
                            .await
                            .ok()?;
                        return None;
                    }
                    client
                        .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                        .await
                        .ok()?;
                    head.split(' ').nth(1)?.to_owned()
                };
                log.lock().unwrap().push(target);
                let mut onward = TcpStream::connect(("127.0.0.1", upstream)).await.ok()?;
                tokio::io::copy_bidirectional(&mut client, &mut onward)
                    .await
                    .ok()?;
                Some(())
            });
        }
    });
    (port, asked)
}

#[tokio::test]
async fn a_tunnel_through_an_http_or_a_socks5_proxy_with_a_name_and_password_to_a_name_only_the_proxy_knows()
 {
    let upstream = echo().await;
    for socks in [false, true] {
        for login in [None, Some(("me", "p@ss"))] {
            let (port, asked) = fake_proxy(socks, login, upstream).await;
            let scheme = if socks { "socks5" } else { "http" };
            let who = login.map_or(String::new(), |(u, _)| format!("{u}:p%40ss@"));
            let proxy = parse_proxy(&format!("{scheme}://{who}127.0.0.1:{port}"), false).unwrap();
            let mut socket = through_proxy(&proxy, "only.the.proxy.knows", 443)
                .await
                .unwrap();
            assert_eq!(echoed(&mut socket, b"through").await, b"through");
            assert_eq!(*asked.lock().unwrap(), ["only.the.proxy.knows:443"]);
            if login.is_some() {
                let wrong = Proxy {
                    pass: Some("wrong".into()),
                    ..proxy
                };
                let err = through_proxy(&wrong, "only.the.proxy.knows", 443)
                    .await
                    .unwrap_err();
                assert!(err.contains("refused"), "{err}");
            }
        }
    }
    let nowhere = parse_proxy("http://127.0.0.1:1", false).unwrap();
    assert!(
        through_proxy(&nowhere, "a.example.com", 443)
            .await
            .unwrap_err()
            .contains("could not be reached")
    );
}

#[tokio::test]
async fn the_gate_goes_on_through_the_proxy_for_a_listed_host_or_any_host_and_never_for_a_host_off_the_list()
 {
    let upstream = echo().await;
    let (proxy_port, asked) = fake_proxy(false, None, upstream).await;
    let proxy = move || {
        let mut p = parse_proxy(&format!("http://127.0.0.1:{proxy_port}"), false)?;
        p.no_proxy = vec![".direct.example".to_owned()];
        Some(p)
    };
    let listed = open_gate(GateOptions {
        hosts: Some(Arc::new(|| {
            vec!["api.example.com".to_owned(), "*.direct.example".to_owned()]
        })),
        proxy: Some(Arc::new(proxy)),
        stand_ins: HashMap::from([("a.direct.example".to_owned(), upstream)]),
        ..GateOptions::default()
    })
    .await
    .unwrap();
    let (status, mut socket) = tunnel(listed.port(), "api.example.com", 443).await;
    assert_eq!(status, "HTTP/1.1 200 Connection Established");
    let hello = client_hello("api.example.com");
    assert_eq!(echoed(&mut socket, &hello).await, hello);
    // off the list: refused here, the proxy never asked
    let (status, _) = tunnel(listed.port(), "evil.example.net", 443).await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
    // one of the proxy's exceptions goes straight there
    let (status, mut socket) = tunnel(listed.port(), "a.direct.example", 443).await;
    assert_eq!(status, "HTTP/1.1 200 Connection Established");
    let hello = client_hello("a.direct.example");
    assert_eq!(echoed(&mut socket, &hello).await, hello);
    assert_eq!(*asked.lock().unwrap(), ["api.example.com:443"]);
    // and only for a hello that names it
    let (_, mut socket) = tunnel(listed.port(), "api.example.com", 443).await;
    assert_eq!(
        echoed(&mut socket, &client_hello("other.example.com")).await,
        b""
    );

    // an agent on Any host that goes through the proxy: any public name, this computer still refused
    let any = open_gate(GateOptions {
        proxy: Some(Arc::new(proxy)),
        ..GateOptions::default()
    })
    .await
    .unwrap();
    let (status, _) = tunnel(any.port(), "anything.example.net", 443).await;
    assert_eq!(status, "HTTP/1.1 200 Connection Established");
    let (status, _) = tunnel(any.port(), "localhost", 443).await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
}
