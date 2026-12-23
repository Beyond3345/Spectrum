//! The source Insert figure writes for each layout and language, and the names new images get.

#![allow(clippy::unwrap_used, reason = "test helpers")]

use super::*;
use crate::insert::{FloatsContext, FloatsPanel, FloatsTab};
use gpui_kit::{TestAppContext, VisualTestContext};
use spectrum_theme::{ColourStyle, ThemeMode};

fn tool(
    cx: &mut TestAppContext,
    language: Language,
) -> (Entity<FloatsPanel>, &mut VisualTestContext) {
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let files = [
        "main.tex",
        "figures/a.png",
        "figures/b.pdf",
        "figures/cat.png",
        "diagrams/c.tex",
        "diagrams/c.pdf",
        "diagrams/d.typ",
    ];
    let context = FloatsContext {
        language: Some(language),
        root: "/p".into(),
        files: files.iter().map(|f| (*f).to_owned()).collect(),
        main_dir: String::new(),
        typst_version: String::new(),
    };
    cx.add_window_view(|window, cx| FloatsPanel::new(FloatsTab::Figure, context, window, cx))
}

fn pick(panel: &Entity<FloatsPanel>, cx: &mut VisualTestContext, files: &[&str], layout: Layout) {
    panel.update_in(cx, |p, window, cx| {
        for f in files {
            p.pick_project_file(f, layout != Layout::Single, window, cx);
        }
        p.figure.set_layout(layout, window, cx);
        p.set_figure_text(
            "Two views.",
            "",
            "What it shows.",
            &["Front.", "Side."],
            window,
            cx,
        );
    });
}

fn generated(panel: &Entity<FloatsPanel>, cx: &mut VisualTestContext) -> super::super::Generated {
    cx.update(|_, cx| panel.read(cx).generated(cx))
}

#[gpui_kit::test]
fn nothing_picked_is_a_problem_not_a_source(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    let g = generated(&panel, cx);
    assert_eq!(g.text, "");
    assert!(g.problem.unwrap().contains("Drop, paste or choose"));
}

#[gpui_kit::test]
fn one_image_in_latex(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    pick(&panel, cx, &["figures/a.png"], Layout::Single);
    let g = generated(&panel, cx);
    assert!(g.text.starts_with("\\begin{figure}[H]"), "{}", g.text);
    assert!(
        g.text.contains("\\includegraphics[width=0.75\\linewidth"),
        "{}",
        g.text
    );
    assert!(g.text.contains("\\label{fig:a}"));
    assert_eq!(g.request.packages, ["graphicx", "float"]);
    assert_eq!(g.request.done, "Inserted figures/a.png as a figure.");
}

#[gpui_kit::test]
fn one_image_in_typst(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Typst);
    pick(&panel, cx, &["figures/a.png"], Layout::Single);
    let g = generated(&panel, cx);
    assert!(g.text.starts_with("#figure("), "{}", g.text);
    assert!(g.text.contains("alt: \"What it shows.\""), "{}", g.text);
    assert_eq!(g.request.packages, Vec::<String>::new());
}

#[gpui_kit::test]
fn one_image_in_markdown(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Markdown);
    pick(&panel, cx, &["figures/a.png"], Layout::Single);
    let g = generated(&panel, cx);
    assert!(
        g.text.starts_with("![Two views.](figures/a.png)"),
        "{}",
        g.text
    );
}

#[gpui_kit::test]
fn sub_figures_grid_separate_and_one_caption(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    pick(&panel, cx, &["figures/a.png", "figures/b.pdf"], Layout::Sub);
    let g = generated(&panel, cx);
    assert_eq!(
        g.text
            .matches("\\begin{subfigure}[t]{0.48\\linewidth}")
            .count(),
        2,
        "{}",
        g.text
    );
    assert!(g.text.contains("\\caption{Front.}") && g.text.contains("\\caption{Two views.}"));
    assert!(g.text.contains("\\label{fig:two-views}"), "{}", g.text);
    assert_eq!(g.request.packages, ["graphicx", "subcaption", "float"]);

    panel.update_in(cx, |p, window, cx| {
        p.figure.set_layout(Layout::Grid, window, cx);
    });
    panel.update_in(cx, |p, window, cx| {
        p.pick_project_file("figures/cat.png", true, window, cx);
    });
    let g = generated(&panel, cx);
    // two columns: the third image starts a new row
    assert_eq!(g.text.matches("\\par\\medskip").count(), 1, "{}", g.text);
    panel.update(cx, |p, _| p.figure.columns = 3);
    let g = generated(&panel, cx);
    assert!(g.text.contains("{0.31\\linewidth}"), "{}", g.text);

    panel.update_in(cx, |p, window, cx| {
        p.figure.set_layout(Layout::Separate, window, cx);
    });
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("\\begin{minipage}") && !g.text.contains("\\caption{Two views.}"),
        "{}",
        g.text
    );
    assert_eq!(g.request.packages, ["graphicx", "float"]);

    panel.update_in(cx, |p, window, cx| {
        p.figure.set_layout(Layout::Sub, window, cx);
    });
    panel.update(cx, |p, _| {
        p.figure.letters = false;
        p.figure.tops = true;
    });
    let g = generated(&panel, cx);
    assert!(
        !g.text.contains("\\caption{Front.}") && g.text.contains("\\vtop"),
        "{}",
        g.text
    );
}

#[gpui_kit::test]
fn typst_sub_figures_need_the_house_rules(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Typst);
    pick(&panel, cx, &["figures/a.png", "figures/b.pdf"], Layout::Sub);
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("#subfigure(image(\"/figures/a.png\""),
        "{}",
        g.text
    );
    assert!(g.request.typst_subfigure);
}

#[gpui_kit::test]
fn diagrams_go_in_as_themselves_alone_and_as_pictures_in_a_set(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    pick(&panel, cx, &["diagrams/c.tex"], Layout::Single);
    let g = generated(&panel, cx);
    assert!(
        g.text
            .contains("\\includestandalone[width=0.75\\linewidth]{diagrams/c}"),
        "{}",
        g.text
    );
    assert_eq!(g.request.first, ["standalone"]);
    assert_eq!(g.request.diagrams, ["diagrams/c.tex"]);

    pick(
        &panel,
        cx,
        &["diagrams/c.tex", "figures/a.png"],
        Layout::Sub,
    );
    let g = generated(&panel, cx);
    assert!(g.text.contains("{diagrams/c.pdf}"), "{}", g.text);
}

#[gpui_kit::test]
fn typst_diagrams(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Typst);
    pick(&panel, cx, &["diagrams/d.typ"], Layout::Single);
    assert!(
        generated(&panel, cx)
            .text
            .contains("include \"/diagrams/d.typ\"")
    );
    pick(
        &panel,
        cx,
        &["diagrams/d.typ", "figures/a.png"],
        Layout::Sub,
    );
    assert!(
        generated(&panel, cx)
            .problem
            .unwrap()
            .contains("compile the diagram first")
    );
    // a TikZ diagram goes in as its PDF, which Typst reads from 0.14
    pick(&panel, cx, &["diagrams/c.tex"], Layout::Single);
    assert!(generated(&panel, cx).text.contains("diagrams/c.pdf"));
    assert_eq!(
        pdf_refused("diagrams/c.pdf", true, "0.13.1", Locale::EnAu).as_deref(),
        Some("Typst 0.13.1 can’t show PDF images. Choose Typst 0.14 or later in the compile menu.")
    );
    assert_eq!(
        pdf_refused("diagrams/c.pdf", true, "0.14.0", Locale::EnAu),
        None
    );
    assert_eq!(
        pdf_refused("diagrams/c.png", true, "0.13.1", Locale::EnAu),
        None
    );
    assert_eq!(
        pdf_refused("diagrams/c.pdf", false, "0.13.1", Locale::EnAu),
        None
    );
}

#[gpui_kit::test]
fn size_crop_and_placement(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    pick(&panel, cx, &["figures/a.png"], Layout::Single);
    panel.update_in(cx, |p, window, cx| {
        let f = &mut p.figure;
        f.sizing = Sizing::Width;
        f.amount.update(cx, |s, cx| s.set_value("50", window, cx));
        f.crop = true;
        f.trim[0].update(cx, |s, cx| s.set_value("2", window, cx));
        f.placement = "tb".into();
        f.span = true;
    });
    let g = generated(&panel, cx);
    assert!(g.text.starts_with("\\begin{figure*}[t]"), "{}", g.text);
    assert!(
        g.text.contains("width=50mm") && g.text.contains("trim=2mm 0mm 0mm 0mm,clip"),
        "{}",
        g.text
    );
    assert_eq!(g.request.packages, ["graphicx"]);
    panel.update(cx, |p, _| p.figure.fit_box = true);
    assert!(generated(&panel, cx).text.contains("keepaspectratio"));
}

#[gpui_kit::test]
fn new_images_never_take_a_name_that_is_there(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    panel.update_in(cx, |p, window, cx| {
        p.figure.set_layout(Layout::Sub, window, cx);
        for _ in 0..2 {
            let image = NewImage {
                name: "cat.png".into(),
                bytes: vec![1].into(),
                note: String::new(),
                preview: None,
            };
            p.figure.add_new(image, window, cx);
        }
    });
    let g = generated(&panel, cx);
    let saved: Vec<&str> = g.request.save.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(saved, ["figures/cat-2.png", "figures/cat-3.png"]);
    assert_eq!(
        g.request.done,
        "Saved 2 images in figures/ and inserted the figure."
    );
}

/// panels-31: "Automatic: …" under the Label box is the label that goes in.
#[gpui_kit::test]
fn the_automatic_label_shown_is_the_one_inserted(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    pick(&panel, cx, &["figures/a.png", "figures/b.pdf"], Layout::Sub);
    for layout in [Layout::Sub, Layout::Separate, Layout::Single] {
        for caption in ["Two views.", ""] {
            panel.update_in(cx, |p, window, cx| {
                p.figure.set_layout(layout, window, cx);
                p.set_figure_text(caption, "", "Alt.", &["Front.", "Side."], window, cx);
            });
            let shown = cx.update(|_, cx| {
                let p = panel.read(cx);
                p.figure.automatic_label(&p.context, cx)
            });
            let text = generated(&panel, cx).text;
            // the figure's own label: after its parts', or on the first of separate figures
            let mut labels = text
                .split("\\label{")
                .skip(1)
                .filter_map(|l| l.split('}').next());
            let own = if layout == Layout::Separate {
                labels.next()
            } else {
                labels.last()
            };
            assert_eq!(own, Some(shown.as_str()), "{text}");
        }
    }
}
