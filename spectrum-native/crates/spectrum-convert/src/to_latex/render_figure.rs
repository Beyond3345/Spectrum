//! A figure as LaTeX: an image, sub-figures, separate figures side by side, or a picture Typst
//! compiled, with the TikZ it was drawn from put back when the project has it.

use std::sync::LazyLock;

use regex::Regex;

use super::assemble::Assembler;
use super::jsre::re;
use super::state::{Figure, Layout};
use crate::floats::{
    FigureAlign, FigureLabels, FigureLayout, FigureOptions, FigurePanel, FigureSet, FigureSize,
    SizeMode, diagram_latex, figure_latex, figure_set_latex,
};
use crate::latex_read::escape_tex_text;

static PICTURE_INDENT: LazyLock<Regex> = LazyLock::new(|| re(r"\n([ \t]+)\\end\{[^}]*\}$"));

/// A float around one line: the image, a box in its place, or TikZ.
fn float(
    env: &str,
    placement: &str,
    indent: &str,
    inside: &str,
    caption: &str,
    label: Option<&str>,
) -> String {
    let mut lines = vec![
        format!("\\begin{{{env}}}[{placement}]"),
        format!("{indent}\\centering"),
        format!("{indent}{inside}"),
        format!("{indent}\\caption{{{caption}}}"),
    ];
    if let Some(l) = label.filter(|l| !l.is_empty()) {
        lines.push(format!("{indent}\\label{{{l}}}"));
    }
    lines.push(format!("\\end{{{env}}}"));
    lines.join("\n")
}

const WHOLE_LINE: FigureSize = FigureSize {
    mode: SizeMode::Line,
    fraction: 1.0,
    width: 0.0,
    height: 0.0,
    scale: 1.0,
    trim: None,
};

impl Assembler<'_> {
    /// A figure as the LaTeX style writes it, its caption LaTeX already.
    pub(super) fn figure(&mut self, figure: &Figure, label_name: Option<&str>) -> String {
        let caption = self.piece_text(figure.caption);
        let placement = figure.placement.as_str();
        self.ctx.used.add("graphicx");
        // a picture whose LaTeX sits beside its PDF: the TikZ it was made from, or the composer's
        // drawing
        let drawn = match &figure.layout {
            Layout::Picture { picture } => self.ctx.pictures.get(*picture).cloned(),
            _ => None,
        };
        let key = match &figure.layout {
            Layout::Image { path, .. } => Some(path.clone()),
            _ => drawn
                .as_ref()
                .filter(|d| d.standalone.as_deref().is_some_and(|s| !s.is_empty()))
                .map(|d| d.pdf.clone()),
        }
        .filter(|k| !k.is_empty());
        let source = key
            .as_ref()
            .and_then(|k| self.ctx.tex_sources.get(k).cloned());
        let size = match &figure.layout {
            Layout::Image { size, .. } => size.clone(),
            _ => None,
        };
        if let (Some(key), Some(source)) = (&key, &source) {
            if let Some(picture) = source.picture.as_deref().filter(|p| !p.is_empty()) {
                self.ctx.used.add(format!("picture:{key}"));
                // the figure indented as the picture's own lines are, by its \end line
                let indent = PICTURE_INDENT
                    .captures(picture)
                    .map_or("  ", |m| m.get(1).map_or("  ", |g| g.as_str()));
                return float(figure.env, placement, indent, picture, &caption, label_name);
            }
            if let Some(standalone) = source.standalone.as_deref().filter(|s| !s.is_empty()) {
                self.ctx.used.add(format!("picture:{key}"));
                return diagram_latex(&FigureOptions {
                    path: standalone.to_owned(),
                    width: size
                        .as_ref()
                        .filter(|s| s.mode == SizeMode::Line)
                        .map(|s| s.fraction),
                    caption,
                    label: label_name.unwrap_or("").to_owned(),
                    placement: placement.to_owned(),
                    markup: true,
                    ..FigureOptions::default()
                });
            }
        }
        let (panels, columns, labels, align) = match &figure.layout {
            Layout::Image { path, .. } => {
                let size = size.unwrap_or(FigureSize {
                    fraction: 0.75,
                    ..WHOLE_LINE
                });
                return figure_latex(&FigureOptions {
                    path: path.clone(),
                    width: Some(size.fraction),
                    size: Some(size),
                    caption,
                    label: label_name.unwrap_or("").to_owned(),
                    placement: placement.to_owned(),
                    markup: true,
                    ..FigureOptions::default()
                });
            }
            Layout::Picture { .. } => {
                let inside = match &drawn {
                    Some(p) if p.ok => format!("\\includegraphics{{{}}}", p.pdf),
                    p => format!(
                        "\\fbox{{Picture not converted: {}}}",
                        escape_tex_text(p.as_ref().map_or("", |p| &p.typ))
                    ),
                };
                if figure.env == "algorithm" {
                    self.ctx.used.add("algorithm");
                }
                return float(figure.env, placement, "  ", &inside, &caption, label_name);
            }
            Layout::Sub {
                panels,
                columns,
                align,
            } => (panels, *columns, FigureLabels::Sub, *align),
            Layout::Separate { panels, columns } => (
                panels,
                *columns,
                FigureLabels::Separate,
                FigureAlign::Bottom,
            ),
        };
        let panels = panels
            .iter()
            .map(|p| FigurePanel {
                path: p.path.clone(),
                caption: self.piece_text(p.caption),
                label: p.label.clone(),
                alt: String::new(),
            })
            .collect();
        if labels == FigureLabels::Sub {
            self.ctx.used.add("subcaption");
        }
        figure_set_latex(&FigureSet {
            panels,
            layout: FigureLayout::Grid,
            columns,
            labels,
            align,
            size: WHOLE_LINE,
            caption,
            label: label_name.unwrap_or("").to_owned(),
            placement: placement.to_owned(),
            span: false,
            markup: true,
        })
    }
}
