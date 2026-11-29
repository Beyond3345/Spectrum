//! A LaTeX document's own build steps and engine options (2.8's `buildRecipe.js` and `runRecipe`), in magic
//! comments as `TeXstudio`'s and LaTeX Workshop's are:
//!
//! ```text
//! % !TEX recipe = pdflatex; pythontex %DOC%; pdflatex; pdflatex
//! % !TEX options = -8bit
//! ```
//!
//! The recipe takes the place of Spectrum's passes. An engine step runs as Spectrum runs that engine (its output
//! folder, `SyncTeX`, shell escape setting, the file) with the step's options before the file; any other step runs
//! in the build folder, as Biber and makeindex do. `%DOC%` is the document's name without .tex, `%OUTDIR%` the
//! build folder and `%DIR%` the document's own folder.
//!
//! Every step runs inside the compile's confinement, and the comments travel with a project that may be someone
//! else's, so a project that isn't trusted (Trust this project in the Compile menu) gets only the programs and
//! options below, never shell escape, and on a computer whose compiles aren't confined (Windows) no recipe at
//! all; there the document compiles with Spectrum's own passes and the log says why. A trusted project's recipe
//! runs any program.

use std::path::Path;

use super::super::command::{self, DEFAULT_LIMIT, PassOptions, build_args, slashed};
use super::super::{Job, LatexEngine, Trust};
use super::Build;
use super::kept::aux_with_inputs;
use crate::CompileError;
use crate::process::Exit;

const ENGINES: [&str; 3] = ["pdflatex", "xelatex", "lualatex"];
/// The programs an untrusted project's recipe may run: TeX's own, each confined like the compile's own helpers.
const TOOLS: [&str; 7] = [
    "bibtex",
    "biber",
    "makeindex",
    "makeglossaries",
    "makeglossaries-lite",
    "bib2gls",
    "pythontex",
];
const MAX_STEPS: usize = 20;
const TRUST: &str = "If the project is yours, or you have checked what it does, turn on “Trust this project” in the Compile menu and compile again.";

/// One step of a recipe: a program by its name, and what it is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Step {
    pub(super) program: String,
    pub(super) args: Vec<String>,
}

/// What a document asks for, as this computer may run it for the project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Recipe {
    /// `None` for Spectrum's own passes.
    pub(super) steps: Option<Vec<Step>>,
    /// For every engine pass.
    pub(super) options: Vec<String>,
    /// Why some or all of what the document asks for didn't run, for its log, or empty.
    pub(super) warning: String,
}

/// Engine options that change nothing a confined compile guards: no shell escape, no other output folder or job
/// name, no configuration line (`-cnf-line=shell_escape=t`), no Lua start-up file, no output driver (a command
/// `XeTeX` runs).
fn safe_option(flag: &str) -> bool {
    crate::regex(r"^--?(?:8bit|etex|recorder|draftmode|src-specials|mltex|enc|no-shell-escape|file-line-error|halt-on-error|translate-file=[A-Za-z0-9_.-]+)$").is_match(flag)
}

fn quoted(items: &[&str]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for item in items {
        if !seen.contains(item) {
            seen.push(item);
        }
    }
    seen.iter()
        .take(3)
        .map(|item| format!("“{item}”"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn magic(tex: &str, name: &str) -> Option<String> {
    crate::regex(&format!(
        r"(?im)^[ \t]*%[ \t]*!TEX[ \t]+{name}[ \t]*=[ \t]*(.*?)[ \t]*\r?$"
    ))
    .captures(tex)
    .map(|c| c[1].to_owned())
}

/// The document's steps and options. `trusted`: the project is trusted here; `confined`: its compiles run
/// confined.
pub(super) fn document_recipe(tex: &str, trusted: bool, confined: bool) -> Recipe {
    let asked = magic(tex, "recipe").unwrap_or_default();
    let flags: Vec<String> = magic(tex, "options")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut warnings = Vec::new();
    let unsafe_flags: Vec<&str> = flags
        .iter()
        .map(String::as_str)
        .filter(|flag| !trusted && !safe_option(flag))
        .collect();
    if !unsafe_flags.is_empty() {
        warnings.push(format!(
            "The “% !TEX options” line asks for {}, which only a trusted project gets, so {} left out. {TRUST}",
            quoted(&unsafe_flags),
            if unsafe_flags.len() > 1 {
                "they were"
            } else {
                "it was"
            }
        ));
    }
    let options: Vec<String> = flags
        .iter()
        .filter(|flag| !unsafe_flags.contains(&flag.as_str()))
        .cloned()
        .collect();
    if asked.is_empty() {
        return Recipe {
            steps: None,
            options,
            warning: warnings.join(" "),
        };
    }
    let steps: Vec<Step> = asked
        .split(';')
        .filter_map(|part| {
            let mut words = part.split_whitespace().map(str::to_owned);
            let program = words.next()?;
            Some(Step {
                program,
                args: words.collect(),
            })
        })
        .collect();
    let is_engine = |step: &Step| ENGINES.contains(&step.program.as_str());
    let problem = || -> Option<String> {
        if steps.is_empty() || steps.len() > MAX_STEPS {
            return Some(format!(
                "The “% !TEX recipe” line needs between 1 and {MAX_STEPS} steps, separated by semicolons."
            ));
        }
        if !steps.iter().any(is_engine) {
            return Some(
                "The “% !TEX recipe” line needs a pdflatex, xelatex or lualatex step.".to_owned(),
            );
        }
        // a program by its name, found on the compile's PATH: never a path of the document's choosing
        let name = crate::regex(r"^[A-Za-z0-9_+-][A-Za-z0-9_.+-]*$");
        if let Some(named) = steps.iter().find(|step| !name.is_match(&step.program)) {
            return Some(format!(
                "The “% !TEX recipe” line names “{}”, which isn’t a program’s name.",
                named.program
            ));
        }
        if trusted {
            return None;
        }
        if !confined {
            return Some(format!(
                "This document’s build recipe runs only in a trusted project on this computer, whose compiles aren’t confined. {TRUST}"
            ));
        }
        let other: Vec<&str> = steps
            .iter()
            .filter(|step| !is_engine(step) && !TOOLS.contains(&step.program.as_str()))
            .map(|step| step.program.as_str())
            .collect();
        if !other.is_empty() {
            return Some(format!(
                "The “% !TEX recipe” line runs {}, which Spectrum runs only for a trusted project. {TRUST}",
                quoted(&other)
            ));
        }
        let shell = crate::regex(r"(?i)shell|write18");
        let unsafe_args: Vec<&str> = steps
            .iter()
            .flat_map(|step| {
                let engine = is_engine(step);
                let shell = &shell;
                step.args.iter().map(String::as_str).filter(move |arg| {
                    if engine {
                        !safe_option(arg)
                    } else {
                        shell.is_match(arg)
                    }
                })
            })
            .collect();
        if !unsafe_args.is_empty() {
            return Some(format!(
                "The “% !TEX recipe” line asks for {}, which only a trusted project gets. {TRUST}",
                quoted(&unsafe_args)
            ));
        }
        None
    };
    let problem = problem();
    if let Some(problem) = &problem {
        warnings.push(format!(
            "{problem} This compile used Spectrum’s own passes instead."
        ));
    }
    Recipe {
        steps: if problem.is_some() { None } else { Some(steps) },
        options,
        warning: warnings.join(" "),
    }
}

/// The document's steps and engine options for this compile, with what the log says about them. A Markdown
/// document's generated LaTeX has neither. The steps run only in a full compile with pdfLaTeX, `XeLaTeX` or
/// `LuaLaTeX` (`full`). `confined`: every program of the compile runs confined.
pub(super) fn for_compile(
    job: &mut Job<'_>,
    tex: &str,
    markdown: bool,
    full: bool,
    confined: bool,
) -> (Option<Vec<Step>>, Vec<String>) {
    if markdown {
        return (None, Vec::new());
    }
    let recipe = document_recipe(tex, job.request.trust == Trust::Trusted, confined);
    if !recipe.warning.is_empty() {
        job.note(&format!("[spectrum warning] {}", recipe.warning));
    }
    if recipe.steps.is_some() && !full {
        job.note("[spectrum note] This compile ran without the document’s “% !TEX recipe”, which applies to full compiles with pdfLaTeX, XeLaTeX or LuaLaTeX.");
    }
    (recipe.steps.filter(|_| full), recipe.options)
}

/// Runs the document's own steps, each through the compile's confinement: an engine as the compile runs it, with
/// the step's options after the document's; any other program in the build folder, as Biber and makeindex run,
/// with `%DOC%`, `%OUTDIR%` and `%DIR%` filled in. Ends as the last engine pass did. ponytail: `MiKTeX`'s
/// `--enable-installer` isn't added to a recipe's engine steps, so one may wait on a missing package.
pub(super) async fn run(
    job: &mut Job<'_>,
    build: &Build<'_>,
    steps: &[Step],
    input: &str,
    main_dir: &Path,
    options: &PassOptions,
) -> Result<Exit, CompileError> {
    let out_dir = build.out_dir;
    let base = &build.base;
    let mut pass = Exit {
        code: Some(0),
        timed_out: false,
        stopped: false,
    };
    for step in steps {
        if job.cancel.is_cancelled()
            || pass.timed_out
            || (options.halt_on_error && pass.code != Some(0))
        {
            break;
        }
        let args: Vec<String> = step
            .args
            .iter()
            .map(|arg| {
                arg.replace("%DOC%", base)
                    .replace("%OUTDIR%", &slashed(out_dir))
                    .replace("%DIR%", &slashed(main_dir))
            })
            .collect();
        let program = step.program.as_str();
        let line: Vec<&str> = std::iter::once(program)
            .chain(args.iter().map(String::as_str))
            .collect();
        job.note(&format!("\n[spectrum note] Recipe: {}", line.join(" ")));
        if let Some(engine) = LatexEngine::from_name(program).filter(|e| e.multi_pass()) {
            let mut with_step = options.clone();
            with_step.extra.extend(args);
            let pass_args = build_args(engine, &slashed(out_dir), input, &with_step);
            pass = build
                .run(
                    job,
                    Path::new(program),
                    pass_args,
                    main_dir,
                    command::pass_limit(engine),
                )
                .await?;
            continue;
        }
        // the glossaries' programs read names from the .aux, as Spectrum's own run of them does
        if program.starts_with("makeglossaries")
            && options.trust != Trust::Trusted
            && command::glossaries_unsafe(&aux_with_inputs(out_dir, &format!("{base}.aux")), base)
        {
            job.note("[spectrum warning] The glossary settings in this document’s .aux file (or its name) hold characters a command line would run, so makeglossaries wasn’t run.");
            continue;
        }
        let args = args.into_iter().map(Into::into).collect();
        match build
            .run(job, Path::new(program), args, out_dir, DEFAULT_LIMIT)
            .await
        {
            Err(err) => job.note(&format!("[spectrum warning] {program} couldn’t run: {err}")),
            Ok(ran) if ran.code != Some(0) && !job.cancel.is_cancelled() => {
                let how = match ran.code {
                    _ if ran.timed_out => "its time limit".to_owned(),
                    Some(code) => format!("code {code}"),
                    None => "no exit code".to_owned(),
                };
                job.note(&format!("[spectrum warning] {program} ended with {how}."));
            }
            Ok(_) => {}
        }
    }
    Ok(pass)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(program: &str, args: &[&str]) -> Step {
        Step {
            program: program.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
        }
    }

    #[test]
    fn a_document_without_the_comments_gets_spectrum_s_passes() {
        assert_eq!(
            document_recipe("\\documentclass{article}", false, true),
            Recipe::default()
        );
        // a comment in the text, not on a line of its own
        assert_eq!(
            document_recipe("text % !TEX recipe = pdflatex", true, true).steps,
            None
        );
    }

    #[test]
    fn steps_and_options_are_read_as_written() {
        let tex = "  % !TEX recipe = pdflatex; pythontex %DOC%; ; pdflatex -recorder ;pdflatex  \r\n%!tex options = -8bit   -file-line-error\n\\documentclass{article}";
        let recipe = document_recipe(tex, false, true);
        assert_eq!(
            recipe.steps.unwrap(),
            [
                step("pdflatex", &[]),
                step("pythontex", &["%DOC%"]),
                step("pdflatex", &["-recorder"]),
                step("pdflatex", &[]),
            ]
        );
        assert_eq!(recipe.options, ["-8bit", "-file-line-error"]);
        assert_eq!(recipe.warning, "");
    }

    #[test]
    fn an_untrusted_project_gets_only_safe_options() {
        let tex = "% !TEX options = -shell-escape -8bit -output-directory=/tmp -shell-escape -cnf-line=shell_escape=t --translate-file=cp1250.tcx";
        let recipe = document_recipe(tex, false, true);
        assert_eq!(recipe.options, ["-8bit", "--translate-file=cp1250.tcx"]);
        assert_eq!(
            recipe.warning,
            format!(
                "The “% !TEX options” line asks for “-shell-escape”, “-output-directory=/tmp”, “-cnf-line=shell_escape=t”, which only a trusted project gets, so they were left out. {TRUST}"
            )
        );
        let one = document_recipe("% !TEX options = -jobname=x", false, false);
        assert!(one.warning.contains("so it was left out"));
        assert_eq!(one.options, Vec::<String>::new());
        // a trusted project's options go as they are
        let trusted = document_recipe(tex, true, false);
        assert_eq!(trusted.options.len(), 6);
        assert_eq!(trusted.warning, "");
    }

    #[test]
    fn a_recipe_needs_an_engine_step_and_plain_program_names() {
        let own = " This compile used Spectrum’s own passes instead.";
        let none = document_recipe("% !TEX recipe = biber %DOC%", true, true);
        assert_eq!(none.steps, None);
        assert_eq!(
            none.warning,
            format!("The “% !TEX recipe” line needs a pdflatex, xelatex or lualatex step.{own}")
        );
        let path = document_recipe("% !TEX recipe = pdflatex; ./run.sh", true, true);
        assert_eq!(
            path.warning,
            format!(
                "The “% !TEX recipe” line names “./run.sh”, which isn’t a program’s name.{own}"
            )
        );
        let empty = document_recipe("% !TEX recipe = ; ;", true, true);
        assert!(empty.warning.contains("between 1 and 20 steps"));
        let many = format!("% !TEX recipe = {}", "pdflatex;".repeat(21));
        assert!(
            document_recipe(&many, true, true)
                .warning
                .contains("between 1 and 20 steps")
        );
        assert!(
            document_recipe(
                &format!("% !TEX recipe = {}", "pdflatex;".repeat(20)),
                true,
                true
            )
            .steps
            .is_some()
        );
    }

    #[test]
    fn an_untrusted_recipe_runs_only_confined_with_tex_s_programs() {
        let tex = "% !TEX recipe = pdflatex; python3 run.py; pdflatex";
        // trusted: any program, confined or not
        assert_eq!(document_recipe(tex, true, false).steps.unwrap().len(), 3);
        // not confined (Windows): no recipe at all
        let open = document_recipe("% !TEX recipe = pdflatex; biber %DOC%", false, false);
        assert_eq!(open.steps, None);
        assert_eq!(
            open.warning,
            format!(
                "This document’s build recipe runs only in a trusted project on this computer, whose compiles aren’t confined. {TRUST} This compile used Spectrum’s own passes instead."
            )
        );
        // confined: TeX's own programs only
        let other = document_recipe(tex, false, true);
        assert_eq!(other.steps, None);
        assert!(
            other
                .warning
                .contains("runs “python3”, which Spectrum runs only for a trusted project.")
        );
        // no shell escape, by an engine's option or a tool's
        let shell = document_recipe(
            "% !TEX recipe = pdflatex -shell-escape; pythontex --shell x; pdflatex -8bit",
            false,
            true,
        );
        assert_eq!(shell.steps, None);
        assert!(
            shell.warning.contains(
                "asks for “-shell-escape”, “--shell”, which only a trusted project gets."
            )
        );
        let fine = document_recipe(
            "% !TEX recipe = xelatex -8bit; makeindex %DOC%.idx; bib2gls %DOC%; xelatex",
            false,
            true,
        );
        assert_eq!(fine.steps.unwrap().len(), 4);
        assert_eq!(fine.warning, "");
    }
}
