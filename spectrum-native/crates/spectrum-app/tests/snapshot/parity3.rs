// Session 11g-3's other screens: the Files box searching the project's text (F17/F18) and the Convert sheet
// (P29/LT1/LT4) before, done and without pandoc, and the Jyutping sheet (I25–I30), at the default window and at its narrowest (860 × 520,
// sidebar 200 px), light and dark.

use super::{
    AppPaths, ColourStyle, LATEX, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};

fn project(dir: &Path, name: &str) -> std::path::PathBuf {
    let root = dir.join(name).join("thesis-2026");
    let write = |rel: &str, text: &str| {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("main.tex", &LATEX.replace("\\end{document}", "The energy is kept.\n\\input{intro}\n\\end{document}"));
    write(
        "intro.tex",
        "\\section{Introduction}\nWhy energy matters, and how the energy of a long sentence that runs on past the sidebar's edge is shown.\n",
    );
    write("refs.bib", "@book{knuth84, title={The TeXbook}}\n");
    root
}

/// A tidying that rewrote a title page, left a CV header to the model's SKIP and one table as converted.
fn tidied() -> spectrum_convert::tidy::Tidy {
    use spectrum_convert::tidy::{FileChange, TidiedRegion, Tidy, TidyResult};
    let region = |id: &str, kind: &str, result| TidiedRegion {
        id: id.into(),
        kind: kind.into(),
        file: "main.typ".into(),
        result,
        answers: 1,
        fault: None,
    };
    let converted = "// spectrum:region r1 start kind=titlepage\n#page(numbering: none)[\n  #align(center)[\n    #v(30mm) #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year, measured on twelve houses] \\\n    #v(12mm) #text(size: 14pt)[Your Name] \\\n    #v(1fr) School of Engineering \\\n    Your University\n  ]\n]\n// spectrum:region r1 end\n\n= Introduction <sec:intro>\n";
    let tidy = converted.replace(
        "    #v(30mm) #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year, measured on twelve houses] \\\n    #v(12mm) #text(size: 14pt)[Your Name] \\\n    #v(1fr) School of Engineering \\\n",
        "    #v(30mm)\n    #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year, measured on twelve houses]\n    #v(12mm)\n    #text(size: 14pt)[Your Name]\n    #v(1fr)\n    School of Engineering \\\n",
    );
    Tidy {
        regions: vec![
            region("r1", "titlepage", TidyResult::Replaced),
            region("r2", "cv-header", TidyResult::Skipped),
            region("r3", "table-layout", TidyResult::Kept),
        ],
        left: 0,
        changes: vec![FileChange {
            file: "main.typ".into(),
            original: converted.into(),
            proposed: tidy,
        }],
        error: None,
    }
}

#[allow(clippy::too_many_lines, reason = "each sheet's states in the order a user meets them")]
pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use spectrum_convert::{Checks, Count, LabelCheck, UseCheck, WordCheck};
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (narrow, width, height) in [(false, 1280., 800.), (true, 860., 520.)] {
            let size = if narrow { "narrow-" } else { "" };
            let root = project(dir, &format!("parity3-{suffix}-{narrow}"));
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    if narrow {
                        w.set_sidebar_width(200., window, cx);
                    }
                    w.set_file_filter("energy", window, cx);
                });
            })
            .unwrap();
            for _ in 0..4 {
                settle(cx);
            }
            save(cx, window, &format!("files-search-{size}{suffix}"));

            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.set_file_filter("", window, cx);
                    w.begin_convert(window, cx);
                });
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("convert-ask-{size}{suffix}"));
            let view = cx
                .read(|cx| workspace.read(cx).convert_view().cloned())
                .unwrap();
            let mut checks = Checks {
                compiles: true,
                labels: LabelCheck { source: 4, kept: 4, ..LabelCheck::default() },
                references: UseCheck { source: 3, kept: 3, ..UseCheck::default() },
                citations: UseCheck { source: 2, kept: 1, lost: vec!["knuth84".into()], ..UseCheck::default() },
                equations: Count { source: Some(2), output: Some(2) },
                words: WordCheck { coverage: 0.991, ..WordCheck::default() },
                ..Checks::default()
            };
            checks
                .floats
                .insert("figure".into(), Count { source: Some(1), output: Some(1) });
            cx.update(|cx| {
                view.update(cx, |v, cx| {
                    v.show_result(
                        &["Reading the LaTeX", "Pictures (3 of 3)", "Checking"],
                        Ok((root.with_file_name("thesis-2026 (Typst)"), "thesis-2026 (Typst)".into(), checks)),
                        cx,
                    );
                });
            });
            save(cx, window, &format!("convert-made-{size}{suffix}"));
            // a fresh sheet whose conversion found no pandoc
            cx.update(|cx| view.update(cx, spectrum_app::convert::ConvertView::close));
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.begin_convert(window, cx));
            })
            .unwrap();
            settle(cx);
            let view = cx
                .read(|cx| workspace.read(cx).convert_view().cloned())
                .unwrap();
            cx.update(|cx| {
                view.update(cx, |v, cx| {
                    v.show_result(
                        &["Reading the LaTeX"],
                        Err("Converting needs pandoc 3.1 or later, and Spectrum couldn’t find it.".into()),
                        cx,
                    );
                });
            });
            save(cx, window, &format!("convert-pandoc-{size}{suffix}"));

            // the AI tidying (LT3): its switch with the quick model set up, its line after, and the review
            cx.update(|cx| view.update(cx, spectrum_app::convert::ConvertView::close));
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.begin_convert(window, cx));
            })
            .unwrap();
            settle(cx);
            let view = cx
                .read(|cx| workspace.read(cx).convert_view().cloned())
                .unwrap();
            let model = spectrum_ai::LlmConfig {
                endpoint: "http://localhost:11434/v1".into(),
                api_key: String::new(),
                model: "llama3.2".into(),
                provider: None,
            };
            cx.update(|cx| view.update(cx, |v, cx| v.set_tidy(Some(model), true, cx)));
            save(cx, window, &format!("convert-tidy-ask-{size}{suffix}"));
            cx.update(|cx| {
                view.update(cx, |v, cx| {
                    v.show_result(
                        &["Reading the LaTeX", "Tidying (3 of 3 regions)"],
                        Ok((root.with_file_name("thesis-2026 (Typst)"), "thesis-2026 (Typst)".into(), Checks { compiles: true, ok: true, words: WordCheck { coverage: 1.0, ..WordCheck::default() }, ..Checks::default() })),
                        cx,
                    );
                    v.show_tidy(tidied(), cx);
                });
            });
            save(cx, window, &format!("convert-tidy-made-{size}{suffix}"));
            cx.update(|cx| view.update(cx, spectrum_app::convert::ConvertView::open_review));
            save(cx, window, &format!("convert-tidy-review-{size}{suffix}"));

            // the Jyutping sheet (I25/I27/I28/I30): Off, then In the .tex file with its options
            cx.update(|cx| view.update(cx, spectrum_app::convert::ConvertView::close));
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.open_jyutping(window, cx));
            })
            .unwrap();
            for _ in 0..4 {
                settle(cx);
            }
            save(cx, window, &format!("jyutping-off-{size}{suffix}"));
            let sheet = cx
                .read(|cx| workspace.read(cx).jyutping_sheet().cloned())
                .unwrap();
            cx.update(|cx| {
                sheet.update(cx, |s, cx| {
                    s.set_mode(spectrum_convert::jyutping::JyutpingMode::Manual, cx);
                });
            });
            for _ in 0..4 {
                settle(cx);
            }
            save(cx, window, &format!("jyutping-manual-{size}{suffix}"));
            cx.update(|cx| sheet.update(cx, spectrum_app::jyutping_sheet::JyutpingSheet::close));
        }
    }
}
