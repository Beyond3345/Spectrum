//! Biber downloaded when a Tectonic compile of a biblatex document needs it, against a local HTTP server and a
//! stand-in Tectonic (a shell script that writes a PDF and says which Biber it would run): no network, no TeX.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use spectrum_compile::{
    Asset, CancelToken, CompileEvent, CompileOutcome, CompileRequest, CompileStatus,
    EngineManifest, Engines, LatexEngine, TARGET, Toolchain, compile, sha256_file,
};
use spectrum_core::AppPaths;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

/// Serves `body` at every path (or a 404 for `None`); `stall` sends half of it, then nothing.
async fn serve(body: Option<Vec<u8>>, stall: bool) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = [0; 4096];
                let _ = socket.read(&mut buf).await;
                let Some(body) = body else {
                    let _ = socket
                        .write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n")
                        .await;
                    return;
                };
                let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", body.len());
                let _ = socket.write_all(head.as_bytes()).await;
                if stall {
                    let _ = socket.write_all(&body[..body.len() / 2]).await;
                    tokio::time::sleep(Duration::from_secs(600)).await;
                } else {
                    let _ = socket.write_all(&body).await;
                }
            });
        }
    });
    base
}

fn script(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A `.tar.gz` holding a Biber that only prints its version.
fn biber_archive(dir: &Path) -> Vec<u8> {
    let src = dir.join("biber-src");
    script(&src.join("biber"), "#!/bin/sh\necho biber 2.17\n");
    let out = dir.join("biber.tar.gz");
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
    dir: tempfile::TempDir,
    toolchain: Toolchain,
}

impl Setup {
    /// A stand-in Tectonic in the "bundled" folder and the manifest's Biber at `url`.
    fn new(url: &str, archive: &[u8]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        // the last two arguments are --outdir's folder and the main file
        script(
            &dir.path().join("app/tectonic"),
            "#!/bin/sh\nfor a in \"$@\"; do out=\"$main\"; main=\"$a\"; done\necho \"biber is $(command -v biber)\"\nprintf '%%PDF-1.4\\n%%%%EOF\\n' > \"$out/$(basename \"$main\" .tex).pdf\"\n",
        );
        let data = dir.path().join("data");
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().into());
        let mut manifest = EngineManifest::bundled().unwrap();
        let digest = dir.path().join("digest");
        std::fs::write(&digest, archive).unwrap();
        manifest.biber.assets.insert(
            TARGET.to_owned(),
            Asset {
                url: url.to_owned(),
                sha256: sha256_file(&digest).unwrap(),
                size: Some(archive.len() as u64),
            },
        );
        let engines = Engines::new(
            &paths,
            Some(dir.path().join("app")),
            "/usr/bin:/bin".into(),
            &manifest,
        );
        let mut toolchain = Toolchain::new(engines, &data);
        toolchain.manifest = Some(std::sync::Arc::new(manifest));
        // a shell script isn't one of TeX's programs the sandbox lets run
        #[cfg(target_os = "macos")]
        {
            toolchain.sandbox = None;
        }
        let project = dir.path().join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("main.tex"),
            "\\documentclass{article}\n\\usepackage{biblatex}\n\\begin{document}\nx\n\\end{document}\n",
        )
        .unwrap();
        Self { dir, toolchain }
    }

    fn request(&self) -> CompileRequest {
        let mut request = CompileRequest::new(
            self.dir.path().join("project"),
            "main.tex".into(),
            self.dir.path().join("build"),
        );
        request.engine = LatexEngine::Tectonic;
        request
    }

    fn biber(&self) -> PathBuf {
        self.dir.path().join("data/engines/biber/biber")
    }

    async fn run(&self, cancel: &CancelToken) -> (CompileOutcome, Vec<String>) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let outcome = compile(&self.toolchain, &self.request(), Some(tx), cancel).await;
        let mut statuses = Vec::new();
        while let Ok(event) = rx.try_recv() {
            if let CompileEvent::Status(text) = event {
                statuses.push(text);
            }
        }
        (outcome, statuses)
    }
}

#[tokio::test]
async fn a_missing_biber_is_downloaded_before_the_compile() {
    let staging = tempfile::tempdir().unwrap();
    let archive = biber_archive(staging.path());
    let base = serve(Some(archive.clone()), false).await;
    let setup = Setup::new(&format!("{base}/biber.tar.gz"), &archive);
    let (outcome, statuses) = setup.run(&CancelToken::new()).await;
    assert_eq!(outcome.status, CompileStatus::Succeeded, "{}", outcome.log);
    assert!(!outcome.biber_missing);
    assert!(setup.biber().is_file());
    assert!(
        outcome
            .log
            .contains("Downloading Biber 2.17 (0 MB) first, once."),
        "{}",
        outcome.log
    );
    assert!(
        outcome
            .log
            .contains("[spectrum note] Downloaded Biber 2.17.")
    );
    // Tectonic finds Spectrum's Biber first on its PATH
    assert!(
        outcome
            .log
            .contains(&format!("biber is {}", setup.biber().display())),
        "{}",
        outcome.log
    );
    assert_eq!(
        statuses.first().map(String::as_str),
        Some("Downloading Biber (0 MB)…")
    );
    assert!(
        statuses.iter().any(|s| s == "Setting up Biber…"),
        "{statuses:?}"
    );
    assert_eq!(statuses.last().map(String::as_str), Some(""));
}

#[tokio::test]
async fn offline_the_compile_says_how_to_get_biber() {
    let staging = tempfile::tempdir().unwrap();
    let archive = biber_archive(staging.path());
    let base = serve(None, false).await;
    let setup = Setup::new(&format!("{base}/biber.tar.gz"), &archive);
    let (outcome, statuses) = setup.run(&CancelToken::new()).await;
    assert!(outcome.biber_missing);
    assert!(!setup.biber().exists());
    assert!(
        outcome
            .log
            .contains("[spectrum] Couldn’t download Biber: Couldn’t download Biber 2.17."),
        "{}",
        outcome.log
    );
    assert!(outcome.log.contains(
        "Download Biber in Logs, or from Settings › Engines › LaTeX, or install TeX Live or MiKTeX."
    ));
    assert_eq!(statuses.last().map(String::as_str), Some(""));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_doesn_t_wait_for_the_download() {
    let staging = tempfile::tempdir().unwrap();
    let archive = biber_archive(staging.path());
    let base = serve(Some(archive.clone()), true).await;
    let setup = Setup::new(&format!("{base}/biber.tar.gz"), &archive);
    let cancel = CancelToken::new();
    let stopper = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        stopper.cancel();
    });
    let started = std::time::Instant::now();
    let (outcome, statuses) = setup.run(&cancel).await;
    assert_eq!(outcome.status, CompileStatus::Stopped, "{}", outcome.log);
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(statuses.last().map(String::as_str), Some(""));
}
