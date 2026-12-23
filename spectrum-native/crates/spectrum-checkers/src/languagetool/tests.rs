use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::mask;

/// What LanguageTool reads (text, and markup as read) and what is sent (text, and markup as is).
fn reads(items: &[Item]) -> String {
    items
        .iter()
        .map(|i| match i {
            Item::Text { text } => text.as_str(),
            Item::Markup { interpret_as, .. } => interpret_as,
        })
        .collect()
}

fn sent(items: &[Item]) -> String {
    items
        .iter()
        .map(|i| match i {
            Item::Text { text } => text.as_str(),
            Item::Markup { markup, .. } => markup,
        })
        .collect()
}

#[test]
fn the_annotation_sends_no_latex() {
    let tex = r"Some bread \cite{key}. With $x^2$ values and \LaTeX{} here.";
    let prose = mask(tex, DocKind::Latex);
    let items = annotate(tex, &prose, 0..tex.len());
    assert_eq!(reads(&items), "Some bread. With x values and LaTeX here.");
    assert_eq!(
        units(&sent(&items)),
        units(tex),
        "each item as long as the source it stands for"
    );
    let data = sent(&items);
    assert!(
        !data.contains(['\\', '$', '^', '{', '}'])
            && !data.contains("cite")
            && !data.contains("key")
    );
}

#[test]
fn runs_go_in_parts_of_at_most_20000_units_cut_at_the_end_of_a_run() {
    let para = format!("{}\n\n", "Ein Satz mit Wörtern. ".repeat(45));
    let text = para.repeat(50);
    let runs: Vec<Range<usize>> = (0..50)
        .map(|k| k * para.len()..(k + 1) * para.len() - 2)
        .collect();
    let chunks = parts(&text, &text, &runs, PART_UNITS);
    assert_eq!(chunks.len(), 3);
    assert!(chunks.iter().all(|c| c.units <= PART_UNITS));
    assert_eq!(chunks.iter().map(|c| c.table.len()).sum::<usize>(), 50);
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

type Handler = Arc<dyn Fn(&HashMap<String, String>) -> (u16, String) + Send + Sync>;

/// A stand-in LanguageTool on 127.0.0.1 answering each form with `handler`; the forms it got.
async fn serve(handler: Handler) -> (String, Arc<Mutex<Vec<HashMap<String, String>>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let forms = Arc::new(Mutex::new(Vec::new()));
    let seen = forms.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut buf = Vec::new();
            let mut chunk = vec![0u8; 65536];
            let body = loop {
                let n = socket.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).into_owned();
                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text[..end]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + length {
                        break String::from_utf8(buf[end + 4..end + 4 + length].to_vec()).unwrap();
                    }
                }
                if n == 0 {
                    break String::new();
                }
            };
            let form: HashMap<String, String> = body
                .split('&')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (decode(k), decode(v)))
                .collect();
            let (status, answer) = handler(&form);
            seen.lock().unwrap().push(form);
            let response = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    (address, forms)
}

/// Matches for `teh` and `das das` in what was sent, in UTF-16 offsets as Java gives them.
fn fake_languagetool(form: &HashMap<String, String>) -> (u16, String) {
    let data: serde_json::Value = serde_json::from_str(&form["data"]).unwrap();
    let text: String = data["annotation"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            i.get("text")
                .or_else(|| i.get("markup"))
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    let mut matches = Vec::new();
    for needle in ["teh", "das das"] {
        for (at, _) in text.match_indices(needle) {
            matches.push(serde_json::json!({
                "offset": units(&text[..at]), "length": units(needle), "message": "Wrong.",
                "replacements": [{ "value": "the" }], "rule": { "id": "TEST_RULE" }
            }));
        }
    }
    (200, serde_json::json!({ "matches": matches }).to_string())
}

#[tokio::test]
async fn a_check_sends_its_fields_and_maps_each_match_back_into_the_file() {
    let (server, forms) = serve(Arc::new(fake_languagetool)).await;
    let source =
        "Das ist das das Haus 😀 und teh Ende.\r\n\r\n% Kommentar teh\r\nNoch \\cite{x}. das das";
    let lt = LanguageTool::new(&server);
    let options = LanguageToolOptions {
        language: "de-DE".into(),
        disabled_rules: vec!["A".into(), "B".into()],
        spelt: true,
        style: false,
        runs: None,
    };
    let report = lt
        .check(source, DocKind::Latex, &options, &AtomicBool::new(false))
        .await;
    assert_eq!(report.failure, None);
    let found: Vec<&str> = report
        .lints
        .iter()
        .map(|l| &source[l.range.clone()])
        .collect();
    assert_eq!(found, ["das das", "teh", "das das"]);
    assert!(report.lints.iter().all(|l| l.fixable
        && l.rule == "TEST_RULE"
        && l.suggestions == [Fix::Replace("the".into())]));
    let form = forms.lock().unwrap()[0].clone();
    assert_eq!(
        (
            form["language"].as_str(),
            form["disabledRules"].as_str(),
            form["disabledCategories"].as_str()
        ),
        ("de-DE", "A,B", "TYPOS")
    );
    assert!(
        !form.contains_key("level"),
        "picky only with style suggestions"
    );
    assert!(!form["data"].contains("Kommentar") && !form["data"].contains("cite"));

    let picky = LanguageToolOptions {
        language: "de-DE".into(),
        style: true,
        ..LanguageToolOptions::default()
    };
    lt.check(source, DocKind::Latex, &picky, &AtomicBool::new(false))
        .await;
    let second = forms.lock().unwrap()[1].clone();
    assert_eq!(second.get("level").map(String::as_str), Some("picky"));
    assert!(!second.contains_key("disabledCategories"));
}

/// checkers-03: LanguageTool reads a formula as "x" too.
#[tokio::test]
async fn an_article_before_a_formula_is_left_alone() {
    let (server, _) = serve(Arc::new(|form| {
        let sent: serde_json::Value = serde_json::from_str(&form["data"]).unwrap();
        assert_eq!(sent["annotation"][0]["text"], "a ");
        let found = |offset: usize| {
            serde_json::json!({ "offset": offset, "length": 1, "message": "Use an.",
                "replacements": [{ "value": "an" }], "rule": { "id": "EN_A_VS_AN" } })
        };
        (
            200,
            serde_json::json!({ "matches": [found(0), found(15)] }).to_string(),
        )
    }))
    .await;
    let report = LanguageTool::new(&server)
        .check(
            "a $k$-mean and a apple",
            DocKind::Latex,
            &LanguageToolOptions::default(),
            &AtomicBool::new(false),
        )
        .await;
    let found: Vec<_> = report.lints.iter().map(|l| l.range.start).collect();
    assert_eq!(found, [15]);
}

#[tokio::test]
async fn cancelling_stops_between_parts_and_failures_keep_the_parts_done() {
    let text = format!("{}\n\n", "Wort ".repeat(3000)).repeat(3);
    let options = LanguageToolOptions {
        language: "de-DE".into(),
        ..LanguageToolOptions::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let (slow, forms) = serve(Arc::new(move |_| {
        flag.store(true, Ordering::Relaxed);
        (200, r#"{"matches":[]}"#.to_owned())
    }))
    .await;
    let report = LanguageTool::new(&slow)
        .check(&text, DocKind::Plain, &options, &cancel)
        .await;
    assert_eq!(
        (report.done, report.parts, forms.lock().unwrap().len()),
        (1, 3, 1)
    );
    assert!(report.cancelled());

    let calls = Arc::new(Mutex::new(0));
    let (flaky, _) = serve(Arc::new(move |_| {
        let mut n = calls.lock().unwrap();
        *n += 1;
        (
            200,
            if *n == 1 {
                r#"{"matches":[]}"#.to_owned()
            } else {
                "not json".to_owned()
            },
        )
    }))
    .await;
    let bad = LanguageTool::new(&flaky)
        .check(&text, DocKind::Plain, &options, &AtomicBool::new(false))
        .await;
    assert_eq!(
        (bad.done, bad.failure.as_deref()),
        (
            1,
            Some("LanguageTool gave an answer Spectrum couldn’t read.")
        )
    );

    let refused = LanguageTool::new("http://127.0.0.1:9")
        .check(&text, DocKind::Plain, &options, &AtomicBool::new(false))
        .await;
    assert_eq!((refused.done, refused.failure.is_some()), (0, true));

    let (broken, _) = serve(Arc::new(|_| (500, "broken".to_owned()))).await;
    let error = LanguageTool::new(&broken)
        .check(&text, DocKind::Plain, &options, &AtomicBool::new(false))
        .await;
    assert!(error.failure.unwrap().contains("500: broken"));
}

/// A stand-in for Java in `folder`: it writes its process id to `pid` and answers on the port it is given.
#[cfg(unix)]
fn stand_in_java(folder: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let java = folder.join("java");
    let script = "#!/bin/sh\necho $$ > pid\nfor a; do port=$a; done\nexec python3 -c 'import http.server,sys\n\
class H(http.server.BaseHTTPRequestHandler):\n  def do_GET(s): s.send_response(200); s.end_headers(); s.wfile.write(b\"[]\")\n  \
def log_message(*a): pass\nhttp.server.HTTPServer((\"127.0.0.1\", int(sys.argv[1])), H).serve_forever()' \"$port\"\n";
    std::fs::write(&java, script).unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    java
}

/// Whether the process of the stand-in in `folder` runs on, given two seconds to end.
#[cfg(unix)]
fn runs_on(folder: &std::path::Path) -> bool {
    let pid = std::fs::read_to_string(folder.join("pid")).unwrap();
    (0..40).all(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let ps = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid.trim()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&ps.stdout).trim().to_owned();
        !state.is_empty() && !state.starts_with('Z')
    })
}

/// checkers-02: quitting drops nothing, so the server is ended by hand, and only the one Spectrum started.
#[cfg(unix)]
#[tokio::test]
async fn quitting_ends_the_server_it_started_and_no_other() {
    let (ours, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let java = stand_in_java(ours.path());
    // a LanguageTool the user runs themselves
    let _own = tokio::process::Command::new(stand_in_java(theirs.path()))
        .args(["org.languagetool.server.HTTPServer", "--port", "0"])
        .current_dir(theirs.path())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let server = LocalServer::new();
    server.ensure(Some(&java), ours.path()).await.unwrap();
    let asked = std::time::Instant::now();
    server.end_for_quit();
    assert!(asked.elapsed() < std::time::Duration::from_millis(100));
    assert!(!runs_on(ours.path()), "Java runs on");
    // a check still under way can't start it again
    std::fs::remove_file(ours.path().join("pid")).unwrap();
    assert!(server.ensure(Some(&java), ours.path()).await.is_err());
    assert!(!ours.path().join("pid").exists());
    assert!(runs_on(theirs.path()), "the user's own server was ended");
}

/// Quitting while the server is still starting: it doesn't answer yet, and is ended all the same.
#[cfg(unix)]
#[tokio::test]
async fn quitting_ends_a_server_that_is_still_starting() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let java = dir.path().join("java");
    std::fs::write(&java, "#!/bin/sh\necho $$ > pid\nexec sleep 60\n").unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    let server = LocalServer::new();
    let (starting, folder) = (server.clone(), dir.path().to_path_buf());
    let start = tokio::spawn(async move { starting.ensure(Some(&java), &folder).await });
    while !std::fs::read_to_string(dir.path().join("pid")).is_ok_and(|p| p.ends_with('\n')) {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    server.end_for_quit();
    assert!(!runs_on(dir.path()), "Java runs on");
    assert!(start.await.unwrap().is_err());
}

/// Run by [`a_spectrum_that_is_killed_takes_the_server_with_it`] in a process of its own.
#[cfg(unix)]
#[tokio::test]
#[ignore = "kills its own process"]
async fn is_killed_with_the_server_running() {
    let Some(folder) = std::env::var_os("SPECTRUM_TEST_LT") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let server = LocalServer::new();
    server
        .ensure(Some(&stand_in_java(&folder)), &folder)
        .await
        .unwrap();
    // as Force Quit does
    let me = std::process::id().to_string();
    let _ = std::process::Command::new("kill")
        .args(["-9", &me])
        .status();
    std::thread::sleep(std::time::Duration::from_secs(10));
}

/// checkers-02: a crash and Force Quit run nothing of Spectrum's.
#[cfg(unix)]
#[test]
fn a_spectrum_that_is_killed_takes_the_server_with_it() {
    use std::os::unix::process::ExitStatusExt;

    let dir = tempfile::tempdir().unwrap();
    let ended = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "languagetool::tests::is_killed_with_the_server_running",
        ])
        .env("SPECTRUM_TEST_LT", dir.path())
        .status()
        .unwrap();
    assert_eq!(ended.signal(), Some(9));
    assert!(!runs_on(dir.path()), "Java runs on");
}
