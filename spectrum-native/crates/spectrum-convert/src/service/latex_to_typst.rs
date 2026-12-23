//! LaTeX to Typst (2.8's `latexToTypst`): the LaTeX document of a project as a Typst project in a
//! folder of its own, with its checks, notes and conversion record.

mod check;
mod record;
mod sources;
mod unknown;

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;
use spectrum_core::notices::convert::Key as K;

pub(crate) use check::Recheck;
use record::{RecordInput, TitlePage, record_of};
use sources::{keeps, plain_author, preamble_with_inputs, typst_bib_style, typst_sources};
use unknown::{keep_unknown, unknown_commands};

use super::Conversion;
use super::checks::{listing_options, without_code};
use super::common::{Kept, bib_keys, conversion_record, copy_files, keep_regions};
use super::compile::{ConvertOptions, compile_scratch, pandoc, pandoc_for};
use super::notes::{Note, NotesInput, lost_note, write_notes};
use crate::ConvertError;
use crate::js::{json_string, trim};
use crate::latex_read::{environments, key_values, mask_comments};
use crate::regions::{RegionFile, finish_regions, region_note};
use crate::tex::{dirname, inline_inputs, own_body, project_files, safe_join};
use crate::to_typst::re::{all, g, re, replace_first, test};
use crate::to_typst::{
    Ctx, Labels, QueueItem, State, assemble_typst, ast_to_typst, counterparts, latex_facts,
    picture_document, prepare_latex, typst_definitions, typst_preamble,
};
use crate::typst_read::expression_end;

const BEGIN: &str = "\\begin{document}";

/// One file of the document through the conversion.
struct File {
    src: String,
    out: String,
    main: bool,
    text: String,
    kept: Kept,
    input: String,
    state: State,
    typst: String,
}

fn io(rel: &str) -> impl Fn(std::io::Error) -> ConvertError + '_ {
    move |source| ConvertError::write(rel, source)
}

fn read(root: &Path, rel: &str) -> Result<String, ConvertError> {
    let path = safe_join(root, rel)
        .ok_or_else(|| ConvertError::refused_with(K::OutsideProject, &[("path", &rel)]))?;
    std::fs::read_to_string(path).map_err(|e| ConvertError::read(rel, e))
}

fn write(staging: &Path, rel: &str, content: impl AsRef<[u8]>) -> Result<(), ConvertError> {
    let path = safe_join(staging, rel)
        .ok_or_else(|| ConvertError::refused_with(K::OutsideProject, &[("path", &rel)]))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io(rel))?;
    }
    std::fs::write(path, content).map_err(io(rel))
}

/// The document's labels, `\input` and `\include` files too: each `\label`, and a listing's own.
fn labels_of(whole: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    let mut add = |label: &str| {
        if !labels.iter().any(|l| l == label) {
            labels.push(label.to_owned());
        }
    };
    for m in all(re!(r"\\label\s*\{([^}]+)\}"), whole) {
        add(trim(g(&m, 1)));
    }
    for options in listing_options(whole) {
        if let Some(label) = key_values(&options).get("label") {
            add(label);
        }
    }
    labels
}

/// Each title page of a converted file with its source, for the record: the ones kept from an
/// earlier conversion as they were, else the one the rules wrote.
fn title_pages_of(file: &File) -> Vec<TitlePage> {
    if !file.kept.regions.is_empty() {
        return file
            .kept
            .regions
            .iter()
            .map(|r| TitlePage {
                kind: r.kind.clone(),
                file: file.out.clone(),
                written: r.source.clone(),
                source: r.written.clone(),
            })
            .collect();
    }
    let sources = environments(&mask_comments(&file.text), &["titlepage"]);
    // the title page the rules wrote, paired with the only one the LaTeX has
    match (
        file.typst.find("#page(numbering: none)["),
        sources.as_slice(),
    ) {
        (Some(at), [only]) => vec![TitlePage {
            kind: "titlepage".to_owned(),
            file: file.out.clone(),
            written: file.typst[at..expression_end(&file.typst, at)].to_owned(),
            source: file.text[only.start..only.end].to_owned(),
        }],
        _ => Vec::new(),
    }
}

/// Each file of the document made ready for pandoc: the main one, and each `\input` or `\include`
/// the pre-pass finds on the way.
fn prepare_files(
    root: &Path,
    main_text: &str,
    previous: Option<&Value>,
    ctx: &mut Ctx,
) -> Result<Vec<File>, ConvertError> {
    let mut prepared = Vec::new();
    let mut i = 0;
    while let Some(QueueItem { src, out, main }) = ctx.queue.get(i).cloned() {
        let text = if main {
            main_text.to_owned()
        } else {
            read(root, &src)?
        };
        let own = if main { &text } else { own_body(&text) };
        let kept = keep_regions(own, &src, previous);
        let ready = prepare_latex(&kept.text, ctx, &src, main);
        if ctx.too_big {
            return Err(ConvertError::refused_with(K::TooBig, &[("file", &src)]));
        }
        prepared.push(File {
            src,
            out,
            main,
            text,
            kept,
            input: ready.input,
            state: ready.state,
            typst: String::new(),
        });
        i += 1;
    }
    Ok(prepared)
}

/// Each picture compiled to a PDF in the new project, its own document written first.
async fn compile_pictures(
    staging: &Path,
    ctx: &mut Ctx,
    options: &ConvertOptions,
    on_step: &(dyn Fn(&str) + Send + Sync),
) -> Result<(), ConvertError> {
    let count = ctx.pictures.len();
    for i in 0..count {
        on_step(&format!("Pictures ({} of {count})", i + 1));
        let tex = if let Some(tex) = &ctx.pictures[i].standalone {
            tex.clone()
        } else {
            let tex = format!("diagrams/converted-{}.tex", i + 1);
            write(
                staging,
                &tex,
                picture_document(&ctx.pictures[i], &ctx.facts),
            )?;
            tex
        };
        let pdf = replace_first(re!(r"(?i)\.tex$"), &tex, |_| ".pdf".to_owned());
        let result = compile_scratch(options, staging, &tex, options.engine, &[]).await;
        let compiled = result.pdf.as_ref().filter(|_| result.ok);
        if let Some(bytes) = compiled {
            write(staging, &pdf, bytes)?;
        } else {
            let picture = &ctx.pictures[i];
            let note = Note::new(
                &picture.file,
                picture.line,
                format!(
                    "The {} did not compile to a picture ({}), so the figure shows a box in its place. Its source is {tex}.",
                    picture.env.as_deref().unwrap_or("diagram"),
                    result
                        .error
                        .as_deref()
                        .filter(|e| !e.is_empty())
                        .unwrap_or("see its log")
                ),
            );
            ctx.notes.push(note);
        }
        let picture = &mut ctx.pictures[i];
        picture.ok = compiled.is_some();
        picture.tex = Some(tex);
        picture.pdf = Some(pdf);
    }
    Ok(())
}

/// pandoc's JSON of `file`. The parser goes 128 levels deep and no further, so what nests too deep is refused here.
fn json(text: &str, file: &str) -> Result<Value, ConvertError> {
    serde_json::from_str(text).map_err(|e| match e.to_string() {
        why if why.starts_with("recursion limit exceeded") => {
            ConvertError::refused_with(K::TooDeep, &[("file", &file)])
        }
        why => super::compile::pandoc_failed(&why, Some(file)),
    })
}

/// Each file read by pandoc and written as Typst, the held constructs still tokens.
async fn pandoc_files(
    executable: &Path,
    work: &Path,
    prepared: &mut [File],
    ctx: &mut Ctx,
) -> Result<Vec<String>, ConvertError> {
    let mut written = Vec::new();
    for file in prepared {
        // the commands pandoc doesn't know: one that holds prose keeps its words, the others are
        // dropped and noted
        let raw = pandoc(
            executable,
            &file.input,
            &["--from=latex-auto_identifiers+raw_tex", "--to=json"],
            work,
            &file.src,
        )
        .await?;
        let detected = unknown_commands(&json(&raw, &file.src)?);
        let input = keep_unknown(&file.input, &detected, &file.src, &mut file.state, ctx);
        let read = pandoc(
            executable,
            &input,
            &["--from=latex-auto_identifiers", "--to=json"],
            work,
            &file.src,
        )
        .await?;
        let ast = ast_to_typst(&json(&read, &file.src)?, &file.state, ctx);
        written.push(
            pandoc(
                executable,
                &ast.to_string(),
                &["--from=json", "--to=typst", "--wrap=preserve", "--eol=lf"],
                work,
                &file.src,
            )
            .await?,
        );
    }
    Ok(written)
}

/// The Typst files written into the new project: the preamble and the house definitions heading
/// the main one, or shared from style.typ when the document has more files than one.
fn write_typst(staging: &Path, prepared: &[File], ctx: &Ctx) -> Result<(), ConvertError> {
    let definitions = typst_definitions(ctx);
    let shared = !definitions.is_empty() && prepared.len() > 1;
    if shared {
        write(
            staging,
            "style.typ",
            format!(
                "// The definitions the chapters share; main.typ and each chapter import them\n\n{definitions}\n"
            ),
        )?;
    }
    let import = "#import \"/style.typ\": *";
    let head: Vec<String> = [
        typst_preamble(ctx),
        if shared {
            import.to_owned()
        } else {
            definitions
        },
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect();
    for file in prepared {
        let text = if file.main {
            format!("{}\n\n{}", head.join("\n\n"), file.typst)
        } else if shared {
            format!("{import}\n\n{}", file.typst)
        } else {
            file.typst.clone()
        };
        write(staging, &file.out, text)?;
    }
    Ok(())
}

/// Each picture kept as PDF as the notes list it: what it is, where it came from and its source.
fn picture_lines(ctx: &Ctx) -> Vec<String> {
    ctx.pictures
        .iter()
        .map(|p| {
            let pdf = p.pdf.as_deref().filter(|_| p.ok).unwrap_or("Not compiled");
            let tex = p.tex.as_deref().unwrap_or("");
            match &p.standalone {
                Some(standalone) => format!("{pdf}, from {standalone}. Its source is {tex}."),
                None => format!(
                    "{pdf}, from the {} in {}{}. Its source is {tex}. Redraw it in Typst (CeTZ or Lilaq in diagrams/) to edit it here.",
                    p.env.as_deref().unwrap_or(""),
                    p.file,
                    p.line.map_or(String::new(), |line| format!(" line {line}"))
                ),
            }
        })
        .collect()
}

/// The LaTeX document doc of the project at root as a Typst project in staging (an empty folder).
/// `on_step` hears each step as it starts. The source project is only read.
///
/// # Errors
///
/// When pandoc or Typst isn't there, the document isn't one Spectrum converts (no
/// `\begin{document}`, a Beamer presentation), pandoc can't read it, or a file can't be read or
/// written.
#[allow(
    clippy::too_many_lines,
    reason = "the conversion's steps in 2.8's order, each a call"
)]
pub async fn latex_to_typst(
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
    // a project converted from Typst: its record says what to put back
    let previous = conversion_record(root, "typst");
    let main_dir = Some(dirname(doc)).filter(|d| d != ".").unwrap_or_default();
    let main_text = read(root, doc)?;
    let Some(begin) = main_text.find(BEGIN) else {
        return Err(ConvertError::refused_with(K::NoBegin, &[("file", &doc)]));
    };
    let facts = latex_facts(&preamble_with_inputs(
        root,
        &main_dir,
        &main_text[..begin],
        &files,
    ));
    if facts.beamer {
        return Err(ConvertError::refused(K::Beamer));
    }

    // what the whole document has, \input and \include files too
    let whole = counterparts(&inline_inputs(root, doc, true));
    let mut ctx = Ctx::new(facts);
    ctx.files = files;
    ctx.main_dir = main_dir;
    let dirs = [ctx.main_dir.clone(), String::new()];
    let bib_files: Vec<String> = ctx
        .facts
        .bib_files
        .iter()
        .filter_map(|f| {
            let name = if test(re!(r"(?i)\.bib$"), f) {
                f.clone()
            } else {
                format!("{f}.bib")
            };
            ctx.find_file(&name, &dirs)
        })
        .collect();
    let mut bib_texts = Vec::new();
    for file in &bib_files {
        bib_texts.push(read(root, file)?);
    }
    let bib_text = bib_texts.join("\n\n");
    ctx.bib_keys = bib_keys(&bib_text).into_iter().collect();
    ctx.labels = Labels::new(&labels_of(&without_code(&whole)), &ctx.bib_keys);
    ctx.queue.push(QueueItem {
        src: doc.to_owned(),
        out: crate::to_typst::typ_path(doc),
        main: true,
    });
    let bib_style = typst_bib_style(ctx.facts.bib_style.as_deref()).unwrap_or_else(|| {
        ctx.notes.push(Note::new(
            doc,
            None,
            format!(
                "The bibliography style {} has no match in Typst, so the references are in APA style.",
                ctx.facts.bib_style.as_deref().unwrap_or("")
            ),
        ));
        "apa"
    });
    bib_style.clone_into(&mut ctx.bib_style);
    ctx.typst_sources = typst_sources(root, &ctx.files, previous.as_ref());

    on_step("Converting");
    let work = tempfile::Builder::new()
        .prefix("spectrum-convert-work-")
        .tempdir()
        .map_err(ConvertError::work_folder)?;
    let mut prepared = prepare_files(root, &main_text, previous.as_ref(), &mut ctx)?;
    // the files the new project keeps, so a picture finds its data and the Typst its images
    let docs: BTreeSet<String> = ctx
        .files
        .iter()
        .filter(|f| test(re!(r"(?i)\.(?:tex|ltx)$"), f))
        .cloned()
        .collect();
    let kept = ctx.files.iter().filter(|rel| keeps(rel, &docs));
    let uncopied = copy_files(root, staging, &inline_inputs(root, doc, true), kept);
    ctx.notes.extend(uncopied);
    if !trim(&bib_text).is_empty() {
        write(staging, "refs.bib", format!("{}\n", trim(&bib_text)))?;
    }
    compile_pictures(staging, &mut ctx, options, on_step).await?;

    let written = pandoc_files(&executable, work.path(), &mut prepared, &mut ctx).await?;
    for (file, typst) in prepared.iter_mut().zip(&written) {
        file.typst = file
            .kept
            .restore(&assemble_typst(typst, &file.state, &mut ctx));
    }
    let regions = {
        let mut region_files: Vec<RegionFile<'_>> = prepared
            .iter_mut()
            .map(|file| RegionFile {
                src: &file.src,
                out: &file.out,
                text: &mut file.typst,
            })
            .collect();
        finish_regions(&mut region_files, &ctx.regions)
    };
    ctx.notes.extend(regions.iter().map(region_note));

    // a document that cites without a \printbibliography still gets its list at the end, as
    // Typst needs one
    ctx.has_bibliography =
        (!ctx.cites_out.is_empty() || ctx.nocite_all) && !trim(&bib_text).is_empty();
    if ctx.has_bibliography && !ctx.bibliography_placed {
        let end = format!(
            "\n#bibliography(\"refs.bib\", style: {})\n",
            json_string(bib_style)
        );
        prepared[0].typst.push_str(&end);
        ctx.notes.push(Note::new(
            doc,
            None,
            "The LaTeX cites sources but has no \\printbibliography, so the Typst ends with its bibliography.",
        ));
    }
    ctx.author_plain = plain_author(&ctx.facts);
    write_typst(staging, &prepared, &ctx)?;

    on_step("Checking");
    let main_out = prepared[0].out.clone();
    let recheck = Recheck {
        out: main_out.clone(),
        outs: prepared.iter().map(|f| f.out.clone()).collect(),
        whole,
        theorems: ctx.facts.theorem_names(),
        report: ctx.facts.report(),
        labels: ctx.labels.clone(),
        bib_keys: ctx.bib_keys.clone(),
        unknown_text: ctx.unknown_text.clone(),
        title_text: ctx.title_text.clone(),
    };
    let typst_files: Vec<(String, String)> = prepared
        .iter()
        .map(|f| (f.out.clone(), f.typst.clone()))
        .collect();
    let checks = recheck.check(staging, &typst_files, options).await;
    let (record_text, record) = record_of(RecordInput {
        doc,
        facts: &ctx.facts,
        bib_files: &bib_files,
        files: prepared
            .iter()
            .map(|f| (f.src.as_str(), f.out.as_str()))
            .collect(),
        pictures: &ctx.pictures,
        whole: &recheck.whole,
        title_pages: prepared.iter().flat_map(title_pages_of).collect(),
        regions: &regions,
        checks: &checks,
    })?;
    if !checks.words.lost.is_empty() {
        ctx.notes
            .push(lost_note(&checks.words.lost, doc, "LaTeX", "Typst"));
    }
    write_notes(
        staging,
        &NotesInput {
            from: "LaTeX",
            to: "Typst",
            source: doc,
            out: &main_out,
            checks: &checks,
            notes: &ctx.notes,
            pictures: &picture_lines(&ctx),
            today: &options.today,
        },
    )?;
    write(
        staging,
        ".spectrum/conversion.json",
        format!("{record_text}\n"),
    )?;
    Ok(Conversion {
        main_file: main_out,
        checks,
        notes: ctx.notes,
        record,
        regions,
        recheck: super::Recheck::ToTypst(Box::new(recheck)),
    })
}
