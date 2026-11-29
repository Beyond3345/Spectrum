//! A project in a temp folder with the engines found on this computer: Typst in a "bundled" folder, where
//! `Engines` finds the built-in one, and pandoc and TeX on the search path.
#![allow(dead_code, reason = "each test file uses some of it")]

use std::ffi::OsString;
use std::path::PathBuf;

use spectrum_compile::{
    CancelToken, CompileOutcome, CompileRequest, EngineManifest, Engines, Toolchain, compile,
    find_executable,
};
use spectrum_core::AppPaths;

fn search_path() -> OsString {
    let path = std::env::var("PATH").unwrap_or_default();
    if cfg!(windows) {
        return path.into();
    }
    spectrum_compile::unix_search_path(&path, &std::env::var("HOME").unwrap_or_default()).into()
}

pub struct Setup {
    pub dir: tempfile::TempDir,
    pub toolchain: Toolchain,
}

impl Setup {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        for (name, text) in files {
            let file = project.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let bundled = dir.path().join("app");
        std::fs::create_dir_all(&bundled).unwrap();
        let path = search_path();
        if let Some(found) = find_executable("typst", &path) {
            let to = bundled.join(format!("typst{}", std::env::consts::EXE_SUFFIX));
            #[cfg(unix)]
            std::os::unix::fs::symlink(&found, &to).unwrap();
            #[cfg(not(unix))]
            std::fs::copy(&found, &to).unwrap();
        }
        let data = dir.path().join("data");
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().into());
        let engines = Engines::new(
            &paths,
            Some(bundled),
            path,
            &EngineManifest::bundled().unwrap(),
        );
        let toolchain = Toolchain::new(engines, &data);
        Self { dir, toolchain }
    }

    pub fn project(&self) -> PathBuf {
        self.dir.path().join("project")
    }

    /// A scratch compile (no cache folder): no kept Typst.
    pub fn request(&self, main: &str) -> CompileRequest {
        CompileRequest::new(
            self.project(),
            main.into(),
            self.dir.path().join("build").join(main),
        )
    }

    /// An app compile, with the project's cache folder: Typst through its kept watcher.
    pub fn app_request(&self, main: &str) -> CompileRequest {
        let mut request = self.request(main);
        request.cache_dir = Some(self.dir.path().join("cache"));
        request
    }

    /// Whether `program` is here; prints why the test is skipped when it isn't.
    pub fn has(&self, program: &str) -> bool {
        let found = if program == "typst" {
            self.toolchain.engines.typst(None).is_some()
        } else {
            self.toolchain.engines.find(program).is_some()
        };
        if !found {
            eprintln!("skipped: {program} isn't installed on this computer");
        }
        found
    }

    pub async fn run(&self, request: &CompileRequest) -> CompileOutcome {
        compile(&self.toolchain, request, None, &CancelToken::new()).await
    }

    pub fn write(&self, name: &str, text: &str) {
        std::fs::write(self.project().join(name), text).unwrap();
    }
}
