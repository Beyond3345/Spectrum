//! What a conversion knows across its files (2.8's `ctx` in `latexToTypst`): the preamble's facts,
//! the labels and keys, the project's files, and what the passes found: pictures to compile,
//! files to bring in, notes, regions.

use std::collections::{BTreeMap, BTreeSet};

use super::Labels;
use super::facts::Facts;
use super::re::{re, replace_first, test};
use super::state::State;
use crate::floats::plain_path;
use crate::js::{json_string, trim};
use crate::regions::RegionDraft;
use crate::service::Note;
use crate::service::common::line_of;
use crate::tex::{dirname, join, normalize};

/// A picture kept as a PDF: a TikZ picture taken out of the document (source and env), or a
/// standalone drawing the document includes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Picture {
    pub source: Option<String>,
    pub env: Option<String>,
    pub standalone: Option<String>,
    pub file: String,
    pub line: Option<usize>,
    /// Its document in the new project, once written.
    pub tex: Option<String>,
    pub pdf: Option<String>,
    pub ok: bool,
}

/// What a PDF with a Typst drawing beside it was drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Drawn {
    /// The figure's own drawing, as the conversion record has it.
    Body(String),
    /// A file a figure can include.
    Include(String),
}

/// A file to convert: the main one, and each `\input` or `\include` found on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QueueItem {
    pub src: String,
    pub out: String,
    pub main: bool,
}

/// What a standalone drawing is in the new project.
pub(crate) enum Standalone {
    /// Its own PDF, beside it.
    Pdf(String),
    /// The drawing, compiled now: its number among the pictures.
    Picture(usize),
    Missing,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "2.8's context, one to a field"
)]
#[derive(Debug, Clone, Default)]
pub(crate) struct Ctx {
    pub facts: Facts,
    pub labels: Labels,
    pub bib_keys: BTreeSet<String>,
    /// What the Typst uses of the house preamble: algorithm, subfigure, code, appendix, proof,
    /// solution and `theorem:name`.
    pub used: BTreeSet<String>,
    pub pictures: Vec<Picture>,
    pub cites_out: Vec<String>,
    /// The equations left for pandoc to write, each with whether it is a display.
    pub pandoc_maths: Vec<(String, bool)>,
    /// The unknown commands, whose text the word check counts as the LaTeX's.
    pub unknown_text: Vec<String>,
    pub notes: Vec<Note>,
    /// A table has more columns than [`crate::MAX_COLUMNS`].
    pub too_big: bool,
    pub nocite_all: bool,
    pub equations: bool,
    pub tables: bool,
    pub bibliography_placed: bool,
    pub has_bibliography: bool,
    pub bibliography_title: Option<String>,
    pub title_text: Option<String>,
    pub author_text: Option<String>,
    pub date_text: Option<String>,
    pub author_plain: Option<String>,
    /// By PDF path.
    pub typst_sources: BTreeMap<String, Drawn>,
    pub regions: Vec<RegionDraft>,
    /// The project's files, project-relative.
    pub files: BTreeSet<String>,
    /// The main file's folder, "" for the project's.
    pub main_dir: String,
    pub queue: Vec<QueueItem>,
    pub bib_style: String,
}

const IMAGE_EXTENSIONS: [&str; 8] = ["", ".pdf", ".png", ".jpg", ".jpeg", ".svg", ".gif", ".webp"];
const NOT_FOR_TYPST: [&str; 5] = [".eps", ".ps", ".tif", ".tiff", ".bmp"];

impl Ctx {
    pub(crate) fn new(facts: Facts) -> Self {
        Self {
            facts,
            unknown_text: super::TEXT_COMMANDS
                .iter()
                .map(|c| (*c).to_owned())
                .collect(),
            bib_style: "apa".to_owned(),
            ..Self::default()
        }
    }

    /// A note for `conversion/notes.md`, at the line of snippet in the file.
    pub(crate) fn note(&mut self, st: &State, snippet: &str, text: impl Into<String>) {
        self.notes
            .push(Note::new(&st.file, line_of(&st.source, snippet), text));
    }

    pub(crate) fn has_label(&self, label: &str) -> bool {
        self.labels.has(label)
    }

    /// A file of the project by name, looked for in each folder in turn.
    pub(crate) fn find_file(&self, name: &str, dirs: &[String]) -> Option<String> {
        dirs.iter()
            .map(|dir| normalize(&join(dir, name)))
            .find(|rel| !rel.starts_with("..") && self.files.contains(rel))
    }

    fn main_dirs(&self) -> Vec<String> {
        vec![self.main_dir.clone(), String::new()]
    }

    /// A file of code the document prints.
    pub(crate) fn code_file(&self, name: &str) -> Option<String> {
        let name = name.strip_prefix("./").unwrap_or(name);
        self.find_file(name, &self.main_dirs())
    }

    /// An image the document names, as a file of the project Typst can read; None (and a note)
    /// when there is none.
    pub(crate) fn image(&mut self, st: &State, src: &str) -> Option<String> {
        let name = plain_path(trim(src));
        let name = name.strip_prefix("./").unwrap_or(&name);
        let mut dirs = self.main_dirs();
        for path in &self.facts.graphics_paths {
            for dir in [join(&self.main_dir, path), path.clone()] {
                if !dirs.contains(&dir) {
                    dirs.push(dir);
                }
            }
        }
        // a file \import brought in names its pictures from its own folder
        dirs.push(dirname(&st.file));
        let unreadable = |f: &str| {
            let lower = f.to_lowercase();
            NOT_FOR_TYPST.iter().any(|ext| lower.ends_with(ext))
        };
        let found = IMAGE_EXTENSIONS
            .iter()
            .filter_map(|ext| self.find_file(&format!("{name}{ext}"), &dirs))
            .find(|f| !unreadable(f));
        if found.is_some() {
            return found;
        }
        let base = replace_first(re!(r"\.\w+$"), name, |_| String::new());
        let other = NOT_FOR_TYPST
            .iter()
            .find_map(|ext| self.find_file(&format!("{base}{ext}"), &dirs));
        let text = match other {
            Some(other) => format!(
                "Typst cannot read {other}; convert it to PDF or PNG and include that instead."
            ),
            None => format!(
                "The image {name} is not in the project, so the figure shows a box in its place."
            ),
        };
        self.note(st, name, text);
        None
    }

    /// A standalone drawing the document includes: its PDF, or the drawing to compile now.
    pub(crate) fn standalone(&mut self, st: &State, src: &str) -> Standalone {
        let base = replace_first(re!(r"(?i)\.tex$"), trim(src), |_| String::new());
        let dirs = self.main_dirs();
        // session 9b: a composer flowchart (diagrams/*.tex) is written again in fletcher here
        if let Some(pdf) = self.find_file(&format!("{base}.pdf"), &dirs) {
            return Standalone::Pdf(pdf);
        }
        let Some(tex) = self.find_file(&format!("{base}.tex"), &dirs) else {
            return Standalone::Missing;
        };
        self.pictures.push(Picture {
            standalone: Some(tex),
            file: st.file.clone(),
            line: line_of(&st.source, src),
            ..Picture::default()
        });
        Standalone::Picture(self.pictures.len() - 1)
    }

    /// A file the document brings in with `\input` or `\include`: the Typst file it becomes, queued
    /// for converting; None (and a note) when it isn't in the project.
    pub(crate) fn include(&mut self, st: &State, target: &str) -> Option<String> {
        let name = if test(re!(r"\.\w+$"), target) {
            target.to_owned()
        } else {
            format!("{target}.tex")
        };
        let own = dirname(&st.file);
        let dirs = [
            if own == "." { String::new() } else { own },
            self.main_dir.clone(),
            String::new(),
        ];
        let Some(src) = self.find_file(&name, &dirs) else {
            self.note(
                st,
                target,
                format!(
                    "The file {name} that the document brings in is not in the project, so it was left out."
                ),
            );
            return None;
        };
        let out = typ_path(&src);
        if !self.queue.iter().any(|q| q.src == src) {
            self.queue.push(QueueItem {
                src,
                out: out.clone(),
                main: false,
            });
        }
        Some(out)
    }

    /// The bibliography in the place the LaTeX prints it; "" when nothing is cited.
    pub(crate) fn bibliography(&mut self, title: Option<&str>) -> String {
        if self.cites_out.is_empty() && !self.nocite_all {
            return String::new();
        }
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            self.bibliography_title = Some(title.to_owned());
        }
        format!(
            "#bibliography(\"refs.bib\", style: {}{})",
            json_string(&self.bib_style),
            if self.nocite_all { ", full: true" } else { "" }
        )
    }
}

/// A LaTeX file's path as the Typst file it becomes.
pub(crate) fn typ_path(src: &str) -> String {
    format!(
        "{}.typ",
        replace_first(re!(r"(?i)\.(?:tex|ltx)$"), src, |_| String::new())
    )
}
