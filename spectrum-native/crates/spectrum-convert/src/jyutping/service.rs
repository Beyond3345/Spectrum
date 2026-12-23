//! xjyutping in compiles: the package and fonts a compile puts on TeX's search paths, how a document uses
//! xjyutping and auto mode's copy of it. Blocking `std::fs`: call these off the UI thread.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::options::{JyutpingEngine, JyutpingMode, JyutpingSetting};
use super::preamble::{auto_additions, cjk_kind, has_chinese, loads_xjyutping};
use super::scan::body_inputs;
use super::transform::{Role, jyutping_transform};
use super::{JyutpingError, re};

pub const XJYUTPING_FILES: [&str; 5] = [
    "xjyutping.sty",
    "xjyutping.lua",
    "xjyutping-chars.def",
    "xjyutping-words.def",
    "xjyutping-simp.def",
];

static PROVIDES: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\\Provides(?:Expl)?Package\s*\{xjyutping\}\s*(?:\{[^}]*\}\s*\{([^}]*)\}|\[\s*\S+\s+v?([0-9.]+))",
    )
});

/// Where the package a compile uses comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// the user's folder (Settings › Engines › LaTeX)
    Folder,
    /// Spectrum's own copy
    Bundled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XjyutpingSource {
    pub version: Option<String>,
    pub source: SourceKind,
    pub dir: PathBuf,
    /// why the user's folder isn't used
    pub folder_problem: Option<String>,
}

/// The package's version, from its `\ProvidesExplPackage` (or an older `\ProvidesPackage`) line.
fn version_in(dir: &Path) -> Option<String> {
    let sty = fs::read(dir.join("xjyutping.sty")).ok()?;
    let sty = String::from_utf8_lossy(&sty);
    let m = PROVIDES.captures(&sty)?;
    m.get(1).or_else(|| m.get(2)).map(|g| g.as_str().to_owned())
}

/// A list as prose: `a, b and c`.
fn listed(items: &[&str]) -> String {
    match items.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => (*last).to_owned(),
        None => String::new(),
    }
}

/// What's wrong with a folder of the user's as xjyutping's, or `None` when it holds all five files.
pub fn folder_problem(folder: &Path) -> Option<String> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Some("This folder doesn’t exist.".to_owned());
    }
    let missing: Vec<&str> = XJYUTPING_FILES
        .into_iter()
        .filter(|f| !folder.join(f).exists())
        .collect();
    (!missing.is_empty()).then(|| format!("This folder doesn’t have {}.", listed(&missing)))
}

/// The xjyutping a compile uses: the user's folder when it holds the package, else Spectrum's own in
/// `bundled_dir` (the app's `vendor/xjyutping`).
pub fn xjyutping_source(user_folder: Option<&Path>, bundled_dir: &Path) -> XjyutpingSource {
    let folder = user_folder.filter(|f| !f.as_os_str().is_empty());
    let problem = folder.and_then(folder_problem);
    match folder {
        Some(folder) if problem.is_none() => XjyutpingSource {
            version: version_in(folder),
            source: SourceKind::Folder,
            dir: folder.to_path_buf(),
            folder_problem: None,
        },
        _ => XjyutpingSource {
            version: version_in(bundled_dir),
            source: SourceKind::Bundled,
            dir: bundled_dir.to_path_buf(),
            folder_problem: problem,
        },
    }
}

/// Where a compile finds xjyutping and the bundled fonts, put before TeX's own on its search paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JyutpingSearch {
    /// the user's folder when it holds the package, then Spectrum's
    pub tex: Vec<PathBuf>,
    pub fonts: PathBuf,
}

pub fn jyutping_search(
    user_folder: Option<&Path>,
    bundled_dir: &Path,
    fonts_dir: &Path,
) -> JyutpingSearch {
    let source = xjyutping_source(user_folder, bundled_dir);
    let tex = match source.source {
        SourceKind::Folder => vec![source.dir, bundled_dir.to_path_buf()],
        SourceKind::Bundled => vec![source.dir],
    };
    JyutpingSearch {
        tex,
        fonts: fonts_dir.to_path_buf(),
    }
}

/// The setting a compile uses (2.8's rule): an explicit one (`Some(None)`: none) wins; a scratch compile has none;
/// else the project's (`ProjectSettings::jyutping`). One that fails [`super::jyutping_problem`] counts as none.
pub fn resolve_setting(
    explicit: Option<Option<&Value>>,
    scratch: bool,
    project: Option<&Value>,
) -> Option<JyutpingSetting> {
    let value = match explicit {
        Some(value) => value,
        None if scratch => None,
        None => project,
    }?;
    JyutpingSetting::from_value(value)
        .map_err(|problem| tracing::warn!(%problem, "ignoring the project’s Jyutping setting"))
        .ok()
}

/// How a document uses xjyutping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JyutpingDocument {
    /// it loads xjyutping itself; `lua`: its CJK support is luatexja's
    Loads { lua: bool },
    /// auto mode applies
    Auto(Box<AutoDocument>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoDocument {
    pub lua: bool,
    pub setting: JyutpingSetting,
    /// the main file's text
    pub tex: String,
    /// the project's `.tex` files the body includes, by absolute path, with their text
    pub files: Vec<(PathBuf, String)>,
}

/// How a document uses xjyutping, or `None` when it doesn't. Auto mode applies to a document that holds Chinese
/// (in the main file or a file its body includes) and doesn't load xjyutping itself.
pub fn jyutping_document(
    project_root: &Path,
    abs_main: &Path,
    setting: Option<&JyutpingSetting>,
) -> Option<JyutpingDocument> {
    let tex = read_text(abs_main);
    let lua = cjk_kind(&tex).is_some_and(super::CjkKind::is_lua);
    if loads_xjyutping(&tex) {
        return Some(JyutpingDocument::Loads { lua });
    }
    let setting = setting.filter(|s| s.mode == JyutpingMode::Auto)?;
    let files = body_files(project_root, abs_main, &tex);
    if !has_chinese(&tex) && !files.iter().any(|(_, text)| has_chinese(text)) {
        return None;
    }
    Some(JyutpingDocument::Auto(Box::new(AutoDocument {
        lua,
        setting: setting.clone(),
        tex,
        files,
    })))
}

/// Where the bytes that aren't UTF-8 are kept in a text: 256 private characters, by the byte.
const BYTES: u32 = 0x0010_FE00;

/// A file's text, each byte that isn't UTF-8 as a private character, which [`bytes_of`] turns back: an old Latin-1
/// chapter goes into auto mode's copy as it is.
fn read_text(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    let mut text = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        let odd = chunk.invalid().iter();
        text.extend(odd.filter_map(|b| char::from_u32(BYTES + u32::from(*b))));
    }
    text
}

fn bytes_of(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut buf = [0; 4];
    for c in text.chars() {
        let byte = u32::from(c).checked_sub(BYTES);
        match byte.and_then(|b| u8::try_from(b).ok()) {
            Some(byte) => bytes.push(byte),
            None => bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes()),
        }
    }
    bytes
}

/// `base` joined with `path`, with `.` and `..` worked out, as Node's `path.resolve`.
fn resolve(base: &Path, path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in base.join(path).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn is_tex(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tex"))
}

// ponytail: a cap on the files a body includes, which a project with thousands of chapters would pass
const MAX_BODY_FILES: usize = 500;

/// The project's `.tex` files the body includes, and those they include, with their text.
fn body_files(project_root: &Path, abs_main: &Path, tex: &str) -> Vec<(PathBuf, String)> {
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut queue: VecDeque<_> = body_inputs(tex).into();
    let in_project = |abs: &Path| {
        abs.strip_prefix(project_root)
            .is_ok_and(|rel| !rel.as_os_str().is_empty())
    };
    let main_dir = abs_main.parent().unwrap_or(project_root);
    while files.len() < MAX_BODY_FILES {
        let Some(input) = queue.pop_front() else {
            break;
        };
        let file = input.file;
        // TeX finds it from the main file's folder (where it runs), then from the project's
        let names = if file.to_ascii_lowercase().ends_with(".tex") {
            vec![file]
        } else {
            vec![format!("{file}.tex"), file]
        };
        let found = [main_dir, project_root]
            .iter()
            .flat_map(|base| names.iter().map(move |n| resolve(base, n)))
            .find(|abs| is_tex(abs) && in_project(abs) && abs != abs_main && abs.is_file());
        let Some(found) = found else { continue };
        if !seen.insert(found.clone()) {
            continue;
        }
        let text = read_text(&found);
        queue.extend(body_inputs(&text));
        files.push((found, text));
    }
    files
}

/// Auto mode's copy of a project: its folder (remove it afterwards) and the main file in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoCopy {
    pub root: PathBuf,
    pub main: PathBuf,
}

/// Without Windows' `\\?\` prefix, which TeX can't read.
fn plain(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(s) = path.to_str()
        && let Some(rest) = s.strip_prefix(r"\\?\")
        && !rest.starts_with("UNC\\")
    {
        return PathBuf::from(rest);
    }
    path
}

/// Auto mode's copy: the main file and the files its body includes, each wrapped in jyutpingscope with its lines
/// where they were, at their paths in the project under a new `jyutping-XXXXXX` folder in `base`. `fonts_dir`: the
/// bundled fonts, named by `Path=` for a bundled (or the default) font.
pub fn write_auto_copy(
    project_root: &Path,
    abs_main: &Path,
    doc: &AutoDocument,
    engine: JyutpingEngine,
    base: &Path,
    fonts_dir: &Path,
) -> Result<AutoCopy, JyutpingError> {
    fs::create_dir_all(base)?;
    let made = tempfile::Builder::new()
        .prefix("jyutping-")
        .tempdir_in(base)?
        .keep();
    // without 8.3 names (RUNNER~1), whose ~ TeX would read as a space
    let root = plain(fs::canonicalize(made)?);
    let write = |abs: &Path, text: String| -> Result<PathBuf, JyutpingError> {
        let rel = abs
            .strip_prefix(project_root)
            .map_err(|_| JyutpingError::OutsideProject(abs.to_path_buf()))?;
        let dest = root.join(rel);
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&dest, bytes_of(&text))?;
        Ok(dest)
    };
    let cjk_font = doc.setting.cjk_font();
    let bundled_dir =
        (cjk_font.is_empty() || cjk_font.starts_with("bundled:")).then_some(fonts_dir);
    let additions = auto_additions(
        &doc.tex,
        &doc.setting.options,
        cjk_font,
        engine,
        bundled_dir,
    );
    let written = write(
        abs_main,
        jyutping_transform(&doc.tex, Role::Main, &additions),
    )
    .and_then(|main| {
        for (abs, text) in &doc.files {
            write(abs, jyutping_transform(text, Role::Body, ""))?;
        }
        Ok(main)
    });
    match written {
        Ok(main) => Ok(AutoCopy { root, main }),
        Err(e) => {
            // a half-written copy isn't left behind
            let _ = fs::remove_dir_all(&root);
            Err(e)
        }
    }
}
