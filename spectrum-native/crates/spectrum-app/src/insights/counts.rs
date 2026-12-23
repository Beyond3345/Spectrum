//! What the compile and the TeX tools know (2.8.1's `statsService.js`): texcount's word counts,
//! each label's number and page from the last compile's `.aux` (Typst: its own `typst eval`), and
//! whether the source has changed since. Blocking; the panel runs these off the UI thread.

use super::scan::{Place, Words};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// texcount's count, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Texcount {
    Counted(Words),
    /// texcount isn't installed.
    Missing,
    /// It ran and failed: its own last words, or what stopped it.
    Failed(Why),
}

/// Why texcount failed: its own last words, or what Spectrum saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// texcount's (or the system's) own words, as they were.
    Said(String),
    /// It ran longer than 20 seconds and was stopped.
    TimedOut,
    /// It couldn't read this file.
    Unread(String),
    /// It failed and said nothing.
    Failed,
}

const TEXCOUNT_FIELDS: [&str; 5] = [
    "Words in text",
    "Words in headers",
    "Words outside text (captions, etc.)",
    "Number of math inlines",
    "Number of math displayed",
];

/// texcount's summary lines; the last of each wins (the total after the per-file reports).
pub fn parse_texcount(output: &str) -> Words {
    let field = |label: &str| {
        output
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix(label)?.strip_prefix(':'))
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0)
    };
    let [text, headers, outside, inline, display] = TEXCOUNT_FIELDS.map(field);
    Words {
        words: text + headers + outside,
        in_text: text,
        in_headers: headers,
        outside_text: Some(outside),
        maths_inline: inline,
        maths_display: display,
    }
}

enum Run {
    Done(String),
    Failed(Why),
    /// It couldn't open a file by name (a non-ASCII path Perl can't spell on Windows).
    Unread(String),
}

/// How long texcount or `typst eval` may take.
const LIMIT: Duration = Duration::from_secs(20);

/// Runs `command` with `input` on its standard input, stopped after `limit`: how it ended, its output and its
/// errors.
pub(super) fn run_limited(
    command: &mut Command,
    input: Option<&str>,
    limit: Duration,
) -> Result<(ExitStatus, String, String), Why> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => return Err(Why::Said(err.to_string())),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.unwrap_or_default().to_owned();
        std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    }
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(40)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Why::TimedOut);
            }
            Err(e) => return Err(Why::Said(e.to_string())),
        }
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    Ok((status, stdout, stderr))
}

/// Runs texcount in `root` with `args`, `input` on its standard input.
fn run_texcount(texcount: &Path, root: &Path, args: &[&str], input: Option<&str>) -> Run {
    let mut command = Command::new(texcount);
    command.args(args).current_dir(root);
    let (status, stdout, stderr) = match run_limited(&mut command, input, LIMIT) {
        Ok(ran) => ran,
        Err(why) => return Run::Failed(why),
    };
    // texcount counts nothing for a file it couldn't open, yet exits 0
    if let Some(at) = stdout.find("!!! File not found or not readable: ") {
        let name = stdout[at + 36..]
            .split(" !!!")
            .next()
            .unwrap_or_default()
            .trim();
        return Run::Unread(name.to_owned());
    }
    if !status.success() {
        let said = format!("{stderr}\n{stdout}");
        let last = said.lines().map(str::trim).rfind(|l| !l.is_empty());
        return Run::Failed(last.map_or(Why::Failed, |l| Why::Said(l.chars().take(300).collect())));
    }
    Run::Done(stdout)
}

/// texcount's count of `doc` and its `\input` and `\include` files. `inlined` is the document's
/// files' text, handed over on standard input when texcount can't open them by name (Perl on
/// Windows can't spell a folder like 大學 in an English locale).
pub fn texcount(texcount: Option<&Path>, root: &Path, doc: &Path, inlined: &str) -> Texcount {
    let Some(texcount) = texcount else {
        return Texcount::Missing;
    };
    let main = format!("./{}", doc.to_string_lossy().replace('\\', "/"));
    // -dir: included files from the main file's folder, as in the compile
    let args: Vec<&str> = if cfg!(windows) {
        vec!["-inc", "-utf8", "-dir", &main]
    } else {
        vec!["-inc", "-total", "-utf8", "-dir", &main]
    };
    let first = match run_texcount(texcount, root, &args, None) {
        // the Windows launcher can turn an unspellable name into a glob that matches nothing:
        // without the per-file report, nothing was read
        Run::Done(out) if cfg!(windows) && !out.lines().any(|l| l.starts_with("File: ")) => {
            Run::Unread(doc.display().to_string())
        }
        other => other,
    };
    match first {
        Run::Done(out) => Texcount::Counted(parse_texcount(&out)),
        Run::Failed(why) => Texcount::Failed(why),
        Run::Unread(_) => {
            match run_texcount(texcount, root, &["-total", "-utf8", "-"], Some(inlined)) {
                Run::Done(out) => Texcount::Counted(parse_texcount(&out)),
                Run::Failed(why) => Texcount::Failed(why),
                Run::Unread(name) => Texcount::Failed(Why::Unread(name)),
            }
        }
    }
}

/// Numbers and pages from the last compile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compiled {
    pub labels: HashMap<String, Place>,
    /// The contents' headings in order: (level, place); Typst's levels are `1`, `2` ….
    pub headings: Vec<(String, Place)>,
    /// When the compile wrote them; `None` when the document hasn't compiled.
    pub at: Option<SystemTime>,
}

/// The index of the brace closing the group that opens at `open`.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in text.bytes().enumerate().skip(open) {
        match c {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// A number or page as text: `\textup {(a)}` gives `(a)`.
fn plain(tex: &str) -> String {
    let mut out = String::new();
    let mut chars = tex.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                while chars
                    .next_if(|n| n.is_ascii_alphabetic() || *n == '@')
                    .is_some()
                {}
                while chars.next_if(|n| *n == ' ').is_some() {}
            }
            '{' | '}' => {}
            _ => out.push(c),
        }
    }
    out.trim().to_owned()
}

/// The labels an `.aux` defines, `\newlabel{key}{{number}{page}…}`; cleveref's copies left out.
pub fn parse_labels(aux: &str) -> HashMap<String, Place> {
    let mut labels = HashMap::new();
    for (at, _) in aux.match_indices("\\newlabel{") {
        let key_open = at + 9;
        let Some(key_close) = closing(aux, key_open) else {
            continue;
        };
        let value = key_close + 1;
        if !aux[value..].starts_with("{{") {
            continue;
        }
        let Some(number_close) = closing(aux, value + 1) else {
            continue;
        };
        if aux.as_bytes().get(number_close + 1) != Some(&b'{') {
            continue;
        }
        let Some(page_close) = closing(aux, number_close + 1) else {
            continue;
        };
        let key = &aux[key_open + 1..key_close];
        if key.ends_with("@cref") {
            continue;
        }
        labels.insert(
            key.to_owned(),
            Place {
                number: plain(&aux[value + 2..number_close]),
                page: plain(&aux[number_close + 2..page_close]),
            },
        );
    }
    labels
}

/// The headings an `.aux` lists for the contents, in order:
/// `\@writefile{toc}{\contentsline {section}{\numberline {1}Title}{page}…}`.
pub fn parse_headings(aux: &str) -> Vec<(String, Place)> {
    const START: &str = "\\@writefile{toc}{\\contentsline";
    let mut out = Vec::new();
    for (at, _) in aux.match_indices(START) {
        let rest = &aux[at + START.len()..];
        let Some(level_open) = rest.find('{') else {
            continue;
        };
        let Some(level_close) = rest[level_open..].find('}').map(|c| level_open + c) else {
            continue;
        };
        let level = rest[level_open + 1..level_close].trim().to_owned();
        let title_open = level_close + 1;
        if rest.as_bytes().get(title_open) != Some(&b'{') {
            continue;
        }
        let Some(title_close) = closing(rest, title_open) else {
            continue;
        };
        if rest.as_bytes().get(title_close + 1) != Some(&b'{') {
            continue;
        }
        let Some(page_close) = closing(rest, title_close + 1) else {
            continue;
        };
        let title = rest[title_open + 1..title_close].trim_start();
        let number = title
            .strip_prefix("\\numberline")
            .map(str::trim_start)
            .and_then(|t| t.strip_prefix('{'))
            .and_then(|t| t.find('}').map(|c| plain(&t[..c])))
            .unwrap_or_default();
        out.push((
            level,
            Place {
                number,
                page: plain(&rest[title_close + 2..page_close]),
            },
        ));
    }
    out
}

/// An `.aux` with the `\include`d chapters' `.aux` its `\@input` lines name in their places.
fn aux_in_order(store: &Path, rel: &str, depth: usize, out: &mut String) {
    let Ok(text) = std::fs::read_to_string(store.join(rel)) else {
        return;
    };
    let mut last = 0;
    for (at, _) in text.match_indices("\\@input{") {
        let Some(close) = text[at..].find('}').map(|c| at + c) else {
            continue;
        };
        out.push_str(&text[last..at]);
        if depth < 20 {
            aux_in_order(store, &text[at + 8..close], depth + 1, out);
        }
        last = close + 1;
    }
    out.push_str(&text[last..]);
}

/// The document's labels and contents headings from its last good compile's kept `.aux`
/// (spectrum-compile keeps it in `<cache>/aux-files/<doc>/<name>.aux`).
pub fn latex_compiled(cache_dir: &Path, doc: &Path) -> Compiled {
    let store = cache_dir.join("aux-files").join(doc);
    let own = format!(
        "{}.aux",
        doc.file_stem().unwrap_or_default().to_string_lossy()
    );
    let at = std::fs::metadata(store.join(&own))
        .and_then(|m| m.modified())
        .ok();
    let mut aux = String::new();
    aux_in_order(&store, &own, 0, &mut aux);
    Compiled {
        labels: parse_labels(&aux),
        headings: parse_headings(&aux),
        at,
    }
}

/// What Typst knows of a compiled document: every heading's number and page, every label's.
const ELEMENTS: &str = r#"{
  let plain(c) = if c == none { "" } else if type(c) == str { c } else if c.func() == [ ].func() { " " } else if c.has("text") { plain(c.text) } else if c.has("children") { c.children.map(plain).sum(default: "") } else if c.has("body") { plain(c.body) } else { "" }
  let shown(e, c) = if e.numbering == none { "" } else if type(e.numbering) == str { numbering(e.numbering, ..c.at(e.location())).trim(regex("[.:)]"), at: end).trim("(", at: start) } else if e.func() == heading { c.at(e.location()).map(str).join(".") } else { (counter(heading).at(e.location()).first(), ..c.at(e.location())).map(str).join(".") }
  let names = (NAMES)
  let labelled = names.map(name => {
    let found = query(selector(label(name)))
    if found.len() == 0 { return none }
    let e = found.first()
    let kind = e.func()
    (label: name, page: e.location().page(), number: if kind == heading {
      shown(e, counter(heading))
    } else if kind == figure {
      shown(e, e.counter)
    } else if kind == math.equation {
      shown(e, counter(math.equation))
    } else { "" })
  }).filter(item => item != none)
  (
    headings: query(heading).map(h => (level: h.level, number: shown(h, counter(heading)), page: h.location().page())),
    labelled: labelled
  )
}"#;

/// Typst's own numbers and pages for the document's labels and headings, by `typst eval` (0.14 and
/// later); empty when no PDF has been compiled beside it or Typst can't eval it.
pub fn typst_compiled(
    typst: Option<&Path>,
    root: &Path,
    doc: &Path,
    labels: &[String],
    fonts: &[PathBuf],
    packages: &Path,
) -> Compiled {
    let at = std::fs::metadata(root.join(doc).with_extension("pdf"))
        .and_then(|m| m.modified())
        .ok();
    let mut compiled = Compiled {
        at,
        ..Compiled::default()
    };
    let (Some(typst), Some(_)) = (typst, at) else {
        return compiled;
    };
    // a lone name in (…) is a grouping, not an array: the trailing comma keeps it one
    let names = labels.iter().fold(String::new(), |mut names, l| {
        names.push_str(&serde_json::Value::from(l.as_str()).to_string());
        names.push(',');
        names
    });
    let mut command = Command::new(typst);
    command
        .arg("eval")
        .arg("--in")
        .arg(root.join(doc))
        .arg("--root")
        .arg(root)
        .args(["--format", "json"]);
    for dir in std::iter::once(root.join("fonts")).chain(fonts.iter().cloned()) {
        if dir.is_dir() {
            command.arg("--font-path").arg(dir);
        }
    }
    command
        .arg(ELEMENTS.replace("NAMES", &names))
        .current_dir(root)
        .env("TYPST_PACKAGE_CACHE_PATH", packages);
    let output = match run_limited(&mut command, None, LIMIT) {
        Ok((status, stdout, _)) if status.success() => stdout,
        Ok((_, _, err)) => {
            tracing::debug!(%err, "typst eval failed");
            return compiled;
        }
        Err(why) => {
            tracing::debug!(?why, "typst eval gave nothing");
            return compiled;
        }
    };
    let value: serde_json::Value = serde_json::from_str(&output).unwrap_or_default();
    let text = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    };
    for item in value["labelled"].as_array().into_iter().flatten() {
        compiled.labels.insert(
            text(&item["label"]),
            Place {
                number: text(&item["number"]),
                page: text(&item["page"]),
            },
        );
    }
    for heading in value["headings"].as_array().into_iter().flatten() {
        compiled.headings.push((
            text(&heading["level"]),
            Place {
                number: text(&heading["number"]),
                page: text(&heading["page"]),
            },
        ));
    }
    compiled
}

/// The source changed since `at`: one of `files` (under `root`) is newer.
pub fn stale(at: Option<SystemTime>, root: &Path, files: &[PathBuf]) -> bool {
    let Some(at) = at else { return true };
    files.iter().any(|rel| {
        std::fs::metadata(root.join(rel))
            .and_then(|m| m.modified())
            .is_ok_and(|m| m > at)
    })
}
