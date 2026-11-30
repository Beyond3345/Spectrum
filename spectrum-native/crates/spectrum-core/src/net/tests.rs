use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;

use super::*;

fn paths() -> (tempfile::TempDir, AppPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::new(
        dir.path().join("data"),
        dir.path().join("l"),
        dir.path().join("p"),
    );
    (dir, paths)
}

#[test]
fn proxies_parse_as_2_8_takes_them() {
    let p = parse_proxy("http://name:p%40ss@proxy.corp:8080", false).unwrap();
    assert_eq!(p.scheme, ProxyScheme::Http);
    assert_eq!((p.host.as_str(), p.port), ("proxy.corp", 8080));
    assert_eq!(
        (p.user.as_deref(), p.pass.as_deref()),
        (Some("name"), Some("p@ss"))
    );
    assert_eq!(p.text(), "http://•••@proxy.corp:8080");
    assert_eq!(
        format!("{p:?}"),
        "http://•••@proxy.corp:8080",
        "never logged with its password"
    );

    let s = parse_proxy("socks5h://[::1]:7890", false).unwrap();
    assert_eq!((s.scheme, s.host.as_str()), (ProxyScheme::Socks5, "::1"));
    assert_eq!(s.text(), "socks5://[::1]:7890");

    assert!(
        parse_proxy("127.0.0.1:7890", false).is_none(),
        "the field wants a scheme"
    );
    assert_eq!(parse_proxy("127.0.0.1:7890", true).unwrap().port, 7890);
    for bad in [
        "",
        "https://p:1",
        "http://p:1/path",
        "http://p:1?q",
        "socks5://p",
        "ftp://p:21",
        "http://a b:1",
    ] {
        assert!(parse_proxy(bad, true).is_none(), "{bad}");
    }
}

#[test]
fn the_shell_prefers_https_then_all_then_http() {
    let vars = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    };
    let (p, no) = shell_proxy(&vars(&[
        ("http_proxy", "http://h:1"),
        ("ALL_PROXY", "socks5://a:2"),
        ("no_proxy", "Intranet.local:80, .corp"),
    ]))
    .unwrap();
    assert_eq!(p.host, "a");
    assert_eq!(no, ["intranet.local", ".corp"]);
    assert_eq!(
        shell_proxy(&vars(&[("https_proxy", "h:3")]))
            .unwrap()
            .0
            .port,
        3
    );
    assert!(shell_proxy(&vars(&[("HTTPS_PROXY", "nonsense:x")])).is_none());
}

#[test]
fn the_macs_network_settings_name_https_else_socks() {
    let scutil = "<dictionary> {
  ExceptionsList : <array> {
    0 : *.local
    1 : 169.254/16
  }
  FTPPassive : 1
  HTTPEnable : 1
  HTTPPort : 7890
  HTTPProxy : 127.0.0.1
  HTTPSEnable : 0
  HTTPSPort : 7890
  HTTPSProxy : 127.0.0.1
  ProxyAutoConfigEnable : 1
  SOCKSEnable : 1
  SOCKSPort : 7891
  SOCKSProxy : 127.0.0.1
}";
    let (p, no) = system_proxy(scutil).unwrap();
    assert_eq!((p.scheme, p.port), (ProxyScheme::Socks5, 7891));
    assert_eq!(no, ["*.local", "169.254/16"]);
    let https = scutil.replace("HTTPSEnable : 0", "HTTPSEnable : 1");
    assert_eq!(system_proxy(&https).unwrap().0.scheme, ProxyScheme::Http);
    assert!(
        system_proxy("<dictionary> {\n  HTTPEnable : 0\n}").is_none(),
        "PAC alone isn't read"
    );
}

#[test]
fn bypass_lists_match_names_and_below() {
    let list = no_proxy_list("example.com, .corp, *.local");
    assert!(bypasses("example.com", &list) && bypasses("a.example.com", &list));
    assert!(bypasses("x.corp", &list) && bypasses("printer.local", &list));
    assert!(!bypasses("notexample.com", &list));
    assert!(bypasses("anything", &["*".to_owned()]));
}

#[test]
fn the_typed_proxy_is_checked_and_kept_private() {
    let (_dir, paths) = paths();
    assert_eq!(typed_proxy(&paths).unwrap(), "");
    assert!(matches!(
        save_typed_proxy(&paths, "nonsense"),
        Err(CoreError::BadProxy)
    ));
    save_typed_proxy(&paths, " socks5://u:p@127.0.0.1:1080 ").unwrap();
    assert_eq!(typed_proxy(&paths).unwrap(), "socks5://u:p@127.0.0.1:1080");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(paths.network_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let found = discover(&paths).unwrap();
    assert_eq!(found.source, ProxySource::Typed);
    assert_eq!(found.server.port, 1080);
    save_typed_proxy(&paths, "").unwrap();
    assert_eq!(typed_proxy(&paths).unwrap(), "");
}

/// A stand-in HTTP proxy: answers each request itself and reports its request line and headers.
fn http_proxy() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            let _ = tx.send(head);
        }
    });
    (port, rx)
}

/// A stand-in SOCKS5 proxy (name and password `u`/`p`): reports the host asked for, then answers HTTP.
fn socks_proxy() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut s: TcpStream = listener.incoming().next().unwrap().unwrap();
        let mut buf = [0u8; 512];
        let n = s.read(&mut buf).unwrap();
        assert!(buf[..n].contains(&2), "offers name and password");
        s.write_all(&[5, 2]).unwrap();
        let n = s.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], &[1, 1, b'u', 1, b'p']);
        s.write_all(&[1, 0]).unwrap();
        let n = s.read(&mut buf).unwrap();
        // version, connect, reserved, a name (3), its length, the name, the port
        assert_eq!(&buf[..4], &[5, 1, 0, 3]);
        let len = usize::from(buf[4]);
        let host = String::from_utf8_lossy(&buf[5..5 + len]).into_owned();
        assert_eq!(n, 5 + len + 2);
        s.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).unwrap();
        let _ = s.read(&mut buf).unwrap();
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
            .unwrap();
        tx.send(host).unwrap();
    });
    (port, rx)
}

fn proxy(text: &str, no_proxy: &[&str]) -> Proxy {
    Proxy {
        server: parse_proxy(text, false).unwrap(),
        no_proxy: no_proxy.iter().map(|s| (*s).to_owned()).collect(),
        source: ProxySource::Typed,
    }
}

fn get(builder: reqwest::ClientBuilder, url: &str) -> String {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let client = builder.build().unwrap();
        client.get(url).send().await.unwrap().text().await.unwrap()
    })
}

#[test]
fn http_client_goes_through_the_proxy_in_use_with_its_password() {
    let (port, seen) = http_proxy();
    // made before the proxy was found, as the app's clients may be
    let shared = SharedClient::default();
    let before = shared.get();
    use_proxy(Some(proxy(
        &format!("http://name:secret@127.0.0.1:{port}"),
        &[],
    )));
    assert_eq!(current_proxy().unwrap().server.port, port);
    assert_eq!(get(http_client(), "http://example.test/hello"), "ok");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let shared_said = rt.block_on(async {
        let res = shared.get().get("http://example.test/shared").send().await;
        res.unwrap().text().await.unwrap()
    });
    use_proxy(None);
    drop(before);
    assert_eq!(shared_said, "ok");
    let head = seen.recv().unwrap();
    assert!(
        head.starts_with("GET http://example.test/hello HTTP/1.1"),
        "{head}"
    );
    // base64 of name:secret
    assert!(
        head.to_lowercase()
            .contains("proxy-authorization: basic bmftztpzzwnyzxq="),
        "{head}"
    );
    let head = seen.recv().unwrap();
    assert!(
        head.starts_with("GET http://example.test/shared HTTP/1.1"),
        "a shared client built again for the new proxy: {head}"
    );
}

#[test]
fn socks5_proxies_are_given_the_name_to_look_up() {
    let (port, seen) = socks_proxy();
    let p = proxy(&format!("socks5://u:p@127.0.0.1:{port}"), &[]);
    assert_eq!(
        get(client_builder(Some(&p)), "http://scholar.example/x"),
        "ok"
    );
    assert_eq!(seen.recv().unwrap(), "scholar.example");
}

#[test]
fn this_computer_and_the_bypass_list_connect_directly() {
    let (proxy_port, through_proxy) = http_proxy();
    let (direct_port, direct) = http_proxy();
    let p = proxy(&format!("http://127.0.0.1:{proxy_port}"), &["*.corp"]);
    get(
        client_builder(Some(&p)),
        &format!("http://127.0.0.1:{direct_port}/local"),
    );
    assert!(
        direct.recv().unwrap().starts_with("GET /local "),
        "not through the proxy"
    );
    assert!(through_proxy.try_recv().is_err());
}
