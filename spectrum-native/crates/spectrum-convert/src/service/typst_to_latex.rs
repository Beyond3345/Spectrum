//! Typst to LaTeX: 2.8's `typstToLatex` and `checkTypstToLatex`. The Typst document of a project
//! becomes a LaTeX project in a folder of its own: pandoc writes the prose, the house rules
//! (`to_latex`) every construct, Typst compiles the drawings LaTeX can't have into pictures, and
//! the checks compile the result and count what came through.

mod check;
#[cfg(test)]
mod golden;
mod pictures;
mod record;
mod sources;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;
use spectrum_core::notices::convert::Key as K;

use check::CheckFile;
pub(crate) use check::Recheck;
use pictures::compile_pictures;
use record::{Record, picture_line};
use sources::{content_of_body, source_class, swap_extension, tex_sources};

use super::Conversion;
use super::common::{Kept, bib_keys, conversion_record, copy_files, keep_regions};
use super::compile::{ConvertOptions, pandoc, pandoc_for};
use super::notes::{Note, NotesInput, lost_note, write_notes};
use crate::ConvertError;
use crate::js::trim;
use crate::regions::{Region, RegionFile, finish_regions, region_note};
use crate::tex::{project_files, read_rel, safe_join};
use crate::to_latex::{
    Ctx, Picture, State, assemble_latex, babel_of, cjk_in, latex_preamble, letters_in,
    mark_typst_input, no_code_letter, out_path, prepare_typst, re, typst_facts, typst_path,
};
use crate::typst_read::too_deep;
use crate::typst_read::{Uses, typst_uses};

/// One file of the document as converted.
pub(super) struct Converted {
    /// The Typst file.
    pub src: String,
    /// Its LaTeX file.
    pub out: String,
    /// The title pages the last conversion's record keeps for it.
    pub kept: Kept,
    /// pandoc's input.
    pub input: String,
    pub state: State,
    pub latex: String,
}

static MATHTOOLS: LazyLock<Regex> = LazyLock::new(|| re(r"\\coloneqq|\\eqqcolon"));
static SOUL: LazyLock<Regex> = LazyLock::new(|| re(r"\\(?:ul|st|hl)\{"));
static COMMANDS: LazyLock<Regex> = LazyLock::new(|| re(r"\\[A-Za-z]+\*?(?:\[[^\]]*\])?"));
static GROUPING: LazyLock<Regex> = LazyLock::new(|| re(r"[{}$]"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));

fn not_read(rel: &str) -> ConvertError {
    ConvertError::read(rel, std::io::Error::from(std::io::ErrorKind::NotFound))
}

fn written(what: &str) -> impl Fn(std::io::Error) -> ConvertError + '_ {
    move |e| ConvertError::write(what, e)
}

/// A file of the new project, its folder made first.
fn write(staging: &Path, rel: &str, contents: &[u8]) -> Result<(), ConvertError> {
    let path = safe_join(staging, rel).ok_or_else(|| not_read(rel))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(written(rel))?;
    }
    std::fs::write(path, contents).map_err(written(rel))
}

/// Refuses a file whose brackets nest too deep to read.
fn check_depth(rel: &str, text: &str) -> Result<(), ConvertError> {
    if too_deep(text) {
        return Err(ConvertError::refused_with(K::TooDeep, &[("file", &rel)]));
    }
    Ok(())
}

/// Every file the document is made of, the main file first, each with what it names and uses.
fn document_files(
    root: &Path,
    doc: &str,
    main_text: &str,
    files: &BTreeSet<String>,
) -> Result<(Vec<String>, Vec<Uses>), ConvertError> {
    let mut order = vec![doc.to_owned()];
    let mut uses = Vec::new();
    let mut i = 0;
    while i < order.len() {
        let text = if i == 0 {
            main_text.to_owned()
        } else {
            read_rel(root, &order[i]).unwrap_or_default()
        };
        check_depth(&order[i], &text)?;
        let found = typst_uses(&text);
        for include in &found.includes {
            let rel = typst_path(include, &order[i]);
            if files.contains(&rel) && !order.contains(&rel) {
                order.push(rel);
            }
        }
        uses.push(found);
        i += 1;
    }
    Ok((order, uses))
}

/// The files the new project keeps: images and data, the Typst drawings as the source of their
/// pictures.
fn kept_files<'a>(
    files: &'a BTreeSet<String>,
    bib_paths: &'a [String],
    pictures: &'a [Picture],
) -> impl Iterator<Item = &'a String> {
    files.iter().filter(move |rel| {
        let drawing = rel.starts_with("diagrams/")
            || pictures.iter().any(|p| p.include.as_ref() == Some(rel));
        if swap_extension(rel, ".typ", "").is_some() && !drawing {
            return false;
        }
        let compiled_here = swap_extension(rel, ".pdf", ".typ").is_some_and(|t| files.contains(&t));
        !bib_paths.contains(rel) && (drawing || !compiled_here)
    })
}

/// Code in a sentence as the LaTeX the project was converted from had it, by its text; the first
/// of two with one text.
fn recorded_inline_code(previous: Option<&Value>) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let codes = previous
        .and_then(|p| p.get("inlineCode"))
        .and_then(Value::as_array);
    for code in codes.into_iter().flatten() {
        let field = |name: &str| code.get(name).and_then(Value::as_str);
        if let (Some(text), Some(latex)) = (field("text"), field("latex")) {
            out.entry(text.to_owned())
                .or_insert_with(|| latex.to_owned());
        }
    }
    out
}

/// biblatex's style for the Typst bibliography's.
fn bib_style(style: Option<&str>) -> &'static str {
    match style.unwrap_or("apa") {
        "ieee" => "ieee",
        "chicago-author-date" => "authoryear",
        "mla" => "mla",
        "nature" => "nature",
        "vancouver" => "vancouver",
        _ => "apa",
    }
}

/// The document read and made ready for pandoc: its files' pre-passes, and what they share.
pub(super) struct Project {
    pub ctx: Ctx,
    /// The document's files, the main one first.
    pub files: Vec<Converted>,
    /// Each file's Typst, as the project has it.
    pub texts: Vec<String>,
    pub uses: Vec<Uses>,
    /// The .bib files it cites from, which become one.
    pub bib_paths: Vec<String>,
    pub bib_text: String,
}

/// Reads the document doc of the project at root (files: every file it has) and runs the pre-pass
/// on each of its files.
pub(super) fn read_project(
    root: &Path,
    doc: &str,
    files: &BTreeSet<String>,
) -> Result<Project, ConvertError> {
    let read = |rel: &str| read_rel(root, rel).ok_or_else(|| not_read(rel));
    let main_text = read(doc)?;
    // a project converted from LaTeX: its record says what to put back
    let previous = conversion_record(root, "latex");
    // every file the document is made of, the main file first
    let (order, uses) = document_files(root, doc, &main_text, files)?;
    let mut texts = vec![main_text];
    for rel in &order[1..] {
        texts.push(read(rel)?);
    }
    let mut labels: Vec<String> = Vec::new();
    for label in uses.iter().flat_map(|u| &u.labels) {
        if !labels.contains(label) {
            labels.push(label.clone());
        }
    }
    let (bib_paths, bib_notes) = bibliography_files(&order, &uses, files);
    let bib_texts = bib_paths
        .iter()
        .map(|path| read(path))
        .collect::<Result<Vec<_>, _>>()?;
    let bib_text = bib_texts.join("\n\n");
    let mut ctx = Ctx {
        facts: typst_facts(),
        main: doc.to_owned(),
        labels,
        bib_keys: bib_keys(&bib_text).into_iter().collect(),
        files: files.clone(),
        tex_sources: tex_sources(root, files, previous.as_ref()),
        inline_code: recorded_inline_code(previous.as_ref()),
        notes: bib_notes,
        ..Ctx::default()
    };
    // the definitions a local #import brings in come first
    for name in &uses[0].imports {
        let rel = typst_path(name, doc);
        if files.contains(&rel) {
            let text = read(&rel)?;
            check_depth(&rel, &text)?;
            ctx.importing = true;
            prepare_typst(&text, &mut ctx, &rel);
            ctx.importing = false;
        }
    }
    let mut prepared: Vec<Converted> = Vec::new();
    for (rel, text) in order.iter().zip(&texts) {
        let kept = keep_regions(text, rel, previous.as_ref());
        let made = prepare_typst(&kept.text, &mut ctx, rel);
        if ctx.too_big {
            return Err(ConvertError::refused_with(K::TooBig, &[("file", rel)]));
        }
        prepared.push(Converted {
            src: rel.clone(),
            out: out_path(rel),
            kept,
            input: made.input,
            state: made.state,
            latex: String::new(),
        });
    }
    ctx.source_class = source_class(previous.as_ref().and_then(|p| p.get("source")), &ctx.facts);
    let packages: Vec<&str> = ctx.facts.packages.iter().map(|p| p.from.as_str()).collect();
    if !packages.is_empty() {
        let text = format!(
            "The document imports {}, which LaTeX has no counterpart of, so each drawing made with {} became a picture that Typst compiled.",
            packages.join(", "),
            if packages.len() == 1 { "it" } else { "them" }
        );
        ctx.notes.push(Note::new(doc, None, text));
    }
    Ok(Project {
        ctx,
        files: prepared,
        texts,
        uses,
        bib_paths,
        bib_text,
    })
}

/// The .bib files the document cites from, whichever of its files names them, and a note of each
/// source the LaTeX can't have.
fn bibliography_files(
    order: &[String],
    uses: &[Uses],
    files: &BTreeSet<String>,
) -> (Vec<String>, Vec<Note>) {
    let (mut found, mut notes) = (Vec::new(), Vec::new());
    let mut named = false;
    for (rel, uses) in order.iter().zip(uses) {
        let Some(bibliography) = &uses.bibliography else {
            continue;
        };
        named = true;
        if bibliography.paths.is_empty() {
            let text = "Spectrum can’t read which file #bibliography names here, so its sources were left out.";
            notes.push(Note::new(rel, None, text));
        }
        for name in &bibliography.paths {
            let path = typst_path(name, rel);
            let lost = if !files.contains(&path) {
                format!(
                    "The bibliography {path} isn’t in the project, so its sources were left out."
                )
            } else if swap_extension(&path, ".yml", "")
                .or(swap_extension(&path, ".yaml", ""))
                .is_some()
            {
                format!(
                    "The bibliography {path} is in Typst’s own YAML format, which LaTeX can’t read, so its sources were left out. Save them as a .bib file to keep them."
                )
            } else {
                if !found.contains(&path) {
                    found.push(path);
                }
                continue;
            };
            notes.push(Note::new(rel, None, lost));
        }
    }
    // cited without a #bibliography
    if !named && files.contains("refs.bib") {
        found.push("refs.bib".to_owned());
    }
    (found, notes)
}

/// What the document's language and letters need, and a note of what LaTeX has nothing for.
fn language(files: &[Converted], bib_text: &str, ctx: &mut Ctx, doc: &str) {
    let mut text: Vec<&str> = files.iter().map(|f| f.latex.as_str()).collect();
    let author = ctx.facts.author.clone().unwrap_or_default();
    text.extend([ctx.title_latex.as_deref().unwrap_or_default(), &author]);
    // ponytail: a source no one cites counts too; pick the cited entries if that ever matters
    if ctx.has_bibliography {
        text.push(bib_text);
    }
    let language = ctx.facts.language();
    let text = text.join("\n");
    let cjk = cjk_in(&text, &language);
    ctx.cjk = cjk;
    ctx.letters = letters_in(&text);
    // LaTeX's own words are in the document's language even where its text has none of the letters yet
    match babel_of(&ctx.facts) {
        Some("greek") => ctx.letters.greek = true,
        Some("belarusian" | "bulgarian" | "russian" | "ukrainian") => ctx.letters.cyrillic = true,
        _ => {}
    }
    let unprinted = no_code_letter(&ctx.letters);
    if cjk.is_none() && !unprinted.is_empty() {
        ctx.notes.push(Note::new(
            doc,
            None,
            format!("pdfLaTeX prints a question mark in the code for each of these: {unprinted}. XeLaTeX and LuaLaTeX print them where the font has them."),
        ));
    }
    if let Some(cjk) = cjk {
        let korean = if cjk.korean {
            " Spectrum’s font has no Korean letters: name one that does in \\setCJKmainfont."
        } else {
            ""
        };
        ctx.notes.push(Note::new(
            doc,
            None,
            format!("The document has Chinese, Japanese or Korean text, so the LaTeX loads ctex and compiles with XeLaTeX or LuaLaTeX, not pdfLaTeX.{korean}"),
        ));
    } else if babel_of(&ctx.facts).is_none() {
        ctx.notes.push(Note::new(
            doc,
            None,
            format!("Spectrum has no LaTeX set-up for the document’s language ({language}), so words like Figure and Contents come out in English, and letters LaTeX’s fonts lack may be missing."),
        ));
    }
}

/// pandoc's LaTeX for each file (in its `latex`) put together into the file's LaTeX, the regions
/// numbered, and the main file's text with its preamble: the regions and that text.
pub(super) fn finish_project(project: &mut Project, doc: &str) -> (Vec<Region>, String) {
    let Project {
        ctx,
        files: prepared,
        uses,
        bib_text,
        ..
    } = project;
    for file in prepared.iter_mut() {
        let assembled = assemble_latex(&file.latex, &file.state, ctx);
        file.latex = file.kept.restore(&assembled);
    }
    let regions = {
        let mut region_files: Vec<RegionFile<'_>> = prepared
            .iter_mut()
            .map(|f| RegionFile {
                src: &f.src,
                out: &f.out,
                text: &mut f.latex,
            })
            .collect();
        finish_regions(&mut region_files, &ctx.regions)
    };
    ctx.notes.extend(regions.iter().map(region_note));

    ctx.has_bibliography = !ctx.cites_out.is_empty() && !trim(bib_text).is_empty();
    if ctx.has_bibliography && !ctx.bibliography_placed {
        prepared[0].latex.push_str("\n\\printbibliography\n");
        ctx.notes.push(Note::new(
            doc,
            None,
            "The Typst cites sources but has no #bibliography, so the LaTeX ends with its bibliography.",
        ));
    }
    let style = uses
        .iter()
        .filter_map(|u| u.bibliography.as_ref())
        .find_map(|b| b.style.as_deref());
    bib_style(style).clone_into(&mut ctx.bib_style);
    "references.bib".clone_into(&mut ctx.bib_file);
    if prepared.iter().any(|f| MATHTOOLS.is_match(&f.latex)) {
        ctx.used.add("mathtools");
    }
    // pandoc's #underline, #strike and #highlight
    if prepared.iter().any(|f| SOUL.is_match(&f.latex)) {
        ctx.used.add("soul");
    }
    // a picture outside a figure
    if prepared
        .iter()
        .any(|f| f.latex.contains("\\includegraphics"))
    {
        ctx.used.add("graphicx");
    }
    let title = ctx
        .title_latex
        .get_or_insert_with(|| ctx.facts.title.clone().unwrap_or_default());
    let plain = COMMANDS.replace_all(title, "");
    let plain = GROUPING.replace_all(&plain, "");
    ctx.pdf_title = trim(&SPACES.replace_all(&plain, " ")).to_owned();
    language(prepared, bib_text, ctx, doc);
    let preamble = latex_preamble(ctx);
    let main = format!(
        "{preamble}\n\n\\begin{{document}}\n\n{}\n\\end{{document}}\n",
        prepared[0].latex
    );
    (regions, main)
}

/// A picture back in its figure as TikZ no longer needs the PDF and the document it was compiled
/// from.
fn drop_drawn_again(staging: &Path, ctx: &Ctx, latex_text: &str) {
    for (pdf, source) in &ctx.tex_sources {
        let stem = swap_extension(pdf, ".pdf", "").unwrap_or_else(|| pdf.clone());
        if source.picture.is_none()
            || !ctx.used.has(&format!("picture:{pdf}"))
            || latex_text.contains(&stem)
        {
            continue;
        }
        for rel in [pdf.clone(), format!("{stem}.tex")] {
            if let Some(path) = safe_join(staging, &rel) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

/// The Typst document doc of the project at root as a LaTeX project in staging (an empty folder).
/// `on_step` hears each step as it starts. `options.engine`: the LaTeX engine that checks the
/// result.
///
/// # Errors
/// When pandoc or Typst isn't there, a file of the document can't be read, pandoc can't read the
/// document, or the new project can't be written.
pub async fn typst_to_latex(
    root: &Path,
    doc: &str,
    staging: &Path,
    options: &ConvertOptions,
    on_step: &(dyn Fn(&str) + Send + Sync),
) -> Result<Conversion, ConvertError> {
    on_step("Reading");
    let executable = pandoc_for(options).await?;
    if options.toolchain.engines.typst(None).is_none() {
        return Err(ConvertError::refused(K::TypstMissing));
    }
    let files = project_files(root);
    let mut project = read_project(root, doc, &files)?;

    on_step("Converting");
    let work = tempfile::Builder::new()
        .prefix("spectrum-convert-work-")
        .tempdir()
        .map_err(ConvertError::work_folder)?;
    let kept = kept_files(&files, &project.bib_paths, &project.ctx.pictures);
    let sources = project.files.iter().filter_map(|f| read_rel(root, &f.src));
    let document = sources.collect::<Vec<_>>().join("\n");
    let uncopied = copy_files(root, staging, &document, kept);
    project.ctx.notes.extend(uncopied);
    if !trim(&project.bib_text).is_empty() {
        let bib = format!("{}\n", trim(&project.bib_text));
        write(staging, "references.bib", bib.as_bytes())?;
    }
    compile_pictures(staging, &files, &mut project.ctx, options, on_step).await;
    for file in &mut project.files {
        let input = mark_typst_input(&file.input, &mut file.state, &mut project.ctx);
        let args = ["--from=typst", "--to=latex", "--wrap=preserve"];
        // pandoc ends its lines as the system does; the rules read them as \n
        file.latex = pandoc(&executable, &input, &args, work.path(), &file.src)
            .await?
            .replace("\r\n", "\n");
    }
    let (regions, main) = finish_project(&mut project, doc);
    let Project {
        ctx,
        files: prepared,
        texts,
        uses,
        bib_paths,
        ..
    } = project;
    write(staging, &prepared[0].out, main.as_bytes())?;
    for file in &prepared[1..] {
        write(staging, &file.out, file.latex.as_bytes())?;
    }
    let latex: Vec<String> = prepared.iter().map(|f| f.latex.clone()).collect();
    drop_drawn_again(staging, &ctx, &latex.join("\n"));

    on_step("Checking");
    let recheck = Recheck {
        root: root.to_path_buf(),
        doc: doc.to_owned(),
        out: prepared[0].out.clone(),
        files: prepared
            .iter()
            .zip(&texts)
            .zip(uses)
            .map(|((file, text), uses)| CheckFile {
                out: file.out.clone(),
                text: text.clone(),
                uses,
            })
            .collect(),
        labels: ctx.labels.clone(),
        theorems: ctx.facts.theorems.iter().map(|(n, _)| n.clone()).collect(),
        drawn: ctx
            .pictures
            .iter()
            .filter(|p| p.ok)
            .filter_map(|p| p.body.as_deref())
            .map(content_of_body)
            .collect(),
    };
    let checks = recheck.check(staging, &latex, options).await;
    let bibliography = bib_paths.join(", ");
    let record = Record::new(
        doc,
        &bibliography,
        &prepared,
        &texts,
        &ctx,
        &regions,
        &checks,
    );
    let record_text =
        serde_json::to_string_pretty(&record).map_err(|e| ConvertError::record(&e))?;
    let record = serde_json::to_value(&record).unwrap_or(Value::Null);
    let pictures: Vec<String> = ctx.pictures.iter().map(picture_line).collect();
    let mut notes = ctx.notes;
    if !checks.words.lost.is_empty() {
        notes.push(lost_note(&checks.words.lost, doc, "Typst", "LaTeX"));
    }
    write_notes(
        staging,
        &NotesInput {
            from: "Typst",
            to: "LaTeX",
            source: doc,
            out: &prepared[0].out,
            checks: &checks,
            notes: &notes,
            pictures: &pictures,
            today: &options.today,
        },
    )?;
    write(
        staging,
        ".spectrum/conversion.json",
        format!("{record_text}\n").as_bytes(),
    )?;
    Ok(Conversion {
        main_file: prepared[0].out.clone(),
        checks,
        notes,
        record,
        regions,
        recheck: super::Recheck::ToLatex(Box::new(recheck)),
    })
}
