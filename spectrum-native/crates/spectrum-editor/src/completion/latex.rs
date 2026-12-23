//! 2.8's `latexCompletionSource`: after `\` (or `/` starting a word in prose) the commands and
//! environments that work there, by mode and by the packages the project loads, and in the braces
//! of `\ref`, `\cite`, `\usepackage`, `\includegraphics` and the like what goes in them. The tables
//! are 2.8's `latexCommands.ts`, `latexEnvs.ts` and siunitx's units, as `latex.json`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use spectrum_i18n::editor::Key as T;
use spectrum_i18n::{Locale, Message as _};

use super::{CompletionItem, CompletionKind, ProjectWords};

/// What `available_envs` names an environment the project defines (shown in the UI's language).
const THIS_PROJECT: &str = "this project";
use crate::tex_context::{Mode, math_opening, tex_context};

/// One level of a snippet's body, as 2.8 indented environments.
const INDENT: &str = "    ";
/// How far back the argument of `\cite{` and the like is looked for.
const ARG_WINDOW: usize = 2000;

// 2.8's flags, one per table column
#[allow(clippy::struct_excessive_bools)]
#[derive(Deserialize)]
struct Cmd {
    name: String,
    #[serde(default)]
    args: Option<String>,
    #[serde(default)]
    snippet: Option<String>,
    mode: String,
    pkg: String,
    #[serde(default)]
    glyph: Option<String>,
    #[serde(default)]
    common: bool,
    #[serde(default)]
    numbered: bool,
    #[serde(default)]
    display: bool,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    preamble: bool,
}

#[derive(Deserialize)]
struct Data {
    commands: Vec<Cmd>,
    packages: Vec<String>,
    classes: Vec<String>,
    #[serde(rename = "bibStyles")]
    bib_styles: Vec<String>,
    #[serde(rename = "COMMON_ENVS")]
    common_envs: Vec<String>,
    #[serde(rename = "MATHS_ONLY_ENVS")]
    maths_only_envs: HashSet<String>,
    #[serde(rename = "KERNEL_ENVS")]
    kernel_envs: Vec<String>,
    #[serde(rename = "PACKAGE_ENVS")]
    package_envs: HashMap<String, Vec<String>>,
    #[serde(rename = "PACKAGE_IMPLIES")]
    package_implies: HashMap<String, Vec<String>>,
    #[serde(rename = "LIBRARY_ENVS")]
    library_envs: HashMap<String, HashMap<String, Vec<String>>>,
    #[serde(rename = "LIBRARY_OF")]
    library_of: HashMap<String, String>,
    /// name → [text after `\begin{name}`, body lines, the line the cursor goes to]
    #[serde(rename = "ENV_SNIPPETS")]
    env_snippets: HashMap<String, Vec<serde_json::Value>>,
    #[serde(rename = "ALGORITHM2E_SNIPPET")]
    algorithm2e: Vec<serde_json::Value>,
    units: BTreeMap<String, String>,
    prefixes: BTreeMap<String, String>,
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    serde_json::from_str(include_str!("latex.json")).unwrap_or_else(|err| {
        tracing::error!(%err, "the LaTeX completion tables don't read");
        Data {
            commands: Vec::new(),
            packages: Vec::new(),
            classes: Vec::new(),
            bib_styles: Vec::new(),
            common_envs: Vec::new(),
            maths_only_envs: HashSet::new(),
            kernel_envs: Vec::new(),
            package_envs: HashMap::new(),
            package_implies: HashMap::new(),
            library_envs: HashMap::new(),
            library_of: HashMap::new(),
            env_snippets: HashMap::new(),
            algorithm2e: Vec::new(),
            units: BTreeMap::new(),
            prefixes: BTreeMap::new(),
        }
    })
});

pub(crate) fn re(pattern: &str) -> Regex {
    // the patterns are constants; a broken one is a bug the tests catch
    Regex::new(pattern).unwrap_or_else(|_| Regex::new("$^").unwrap_or_else(|_| unreachable!()))
}

const VERBATIM_ENVS: [&str; 7] = [
    "verbatim",
    "verbatim*",
    "lstlisting",
    "minted",
    "comment",
    "Verbatim",
    "Verbatim*",
];
const NOT_DISPLAY: [&str; 3] = ["math", "tikzcd", "mathpar"];

/// What one TeX file loads and defines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TexScan {
    /// The project file it came from.
    pub file: String,
    pub packages: Vec<String>,
    pub classes: Vec<String>,
    /// `(package, library)` from `\usetikzlibrary` and the like.
    pub libraries: Vec<(String, String)>,
    /// The environments it defines.
    pub defined: Vec<String>,
    pub labels: Vec<String>,
    /// Its own commands: name, mandatory arguments, only in maths.
    pub commands: Vec<(String, usize, bool)>,
    /// xr's `\externaldocument[prefix]{name}`: (prefix, name).
    pub externals: Vec<(String, String)>,
    /// The names it `\input`s, `\include`s or `\subfile`s, as written.
    pub inputs: Vec<String>,
}

/// The labels of the documents a scan `\externaldocument`s (and of the files those pull in),
/// with the link's prefix, as scans of their own: 2.8's `scanProject` with `follow`. A link
/// without a prefix adds nothing (its labels are in the list already); links aren't followed
/// further, so two documents that link each other can't loop.
pub fn link_external_labels(scans: &mut Vec<TexScan>) {
    let files: HashSet<std::path::PathBuf> = scans.iter().map(|s| s.file.clone().into()).collect();
    let by_file: HashMap<&str, &TexScan> = scans.iter().map(|s| (s.file.as_str(), s)).collect();
    let mut linked = Vec::new();
    for scan in scans.iter() {
        let dir = std::path::Path::new(&scan.file)
            .parent()
            .unwrap_or(std::path::Path::new(""));
        for (prefix, name) in scan.externals.iter().filter(|(p, _)| !p.is_empty()) {
            let file = if name.to_ascii_lowercase().ends_with(".tex") {
                name.clone()
            } else {
                format!("{name}.tex")
            };
            let target = crate::includes::normalise(&dir.join(file))
                .to_string_lossy()
                .replace('\\', "/");
            if target == scan.file || !by_file.contains_key(target.as_str()) {
                continue;
            }
            // the target and what it pulls in, each once
            let mut queue = vec![target.clone()];
            let mut labels = Vec::new();
            let mut ix = 0;
            while let Some(path) = queue.get(ix).cloned() {
                ix += 1;
                let Some(other) = by_file.get(path.as_str()) else {
                    continue;
                };
                labels.extend(other.labels.iter().map(|l| format!("{prefix}{l}")));
                for input in &other.inputs {
                    if let Some(p) = crate::resolve_include(
                        crate::Language::Latex,
                        path.as_ref(),
                        target.as_ref(),
                        input,
                        &files,
                    ) {
                        let p = p.to_string_lossy().replace('\\', "/");
                        if !queue.contains(&p) {
                            queue.push(p);
                        }
                    }
                }
            }
            linked.push(TexScan {
                file: target,
                labels,
                ..TexScan::default()
            });
        }
    }
    scans.extend(linked);
}

/// TeX without its comments (an escaped `\%` stays).
pub(crate) fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '%' => {
                for next in chars.by_ref() {
                    if next == '\n' || next == '\r' {
                        out.push(next);
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// A command name in a definition: `{\name}` or `\name` not followed by a letter or `@`.
fn defined_name(caps: &regex::Captures, src: &str) -> Option<String> {
    if let Some(m) = caps.name("braced") {
        return Some(m.as_str().to_owned());
    }
    let m = caps.name("bare")?;
    let next = src[m.end()..].chars().next();
    (!next.is_some_and(|c| c.is_ascii_alphabetic() || c == '@')).then(|| m.as_str().to_owned())
}

fn is_valid_env(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | '*' | '-'))
}

fn names(list: &str) -> impl Iterator<Item = String> + '_ {
    list.split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
}

/// 2.8's `scanTex`: what a file loads, defines and labels.
#[allow(clippy::too_many_lines, clippy::items_after_statements)]
pub fn scan_tex(file: &str, src: &str) -> TexScan {
    static LOAD: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"\\(usepackage|RequirePackage|documentclass|LoadClass)(?:WithOptions)?\s*(?:\[[^\]]*\]\s*)?\{([^}]+)\}",
        )
    });
    static LIB: LazyLock<Regex> =
        LazyLock::new(|| re(r"\\(usetikzlibrary|usepgfplotslibrary|tcbuselibrary)\s*\{([^}]+)\}"));
    static LABEL: LazyLock<Regex> = LazyLock::new(|| re(r"\\label\s*\{([^{}#\\]+)\}"));
    const NAME: &str = r"(?:\{\s*\\(?P<braced>[A-Za-z]+)\s*\}|\\(?P<bare>[A-Za-z]+))";
    static NEWCOMMAND: LazyLock<Regex> = LazyLock::new(|| {
        re(&format!(
            r"\\(?:(?:re)?newcommand|providecommand|DeclareRobustCommand)\*?\s*{NAME}\s*(?:\[(?P<n>\d)\]\s*(?P<opt>\[)?)?"
        ))
    });
    static DOCUMENTCOMMAND: LazyLock<Regex> = LazyLock::new(|| {
        re(&format!(
            r"\\(?:New|Renew|Provide|Declare)DocumentCommand\s*{NAME}\s*\{{(?P<spec>(?:[^{{}}]|\{{[^{{}}]*\}})*)\}}"
        ))
    });
    static MATHOP: LazyLock<Regex> =
        LazyLock::new(|| re(&format!(r"\\DeclareMathOperator\*?\s*{NAME}")));
    static PAIRED: LazyLock<Regex> =
        LazyLock::new(|| re(&format!(r"\\DeclarePairedDelimiter(?:X|XPP)?\s*{NAME}")));
    static DEF: LazyLock<Regex> =
        LazyLock::new(|| re(r"\\(?:[egx]?def|let)\s*\\(?P<bare>[A-Za-z]+)"));
    static ENV_DEFINERS: LazyLock<Vec<(Regex, bool, &str)>> = LazyLock::new(|| {
        let def = |cmds: &str, star: bool, prefix: &'static str| {
            (
                re(&format!(
                    r"\\(?:{cmds})\*?\s*(?:\[[^\]]*\]\s*)?\{{([^{{}}]+)\}}"
                )),
                star,
                prefix,
            )
        };
        vec![
            def(
                "(?:re)?newenvironmentx?|(?:New|Renew|Provide|Declare)DocumentEnvironment|(?:Re)?NewEnviron",
                false,
                "",
            ),
            def(
                "newtheorem|spnewtheorem|declaretheorem|newframedtheorem|newshadedtheorem|newmdtheoremenv|newsiamthm|newsiamremark|newdefinition|newproof",
                false,
                "",
            ),
            def(
                "(?:re)?newtcolorbox|(?:New|Renew|Provide|Declare)TColorBox|(?:re)?newtcblisting|(?:New|Renew|Provide|Declare)TCBListing",
                false,
                "",
            ),
            def(
                "(?:re)?newtcbtheorem|(?:New|Renew|Provide|Declare)TcbTheorem|newfloat|DeclareFloatingEnvironment",
                true,
                "",
            ),
            def(
                "lstnewenvironment|(?:Define|Recustom)VerbatimEnvironment|newmdenv|(?:re)?newlist|NewTasksEnvironment|NewTblrEnviron|newcases|newgathered|(?:include|exclude|special|process)comment",
                false,
                "",
            ),
            def("DeclareCaptionSubType", false, "sub"),
        ]
    });

    let src = without_comments(src);
    let mut scan = TexScan {
        file: file.to_owned(),
        ..TexScan::default()
    };
    for caps in LOAD.captures_iter(&src) {
        let list = if caps[1].to_ascii_lowercase().contains("class") {
            &mut scan.classes
        } else {
            &mut scan.packages
        };
        list.extend(names(&caps[2]));
    }
    for caps in LIB.captures_iter(&src) {
        if let Some(pkg) = DATA.library_of.get(&caps[1]) {
            for lib in names(&caps[2]) {
                scan.libraries.push((pkg.clone(), lib));
            }
        }
    }
    // a listing's or a slide's `label=` option is a label too (minted's is a caption)
    static OPTION: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?:\\begin\s*\{(?:lstlisting|frame)\}|\\lstinputlisting)\s*(?:<[^>]*>\s*)?\[((?:[^\[\]{}]|\{[^{}]*\})*)\]",
        )
    });
    static OPTION_LABEL: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?:^|,)\s*label\s*=\s*(?:\{([^{}#\\]+)\}|([^,{}#\\]+))"));
    let mut labels: Vec<(usize, String)> = LABEL
        .captures_iter(&src)
        .filter_map(|c| c.get(1))
        .map(|m| (m.start(), m.as_str().trim().to_owned()))
        .collect();
    for options in OPTION.captures_iter(&src).filter_map(|c| c.get(1)) {
        if let Some(c) = OPTION_LABEL.captures(options.as_str())
            && let Some(m) = c.get(1).or_else(|| c.get(2))
        {
            labels.push((options.start(), m.as_str().trim().to_owned()));
        }
    }
    labels.sort_by_key(|(at, _)| *at);
    scan.labels = labels.into_iter().map(|(_, label)| label).collect();
    for caps in NEWCOMMAND.captures_iter(&src) {
        if let Some(name) = defined_name(&caps, &src) {
            let n: usize = caps
                .name("n")
                .map_or(0, |m| m.as_str().parse().unwrap_or(0));
            let optional = usize::from(caps.name("opt").is_some());
            scan.commands
                .push((name, n.saturating_sub(optional), false));
        }
    }
    for caps in DOCUMENTCOMMAND.captures_iter(&src) {
        if let Some(name) = defined_name(&caps, &src) {
            static DEFAULTS: LazyLock<Regex> = LazyLock::new(|| re(r"\{[^{}]*\}"));
            let spec = DEFAULTS.replace_all(&caps["spec"], "");
            scan.commands.push((name, spec.matches('m').count(), false));
        }
    }
    for (pattern, args) in [(&*MATHOP, 0), (&*PAIRED, 1)] {
        for caps in pattern.captures_iter(&src) {
            if let Some(name) = defined_name(&caps, &src) {
                scan.commands.push((name, args, true));
            }
        }
    }
    for caps in DEF.captures_iter(&src) {
        if let Some(name) = defined_name(&caps, &src)
            && name != "csname"
        {
            scan.commands.push((name, 0, false));
        }
    }
    let mut add = |name: String| {
        if is_valid_env(&name) {
            scan.defined.push(name);
        }
    };
    for (pattern, star, prefix) in ENV_DEFINERS.iter() {
        for caps in pattern.captures_iter(&src) {
            for name in names(&caps[1]) {
                add(format!("{prefix}{name}"));
                if *star {
                    add(format!("{prefix}{name}*"));
                }
            }
        }
    }
    static MINTED: LazyLock<Regex> =
        LazyLock::new(|| re(r"\\newminted\s*(?:\[([^\]]*)\]\s*)?\{([^}]+)\}"));
    for caps in MINTED.captures_iter(&src) {
        let name = caps
            .get(1)
            .map(|m| m.as_str().trim())
            .filter(|n| !n.is_empty())
            .map_or_else(|| format!("{}code", caps[2].trim()), str::to_owned);
        add(format!("{name}*"));
        add(name);
    }
    static EXTERNAL: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\\z?externaldocument\*?\s*(?:\[([^\]]*)\]\s*)?(?:\[[^\]]*\]\s*)*\{([^}]+)\}")
    });
    scan.externals = EXTERNAL
        .captures_iter(&src)
        .map(|c| {
            let prefix = c.get(1).map_or("", |m| m.as_str()).trim().to_owned();
            (prefix, c[2].trim().to_owned())
        })
        .collect();
    scan.inputs = crate::includes(crate::Language::Latex, &src)
        .into_iter()
        .map(|i| i.name)
        .collect();
    scan
}

/// The packages and classes these files load, and what those load in turn.
fn loaded_packages<'a>(scans: impl Iterator<Item = &'a TexScan>) -> HashSet<String> {
    fn load(pkg: &str, loaded: &mut HashSet<String>) {
        if loaded.insert(pkg.to_owned())
            && let Some(more) = DATA.package_implies.get(pkg)
        {
            for next in more {
                load(next, loaded);
            }
        }
    }
    let mut loaded = HashSet::new();
    for scan in scans {
        for pkg in scan.classes.iter().chain(&scan.packages) {
            load(pkg, &mut loaded);
        }
    }
    loaded
}

/// What `\begin{` offers: name → where it comes from, the common ones first.
fn available_envs(scans: &[&TexScan]) -> Vec<(String, String)> {
    let mut envs: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |name: &str, from: &str| {
        if seen.insert(name.to_owned()) {
            envs.push((name.to_owned(), from.to_owned()));
        }
    };
    let amsmath = DATA.package_envs.get("amsmath");
    for name in &DATA.common_envs {
        let from = if amsmath.is_some_and(|a| a.contains(name)) {
            "amsmath"
        } else {
            ""
        };
        add(name, from);
    }
    for scan in scans {
        for name in &scan.defined {
            add(name, THIS_PROJECT);
        }
    }
    let mut loaded: Vec<String> = loaded_packages(scans.iter().copied()).into_iter().collect();
    loaded.sort();
    for pkg in &loaded {
        for name in DATA.package_envs.get(pkg).into_iter().flatten() {
            add(name, pkg);
        }
    }
    for scan in scans {
        for (pkg, lib) in &scan.libraries {
            let found = DATA.library_envs.get(pkg).and_then(|l| l.get(lib));
            for name in found.into_iter().flatten() {
                add(name, pkg);
            }
        }
    }
    for name in &DATA.kernel_envs {
        add(name, "");
    }
    envs
}

/// 2.8's context: maths or text, numbered display, display, preamble, open environments.
struct Context {
    mode: Mode,
    numbered: bool,
    display: bool,
    preamble: bool,
    open_envs: Vec<String>,
}

fn context_at(text: &str, pos: usize) -> Context {
    let base = tex_context(text, pos);
    let opening = math_opening(text, pos);
    let math_env = opening
        .as_ref()
        .map(|o| o.open.as_str())
        .filter(|o| !matches!(*o, "$" | "$$" | "\\(" | "\\["));
    let display = match math_env {
        Some(env) => !NOT_DISPLAY.contains(&env),
        None => opening
            .as_ref()
            .is_some_and(|o| o.open == "\\[" || o.open == "$$"),
    };
    let numbered = display && math_env.is_some_and(|e| !e.ends_with('*') && e != "displaymath");
    let preamble = !base.open_envs.iter().any(|e| e == "document")
        && text[pos.min(text.len())..].contains("\\begin{document}");
    Context {
        mode: base.mode,
        numbered,
        display,
        preamble,
        open_envs: base.open_envs,
    }
}

/// A command template's text without its fields: `\frac{}{}`.
fn plain(template: &str) -> String {
    template
        .replace("${}", "")
        .replace("\\{", "{")
        .replace("\\}", "}")
}

/// A template as a snippet body: numbered fields, then the end.
fn snippet_body(template: &str) -> Option<String> {
    if !template.contains("${}") {
        return None;
    }
    let unescaped = template.replace("\\{", "{").replace("\\}", "}");
    let mut body = String::new();
    for (n, part) in unescaped.split("${}").enumerate() {
        if n > 0 {
            body.push_str("${");
            body.push_str(&n.to_string());
            body.push('}');
        }
        body.push_str(part);
    }
    body.push_str("${0}");
    Some(body)
}

fn snippet_of(name: &str, args: &str) -> String {
    format!(
        "\\{name}{}",
        args.replace("{}", "{${}}").replace("[]", "[${}]")
    )
}

fn command_item(template: &str, detail: &str, from: usize) -> CompletionItem {
    let text = plain(template);
    let label = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut item = CompletionItem::new(label, CompletionKind::Command, from).detail(detail);
    item.insert = match snippet_body(template) {
        Some(body) => super::CompletionInsert::Snippet(body),
        None => super::CompletionInsert::Text(text),
    };
    item
}

/// An environment that keeps the line's indent: its body a step in, `\end{…}` back under it.
fn env_item(name: &str, detail: &str, top: bool, from: usize) -> CompletionItem {
    let snip = if name.trim_end_matches('*') == "algorithm" && detail == "algorithm2e" {
        Some(&DATA.algorithm2e)
    } else {
        DATA.env_snippets.get(name)
    };
    let get = |i: usize| snip.and_then(|s| s.get(i));
    let args = get(0).and_then(|v| v.as_str()).unwrap_or_default();
    let body: Vec<&str> = get(1).and_then(|v| v.as_array()).map_or_else(
        || vec![""],
        |a| a.iter().filter_map(|l| l.as_str()).collect(),
    );
    let cursor_line = get(2)
        .and_then(serde_json::Value::as_u64)
        .map_or(1, |n| usize::try_from(n).unwrap_or(1));
    let mut depth = 1;
    let mut lines = vec![format!("\\begin{{{name}}}{args}")];
    for line in &body {
        if line.starts_with("\\end{") {
            depth -= 1;
        }
        lines.push(format!("{}{line}", INDENT.repeat(depth)));
        if line.starts_with("\\begin{") {
            depth += 1;
        }
    }
    lines.push(format!("\\end{{{name}}}"));
    // the cursor goes to the end of its line, or into the {} that ends it
    if let Some(line) = lines.get_mut(cursor_line) {
        if line.ends_with("{}") {
            line.insert_str(line.len() - 1, "${0}");
        } else {
            line.push_str("${0}");
        }
    }
    CompletionItem::new(
        format!("\\begin{{{name}}}"),
        CompletionKind::Environment,
        from,
    )
    .detail(detail)
    .boost(i32::from(top))
    .snippet(lines.join("\n"))
}

fn end_item(name: &str, depth: usize, from: usize) -> CompletionItem {
    CompletionItem::new(
        format!("\\end{{{name}}}"),
        CompletionKind::Environment,
        from,
    )
    .boost(i32::try_from(depth).unwrap_or(0))
}

fn command_doc(cmd: &Cmd, locale: Locale) -> String {
    let mode = match cmd.mode.as_str() {
        "math" => T::WorksInMaths,
        "text" => T::WorksInText,
        _ => T::WorksInBoth,
    }
    .text(locale);
    let from = if cmd.pkg.is_empty() {
        T::FromLatex.text(locale).to_owned()
    } else {
        T::FromPackage.fill(locale, &[("package", &cmd.pkg)])
    };
    let note = T::CommandNote.fill(locale, &[("mode", &mode), ("from", &from)]);
    match &cmd.glyph {
        Some(glyph) => format!("{glyph}\n{note}"),
        None => note,
    }
}

/// The commands that work here: by mode, by the packages loaded, and the project's own.
fn command_items(
    ctx: &Context,
    scans: &[&TexScan],
    from: usize,
    locale: Locale,
) -> Vec<CompletionItem> {
    let loaded = loaded_packages(scans.iter().copied());
    let mut own: Vec<(String, usize)> = Vec::new();
    let mut own_seen = HashSet::new();
    for scan in scans {
        // not a class's: a template's .cls defines hundreds of internals
        if scan.file.to_ascii_lowercase().ends_with(".cls") {
            continue;
        }
        for (name, args, math) in &scan.commands {
            if (ctx.mode != Mode::Text || !math) && own_seen.insert(name.clone()) {
                own.push((name.clone(), *args));
            }
        }
    }
    let body = ctx.open_envs.iter().any(|e| e == "document");
    let mut items = Vec::new();
    for cmd in &DATA.commands {
        let always = matches!(cmd.pkg.as_str(), "" | "amsmath" | "amssymb");
        if !(always || loaded.contains(&cmd.pkg) || cmd.also.iter().any(|p| loaded.contains(p))) {
            continue;
        }
        // a project's redefinition keeps the package's arguments and mode
        own.retain(|(name, _)| *name != cmd.name);
        let mode_fits = matches!(
            (cmd.mode.as_str(), ctx.mode),
            ("both", _) | (_, Mode::Both) | ("math", Mode::Math) | ("text", Mode::Text)
        );
        if !mode_fits
            || (cmd.numbered && !ctx.numbered)
            || (cmd.display && !ctx.display)
            || (cmd.preamble && body)
        {
            continue;
        }
        let template = cmd
            .snippet
            .clone()
            .unwrap_or_else(|| snippet_of(&cmd.name, cmd.args.as_deref().unwrap_or_default()));
        let detail = [cmd.glyph.as_deref().unwrap_or_default(), cmd.pkg.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let boost = if cmd.common { 2 } else { 0 } - i32::from(cmd.numbered)
            + if cmd.preamble && ctx.preamble { 4 } else { 0 };
        let mut item = command_item(&template, &detail, from).boost(boost);
        item.documentation = Some(command_doc(cmd, locale));
        items.push(item);
    }
    for (name, args) in own {
        items.push(
            command_item(
                &snippet_of(&name, &"{}".repeat(args)),
                T::ThisProject.text(locale),
                from,
            )
            .boost(2),
        );
    }
    items
}

fn env_items(
    ctx: &Context,
    scans: &[&TexScan],
    from: usize,
    locale: Locale,
) -> Vec<CompletionItem> {
    let math = ctx.mode == Mode::Math;
    available_envs(scans)
        .into_iter()
        .filter(|(name, _)| {
            ctx.mode == Mode::Both
                || if math {
                    DATA.maths_only_envs.contains(name) || name == "tikzcd"
                } else {
                    !DATA.maths_only_envs.contains(name)
                }
        })
        .map(|(name, detail)| {
            let own = detail == THIS_PROJECT;
            let top = DATA.common_envs.contains(&name) || own;
            let detail = if own {
                T::ThisProject.text(locale)
            } else {
                &detail
            };
            env_item(&name, detail, top, from)
        })
        .collect()
}

fn is_ref_command(name: &str) -> bool {
    matches!(
        name,
        "ref"
            | "eqref"
            | "pageref"
            | "cref"
            | "Cref"
            | "autoref"
            | "nameref"
            | "vref"
            | "Vref"
            | "labelcref"
            | "cpageref"
            | "Cpageref"
            | "namecref"
            | "nameCref"
    )
}

/// `\cite`, `\citep`, `\parencite`, `\Textcite`, `\nocite` and the rest, not `\setcitestyle`.
fn is_cite_command(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_alphabetic())
        && (name.contains("cite") || name.contains("Cite"))
        && !name.to_ascii_lowercase().contains("style")
}

fn is_file_command(name: &str) -> bool {
    matches!(
        name,
        "usepackage"
            | "RequirePackage"
            | "documentclass"
            | "LoadClass"
            | "bibliographystyle"
            | "bibliography"
            | "addbibresource"
            | "includegraphics"
            | "input"
            | "include"
            | "subfile"
    )
}

/// The command whose braces the cursor is in, when it completes something, and where the typed
/// item (after the last comma of a list) starts.
#[allow(clippy::items_after_statements)]
fn arg_context(text: &str, pos: usize) -> Option<(String, usize)> {
    static ARG: LazyLock<Regex> =
        LazyLock::new(|| re(r"\\([A-Za-z]+)\*?\s*(?:<[^>]*>\s*)?(?:\[[^\]]*\]\s*)*\{([^{}\\]*)$"));
    let mut start = pos.saturating_sub(ARG_WINDOW);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let caps = ARG.captures(&text[start..pos])?;
    let command = &caps[1];
    if !(is_ref_command(command) || is_cite_command(command) || is_file_command(command)) {
        return None;
    }
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"%[^\n]*"));
    let list = COMMENT.replace_all(&caps[2], "");
    let typed = list[list.rfind(',').map_or(0, |at| at + 1)..].trim_start();
    Some((command.to_owned(), pos - typed.len()))
}

/// Where the key being typed in a `\cite{…}` argument starts, and the key so far.
pub(crate) fn cite_at(text: &str, cursor: usize) -> Option<(usize, &str)> {
    let (command, from) = arg_context(text, cursor)?;
    is_cite_command(&command).then(|| (from, &text[from..cursor]))
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A project path as written from `dir` (empty, or ending in a slash), where TeX runs.
fn from_folder(dir: &str, path: &str) -> String {
    let shared = dir
        .split_inclusive('/')
        .zip(path.split_inclusive('/'))
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len())
        .sum::<usize>();
    "../".repeat(dir[shared..].matches('/').count()) + &path[shared..]
}

fn arg_items(
    command: &str,
    project: &ProjectWords,
    scans: &[&TexScan],
    from: usize,
) -> Vec<CompletionItem> {
    let item = |label: &str, kind| CompletionItem::new(label, kind, from);
    if is_ref_command(command) {
        // the open file's own labels as it is now first, then the rest of the project's
        let mut seen = HashSet::new();
        return scans
            .iter()
            .rev()
            .flat_map(|scan| scan.labels.iter().map(move |l| (l, name_of(&scan.file))))
            .filter(|(label, _)| seen.insert(label.as_str()))
            .map(|(label, file)| item(label, CompletionKind::Label).detail(file))
            .collect();
    }
    if is_cite_command(command) {
        return project
            .bib
            .iter()
            .map(|e| item(&e.key, CompletionKind::Citation).detail(&e.detail))
            .collect();
    }
    let dir = project
        .main_file
        .rfind('/')
        .map_or("", |at| &project.main_file[..=at]);
    let paths = |exts: &[&str], keep_ext: bool| -> Vec<CompletionItem> {
        project
            .files
            .iter()
            .filter(|p| *p != &project.main_file)
            .filter_map(|p| {
                let lower = p.to_ascii_lowercase();
                let ext = exts.iter().find(|e| lower.ends_with(*e))?;
                let path = from_folder(dir, p);
                let label = if keep_ext {
                    path.as_str()
                } else {
                    &path[..path.len() - ext.len()]
                };
                Some(item(label, CompletionKind::File))
            })
            .collect()
    };
    let named = |list: &[String]| -> Vec<CompletionItem> {
        list.iter().map(|n| item(n, CompletionKind::File)).collect()
    };
    match command {
        "usepackage" | "RequirePackage" => {
            [paths(&[".sty"], false), named(&DATA.packages)].concat()
        }
        "documentclass" | "LoadClass" => [paths(&[".cls"], false), named(&DATA.classes)].concat(),
        "bibliographystyle" => [paths(&[".bst"], false), named(&DATA.bib_styles)].concat(),
        "bibliography" => paths(&[".bib"], false),
        "addbibresource" => paths(&[".bib"], true),
        "includegraphics" => paths(&[".png", ".jpg", ".jpeg", ".pdf", ".eps", ".svg"], true),
        "subfile" => paths(&[".tex"], true),
        _ => paths(&[".tex"], false),
    }
}

/// The index of the brace matching the `{` at `start`, if it closes.
fn match_brace(text: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0;
    let mut i = start;
    while i < text.len() {
        match text[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Whether the cursor (at the end of `before`) is in the unit argument of an siunitx command.
fn in_unit_argument(before: &str) -> bool {
    static UNIT: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"\\(?:\\|(qtyrange|SIrange|complexqty|qtyproduct|qtylist|SIlist|qty|SI|unit|si)\s*(?:\[[^\]]*\]\s*)?)",
        )
    });
    let text = without_comments(before);
    let bytes = text.as_bytes();
    for caps in UNIT.captures_iter(&text) {
        let Some(command) = caps.get(1) else { continue };
        // not \qtyx: the name must end there
        if text[command.end()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '@')
        {
            continue;
        }
        let command = command.as_str();
        let mut start = caps.get(0).map_or(0, |m| m.end());
        let numbers = if command.to_ascii_lowercase().ends_with("range") {
            2
        } else {
            usize::from(command != "unit" && command != "si")
        };
        for _ in 0..numbers {
            if bytes.get(start) != Some(&b'{') {
                break;
            }
            let Some(end) = match_brace(bytes, start) else {
                start = bytes.len();
                break;
            };
            start = end + 1;
            while bytes.get(start).is_some_and(u8::is_ascii_whitespace) {
                start += 1;
            }
        }
        if bytes.get(start) == Some(&b'{') && match_brace(bytes, start).is_none() {
            return true;
        }
    }
    false
}

fn unit_items(from: usize) -> Vec<CompletionItem> {
    let mut items: Vec<CompletionItem> = DATA
        .units
        .iter()
        .chain(&DATA.prefixes)
        .map(|(name, symbol)| {
            command_item(&snippet_of(name, ""), &format!("{symbol} siunitx"), from)
        })
        .collect();
    items.extend(
        ["per", "squared", "cubed"]
            .into_iter()
            .map(|n| command_item(&snippet_of(n, ""), "siunitx", from)),
    );
    items.extend(
        ["tothe", "raiseto"]
            .into_iter()
            .map(|n| command_item(&snippet_of(n, "{}"), "siunitx", from)),
    );
    for item in &mut items {
        item.kind = CompletionKind::Unit;
        item.boost = 3;
    }
    items
}

/// What was typed: `\` or `/` then letters, or `\begin{` / `\end{` and a name; where it starts.
fn typed_before(line: &str) -> Option<usize> {
    static TYPED: LazyLock<Regex> =
        LazyLock::new(|| re(r"[\\/](?:[A-Za-z]*|(?:begin|end)\{[\w*-]*)$"));
    TYPED.find(line).map(|m| m.start())
}

/// "begin" for names `\be…` on, "end" after `\end`, else empty (2.8's `group`).
fn group(typed: &str) -> &'static str {
    let name = &typed[1..];
    if name.starts_with("begin{") || (name.len() >= 2 && "begin".starts_with(name)) {
        "begin"
    } else if name == "end" || name.starts_with("end{") {
        "end"
    } else {
        ""
    }
}

/// Completions in a TeX file (`tex`) or a `.bib`, where any command may come.
pub(super) fn complete(
    text: &str,
    pos: usize,
    project: &ProjectWords,
    file: &str,
    tex: bool,
    locale: Locale,
) -> Vec<CompletionItem> {
    let open_scan = tex.then(|| scan_tex(file, text));
    let scans: Vec<&TexScan> = project
        .scans
        .iter()
        .filter(|s| s.file != file)
        .chain(open_scan.as_ref())
        .collect();
    let ctx = || {
        if tex {
            context_at(text, pos)
        } else {
            Context {
                mode: Mode::Both,
                numbered: false,
                display: false,
                preamble: false,
                open_envs: Vec::new(),
            }
        }
    };
    complete_with(text, pos, project, &scans, tex, &ctx, locale)
}

/// Markdown: LaTeX commands in maths only, its context read from the paragraph.
pub(super) fn complete_markdown(
    text: &str,
    pos: usize,
    project: &ProjectWords,
    locale: Locale,
) -> Vec<CompletionItem> {
    let start = crate::paragraph_start(text, pos);
    let ctx = || {
        let mut c = context_at(&text[start..pos], pos - start);
        c.preamble = false;
        c
    };
    if ctx().mode != Mode::Math {
        return Vec::new();
    }
    complete_with(text, pos, project, &[], false, &ctx, locale)
}

fn complete_with(
    text: &str,
    pos: usize,
    project: &ProjectWords,
    scans: &[&TexScan],
    tex: bool,
    ctx: &dyn Fn() -> Context,
    locale: Locale,
) -> Vec<CompletionItem> {
    let innermost = |c: &Context| c.open_envs.last().cloned().unwrap_or_default();
    if let Some((command, from)) = arg_context(text, pos) {
        if VERBATIM_ENVS.contains(&innermost(&ctx()).as_str()) {
            return Vec::new();
        }
        return arg_items(&command, project, scans, from);
    }
    let line_start = text[..pos].rfind('\n').map_or(0, |at| at + 1);
    let Some(at) = typed_before(&text[line_start..pos]) else {
        return Vec::new();
    };
    let from = line_start + at;
    let typed = &text[from..pos];
    let trigger = typed.as_bytes()[0];
    // after an odd run of "\" it's escaped; after \\ (a line break) it starts a command
    if trigger == b'\\' {
        let run = text[..from]
            .bytes()
            .rev()
            .take(64)
            .take_while(|b| *b == b'\\')
            .count();
        if run % 2 == 1 {
            return Vec::new();
        }
    }
    let context = ctx();
    let top = innermost(&context);
    if VERBATIM_ENVS.contains(&top.as_str()) {
        return if typed == "\\end" || typed.starts_with("\\end{") {
            vec![end_item(&top, 1, from)]
        } else {
            Vec::new()
        };
    }
    let kind = group(typed);
    let prev = text[..from].chars().next_back().unwrap_or(' ');
    let unit_before = if tex && kind.is_empty() {
        let mut start = pos.saturating_sub(ARG_WINDOW);
        while !text.is_char_boundary(start) {
            start += 1;
        }
        &text[start..from]
    } else {
        ""
    };
    let slash_start = prev.is_whitespace() || prev == '(' || prev == '{';
    let slash_restricted = trigger == b'/' && (!slash_start || context.mode == Mode::Math);
    let after_prefix = {
        let letters = unit_before.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        letters.len() < unit_before.len() && letters.ends_with('\\')
    };
    let unit = (trigger != b'/' || slash_start || after_prefix) && in_unit_argument(unit_before);
    if slash_restricted && !unit {
        return Vec::new();
    }
    let siunitx = unit && loaded_packages(scans.iter().copied()).contains("siunitx");
    if slash_restricted && !siunitx {
        return Vec::new();
    }
    let mut items = if typed.contains('{') || slash_restricted {
        Vec::new()
    } else {
        command_items(&context, scans, from, locale)
    };
    if siunitx {
        let units = unit_items(from);
        let labels: HashSet<String> = units.iter().map(|u| u.label.clone()).collect();
        items.retain(|i| !labels.contains(&i.label));
        items.splice(0..0, units);
    }
    if kind == "begin" {
        items.extend(env_items(&context, scans, from, locale));
    }
    if kind == "end" {
        let mut depths: Vec<(String, usize)> = Vec::new();
        for (depth, name) in context.open_envs.iter().enumerate() {
            match depths.iter_mut().find(|(n, _)| n == name) {
                Some(found) => found.1 = depth,
                None => depths.push((name.clone(), depth)),
            }
        }
        items.extend(
            depths
                .into_iter()
                .map(|(name, depth)| end_item(&name, depth, from)),
        );
    }
    // a scattered match is noise: keep commands whose name holds what was typed, and when none
    // does, the environments its first three letters or more start ("\ali" offers align)
    let name = typed[1..].to_lowercase();
    if kind.is_empty() && !name.is_empty() {
        items.retain(|i| i.label[1..].to_lowercase().contains(&name));
        if items.is_empty() && name.len() >= 3 {
            items = env_items(&context, scans, from, locale)
                .into_iter()
                .filter(|i| {
                    i.label["\\begin{".len()..]
                        .to_lowercase()
                        .starts_with(&name)
                })
                .map(|mut i| {
                    i.filter = Some(format!(
                        "\\{}",
                        &i.label["\\begin{".len()..i.label.len() - 1]
                    ));
                    i
                })
                .collect();
        }
    }
    if trigger == b'/' {
        for item in &mut items {
            let filter = item.filter.as_deref().unwrap_or(&item.label);
            item.filter = Some(format!("/{}", &filter[1..]));
        }
    }
    // typing { added a } after the cursor, which picking an item replaces
    if typed.contains('{') && text[pos..].starts_with('}') {
        for item in &mut items {
            item.past = 1;
        }
    }
    items
}
