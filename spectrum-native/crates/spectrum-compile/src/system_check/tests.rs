use super::*;

/// `--version` as each program prints it: TeX Live 2026 on macOS 27 and Tectonic 0.17.0 from Homebrew (captured
/// 29 Nov 2026), MiKTeX 25.4's formats, and the error TeX Live 2026's universal Biber gives under macOS 27.
const PDFTEX: &str = "pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)\nkpathsea version 6.4.2\nCopyright 2026 Han The Thanh (pdfTeX) et al.\n";
const XETEX: &str = "XeTeX 3.141592653-2.6-0.999998 (TeX Live 2026)\nkpathsea version 6.4.2\n";
const LUATEX: &str = "This is LuaHBTeX, Version 1.24.0 (TeX Live 2026)\nDevelopment id: 7724\n\nExecute  'luahbtex --credits'  for credits and version details.\n";
const LATEXMK: &str = "\nLatexmk, John Collins, 9 March 2026. Version 4.88\n";
const TECTONIC: &str = "Tectonic 0.17.0\n";
const BIBTEX: &str = "BibTeX 0.99e (TeX Live 2026)\nkpathsea version 6.4.2\n";
const BIBER: &str = "biber version: 2.22\n";
const TEXCOUNT: &str = "TeXcount version 3.1.1, 2018 Oct 28.\n";
const MIKTEX_PDFTEX: &str =
    "MiKTeX-pdfTeX 4.20 (MiKTeX 25.4)\n© 1982 D. E. Knuth, © 1996-2023 Hàn Thế Thành\n";
const BROKEN_BIBER: &str = "Error: lipo: can't figure out the architecture type of: /var/folders/x/par-62/cache/biber\nmore\n";

#[test]
fn versions_come_from_real_version_output() {
    let cases = [
        (PDFTEX, "1.40.29"),
        (XETEX, "0.999998"),
        (LUATEX, "1.24.0"),
        (LATEXMK, "4.88"),
        (TECTONIC, "0.17.0"),
        (BIBTEX, "0.99e"),
        (BIBER, "2.22"),
        (TEXCOUNT, "3.1.1"),
        (MIKTEX_PDFTEX, "4.20"),
    ];
    for (output, version) in cases {
        assert_eq!(parse_version(output).as_deref(), Some(version), "{output}");
    }
    assert_eq!(parse_version(""), None);
    assert_eq!(parse_version("no number here"), None);
}

#[test]
fn a_tool_that_won_t_run_is_broken_with_its_first_line() {
    let run = Probe {
        ok: false,
        missing: false,
        stdout: String::new(),
        stderr: BROKEN_BIBER.into(),
    };
    let check = tool_check(
        "biber",
        Some("/Library/TeX/texbin/biber".into()),
        Some(&run),
    );
    assert_eq!(check.status, CheckStatus::Broken);
    assert_eq!(
        check.detail.as_deref(),
        Some(
            "Installed but not working: Error: lipo: can't figure out the architecture type of: /var/folders/x/par-62/cache/biber"
        )
    );
    let missing = tool_check("latexmk", None, None);
    assert_eq!(missing.status, CheckStatus::Missing);
    assert_eq!(
        missing.hint.as_deref(),
        Some(if cfg!(windows) {
            windows_tex()
        } else {
            MAC_TEX
        })
    );
    let ok = Probe {
        ok: true,
        missing: false,
        stdout: PDFTEX.into(),
        stderr: String::new(),
    };
    let found = tool_check("pdflatex", Some("/x/pdflatex".into()), Some(&ok));
    assert_eq!(
        (found.status, found.version.as_deref()),
        (CheckStatus::Ok, Some("1.40.29"))
    );
}

#[test]
fn tectonic_needs_its_own_biber() {
    let own = tectonic_biber(
        Some("/d/engines/biber/biber".into()),
        "2.17",
        Some("2.22".into()),
    );
    assert_eq!(
        (own.status, own.version.as_deref()),
        (CheckStatus::Ok, Some("2.17"))
    );
    let none = tectonic_biber(None, "2.17", Some("2.22".into()));
    assert_eq!(none.status, CheckStatus::Missing);
    assert!(none.detail.unwrap().contains("is 2.22"));
    assert!(none.hint.unwrap().starts_with("Download Biber 2.17"));
    assert_eq!(
        tectonic_biber(None, "2.17", Some("2.17".into()))
            .detail
            .as_deref(),
        Some("Not downloaded")
    );
}

#[test]
fn python_hints_as_2_8_gave_them() {
    let python = Path::new("/opt/py/bin/python3");
    let no_ddgs = Probe {
        ok: false,
        missing: false,
        stdout: String::new(),
        stderr: "ModuleNotFoundError".into(),
    };
    let check = python_check(python, &no_ddgs);
    assert_eq!(
        check.hint.as_deref(),
        Some("/opt/py/bin/python3 -m pip install ddgs")
    );
    assert_eq!(check.path.as_deref(), Some(python));
    let gone = Probe {
        ok: false,
        missing: true,
        stdout: String::new(),
        stderr: String::new(),
    };
    assert_eq!(
        python_check(python, &gone).hint.as_deref(),
        Some("Install Python 3, then: python3 -m pip install ddgs")
    );
    let ok = Probe {
        ok: true,
        missing: false,
        stdout: String::new(),
        stderr: String::new(),
    };
    assert_eq!(python_check(python, &ok).status, CheckStatus::Ok);
}

#[test]
fn tex_names_as_the_setup_page_gave_them() {
    let cases = [
        (
            "/usr/local/texlive/2026/bin/universal-darwin/pdftex",
            "TeX Live 2026",
        ),
        (r"C:\texlive\2025\bin\windows\pdflatex.exe", "TeX Live 2025"),
        (
            r"C:\Program Files\MiKTeX\miktex\bin\x64\pdflatex.exe",
            "MiKTeX",
        ),
        ("/Library/TeX/texbin/pdflatex", "TeX Live"),
        ("/opt/tex/pdflatex", "the TeX on this computer"),
    ];
    for (path, name) in cases {
        assert_eq!(tex_name(Path::new(path)), name);
    }
}

#[cfg(unix)]
#[tokio::test]
async fn the_check_runs_what_it_finds_and_remembers_what_worked() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let script = |name: &str, body: &str| {
        let file = bin.join(name);
        std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let count = dir.path().join("count");
    script(
        "pdflatex",
        &format!(
            "echo run >> '{}'; echo '{}'",
            count.display(),
            PDFTEX.lines().next().unwrap()
        ),
    );
    script("biber", "echo 'lipo: bad' >&2; exit 1");
    let paths = spectrum_core::AppPaths::new(
        dir.path().join("data"),
        dir.path().join("logs"),
        dir.path().join("p"),
    );
    let manifest = EngineManifest::bundled().unwrap();
    let engines = Engines::new(&paths, None, bin.clone().into_os_string(), &manifest);
    let checker = SystemChecker::new();
    let report = checker.check(&engines, &manifest, false).await;
    let row = |name: &str| {
        report
            .tools
            .iter()
            .find(|t| t.name == name)
            .unwrap()
            .clone()
    };
    assert_eq!(row("pdflatex").version.as_deref(), Some("1.40.29"));
    assert_eq!(row("biber").status, CheckStatus::Broken);
    assert_eq!(row("xelatex").status, CheckStatus::Missing);
    assert_eq!(report.tools.len(), 8);
    assert_eq!(report.tectonic_biber.status, CheckStatus::Missing);
    assert_eq!(report.tex_name.as_deref(), Some("the TeX on this computer"));
    checker.check(&engines, &manifest, false).await;
    assert_eq!(std::fs::read_to_string(&count).unwrap().lines().count(), 1);
    checker.check(&engines, &manifest, true).await;
    assert_eq!(std::fs::read_to_string(&count).unwrap().lines().count(), 2);
}
