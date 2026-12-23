use std::collections::HashMap;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::catalogue::{
    Catalogue, DictionaryFiles, DictionaryState, Download, Pinned, Spelling, dictionary_state,
};

fn sha(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// A file server on 127.0.0.1 for `files` by path.
async fn serve(files: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).into_owned();
            let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
            let (status, body) = files
                .get(&path)
                .map_or((404, Vec::new()), |b| (200, b.clone()));
            let head = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(&body).await;
        }
    });
    base
}

const AFF: &[u8] = b"SET UTF-8\nTRY abc\n";
const DIC: &[u8] = "3\nhello\nworld\nmañana\n".as_bytes();

fn entry(base: &str, dic_sha: &str, self_test: &[&str]) -> LanguageEntry {
    let pin = |name: &str, bytes: &[u8], sha: String| {
        Pinned(format!("{base}/{name}"), sha, bytes.len() as u64)
    };
    LanguageEntry {
        tag: "xx".into(),
        babel: Vec::new(),
        harper: None,
        language_tool: None,
        script: Some("Latin".into()),
        word_chars: String::new(),
        spelling: Some(Spelling::Download(Box::new(Download {
            source: "test".into(),
            commit: "abc".into(),
            files: DictionaryFiles {
                aff: pin("x.aff", AFF, sha(AFF)),
                dic: pin("x.dic", DIC, dic_sha.to_owned()),
                licence: pin("LICENSE", b"MIT", sha(b"MIT")),
            },
            encoding: "UTF-8".into(),
            licence: "MIT".into(),
            self_test: self_test.iter().map(|w| (*w).to_owned()).collect(),
        }))),
    }
}

async fn dictionary_server() -> String {
    serve(HashMap::from([
        ("/x.aff".to_owned(), AFF.to_vec()),
        ("/x.dic".to_owned(), DIC.to_vec()),
        ("/LICENSE".to_owned(), b"MIT".to_vec()),
    ]))
    .await
}

#[tokio::test]
async fn a_dictionary_installs_only_after_its_checksums_and_self_test() {
    let data = tempfile::tempdir().unwrap();
    let base = dictionary_server().await;
    let cancel = CancelToken::new();

    let tampered = entry(&base, &"0".repeat(64), &["hello"]);
    let err = install_dictionary(data.path(), &tampered, &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("checksum"), "{err}");
    let failing = entry(&base, &sha(DIC), &["hello", "nope"]);
    let err = install_dictionary(data.path(), &failing, &cancel)
        .await
        .unwrap_err();
    assert!(matches!(err, InstallError::SelfTest(_)), "{err}");
    // nothing left behind by either
    let left: Vec<_> = std::fs::read_dir(downloads_dir(data.path()))
        .unwrap()
        .flatten()
        .collect();
    assert!(left.is_empty(), "{left:?}");

    let good = entry(&base, &sha(DIC), &["hello", "mañana"]);
    assert_eq!(
        dictionary_state(data.path(), &good),
        DictionaryState::Available
    );
    install_dictionary(data.path(), &good, &cancel)
        .await
        .unwrap();
    assert_eq!(
        dictionary_state(data.path(), &good),
        DictionaryState::Downloaded
    );
    let speller = open_dictionary(data.path(), "xx", None).unwrap();
    assert!(speller.is_correct("world") && !speller.is_correct("wrold"));
    // a second install replaces the first in place
    install_dictionary(data.path(), &good, &cancel)
        .await
        .unwrap();
    assert_eq!(
        dictionary_state(data.path(), &good),
        DictionaryState::Downloaded
    );
    assert_eq!(
        prune_dictionaries(data.path(), &["xx".into()]),
        Vec::<String>::new()
    );
    assert_eq!(prune_dictionaries(data.path(), &[]), ["xx"]);
    assert!(Catalogue::bundled().entry("xx").is_none());
}

#[tokio::test]
async fn a_cancelled_download_installs_nothing() {
    let data = tempfile::tempdir().unwrap();
    let base = dictionary_server().await;
    let cancel = CancelToken::new();
    cancel.cancel();
    let good = entry(&base, &sha(DIC), &["hello"]);
    let err = install_dictionary(data.path(), &good, &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("stopped"), "{err}");
    assert_eq!(
        dictionary_state(data.path(), &good),
        DictionaryState::Available
    );
}

/// checkers-13, from the 3.1 audit.
#[test]
fn removing_unused_dictionaries_leaves_a_download_under_way_alone() {
    let data = tempfile::tempdir().unwrap();
    let root = downloads_dir(data.path());
    let running = Part(root.join(format!("de.part-{}", unique())));
    // what a run of Spectrum that has ended left behind
    let stale = root.join("fr.part-1-abc");
    for folder in [&running.0, &stale, &root.join("it"), &root.join("pt-PT")] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("dictionary.aff"), "SET UTF-8\n").unwrap();
    }
    assert_eq!(prune_dictionaries(data.path(), &["pt-PT".into()]), ["it"]);
    assert!(running.0.join("dictionary.aff").is_file());
    assert!(!stale.exists() && root.join("pt-PT").is_dir());
}

#[test]
fn the_bundled_pins_match_2_8s_digest_shape() {
    let pins = LanguageToolPins::bundled();
    assert_eq!(pins.version, "6.8");
    assert_eq!(pins.jar_list().len(), 172);
    assert!(pins.bytes() > 250_000_000);
    assert_eq!(pins.digest().len(), 64);
    assert!(pins.java_version().is_some_and(|v| v.starts_with("21.")));
}

#[cfg(unix)]
#[tokio::test]
async fn languagetool_installs_from_its_jars_and_java_then_starts_and_stops() {
    use std::os::unix::fs::PermissionsExt;

    use crate::languagetool::{LocalServer, ServerError};

    let work = tempfile::tempdir().unwrap();
    // a Java archive whose bin/java is a stand-in server answering /v2/languages
    let jdk = work.path().join("jdk/Contents/Home/bin");
    std::fs::create_dir_all(&jdk).unwrap();
    let script = "#!/bin/sh\nfor a; do port=$a; done\nexec python3 -c 'import http.server,sys\n\
class H(http.server.BaseHTTPRequestHandler):\n  def do_GET(s): s.send_response(200); s.end_headers(); s.wfile.write(b\"[]\")\n  \
def log_message(*a): pass\nhttp.server.HTTPServer((\"127.0.0.1\", int(sys.argv[1])), H).serve_forever()' \"$port\"\n";
    std::fs::write(jdk.join("java"), script).unwrap();
    std::fs::set_permissions(jdk.join("java"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let archive = work.path().join("java.tar.gz");
    let made = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(work.path())
        .arg("jdk")
        .status()
        .unwrap();
    assert!(made.success());
    let java_bytes = std::fs::read(&archive).unwrap();
    let base = serve(HashMap::from([
        ("/a/one.jar".to_owned(), b"one".to_vec()),
        ("/b/two.jar".to_owned(), b"two".to_vec()),
        ("/java.tar.gz".to_owned(), java_bytes.clone()),
    ]))
    .await;
    let arch = LanguageToolPins::arch();
    let pins: LanguageToolPins = serde_json::from_value(serde_json::json!({
        "version": "6.8",
        "base": format!("{base}/"),
        "jars": [["a/one.jar", sha(b"one"), 3], ["b/two.jar", sha(b"two"), 3]],
        "java": { arch: [format!("{base}/java.tar.gz"), sha(&java_bytes), java_bytes.len(), "21"] }
    }))
    .unwrap();
    let data = work.path().join("data");
    assert_eq!(installed_java(&data, &pins), None);
    let progress = Arc::new(Progress::default());
    let java = install_languagetool(&data, &pins, progress.clone(), &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(progress.done.load(Ordering::Relaxed), pins.bytes());
    assert_eq!(installed_java(&data, &pins), Some(java.clone()));
    let folder = languagetool_folder(&data, &pins);
    assert!(folder.join("jars/one.jar").is_file() && folder.join("jars/two.jar").is_file());

    let server = LocalServer::with_idle(std::time::Duration::from_millis(400));
    assert_eq!(
        server.ensure(None, &folder).await,
        Err(ServerError::NotDownloaded)
    );
    let url = server.ensure(Some(&java), &folder).await.unwrap();
    assert!(url.starts_with("http://127.0.0.1:"));
    assert!(server.is_running());
    // a second check finds it running
    assert_eq!(server.ensure(Some(&java), &folder).await.unwrap(), url);
    server.stop().await;
    assert!(!server.is_running());
    // stopped after the idle time without a check
    server.ensure(Some(&java), &folder).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    assert!(!server.is_running());

    // a Java that can't serve says why
    let broken = work.path().join("broken");
    std::fs::write(
        &broken,
        "#!/bin/sh\necho 'Error: no main class' >&2\nexit 3\n",
    )
    .unwrap();
    std::fs::set_permissions(&broken, std::fs::Permissions::from_mode(0o755)).unwrap();
    match server.ensure(Some(&broken), &folder).await {
        Err(ServerError::Stopped { message, details }) => {
            assert!(message.contains("exit code 3"), "{message}");
            assert!(details.contains("no main class"), "{details}");
        }
        other => panic!("{other:?}"),
    }

    remove_languagetool(&data).await.unwrap();
    assert_eq!(installed_java(&data, &pins), None);
}

/// checkers-18: a copy that can't be put in place leaves the working one there.
#[tokio::test]
async fn an_install_that_cannot_be_put_in_place_keeps_the_old_copy() {
    let data = tempfile::tempdir().unwrap();
    let target = data.path().join("6.8");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("installed.json"), "works").unwrap();
    // the second rename fails: there is nothing to move
    let part = data.path().join("6.8.part-1-a");
    assert!(put_in_place(&part, &target).await.is_err());
    assert_eq!(
        std::fs::read_to_string(target.join("installed.json")).unwrap(),
        "works"
    );
    assert_eq!(std::fs::read_dir(data.path()).unwrap().count(), 1);
}

/// checkers-18: what a crash left of a download goes with the next one, and nothing else does.
#[test]
fn a_new_languagetool_download_clears_what_stopped_ones_left() {
    let data = tempfile::tempdir().unwrap();
    let root = data.path().join("languagetool");
    let ours = format!("6.8.part-{}", unique());
    let stay = [
        "6.8",
        "notes",
        "6.8.part-mine",
        "my 6.8.part-1-a",
        "6.8.part-1-xyz",
        "研究 😀.old-1-a",
        ours.as_str(),
    ];
    let left = [
        "6.8.part-123-18a0f",
        "6.7.old-9-1b",
        "6.old-77-abc",
        "6.8.part-1b4e28ba-2fa1-4d3b-883f-0016d3cca427",
    ];
    for name in stay.iter().chain(&left) {
        std::fs::create_dir_all(root.join(name).join("jars")).unwrap();
    }
    clear_leftovers(&root);
    for name in stay {
        assert!(root.join(name).is_dir(), "{name}");
    }
    for name in left {
        assert!(!root.join(name).exists(), "{name}");
    }
}
