use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::json;

use super::*;

/// A local HTTP server answering each path with its (status, body), 404 otherwise; its base URL.
pub(crate) fn serve(routes: Vec<(&str, u16, Vec<u8>)>) -> String {
    let routes: HashMap<String, (u16, Vec<u8>)> = routes
        .into_iter()
        .map(|(path, status, body)| (path.to_owned(), (status, body)))
        .collect();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head);
            let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
            let (status, body) = routes.get(&path).cloned().unwrap_or((404, Vec::new()));
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    format!("http://127.0.0.1:{port}")
}

/// A port nothing listens on.
pub(crate) fn dead() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    format!("http://127.0.0.1:{port}")
}

pub(crate) fn run<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}

fn paths() -> (tempfile::TempDir, AppPaths) {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
    (tmp, paths)
}

fn index() -> Value {
    json!([
        { "name": "letter", "version": "0.1.0", "template": { "path": "template", "entrypoint": "main.typ" },
          "license": "MIT", "authors": ["Ann Lee <ann@example.com>"], "keywords": ["letter"],
          "categories": ["office"], "description": "A letter" },
        { "name": "letter", "version": "0.10.0", "template": { "path": "template", "entrypoint": "main.typ" },
          "license": "MIT", "authors": ["Ann Lee <ann@example.com>"], "description": "A letter" },
        { "name": "letter", "version": "0.11.0", "compiler": "99.0.0", "template": { "entrypoint": "main.typ" } },
        { "name": "thesis", "version": "1.0.0", "template": { "entrypoint": "thesis.typ" },
          "license": "GPL-3.0-only", "homepage": "https://example.com" },
        { "name": "cetz", "version": "0.3.0", "license": "MIT" },
        { "name": "Bad", "version": "1.0.0", "template": {} }
    ])
}

#[test]
fn licences_compatible_with_mit() {
    for (expr, ok) in [
        ("MIT", true),
        ("MIT OR GPL-3.0-only", true),
        ("(Apache-2.0 AND MIT)", true),
        ("MIT AND GPL-3.0-only", false),
        ("GPL-3.0-only", false),
        ("Apache-2.0 WITH LLVM-exception", false),
        ("", false),
    ] {
        assert_eq!(mit_compatible(expr), ok, "{expr}");
    }
}

#[test]
fn the_index_lists_the_newest_template_typst_can_compile() {
    let packages = index().as_array().unwrap().clone();
    let list = universe_templates(&packages, "0.13.1");
    let names: Vec<(&str, &str)> = list
        .iter()
        .map(|t| (t.name.as_str(), t.version.as_str()))
        .collect();
    assert_eq!(names, [("letter", "0.10.0"), ("thesis", "1.0.0")]);
    assert_eq!(list[0].authors, ["Ann Lee"]);
    assert!(list[0].mit_compatible && !list[1].mit_compatible);
    assert_eq!(list[1].repository, "https://example.com");
    assert_eq!(list[1].entrypoint, "thesis.typ");
    assert!(list[0].matches("ann LETTER") && !list[0].matches("thesis"));
    let old = universe_templates(&packages, "0.9.0");
    assert_eq!(old.len(), 2);
}

#[test]
fn the_index_is_kept_for_a_day_and_offline() {
    let (_tmp, paths) = paths();
    assert!(matches!(
        run(index_from(&paths, &dead())),
        Err(CoreError::UniverseUnreachable(_))
    ));
    let base = serve(vec![("/index.json", 200, index().to_string().into_bytes())]);
    let fresh = run(index_from(&paths, &base)).unwrap();
    assert!(!fresh.offline && fresh.packages.len() == 6);
    // within a day the copy serves, with no server at all
    assert_eq!(run(index_from(&paths, &dead())).unwrap().packages.len(), 6);
    // an old copy is refreshed, or served marked offline
    let mut old = fresh.clone();
    old.fetched_at -= 2 * DAY_MS;
    fs::write(index_file(&paths), serde_json::to_vec(&old).unwrap()).unwrap();
    let offline = run(index_from(&paths, &dead())).unwrap();
    assert!(offline.offline && offline.fetched_at == old.fetched_at);
    let bad = serve(vec![("/index.json", 500, Vec::new())]);
    assert!(run(index_from(&paths, &bad)).unwrap().offline);
}

fn package() -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, text) in [
        (
            "typst.toml",
            "[package]\nname = \"letter\"\n\n[template]\npath = \"template\"\n",
        ),
        ("lib.typ", "#let letter(body) = body"),
        ("template/main.typ", "#import \"@preview/letter:0.10.0\": *"),
    ] {
        let mut header = tar::Header::new_ustar();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, name, text.as_bytes())
            .unwrap();
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&builder.into_inner().unwrap()).unwrap();
    gz.finish().unwrap()
}

#[test]
fn a_template_becomes_a_project_and_its_package_is_cached() {
    let (_tmp, paths) = paths();
    let mut packages = index();
    // an entry without its path: typst.toml has it
    packages[1]["template"]
        .as_object_mut()
        .unwrap()
        .remove("path");
    let base = serve(vec![
        ("/index.json", 200, packages.to_string().into_bytes()),
        ("/letter-0.10.0.tar.gz", 200, package()),
    ]);
    let parent = paths.projects_dir.clone();
    let (root, meta) = run(universe_project_from(
        &paths, &base, &parent, "", "letter", "0.10.0",
    ))
    .unwrap();
    assert!(root.ends_with("letter"));
    assert_eq!(meta.main_file.as_deref(), Some("main.typ"));
    assert!(root.join("main.typ").is_file() && !root.join("lib.typ").exists());
    let cache = paths.data_dir.join("typst/packages/preview/letter/0.10.0");
    assert!(cache.join("lib.typ").is_file());
    assert!(matches!(
        run(universe_project_from(
            &paths, &base, &parent, "x", "letter", "9.9.9"
        )),
        Err(CoreError::UniverseMissing { .. })
    ));
    assert!(matches!(
        run(universe_project_from(
            &paths, &base, &parent, "x", "../x", "1.0.0"
        )),
        Err(CoreError::NotUniverseTemplate)
    ));
    // thesis is in the index, its tarball isn't on the server
    assert!(matches!(
        run(universe_project_from(
            &paths, &base, &parent, "x", "thesis", "1.0.0"
        )),
        Err(CoreError::UniverseDownload { .. })
    ));
}
