//! The preamble lines the pictures put back as TikZ or `\\includestandalone` need.

use std::sync::LazyLock;

use regex::Regex;

use super::commented;
use crate::js::trim;
use crate::to_latex::jsre::re;
use crate::to_latex::state::{TexSource, Used};

static PACKAGE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\\usepackage\s*(?:\[[^\]]*\])?\s*\{([^}]+)\}"));
static PACKAGE_LINE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\\usepackage\s*(?:\[[^\]]*\])?\s*\{([^}]+)\}$"));
static SISETUP: LazyLock<Regex> = LazyLock::new(|| re(r"^\\sisetup\b"));
static DEFINES: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^\\(?:newcommand|renewcommand|providecommand|DeclareRobustCommand|DeclareMathOperator|def)\*?\s*\{?(\\[A-Za-z@]+)",
    )
});
static PGFPLOTS_COMPAT: LazyLock<Regex> = LazyLock::new(|| re(r"^\\pgfplotsset\{compat=[\d.]+\}$"));

/// What the drawing packages do, as the house preamble says it.
fn drawing_comment(package: &str) -> Option<&'static str> {
    Some(match package {
        "tikz" => "drawing diagrams",
        "pgfplots" => "charts drawn from data, right in the document",
        "circuitikz" => "circuit diagrams",
        "tikz-cd" => "commutative diagrams",
        _ => return None,
    })
}

/// Whether text uses a command (`\name`) as a whole name.
fn uses_command(text: &str, command: &str) -> bool {
    text.match_indices(command).any(|(at, _)| {
        !text[at + command.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '@')
    })
}

/// Whether a picture's preamble loads a package.
pub(super) fn loads(pictures: &[&TexSource], name: &str) -> bool {
    pictures.iter().any(|p| {
        p.preamble.iter().any(|line| {
            PACKAGE_LINE_START
                .captures(line)
                .is_some_and(|m| &m[1] == name)
        })
    })
}

static PACKAGE_LINE_START: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\\usepackage\s*(?:\[[^\]]*\])?\s*\{([^}]*)\}"));

/// The preamble lines the pictures put back as TikZ or `\includestandalone` need, from the LaTeX
/// documents beside their PDFs: their packages and settings, each once, and the document's own
/// commands a picture uses. The packages the house preamble loads (amsmath, babel, siunitx when
/// anything uses it, and the like) are left to it.
pub(super) fn picture_lines(pictures: &[&TexSource], used: &Used) -> Vec<String> {
    let mut house = vec![
        "amsmath",
        "amssymb",
        "babel",
        "standalone",
        "iftex",
        "fontenc",
        "lmodern",
        "inputenc",
    ];
    house.extend(
        ["mathtools", "graphicx", "siunitx"]
            .into_iter()
            .filter(|p| used.has(p)),
    );
    if used.has("code") {
        house.push("xcolor");
    }
    let mut lines: Vec<&str> = Vec::new();
    for line in pictures.iter().flat_map(|p| &p.preamble) {
        if !lines.contains(&line.as_str()) {
            lines.push(line);
        }
    }
    let bodies = pictures
        .iter()
        .map(|p| p.picture.as_deref().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    lines
        .into_iter()
        .filter(|line| {
            if let Some(package) = PACKAGE.captures(line) {
                return !package[1]
                    .split(',')
                    .all(|name| house.contains(&trim(name)));
            }
            if SISETUP.is_match(line) {
                return false;
            }
            DEFINES
                .captures(line)
                .is_none_or(|command| uses_command(&bodies, &command[1]))
        })
        .map(|line| {
            if PGFPLOTS_COMPAT.is_match(line) {
                return commented(
                    line,
                    "use current pgfplots behaviour (label placement and so on)",
                );
            }
            let comment = PACKAGE_LINE
                .captures(line)
                .and_then(|package| drawing_comment(&package[1]));
            match comment {
                Some(comment) => commented(line, comment),
                None => line.to_owned(),
            }
        })
        .collect()
}
