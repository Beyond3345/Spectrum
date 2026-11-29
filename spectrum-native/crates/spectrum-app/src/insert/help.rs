//! "What these options mean": 2.8.1's `FigureHelp` and `TableHelp`, as a key under the source.

use super::FloatsTab;
use super::model::PLACEMENT_LETTERS;
use gpui_kit::{FontWeight, IntoElement, ParentElement, Styled, div, px};
use spectrum_theme::SpectrumTheme;

const FIGURE: [(&str, &str); 9] = [
    (
        "Files",
        "The image is saved in figures/, never over a file that’s there. PNG, JPEG, PDF and EPS go in as they are; HEIC photos are converted to JPEG, and GIF, WebP, BMP, TIFF and SVG to PNG, which LaTeX can read.",
    ),
    (
        "Single, sub-figures, grid and separate",
        "Single puts one image in a figure. Sub-figures put the images picked in one row, sharing the line; a grid puts them in rows of the chosen number of columns. The order is the order you pick them in: click a tile again to take it out, and again to put it last.",
    ),
    (
        "(a), (b): sub-figures",
        "One figure with one number and caption, whose images are lettered (a), (b) with a short caption each, through the subcaption package (the maintained way; subfig and subfigure clash with it). With cleveref, \\cref on an image’s label prints “Figure 2a”. Untick the letters for one caption alone.",
    ),
    (
        "Separate figures",
        "Each image is a full figure with its own number, caption and label, side by side in one float. No extra package.",
    ),
    (
        "Line up along tops",
        "How images of different heights line up in a row: along their tops, or (unticked) their bottoms, which keeps the captions under them level.",
    ),
    (
        "Size",
        "Share sets the width as a part of the line, or of the image’s panel in a row. Width and Height set an exact size in millimetres and keep the shape. Fit in box makes it as big as fits in a width and height without stretching (keepaspectratio). Scale multiplies the image’s own size.",
    ),
    (
        "Crop edges",
        "Cuts millimetres off each edge with trim and clip, for white space or a border in a screenshot. The file itself is not changed.",
    ),
    (
        "Alt text",
        "What the image shows, for someone who can’t see it. Typst writes it into the PDF, which PDF/UA-1 needs.",
    ),
    (
        "graphicx",
        "The standard package for \\includegraphics, added to every LaTeX document a figure goes into. A composer diagram goes in with \\includestandalone and the standalone package.",
    ),
];

const TABLE: [(&str, &str); 11] = [
    (
        "The grid",
        "Return moves down, adding a row at the bottom. Rows copied from Excel, Numbers or a CSV file and pasted into a cell fill the grid from there, as does Paste CSV. Click between two rows or two columns, or along an edge, to add or remove a line.",
    ),
    (
        "tabular",
        "LaTeX’s own table: each column as wide as its widest cell. Best for short entries and numbers. No package.",
    ),
    (
        "tabularx",
        "A table exactly as wide as the line. Its Fill (X) columns share out the width left over and wrap their text, so it suits sentences. Uses the tabularx package, which is added.",
    ),
    (
        "xltabular",
        "Like tabularx, but it can run over several pages: the header rows repeat at the top of each page. It holds its own caption, so it does not float. Uses the xltabular package, which is added.",
    ),
    (
        "L, C, R and X",
        "How the text in a column lines up. Fill (X) is for tabularx and xltabular: the column takes the spare width and wraps.",
    ),
    (
        "S (siunitx)",
        "Lines numbers up on their decimal point, so 12.5 sits over 3.25. Spectrum works out the column’s table-format from the numbers typed. Type numbers plainly, without commas; headings stay text.",
    ),
    (
        "Booktabs, Grid, Minimal and None",
        "Booktabs draws the rules journals use (\\toprule, \\midrule, \\bottomrule) and no vertical lines. Grid draws \\hline under every row and lines between columns. Minimal draws plain lines at the top, under the header and at the bottom. None draws none.",
    ),
    (
        "Merged cells",
        "Merge joins the cell with the one beside it (\\multicolumn, built in); Merge down with the one below (\\multirow, from the multirow package, which is added). A line that would cross a merged cell stops either side of it.",
    ),
    (
        "Short rule",
        "A rule under only the cell’s columns, as under a heading over a group of them: \\cmidrule with booktabs, \\cline otherwise.",
    ),
    (
        "Line breaks and notes",
        "With Line break on, a \\\\ in a cell starts a new line inside it, through makecell. Table notes go under the table and as wide as it, through threeparttable: mark a cell with \\tnote{a} and start the note’s line with a:.",
    ),
    (
        "Escape special characters",
        "Lets & % # _ and the like print as themselves in cells. Turn it off to type LaTeX commands that use them.",
    ),
];

/// The key for the tool showing.
pub(super) fn key(tab: FloatsTab, theme: &SpectrumTheme) -> impl IntoElement + use<> {
    let rows = match tab {
        FloatsTab::Figure => &FIGURE[..],
        FloatsTab::Table => &TABLE[..],
    };
    let placement = format!(
        "Where LaTeX may put it: {}. With no letter, LaTeX uses tbp. Span both columns uses figure* or table*, at the top of a page or on a page of floats only. In Typst the float goes in the text, at the top or the bottom.",
        PLACEMENT_LETTERS
            .iter()
            .map(|(l, m)| format!("{l} {m}"))
            .collect::<Vec<_>>()
            .join("; ")
    );
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .px(px(9.))
        .py(px(7.))
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .children(
            rows.iter()
                .map(|(term, text)| ((*term).to_owned(), (*text).to_owned()))
                .chain([("Placement".to_owned(), placement)])
                .map(|(term, text)| {
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(term),
                        )
                        .child(div().text_color(theme.text_secondary).child(text))
                }),
        )
}
