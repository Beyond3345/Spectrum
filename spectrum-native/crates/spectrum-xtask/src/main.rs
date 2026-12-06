//! Build tasks: the gate, dependency fetching, the TexLab build, packaging.
//!
//! `cargo xtask check` runs the gate every session must pass before it commits.
//! `cargo xtask check-windows` lints the whole workspace for `x86_64-pc-windows-msvc` from this Mac
//! with cargo-xwin (Microsoft's SDK headers, licence accepted by the user on 29 Nov 2026), so code
//! behind `cfg(windows)` is checked before it reaches CI.
//! `cargo xtask fetch-pdfium [--target <triple>]` downloads the pinned PDFium (`assets/pdfium.json`)
//! into `target/pdfium/<triple>/`, where spectrum-pdf's tests and a dev build find it.
//! `cargo xtask update-key public` / `sign-manifest <file>`: the self-updater's release key (`sign.rs`).
//! `cargo xtask package-mac [--version <v>] [--out <folder>]` builds, signs and checks the Apple
//! silicon DMG and updater archive (`package_mac.rs`).
//! `cargo xtask make-manifest` hashes release assets and writes the updater manifest.
//! `cargo xtask package-windows [--version <v>] [--out <folder>]` builds the x64 installer.

mod manifest;
mod package_linux;
#[cfg(target_os = "macos")]
mod package_mac;
mod package_win;
mod pdfium;
mod sign;
#[cfg(test)]
mod ui_lint;

use std::io::Write as _;
use std::process::{Command, ExitCode};

const GATE: &[&[&str]] = &[
    &["fmt", "--all", "--check"],
    &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ],
    &["test", "--workspace", "--no-fail-fast"],
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => check(),
        Some("check-windows") => check_windows(),
        Some("fetch-pdfium") => {
            let target = match args.get(1).map(String::as_str) {
                Some("--target") => args.get(2).cloned(),
                Some(_) => None,
                None => pdfium::host_target().map(str::to_owned),
            };
            let Some(target) = target else {
                eprintln!(
                    "usage: cargo xtask fetch-pdfium [--target aarch64-apple-darwin|x86_64-pc-windows-msvc|x86_64-unknown-linux-gnu]"
                );
                return ExitCode::FAILURE;
            };
            match pdfium::fetch(&target) {
                Ok(path) => {
                    eprintln!("PDFium ready: {}", path.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("fetch-pdfium: {e:#}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("make-manifest") => report(manifest::run_cli(&args[1..])),
        Some("package-mac") => package_mac(&args[1..]),
        Some("package-windows") => {
            report(package_win::run_cli(&args[1..]).map_err(|e| e.context("package-windows")))
        }
        Some("package-linux") => {
            report(package_linux::run_cli(&args[1..]).map_err(|e| e.context("package-linux")))
        }
        Some("update-key") if args.get(1).map(String::as_str) == Some("public") => {
            report(sign::public_key().and_then(|k| Ok(writeln!(std::io::stdout(), "{k}")?)))
        }
        Some("sign-manifest") if args.len() == 2 => report(
            sign::sign_manifest(std::path::Path::new(&args[1]))
                .map(|out| eprintln!("signed: {}", out.display())),
        ),
        _ => {
            eprintln!(
                "usage: cargo xtask check | check-windows | fetch-pdfium [--target <triple>] | package-mac [--version <v>] [--out <folder>] | package-windows [--version <v>] [--out <folder>] | package-linux [--version <v>] [--out <folder>] | update-key public | sign-manifest <latest.json> | {}",
                manifest::USAGE
            );
            ExitCode::FAILURE
        }
    }
}

fn report(result: anyhow::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "macos")]
fn package_mac(args: &[String]) -> ExitCode {
    match package_mac::run_cli(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("package-mac: {e:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn package_mac(_args: &[String]) -> ExitCode {
    eprintln!("package-mac runs on an Apple silicon Mac");
    ExitCode::FAILURE
}

fn check() -> ExitCode {
    for args in GATE {
        eprintln!("cargo {}", args.join(" "));
        let ok = Command::new(env!("CARGO"))
            .args(*args)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Clippy for Windows on this machine through cargo-xwin. Needs `cargo install cargo-xwin` and LLVM's
/// clang-cl (Homebrew's `llvm` is put on the PATH when present).
fn check_windows() -> ExitCode {
    let mut path = std::env::var_os("PATH").unwrap_or_default();
    let llvm = std::path::Path::new("/opt/homebrew/opt/llvm/bin");
    if llvm.is_dir() {
        let mut parts = vec![llvm.to_path_buf()];
        parts.extend(std::env::split_paths(&path));
        if let Ok(joined) = std::env::join_paths(parts) {
            path = joined;
        }
    }
    eprintln!(
        "cargo xwin clippy --target x86_64-pc-windows-msvc --workspace --all-targets -- -D warnings"
    );
    let ok = Command::new(env!("CARGO"))
        .args([
            "xwin",
            "clippy",
            "--target",
            "x86_64-pc-windows-msvc",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ])
        .env("PATH", path)
        .env("XWIN_ACCEPT_LICENSE", "1")
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "Windows lint failed (or cargo-xwin is missing: `cargo install cargo-xwin --locked`)"
        );
        ExitCode::FAILURE
    }
}
