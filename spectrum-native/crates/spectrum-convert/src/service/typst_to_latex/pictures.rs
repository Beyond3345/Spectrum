//! The pictures of a Typst to LaTeX conversion: each drawing LaTeX can't have (a figure's own
//! Typst, a package's, the document's scripting), compiled by Typst on a page its own size, its
//! source kept beside the PDF.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::sources::{content_of_body, swap_extension};
use crate::js::number;
use crate::service::Note;
use crate::service::compile::{ConvertOptions, compile_scratch};
use crate::tex::safe_join;
use crate::to_latex::{Ctx, re};

static SHARES: LazyLock<Regex> = LazyLock::new(|| re(r"\dfr\b|\b(?:width|columns):[^,\n]*\d%"));

/// The Typst file that draws a picture on a page of its own.
fn wrapper_text(ctx: &Ctx, at: usize) -> String {
    let picture = &ctx.pictures[at];
    let facts = &ctx.facts;
    // a figure's own drawing sets its page only on its own, as the composer's do, so a document
    // can include it too
    let alone = if picture.include.is_some() {
        ""
    } else {
        " if sys.inputs.at(\"spectrum-diagram\", default: \"\") == \"standalone\""
    };
    let mut lines = Vec::new();
    if picture.include.is_none() {
        let from = match picture.what.as_deref() {
            Some(what) if !what.is_empty() => {
                let mut chars = what.chars();
                let first: String = chars
                    .next()
                    .into_iter()
                    .flat_map(char::to_uppercase)
                    .collect();
                format!("{first}{}", chars.as_str())
            }
            _ => "A drawing from the figure".to_owned(),
        };
        lines.push(format!(
            "// {from} in {}, compiled to {} for the LaTeX version",
            picture.file, picture.pdf
        ));
    }
    lines.push(format!(
        "#set page(width: auto, height: auto, margin: 2pt){alone}"
    ));
    lines.push(format!("#set text(size: {}pt){alone}", number(facts.size)));
    if let Some(include) = &picture.include {
        lines.push(format!("#include \"/{include}\""));
    } else {
        lines.extend(facts.packages.iter().map(|p| p.text.clone()));
        lines.extend(facts.definitions.iter().cloned());
        let body = content_of_body(picture.body.as_deref().unwrap_or(""));
        // a share of the line is a share of nothing on a page as wide as its content
        lines.push(if SHARES.is_match(&body) {
            format!("#block(width: 160mm)[\n{body}\n]")
        } else {
            body
        });
    }
    lines.push(String::new());
    lines.join("\n")
}

/// Compiles one picture's wrapper into its PDF in staging; why not, when it couldn't be.
async fn compile_picture(
    staging: &Path,
    wrapper: &str,
    text: &str,
    pdf: &str,
    keep_wrapper: bool,
    options: &ConvertOptions,
) -> Result<(), String> {
    let outside = || "its path leaves the project".to_owned();
    let file = safe_join(staging, wrapper).ok_or_else(outside)?;
    let target = safe_join(staging, pdf).ok_or_else(outside)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, text).map_err(|e| e.to_string())?;
    // with the packages the document's own compiles keep in Spectrum's cache
    let result = compile_scratch(
        options,
        staging,
        wrapper,
        options.engine,
        &[("spectrum-diagram", "standalone")],
    )
    .await;
    if !keep_wrapper {
        let _ = std::fs::remove_file(&file);
    }
    match result.pdf.filter(|_| result.ok) {
        Some(bytes) => std::fs::write(target, bytes).map_err(|e| e.to_string()),
        None => Err(result
            .diagnostics
            .first()
            .map(|d| d.1.clone())
            .or(result.error)
            .unwrap_or_else(|| "see its log".to_owned())),
    }
}

/// Names a picture's PDF and its Typst source in the new project: beside the file a figure
/// includes, else `diagrams/converted-N`. Returns the name both share, without an extension.
pub(super) fn name_picture(ctx: &mut Ctx, i: usize) -> String {
    let picture = &mut ctx.pictures[i];
    let name = match &picture.include {
        Some(include) => swap_extension(include, ".typ", "").unwrap_or_else(|| include.clone()),
        None => format!("diagrams/converted-{}", i + 1),
    };
    picture.pdf = format!("{name}.pdf");
    picture.typ = picture
        .include
        .clone()
        .unwrap_or_else(|| format!("{name}.typ"));
    name
}

/// Each picture compiled into the new project, named and marked as compiled or not.
pub(super) async fn compile_pictures(
    staging: &Path,
    files: &BTreeSet<String>,
    ctx: &mut Ctx,
    options: &ConvertOptions,
    on_step: &(dyn Fn(&str) + Send + Sync),
) {
    let count = ctx.pictures.len();
    for i in 0..count {
        on_step(&format!("Pictures ({} of {count})", i + 1));
        // a composer's or the template's drawing, or a figure's own Typst, compiled on a page its
        // own size
        let name = name_picture(ctx, i);
        let include = ctx.pictures[i].include.clone();
        let (pdf, typ) = (ctx.pictures[i].pdf.clone(), ctx.pictures[i].typ.clone());
        // session 9b: a composer flowchart (2.8's composerFlowcharts) is written again in TikZ
        // from its drawing here, and included as the composer's are, instead of compiled
        if include.is_some() && files.contains(&pdf) {
            ctx.pictures[i].ok = true;
            continue;
        }
        let wrapper = if include.is_some() {
            format!("{name}.page.typ")
        } else {
            typ.clone()
        };
        let text = wrapper_text(ctx, i);
        let compiled =
            compile_picture(staging, &wrapper, &text, &pdf, include.is_none(), options).await;
        ctx.pictures[i].ok = compiled.is_ok();
        if let Err(why) = compiled {
            ctx.notes.push(Note::new(
                ctx.pictures[i].file.clone(),
                None,
                format!(
                    "The Typst drawing {typ} did not compile ({why}), so the figure shows a box in its place."
                ),
            ));
        }
    }
}
