//! What a running compile is doing, from its output so far, for the line over its live output and the Logs tab
//! (2.8's `compileStatus.ts`). Neither Tectonic nor `MiKTeX` knows how many files it will download, so the line
//! counts the ones so far rather than showing a percentage.

use spectrum_core::notices::compile::Key as K;
use spectrum_core::{notice_fill, notice_text};

/// This many downloads in one compile, and it's Tectonic's first: the status line says so.
const FIRST_COMPILE: usize = 20;

fn tool(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "biber" => "Biber",
        "bibtex" => "BibTeX",
        "makeindex" => "MakeIndex",
        "makeglossaries" => "makeglossaries",
        "xdvipdfmx" => "xdvipdfmx",
        "pdflatex" => "pdfLaTeX",
        "xelatex" => "XeLaTeX",
        "lualatex" => "LuaLaTeX",
        _ => return name.to_owned(),
    }
    .to_owned()
}

/// What a line of the log says the compile is doing.
type Say = fn(&regex::Captures) -> String;

fn running(tool: &str) -> String {
    notice_fill(K::StatusRunning, &[("tool", &tool)])
}

/// The status line: "Downloading latex.ltx… (37 files so far)", "Running pdfLaTeX, pass 2: reading article.cls".
pub fn compile_status(engine: &str, output: &[String]) -> String {
    if engine == "tectonic" {
        tectonic_status(output)
    } else {
        tex_status(output)
    }
}

/// Tectonic's, from its latest note.
fn tectonic_status(output: &[String]) -> String {
    let notes: Vec<String> = output
        .iter()
        .filter_map(|l| l.strip_prefix("note: "))
        .map(|n| n.trim().trim_end_matches("...").trim_end().to_owned())
        .collect();
    let Some(last) = notes.last() else {
        return notice_text(K::StatusStarting).to_owned();
    };
    let count = notes
        .iter()
        .filter(|n| n.starts_with("downloading "))
        .count();
    if let Some(name) = last.strip_prefix("downloading ") {
        let key = match count {
            1 => K::StatusDownloadingOne,
            n if n >= FIRST_COMPILE => K::StatusDownloadingFirst,
            _ => K::StatusDownloading,
        };
        return notice_fill(key, &[("name", &name), ("count", &count)]);
    }
    if crate::regex(r"^Rerunning TeX\b").is_match(last) {
        return notice_text(K::StatusTexAgain).to_owned();
    }
    if crate::regex(r"^Running TeX\b").is_match(last) {
        return notice_text(K::StatusTex).to_owned();
    }
    if let Some(c) = crate::regex(r"^Running (?:external tool )?(\S+)").captures(last) {
        return notice_fill(K::StatusRunning, &[("tool", &tool(&c[1]))]);
    }
    if last.starts_with("Writing") {
        return notice_text(K::StatusWriting).to_owned();
    }
    let mut chars = last.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// pdfLaTeX's, `XeLaTeX`'s, `LuaLaTeX`'s and latexmk's: the latest program to start and, in a TeX pass, what
/// it's reading.
fn tex_status(output: &[String]) -> String {
    // TeX breaks its lines at 79 characters, paths too
    let mut lines: Vec<String> = Vec::new();
    let mut carry = String::new();
    for line in output {
        carry.push_str(line);
        if line.chars().count() != 79 {
            lines.push(std::mem::take(&mut carry));
        }
    }
    if !carry.is_empty() {
        lines.push(carry);
    }
    let banner = crate::regex(r"^This is (pdfTeX|XeTeX|LuaHBTeX|LuaTeX|e-TeX|TeX), Version");
    let marks: [(&str, Say); 9] = [
        (r"^This is BibTeX\b", |_| running("BibTeX")),
        (r"^INFO - This is Biber\b", |_| running("Biber")),
        (r"^This is makeindex\b", |_| running("MakeIndex")),
        (r"^makeglossaries(?:\.lua)? version\b", |_| {
            running("makeglossaries")
        }),
        (r"^Run number (\d+) of rule '(\S+?)[\s']", |m| {
            notice_fill(
                K::StatusRunningRun,
                &[("tool", &tool(&m[2])), ("run", &&m[1])],
            )
        }),
        (r"^starting package maintenance\b", |_| {
            notice_text(K::StatusMiktexInstalling).into()
        }),
        (r"^downloading \S*/miktex-zzdb\S*", |_| {
            notice_text(K::StatusMiktexList).into()
        }),
        (
            r"^(?:downloading \S*/|extracting files from )([^/\s]+)\.tar\.lzma",
            |m| notice_fill(K::StatusMiktexPackage, &[("package", &&m[1])]),
        ),
        (r"^={40,}$", |_| String::new()),
    ];
    let marks: Vec<_> = marks
        .iter()
        .map(|(p, say)| (crate::regex(p), say))
        .collect();
    let mut last = 0;
    let mut status = notice_text(K::StatusStarting).to_owned();
    let mut passes = 0;
    let mut engine = "TeX";
    for (at, line) in lines.iter().enumerate() {
        if let Some(b) = banner.captures(line) {
            passes += 1;
            engine = match &b[1] {
                "pdfTeX" => "pdfLaTeX",
                "XeTeX" => "XeLaTeX",
                "LuaHBTeX" | "LuaTeX" => "LuaLaTeX",
                _ => "TeX",
            };
            last = at;
            status = String::new();
            continue;
        }
        if let Some((m, say)) = marks
            .iter()
            .find_map(|(re, say)| re.captures(line).map(|m| (m, say)))
        {
            last = at;
            status = say(&m);
        }
    }
    if !status.is_empty() {
        return status;
    }
    // in a TeX pass: the file it opened last, and the pages it has written
    let pass = lines[last..].join("\n");
    let opened = crate::regex(
        r#"\("?((?:[A-Za-z]:)?[^()"\n]*?\.(?:tex|sty|cls|clo|cfg|def|fd|ltx|bbl|aux|toc|lof|lot|ind|gls|nav|out|lbx|bbx|cbx|dbx))"?(?:[\s()"]|$)"#,
    );
    let page = crate::regex(r"(?m)(?:^|[\s)\]])\[\d+(?:[\s{<\]]|$)");
    let file = opened.captures_iter(&pass).last();
    let pages: Vec<_> = page.find_iter(&pass).collect();
    let (key, name) = match (&file, pages.last()) {
        (Some(f), p) if p.is_none_or(|p| f.get(0).is_some_and(|m| m.start() > p.start())) => {
            let name = f[1].rsplit(['/', '\\']).next().unwrap_or(&f[1]);
            let key = match pages.len() {
                0 => K::PassReading,
                1 => K::PassReadingPage,
                _ => K::PassReadingPages,
            };
            (key, name)
        }
        (_, Some(_)) if pages.len() == 1 => (K::PassPage, ""),
        (_, Some(_)) => (K::PassPages, ""),
        _ => (K::PassStarting, ""),
    };
    notice_fill(
        key,
        &[
            ("engine", &engine),
            ("pass", &passes),
            ("file", &name),
            ("pages", &pages.len()),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn tectonic_counts_its_downloads() {
        assert_eq!(compile_status("tectonic", &[]), "Starting…");
        let out = lines("note: downloading latex.ltx\nnote: downloading article.cls");
        assert_eq!(
            compile_status("tectonic", &out),
            "Downloading article.cls… (2 files so far)"
        );
        let many: Vec<String> = (0..20)
            .map(|i| format!("note: downloading f{i}.sty"))
            .collect();
        assert!(compile_status("tectonic", &many).ends_with("later ones are quick."));
        assert_eq!(
            compile_status("tectonic", &lines("note: Running TeX ...")),
            "Running TeX"
        );
        assert_eq!(
            compile_status("tectonic", &lines("note: Running external tool biber ...")),
            "Running Biber"
        );
        assert_eq!(
            compile_status("tectonic", &lines("note: Writing `main.pdf`")),
            "Writing the PDF"
        );
    }

    #[test]
    fn tex_says_its_pass_and_file() {
        let out = lines(
            "This is pdfTeX, Version 3.141592653\n(./main.tex (/usr/share/article.cls\n[1] [2",
        );
        assert_eq!(
            compile_status("pdflatex", &out),
            "Running pdfLaTeX, pass 1: 2 pages so far"
        );
        let out = lines("This is XeTeX, Version 3\n(./main.tex (/texmf/article.cls");
        assert_eq!(
            compile_status("xelatex", &out),
            "Running XeLaTeX, pass 1: reading article.cls"
        );
        let out = lines("This is pdfTeX, Version 3\nThis is BibTeX, Version 0.99d");
        assert_eq!(compile_status("pdflatex", &out), "Running BibTeX");
        let out = lines("Run number 2 of rule 'pdflatex'");
        assert_eq!(compile_status("latexmk", &out), "Running pdfLaTeX (run 2)");
    }
}
