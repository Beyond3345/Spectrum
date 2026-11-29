//! 2.8.1's `floats.check.ts` cases for the tools' helpers.

use super::*;
use spectrum_convert::floats::{FigurePanel, TableModel};

fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|r| r.iter().map(|c| (*c).to_owned()).collect())
        .collect()
}

#[test]
fn kinds_and_names() {
    assert_eq!(figure_kind("a.PNG"), Some(FigureKind::Keep));
    assert_eq!(figure_kind("old.eps"), Some(FigureKind::Keep));
    assert_eq!(figure_kind("IMG_0001.HEIC"), Some(FigureKind::Convert));
    assert_eq!(figure_kind("logo.svg"), Some(FigureKind::Convert));
    assert_eq!(figure_kind("notes.txt"), None);
    assert_eq!(safe_file_name("My Photo (1)", "png"), "My-Photo-1.png");
    assert_eq!(
        safe_file_name("results.final.png", "png"),
        "results-final.png"
    );
    assert_eq!(safe_file_name("results.jpg", "png"), "results-jpg.png");
    assert_eq!(safe_file_name("Café_über", "jpeg"), "Cafe_uber.jpeg");
    assert_eq!(safe_file_name("  ", "png"), "image.png");
    let taken = |paths: &[&str]| paths.iter().map(|p| p.to_lowercase()).collect();
    assert_eq!(
        unique_name(
            "cat.png",
            &taken(&["main.tex", "figures/dog.png"]),
            "figures"
        ),
        "cat.png"
    );
    assert_eq!(
        unique_name(
            "cat.png",
            &taken(&["figures/cat.png", "figures/cat-2.png"]),
            "figures"
        ),
        "cat-3.png"
    );
    assert_eq!(
        unique_name("cat.png", &taken(&["figures/Cat.PNG"]), "figures"),
        "cat-2.png"
    );
    assert_eq!(
        unique_name(
            "cat.png",
            &taken(&["cat.png", "figs/figures/cat.png"]),
            "figures"
        ),
        "cat.png"
    );
}

#[test]
fn labels() {
    assert_eq!(figure_label("images/My Plot.v2.png"), "fig:My-Plot-v2");
    assert_eq!(
        table_label("Results on \\textbf{the} test set."),
        "tab:results-on-the"
    );
    assert_eq!(table_label(""), "");
    assert_eq!(
        table_title("", &strings(&[&["Method", "Score"], &["a", "1"]])),
        ("Caption.".into(), "tab:method-score".into())
    );
    assert_eq!(
        table_title("Results", &strings(&[&["Method"]])),
        ("Results".into(), "tab:results".into())
    );
    assert_eq!(table_title(" ", &[]), ("Caption.".into(), String::new()));
    assert_eq!(
        figure_set_label("Two views of the bridge", ""),
        "fig:two-views-of"
    );
    assert_eq!(figure_set_label("", "images/bridge.png"), "fig:bridge-set");
}

#[test]
fn rows_pasted_from_a_spreadsheet() {
    assert_eq!(
        parse_delimited("a\tb\tc\n1\t2\t3\n"),
        strings(&[&["a", "b", "c"], &["1", "2", "3"]])
    );
    assert_eq!(
        parse_delimited("a,\"b, c\",\"say \"\"hi\"\"\"\r\n1,,3"),
        strings(&[&["a", "b, c", "say \"hi\""], &["1", "", "3"]])
    );
    assert_eq!(
        parse_delimited("\"two\nlines\"\tx"),
        strings(&[&["two\nlines", "x"]])
    );
    assert_eq!(
        paste_cells(
            &strings(&[&["a", "b"], &["c", "d"]]),
            1,
            1,
            &strings(&[&["1", "2"], &["3", "4"]])
        ),
        strings(&[&["a", "b", ""], &["c", "1", "2"], &["", "3", "4"]])
    );
    assert_eq!(
        paste_cells(
            &strings(&[&["a", "b"], &["c", "d"]]),
            0,
            0,
            &strings(&[&["x"]])
        ),
        strings(&[&["x", "b"], &["c", "d"]])
    );
}

#[test]
fn merges_and_packages() {
    let merge = |r, c, rows, cols| TableMerge { r, c, rows, cols };
    assert_eq!(
        with_merge(&[merge(0, 1, 1, 2)], merge(0, 0, 1, 2)),
        [merge(0, 0, 1, 3)]
    );
    let grouped = TableModel {
        cells: strings(&[&["", "A", "B"], &["x", "1.5", "2"], &["", "3", "4.25"]]),
        align: vec!["l".into(), "S".into(), "S".into()],
        merges: vec![merge(1, 0, 2, 1)],
        ..TableModel::default()
    };
    assert_eq!(
        table_packages(&grouped),
        ["booktabs", "siunitx", "multirow"]
    );
    let long = TableModel {
        cells: strings(&[&["a"]]),
        align: vec!["X".into()],
        env: TableEnv::Xltabular,
        ..TableModel::default()
    };
    assert_eq!(table_packages(&long), ["booktabs", "xltabular"]);
    assert_eq!(
        table_packages(&TableModel {
            notes: "a: x".into(),
            ..long.clone()
        }),
        ["booktabs", "xltabular"]
    );
    let bare = TableModel {
        cells: strings(&[&["Two \\\\ lines"]]),
        align: vec!["l".into()],
        breaks: true,
        notes: "a: note".into(),
        ..TableModel::default()
    };
    assert_eq!(
        table_packages(&bare),
        ["booktabs", "makecell", "threeparttable"]
    );
    let set = FigureSet {
        panels: vec![FigurePanel::default()],
        labels: FigureLabels::Sub,
        ..FigureSet::default()
    };
    assert_eq!(figure_set_packages(&set), ["graphicx", "subcaption"]);
}

/// A JPEG start: SOI, an APP0, then an APP1 "Exif" whose first IFD has one entry.
fn jpeg(orientation: Option<u16>, little: bool) -> Vec<u8> {
    let u16b = |n: u16| {
        if little {
            n.to_le_bytes()
        } else {
            n.to_be_bytes()
        }
        .to_vec()
    };
    let u32b = |n: u32| {
        if little {
            n.to_le_bytes()
        } else {
            n.to_be_bytes()
        }
        .to_vec()
    };
    let mut tiff = if little {
        vec![0x49, 0x49]
    } else {
        vec![0x4d, 0x4d]
    };
    tiff.extend(u16b(42));
    tiff.extend(u32b(8));
    tiff.extend(u16b(1));
    tiff.extend(u16b(if orientation.is_some() {
        0x0112
    } else {
        0x0100
    }));
    tiff.extend(u16b(3));
    tiff.extend(u32b(1));
    tiff.extend(u16b(orientation.unwrap_or(0)));
    tiff.extend([0, 0]);
    tiff.extend(u32b(0));
    let len = u16::try_from(tiff.len() + 8).unwrap();
    let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xe1];
    out.extend(len.to_be_bytes());
    out.extend([0x45, 0x78, 0x69, 0x66, 0, 0]);
    out.extend(tiff);
    out.extend([0xff, 0xda]);
    out
}

#[test]
fn jpeg_turns() {
    assert_eq!(jpeg_orientation(&jpeg(Some(6), false)), 6);
    assert_eq!(jpeg_orientation(&jpeg(Some(8), true)), 8);
    assert_eq!(jpeg_orientation(&jpeg(None, false)), 1);
    assert_eq!(
        jpeg_orientation(&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xda]),
        1
    );
    assert_eq!(jpeg_orientation(&[0x89, 0x50]), 1);
    assert_eq!(jpeg_orientation(&jpeg(Some(6), false)[..30]), 1);
}

#[test]
fn placement_letters() {
    assert_eq!(toggle_placement("H", 't'), "t");
    assert_eq!(toggle_placement("ht", 'H'), "H");
    assert_eq!(toggle_placement("H", 'H'), "");
    assert_eq!(toggle_placement("ht", 'h'), "t");
}
