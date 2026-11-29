//! What a running compile is doing, from its output so far, for the line over its live output and the Logs tab
//! (2.8's `compileStatus.ts`). Neither Tectonic nor `MiKTeX` knows how many files it will download, so the line
//! counts the ones so far rather than showing a percentage.

/// This many downloads in one compile, and it's Tectonic's first: the status line says so.
const FIRST_COMPILE: usize = 20;
const FIRST_COMPILE_NOTE: &str =
    ". The first compile downloads the packages it needs; later ones are quick.";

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

fn files(count: usize) -> String {
    format!("{count} {}", if count == 1 { "file" } else { "files" })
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
        return "Starting…".to_owned();
    };
    let count = notes
        .iter()
        .filter(|n| n.starts_with("downloading "))
        .count();
    if let Some(name) = last.strip_prefix("downloading ") {
        let note = if count >= FIRST_COMPILE {
            FIRST_COMPILE_NOTE
        } else {
            ""
        };
        return format!("Downloading {name}… ({} so far){note}", files(count));
    }
    if crate::regex(r"^Rerunning TeX\b").is_match(last) {
        return "Running TeX again".to_owned();
    }
    if crate::regex(r"^Running TeX\b").is_match(last) {
        return "Running TeX".to_owned();
    }
    if let Some(c) = crate::regex(r"^Running (?:external tool )?(\S+)").captures(last) {
        return format!("Running {}", tool(&c[1]));
    }
    if last.starts_with("Writing") {
        return "Writing the PDF".to_owned();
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
        (r"^This is BibTeX\b", |_| "Running BibTeX".into()),
        (r"^INFO - This is Biber\b", |_| "Running Biber".into()),
        (r"^This is makeindex\b", |_| "Running MakeIndex".into()),
        (r"^makeglossaries(?:\.lua)? version\b", |_| {
            "Running makeglossaries".into()
        }),
        (r"^Run number (\d+) of rule '(\S+?)[\s']", |m| {
            format!("Running {} (run {})", tool(&m[2]), &m[1])
        }),
        (r"^starting package maintenance\b", |_| {
            "MiKTeX is installing packages…".into()
        }),
        (r"^downloading \S*/miktex-zzdb\S*", |_| {
            "MiKTeX is reading its package list…".into()
        }),
        (
            r"^(?:downloading \S*/|extracting files from )([^/\s]+)\.tar\.lzma",
            |m| format!("MiKTeX is installing {}…", &m[1]),
        ),
        (r"^={40,}$", |_| String::new()),
    ];
    let marks: Vec<_> = marks
        .iter()
        .map(|(p, say)| (crate::regex(p), say))
        .collect();
    let mut last = 0;
    let mut status = "Starting…".to_owned();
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
    let written = format!(
        "{} {} so far",
        pages.len(),
        if pages.len() == 1 { "page" } else { "pages" }
    );
    let doing = match (&file, pages.last()) {
        (Some(f), p) if p.is_none_or(|p| f.get(0).is_some_and(|m| m.start() > p.start())) => {
            let name = f[1].rsplit(['/', '\\']).next().unwrap_or(&f[1]);
            if pages.is_empty() {
                format!("reading {name}")
            } else {
                format!("reading {name}, {written}")
            }
        }
        (_, Some(_)) => written,
        _ => "starting".to_owned(),
    };
    format!("Running {engine}, pass {passes}: {doing}")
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
