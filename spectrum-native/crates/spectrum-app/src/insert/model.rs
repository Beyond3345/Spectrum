//! The Insert figure and table tools' pure helpers: 2.8.1's `editor/floats.ts` (file names,
//! labels, packages, merges, pasted rows, a JPEG's turn). Checked by `model/tests.rs`.

use spectrum_convert::floats::{
    FigureLabels, FigureSet, TableEnv, TableLines, TableMerge, TableModel, fit_merges, table_notes,
};
use std::collections::HashSet;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

/// The extension in lower case, or "".
pub(crate) fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// What happens to an image on its way into `figures/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FigureKind {
    /// pdfLaTeX, XeLaTeX and LuaLaTeX read it as it is (EPS through epstopdf).
    Keep,
    /// Drawn to PNG (or JPEG, for a photo) first.
    Convert,
}

pub(crate) fn figure_kind(name: &str) -> Option<FigureKind> {
    match ext_of(name).as_str() {
        "png" | "jpg" | "jpeg" | "pdf" | "eps" => Some(FigureKind::Keep),
        "gif" | "webp" | "heic" | "heif" | "bmp" | "tif" | "tiff" | "svg" | "avif" => {
            Some(FigureKind::Convert)
        }
        _ => None,
    }
}

/// Letters, digits, `-` and `_` only: spaces, dots and brackets become `-`, accents are dropped.
fn slug(text: &str) -> String {
    let plain: String = text
        .nfkd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect();
    let mut out = String::new();
    for c in plain.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    // runs of typed dashes become one, as 2.8's -{2,}
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    out.trim_matches('-').to_owned()
}

/// A file name LaTeX is happy with, ending in `.ext` (a typed `.ext` isn't doubled).
pub(crate) fn safe_file_name(typed: &str, ext: &str) -> String {
    let typed = typed.trim();
    let stem = if typed.to_ascii_lowercase().ends_with(&format!(".{ext}")) {
        &typed[..typed.len() - ext.len() - 1]
    } else {
        typed
    };
    let slug = slug(stem);
    format!("{}.{ext}", if slug.is_empty() { "image" } else { &slug })
}

/// `name`, or `name-2`, `name-3`… when `dir` already has it. Letter case doesn't count: macOS
/// and Windows file names ignore it.
pub(crate) fn unique_name(name: &str, taken: &HashSet<String>, dir: &str) -> String {
    let dot = name.rfind('.').unwrap_or(name.len());
    (1..=usize::MAX)
        .map(|n| {
            if n == 1 {
                name.to_owned()
            } else {
                format!("{}-{n}{}", &name[..dot], &name[dot..])
            }
        })
        .find(|c| !taken.contains(&format!("{dir}/{c}").to_lowercase()))
        .unwrap_or_else(|| name.to_owned())
}

/// `fig:name` for `figures/name.png`.
pub(crate) fn figure_label(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.rfind('.').map_or(file, |i| &file[..i]);
    let slug = slug(stem);
    format!("fig:{}", if slug.is_empty() { "figure" } else { &slug })
}

/// `tab:` and the caption's first words, or none.
pub(crate) fn table_label(caption: &str) -> String {
    let mut text = String::new();
    let mut chars = caption.chars().peekable();
    // \commands become spaces
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_alphabetic) {
            while chars.peek().is_some_and(char::is_ascii_alphabetic) {
                chars.next();
            }
            text.push(' ');
        } else {
            text.push(c.to_ascii_lowercase());
        }
    }
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .take(3)
        .collect();
    if words.is_empty() {
        String::new()
    } else {
        format!("tab:{}", words.join("-"))
    }
}

/// A table's caption and label as written: an empty caption becomes "Caption." to fill in, and
/// the label comes from the header cells instead.
pub(crate) fn table_title(caption: &str, cells: &[Vec<String>]) -> (String, String) {
    if caption.trim().is_empty() {
        let head = cells.first().map(|r| r.join(" ")).unwrap_or_default();
        ("Caption.".into(), table_label(&head))
    } else {
        (caption.to_owned(), table_label(caption))
    }
}

/// `fig:` and the caption's first words, or the first panel's file name with `-set`.
pub(crate) fn figure_set_label(caption: &str, first_path: &str) -> String {
    let from_caption = table_label(caption);
    if let Some(rest) = from_caption.strip_prefix("tab:") {
        format!("fig:{rest}")
    } else if first_path.is_empty() {
        String::new()
    } else {
        format!("{}-set", figure_label(first_path))
    }
}

/// The packages a set of figures needs, apart from float for `[H]`.
pub(crate) fn figure_set_packages(f: &FigureSet) -> Vec<&'static str> {
    let mut out = vec!["graphicx"];
    if f.labels == FigureLabels::Sub {
        out.push("subcaption");
    }
    out
}

/// The default alignment of a column.
pub(crate) fn default_align(env: TableEnv, column: usize) -> &'static str {
    if env != TableEnv::Tabular {
        "X"
    } else if column == 0 {
        "l"
    } else {
        "c"
    }
}

/// `merges` with `block` added; any merge it overlaps is taken into it.
pub(crate) fn with_merge(merges: &[TableMerge], block: TableMerge) -> Vec<TableMerge> {
    let overlaps = |g: &TableMerge| {
        g.r < block.r + block.rows
            && block.r < g.r + g.rows
            && g.c < block.c + block.cols
            && block.c < g.c + g.cols
    };
    let mut grown = block;
    for g in merges.iter().filter(|g| overlaps(g)) {
        let (r, c) = (grown.r.min(g.r), grown.c.min(g.c));
        grown = TableMerge {
            r,
            c,
            rows: (grown.r + grown.rows).max(g.r + g.rows) - r,
            cols: (grown.c + grown.cols).max(g.c + g.cols) - c,
        };
    }
    let mut out: Vec<TableMerge> = merges.iter().copied().filter(|g| !overlaps(g)).collect();
    out.push(grown);
    out
}

/// The packages a table's LaTeX needs, apart from float for `[H]`.
pub(crate) fn table_packages(m: &TableModel) -> Vec<&'static str> {
    let merges = fit_merges(&m.merges, m.cells.len(), m.align.len());
    let mut out = Vec::new();
    if m.lines == TableLines::Booktabs {
        out.push("booktabs");
    }
    match m.env {
        TableEnv::Tabular => {}
        TableEnv::Tabularx => out.push("tabularx"),
        TableEnv::Xltabular => out.push("xltabular"),
    }
    if m.align.iter().any(|a| a == "S") {
        out.push("siunitx");
    }
    if merges.iter().any(|g| g.rows > 1) {
        out.push("multirow");
    }
    if m.breaks
        && m.cells
            .iter()
            .any(|row| row.iter().any(|c| c.contains("\\\\")))
    {
        out.push("makecell");
    }
    if m.env != TableEnv::Xltabular && !table_notes(&m.notes).is_empty() {
        out.push("threeparttable");
    }
    out
}

/// Rows of cells from text copied out of Numbers or Excel (tab-separated) or a CSV file (commas,
/// `"quoted"` cells).
pub(crate) fn parse_delimited(text: &str) -> Vec<Vec<String>> {
    let src = text.replace("\r\n", "\n").replace('\r', "\n");
    let src = src.strip_suffix('\n').unwrap_or(&src);
    let delim = if src.contains('\t') { '\t' } else { ',' };
    let mut rows = vec![Vec::new()];
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' && chars.peek() == Some(&'"') {
                cell.push('"');
                chars.next();
            } else if ch == '"' {
                quoted = false;
            } else {
                cell.push(ch);
            }
        } else if ch == '"' && cell.is_empty() {
            quoted = true;
        } else if ch == delim || ch == '\n' {
            if let Some(row) = rows.last_mut() {
                row.push(std::mem::take(&mut cell));
            }
            if ch == '\n' {
                rows.push(Vec::new());
            }
        } else {
            cell.push(ch);
        }
    }
    if let Some(row) = rows.last_mut() {
        row.push(cell);
    }
    rows
}

/// `cells` with `block` pasted in from row `r`, column `c`, growing the grid to fit.
pub(crate) fn paste_cells(
    cells: &[Vec<String>],
    r: usize,
    c: usize,
    block: &[Vec<String>],
) -> Vec<Vec<String>> {
    let rows = cells.len().max(r + block.len());
    let widest = block.iter().map(Vec::len).max().unwrap_or(0);
    let cols = cells.first().map_or(0, Vec::len).max(c + widest);
    (0..rows)
        .map(|i| {
            (0..cols)
                .map(|j| {
                    i.checked_sub(r)
                        .zip(j.checked_sub(c))
                        .and_then(|(bi, bj)| block.get(bi)?.get(bj))
                        .or_else(|| cells.get(i)?.get(j))
                        .cloned()
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect()
}

/// The EXIF Orientation of a JPEG's first bytes: 1 is upright, 2–8 flipped or turned. pdfLaTeX
/// ignores the tag, so a portrait phone photo would come out sideways.
pub(crate) fn jpeg_orientation(bytes: &[u8]) -> u16 {
    let u16_at = |p: usize, le: bool| -> Option<u16> {
        let b = [*bytes.get(p)?, *bytes.get(p + 1)?];
        Some(if le {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |p: usize, le: bool| -> Option<u32> {
        let b = [
            *bytes.get(p)?,
            *bytes.get(p + 1)?,
            *bytes.get(p + 2)?,
            *bytes.get(p + 3)?,
        ];
        Some(if le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let read = || -> Option<u16> {
        if u16_at(0, false)? != 0xffd8 {
            return Some(1);
        }
        // the segments before the image data; EXIF is an APP1 (ffe1) starting "Exif"
        let mut p = 2;
        while p + 10 < bytes.len() {
            if u16_at(p, false)? == 0xffe1 && u32_at(p + 4, false)? == 0x4578_6966 {
                let tiff = p + 10;
                let le = u16_at(tiff, false)? == 0x4949;
                let ifd = tiff + u32_at(tiff + 4, le)? as usize;
                for i in 0..usize::from(u16_at(ifd, le)?) {
                    if u16_at(ifd + 2 + i * 12, le)? == 0x0112 {
                        return u16_at(ifd + 10 + i * 12, le);
                    }
                }
                return Some(1);
            }
            p += 2 + usize::from(u16_at(p + 2, false)?);
        }
        Some(1)
    };
    read().unwrap_or(1)
}

/// The placement letters and what each asks of LaTeX, for the toggles and their key.
pub(crate) const PLACEMENT_LETTERS: [(&str, &str); 6] = [
    (
        "H",
        "exactly here, no longer floating (needs the float package, which is added)",
    ),
    (
        "h",
        "roughly here in the text, if there is room on the page",
    ),
    ("t", "at the top of a page"),
    ("b", "at the bottom of a page"),
    ("p", "on a separate page that holds only floats"),
    (
        "!",
        "ignore LaTeX’s limits on how many floats a page holds and how much of it they fill",
    ),
];

/// Letters with `letter` turned on or off; H stands alone.
pub(crate) fn toggle_placement(letters: &str, letter: char) -> String {
    if letter == 'H' {
        return if letters.contains('H') {
            String::new()
        } else {
            "H".into()
        };
    }
    let mut out: String = letters.chars().filter(|c| *c != 'H').collect();
    if out.contains(letter) {
        out.retain(|c| c != letter);
    } else {
        out.push(letter);
    }
    out
}

#[cfg(test)]
mod tests;
