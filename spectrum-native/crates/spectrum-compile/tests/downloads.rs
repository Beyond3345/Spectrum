//! Engine downloads against a local HTTP server serving small archives made here: no network.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use spectrum_compile::{
    Asset, CancelToken, DownloadError, Downloader, EngineDownload, EngineManifest, Engines, TARGET,
    sha256_file,
};
use spectrum_core::AppPaths;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

const EXE: &str = std::env::consts::EXE_SUFFIX;

#[derive(Clone)]
enum Route {
    Body(Vec<u8>),
    /// Sends the headers and half the body, then nothing.
    Stall(Vec<u8>),
}

/// Serves `routes` at `http://127.0.0.1:<port>/<name>`; answers the base URL and how many requests came.
async fn serve(routes: HashMap<String, Route>) -> (String, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let counted = hits.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            counted.fetch_add(1, Ordering::SeqCst);
            let routes = routes.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buf = [0; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match socket.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => request.extend_from_slice(&buf[..n]),
                    }
                }
                let text = String::from_utf8_lossy(&request);
                let path = text
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .trim_start_matches('/');
                let (body, stall) = match routes.get(path) {
                    Some(Route::Body(body)) => (body.clone(), false),
                    Some(Route::Stall(body)) => (body.clone(), true),
                    None => {
                        let _ = socket
                            .write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n")
                            .await;
                        return;
                    }
                };
                let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", body.len());
                let _ = socket.write_all(head.as_bytes()).await;
                if stall {
                    let _ = socket.write_all(&body[..body.len() / 2]).await;
                    let _ = socket.flush().await;
                    tokio::time::sleep(std::time::Duration::from_secs(600)).await;
                } else {
                    let _ = socket.write_all(&body).await;
                }
            });
        }
    });
    (base, hits)
}

/// An archive (`.tar.gz` via `tar`, or `.zip` via `zip`) of `files` (path, contents).
fn archive(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    if Path::new(name).extension().is_some_and(|e| e == "zip") {
        use std::io::Write as _;
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut cursor);
            let opts = zip::write::SimpleFileOptions::default();
            for (path, contents) in files {
                zip.start_file(*path, opts).unwrap();
                zip.write_all(contents).unwrap();
            }
            zip.finish().unwrap();
        }
        return cursor.into_inner();
    }
    let src = dir.join(format!("{name}-src"));
    for (path, contents) in files {
        let file = src.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    }
    let out = dir.join(name);
    let status = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&out)
        .arg("-C")
        .arg(&src)
        .arg(".")
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::read(out).unwrap()
}

struct Setup {
    _dir: tempfile::TempDir,
    root: PathBuf,
    engines: Engines,
    manifest: EngineManifest,
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let paths = AppPaths::new(root.join("data"), root.join("logs"), root.join("p"));
        let manifest = EngineManifest::bundled().unwrap();
        let engines = Engines::new(&paths, None, "".into(), &manifest);
        Self {
            _dir: dir,
            root,
            engines,
            manifest,
        }
    }

    fn engines_dir(&self) -> PathBuf {
        self.root.join("data").join("engines")
    }

    /// Points an engine's asset for this target at `url`, with `bytes`' digest (or `sha256` when given).
    fn point(&mut self, engine: &EngineDownload, url: String, bytes: &[u8], sha256: Option<&str>) {
        let file = self.root.join("digest");
        std::fs::write(&file, bytes).unwrap();
        let asset = Asset {
            url,
            sha256: sha256.map_or_else(|| sha256_file(&file).unwrap(), str::to_owned),
            size: Some(bytes.len() as u64),
        };
        let m = &mut self.manifest;
        let assets = match engine {
            EngineDownload::Typst(v) => {
                &mut m
                    .typst
                    .versions
                    .iter_mut()
                    .find(|r| &r.version == v)
                    .unwrap()
                    .assets
            }
            EngineDownload::Pandoc => &mut m.pandoc.release.assets,
            EngineDownload::Biber => &mut m.biber.assets,
            EngineDownload::Tinymist => &mut m.tinymist.release.assets,
        };
        assets.insert(TARGET.to_owned(), asset);
    }

    fn downloader(&self) -> Downloader {
        Downloader::new(self.engines.clone(), self.manifest.clone())
    }

    /// Nothing but what's installed: no `tmp`, no partial files.
    fn no_leftovers(&self) {
        assert!(!self.engines_dir().join("tmp").exists());
    }
}

fn program(name: &str) -> String {
    format!("{name}{EXE}")
}

#[tokio::test]
async fn a_typst_version_downloads_verifies_and_installs_then_removes() {
    let mut s = Setup::new();
    let typst = archive(
        &s.root,
        "typst.tar.gz",
        &[(
            &format!("typst-{TARGET}/{}", program("typst")),
            b"#!/bin/sh\necho typst 0.14.2\n",
        )],
    );
    let (base, _) = serve(HashMap::from([(
        "typst".into(),
        Route::Body(typst.clone()),
    )]))
    .await;
    let v = EngineDownload::Typst("0.14.2".into());
    s.point(&v, format!("{base}/typst"), &typst, None);
    let downloader = s.downloader();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let installed = downloader
        .install(&v, Some(tx), &CancelToken::new())
        .await
        .unwrap();

    let expected = s
        .engines_dir()
        .join("typst")
        .join("0.14.2")
        .join(program("typst"));
    assert_eq!(installed, expected);
    assert_eq!(
        std::fs::read(&expected).unwrap(),
        b"#!/bin/sh\necho typst 0.14.2\n"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&expected).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
    let mut newest = None;
    while let Ok(event) = rx.try_recv() {
        newest = Some(event);
    }
    let final_event = newest.unwrap();
    assert_eq!(
        (final_event.received, final_event.total),
        (typst.len() as u64, Some(typst.len() as u64))
    );
    s.no_leftovers();
    assert_eq!(s.engines.installed_typst(), ["0.14.2"]);
    assert_eq!(s.engines.typst(Some("0.14.2")), Some(expected.clone()));
    let list = downloader.list().await;
    assert_eq!(list.typst.installed, ["0.14.2"]);
    let available: Vec<_> = list
        .typst
        .available
        .iter()
        .map(|a| a.version.as_str())
        .collect();
    assert_eq!(available, ["0.14.2", "0.13.1", "0.12.0"]);

    downloader.remove(&v).await.unwrap();
    assert!(!expected.parent().unwrap().exists());
    assert_eq!(s.engines.installed_typst(), Vec::<String>::new());
    let built_in = EngineDownload::Typst("0.15.1".into());
    assert!(matches!(
        downloader.remove(&built_in).await,
        Err(DownloadError::BuiltIn)
    ));
    let bad = EngineDownload::Typst("../x".into());
    assert!(matches!(
        downloader.remove(&bad).await,
        Err(DownloadError::BadVersion)
    ));
    assert!(matches!(
        downloader.install(&bad, None, &CancelToken::new()).await,
        Err(DownloadError::BadVersion)
    ));
    let unknown = EngineDownload::Typst("0.1.0".into());
    assert!(matches!(
        downloader
            .install(&unknown, None, &CancelToken::new())
            .await,
        Err(DownloadError::Unavailable { .. })
    ));
}

#[tokio::test]
async fn pandoc_comes_out_of_a_zip_s_bin_folder() {
    let mut s = Setup::new();
    // checkers-18: what a crash of an earlier run left, and one of 2.8's
    let tmp = s.engines_dir().join("tmp");
    for id in ["1-1766530000", "1b4e28ba-2fa1-4d3b-883f-0016d3cca427"] {
        std::fs::create_dir_all(tmp.join(id).join("bin")).unwrap();
        std::fs::write(tmp.join(format!("{id}.part")), "half").unwrap();
    }
    let zip = archive(
        &s.root,
        "pandoc.zip",
        &[
            (&format!("pandoc-3.14/bin/{}", program("pandoc")), b"pandoc"),
            ("pandoc-3.14/share/man/pandoc.1", b"man"),
        ],
    );
    let (base, _) = serve(HashMap::from([("pandoc".into(), Route::Body(zip.clone()))])).await;
    s.point(
        &EngineDownload::Pandoc,
        format!("{base}/pandoc"),
        &zip,
        None,
    );
    let installed = s
        .downloader()
        .install(&EngineDownload::Pandoc, None, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(
        installed,
        s.engines_dir().join("pandoc").join(program("pandoc"))
    );
    assert_eq!(s.engines.pandoc(), Some(installed));
    assert!(!s.engines_dir().join("pandoc").join("share").exists());
    s.no_leftovers();
}

#[tokio::test]
async fn a_tampered_download_installs_nothing() {
    let mut s = Setup::new();
    let typst = archive(&s.root, "t.tar.gz", &[(&program("typst"), b"evil")]);
    let (base, _) = serve(HashMap::from([(
        "typst".into(),
        Route::Body(typst.clone()),
    )]))
    .await;
    let v = EngineDownload::Typst("0.13.1".into());
    s.point(&v, format!("{base}/typst"), &typst, Some(&"ab".repeat(32)));
    let result = s.downloader().install(&v, None, &CancelToken::new()).await;
    assert!(matches!(result, Err(DownloadError::Checksum)), "{result:?}");
    assert!(!s.engines_dir().join("typst").exists());
    s.no_leftovers();
}

#[tokio::test]
async fn a_failed_or_empty_download_installs_nothing() {
    let mut s = Setup::new();
    let empty = archive(&s.root, "e.tar.gz", &[("README", b"no program")]);
    let (base, _) = serve(HashMap::from([(
        "empty".into(),
        Route::Body(empty.clone()),
    )]))
    .await;
    s.point(
        &EngineDownload::Pandoc,
        format!("{base}/gone"),
        &empty,
        None,
    );
    let result = s
        .downloader()
        .install(&EngineDownload::Pandoc, None, &CancelToken::new())
        .await;
    assert_eq!(
        result.unwrap_err().to_string(),
        "Couldn’t download pandoc 3.14. Check the internet connection and try again."
    );
    s.point(
        &EngineDownload::Pandoc,
        format!("{base}/empty"),
        &empty,
        None,
    );
    let result = s
        .downloader()
        .install(&EngineDownload::Pandoc, None, &CancelToken::new())
        .await;
    assert!(
        matches!(result, Err(DownloadError::NoProgram { .. })),
        "{result:?}"
    );
    let junk = b"not an archive".to_vec();
    let (base, _) = serve(HashMap::from([("junk".into(), Route::Body(junk.clone()))])).await;
    s.point(&EngineDownload::Pandoc, format!("{base}/junk"), &junk, None);
    let result = s
        .downloader()
        .install(&EngineDownload::Pandoc, None, &CancelToken::new())
        .await;
    assert!(
        matches!(result, Err(DownloadError::Unreadable("pandoc"))),
        "{result:?}"
    );
    assert!(!s.engines_dir().join("pandoc").exists());
    s.no_leftovers();
}

#[tokio::test]
async fn cancelling_mid_download_stops_it_and_leaves_nothing() {
    let mut s = Setup::new();
    let big = vec![7u8; 256 * 1024];
    let (base, _) = serve(HashMap::from([("slow".into(), Route::Stall(big.clone()))])).await;
    s.point(&EngineDownload::Biber, format!("{base}/slow"), &big, None);
    let downloader = s.downloader();
    let cancel = CancelToken::new();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let stop = cancel.clone();
    let canceller = tokio::spawn(async move {
        let first: spectrum_compile::DownloadEvent = rx.recv().await.unwrap();
        assert!(first.received > 0 && first.received < 256 * 1024);
        stop.cancel();
    });
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        downloader.install(&EngineDownload::Biber, Some(tx), &cancel),
    )
    .await
    .unwrap();
    canceller.await.unwrap();
    assert!(
        matches!(result, Err(DownloadError::Cancelled)),
        "{result:?}"
    );
    assert!(!s.engines_dir().join("biber").exists());
    s.no_leftovers();
}

#[tokio::test]
async fn a_2_8_install_is_found_and_reused() {
    let s = Setup::new();
    // as 2.8 laid them out
    let engines = s.engines_dir();
    for file in [
        engines.join("biber").join(program("biber")),
        engines
            .join("tinymist")
            .join("0.15.14")
            .join(program("tinymist")),
        engines.join("typst").join("0.12.0").join(program("typst")),
        engines.join("pandoc").join(program("pandoc")),
    ] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "2.8").unwrap();
    }
    let (_, hits) = serve(HashMap::new()).await;
    let downloader = s.downloader();
    let cancel = CancelToken::new();
    for engine in [
        EngineDownload::Biber,
        EngineDownload::Tinymist,
        EngineDownload::Typst("0.12.0".into()),
    ] {
        downloader.install(&engine, None, &cancel).await.unwrap();
    }
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    let list = downloader.list().await;
    assert_eq!(list.biber.installed.as_deref(), Some("2.17"));
    assert_eq!(list.tinymist.installed.as_deref(), Some("0.15.14"));
    assert_eq!(list.typst.installed, ["0.12.0"]);
    assert!(list.pandoc.found.unwrap().from_download);
    assert!(s.engines.tinymist().is_some());

    downloader.remove(&EngineDownload::Biber).await.unwrap();
    downloader.remove(&EngineDownload::Tinymist).await.unwrap();
    assert!(!engines.join("biber").exists() && !engines.join("tinymist").exists());
    let list = downloader.list().await;
    assert_eq!(
        (list.biber.installed, list.tinymist.installed),
        (None, None)
    );
}

#[tokio::test]
async fn a_new_tinymist_drops_older_versions() {
    let mut s = Setup::new();
    let old = s.engines_dir().join("tinymist").join("0.15.10");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join(program("tinymist")), "old").unwrap();
    let tgz = archive(
        &s.root,
        "tm.tar.gz",
        &[(
            &format!("tinymist-{TARGET}/{}", program("tinymist")),
            b"new",
        )],
    );
    let (base, _) = serve(HashMap::from([("tm".into(), Route::Body(tgz.clone()))])).await;
    s.point(&EngineDownload::Tinymist, format!("{base}/tm"), &tgz, None);
    s.downloader()
        .install(&EngineDownload::Tinymist, None, &CancelToken::new())
        .await
        .unwrap();
    assert!(!old.exists());
    assert_eq!(
        std::fs::read(s.engines.tinymist().unwrap()).unwrap(),
        b"new"
    );
}

/// Biber's Mac tarball is universal: only this Mac's slice is installed.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_universal_program_is_thinned_to_this_mac_s_slice() {
    let mut s = Setup::new();
    let mut fat = Vec::new();
    fat.extend_from_slice(&0xcafe_babe_u32.to_be_bytes());
    fat.extend_from_slice(&2u32.to_be_bytes());
    let x86 = b"x86 slice";
    let arm = b"arm64 slice";
    let start = 8 + 2 * 20;
    for (cpu, offset, len) in [
        (0x0100_0007u32, start, x86.len()),
        (0x0100_000c, start + x86.len(), arm.len()),
    ] {
        for word in [
            cpu,
            0,
            u32::try_from(offset).unwrap(),
            u32::try_from(len).unwrap(),
            0,
        ] {
            fat.extend_from_slice(&word.to_be_bytes());
        }
    }
    fat.extend_from_slice(x86);
    fat.extend_from_slice(arm);
    let tgz = archive(&s.root, "biber.tar.gz", &[("biber", &fat)]);
    let (base, _) = serve(HashMap::from([("biber".into(), Route::Body(tgz.clone()))])).await;
    s.point(&EngineDownload::Biber, format!("{base}/biber"), &tgz, None);
    let installed = s
        .downloader()
        .install(&EngineDownload::Biber, None, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(std::fs::read(installed).unwrap(), arm);
    assert!(s.engines_dir().join("biber").join("cache").is_dir());
}
