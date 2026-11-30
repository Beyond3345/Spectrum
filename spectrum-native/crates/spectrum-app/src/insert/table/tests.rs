//! The source Insert table writes: siunitx columns, merges, short rules, line presets and clicked
//! rules, xltabular, notes, and Typst and Markdown tables.

#![allow(clippy::unwrap_used, reason = "test helpers")]

use super::*;
use crate::insert::{FloatsTab, Generated};
use gpui_kit::{TestAppContext, VisualTestContext};
use spectrum_theme::{ColourStyle, ThemeMode};

const ROWS: &str =
    "Stage\tGain\tNotes\nCommon-Source\t24.6\tHigh swing\nCascode\t38.25\tLow Miller";

fn tool(
    cx: &mut TestAppContext,
    language: Language,
) -> (Entity<FloatsPanel>, &mut VisualTestContext) {
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let context = FloatsContext {
        language: Some(language),
        ..FloatsContext::default()
    };
    let (panel, cx) =
        cx.add_window_view(|window, cx| FloatsPanel::new(FloatsTab::Table, context, window, cx));
    panel.update_in(cx, |p, window, cx| {
        p.set_table(ROWS, &["l", "S", "l"], "Amplifier results.", window, cx);
    });
    (panel, cx)
}

fn generated(panel: &Entity<FloatsPanel>, cx: &mut VisualTestContext) -> Generated {
    cx.update(|_, cx| panel.read(cx).generated(cx))
}

#[gpui_kit::test]
fn a_booktabs_table_with_numbers_on_the_point(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("\\begin{tabular}{lS[table-format=2.2]l}"),
        "{}",
        g.text
    );
    assert!(
        g.text.contains("\\caption{Amplifier results.}")
            && g.text.contains("\\label{tab:amplifier-results}")
    );
    assert!(
        g.text.contains("\\toprule")
            && g.text.contains("\\midrule")
            && g.text.contains("\\bottomrule")
    );
    assert!(g.text.contains("Stage & {Gain} & Notes"), "{}", g.text);
    assert_eq!(g.request.packages, ["booktabs", "siunitx", "float"]);
}

#[gpui_kit::test]
fn merges_short_rules_and_clicked_lines(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    panel.update(cx, |p, _| {
        let t = &mut p.table;
        t.at = (1, 0);
        t.merge_by(0, 1);
        t.toggle_short_rule();
        t.at = (1, 2);
        t.merge_by(1, 0);
    });
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("\\multicolumn{2}{c}{Common-Source}"),
        "{}",
        g.text
    );
    assert!(g.text.contains("\\cmidrule(lr){1-2}"), "{}", g.text);
    assert!(
        g.text.contains("\\multirow{2}{*}{High swing}"),
        "{}",
        g.text
    );
    assert!(g.request.packages.contains(&"multirow".to_owned()));

    panel.update(cx, |p, _| {
        p.table.lines = TableLines::Grid;
        p.table.flip("after-1");
    });
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("{|lS[table-format=2.2]|l|}") || g.text.contains("|l"),
        "{}",
        g.text
    );
    assert!(g.text.contains("\\hline"), "{}", g.text);

    // the current cell's lines from the keyboard: on, then off again
    let before = generated(&panel, cx).text;
    panel.update(cx, |p, _| {
        p.table.at = (0, 0);
        p.table.flip_at(false, false);
    });
    let above = generated(&panel, cx).text;
    assert!(
        !above.contains("{|lS[table-format=2.2]|l|}\n        \\hline"),
        "{above}"
    );
    panel.update(cx, |p, _| p.table.flip_at(false, false));
    assert_eq!(generated(&panel, cx).text, before);
    panel.update(cx, |p, _| p.table.flip_at(true, false));
    assert_ne!(generated(&panel, cx).text, before, "a line before column 1");
}

#[gpui_kit::test]
fn long_tables_notes_and_line_breaks(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    panel.update_in(cx, |p, window, cx| {
        p.table.notes_on = true;
        p.table
            .notes
            .update(cx, |s, cx| s.set_value("a: Measured at 25 °C.", window, cx));
        p.table.breaks = true;
        p.table.cells[1][2].update(cx, |s, cx| s.set_value("High \\\\ swing", window, cx));
    });
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("\\begin{threeparttable}") && g.text.contains("\\makecell"),
        "{}",
        g.text
    );
    assert!(g.request.packages.contains(&"threeparttable".to_owned()));
    assert!(g.request.packages.contains(&"makecell".to_owned()));

    panel.update(cx, |p, _| p.table.env = TableEnv::Xltabular);
    let g = generated(&panel, cx);
    assert!(g.text.starts_with("\\begin{xltabular}"), "{}", g.text);
    assert!(
        !g.text.contains("threeparttable") && g.text.contains("\\endhead"),
        "{}",
        g.text
    );
    assert!(!g.request.packages.contains(&"float".to_owned()));
}

#[gpui_kit::test]
fn typst_and_markdown_tables(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Typst);
    let g = generated(&panel, cx);
    assert!(
        g.text.contains("table(") && g.text.contains("table.hline"),
        "{}",
        g.text
    );
    assert_eq!(g.request.packages, Vec::<String>::new());
}

#[gpui_kit::test]
fn markdown_pipe_table(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Markdown);
    let g = generated(&panel, cx);
    assert!(g.text.contains("| Stage | Gain | Notes |"), "{}", g.text);
}

#[gpui_kit::test]
fn rows_pasted_grow_the_grid(cx: &mut TestAppContext) {
    let (panel, cx) = tool(cx, Language::Latex);
    panel.update_in(cx, |p, window, cx| {
        p.table.at = (2, 2);
        p.table.paste_rows("x\ty\n1\t2", window, cx);
    });
    let values = cx.update(|_, cx| panel.read(cx).table.values(cx));
    assert_eq!(values.len(), 4);
    assert_eq!(values[3], ["", "", "1", "2"]);
}
