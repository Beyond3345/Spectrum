//! The Insert (+) menu's own entries per language (2.8.1's `SNIPPETS` in `EditorPage.tsx`), how a
//! piece of text goes in at the cursor, and the preamble edits that add the packages it needs
//! (`preamble.rs`). Pure: the view and the app's Insert menu use it.

mod preamble;

use std::ops::Range;
use std::path::Path;

use spectrum_i18n::research::Key as R;
use spectrum_ui::IconName;

use crate::Language;

pub use preamble::{
    PACKAGE_ORDER, PackageEdit, TYPST_SUBFIGURE, add_libraries, add_packages, add_typst_subfigure,
    change_between, loaded_libraries, loaded_packages, preamble_inputs, preamble_of,
};

/// How an inserted piece is laid out around the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertLayout {
    /// Where the cursor is, each later line at the cursor line's indent.
    Inline,
    /// On a line of its own with a blank line after it, as 2.8's Insert menu put blocks.
    Block,
    /// On lines of its own at the cursor line's indent, whatever was either side of the cursor kept
    /// on lines of its own (2.8's `blockAt`, for figures and tables).
    Float,
}

/// One of the Insert menu's built-in entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InsertItem {
    /// Its words in the menu.
    pub label: R,
    pub icon: IconName,
    pub text: &'static str,
    /// The part of `text` selected after it goes in, to type over.
    pub select: &'static str,
    pub block: bool,
    /// LaTeX packages it needs, added before `\begin{document}` when missing.
    pub packages: &'static [&'static str],
}

/// A line of the Insert menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertEntry {
    Item(&'static InsertItem),
    /// The Insert figure tool.
    Figure,
    /// The Insert table tool.
    Table,
    /// Draw a diagram… (the composer) and, in LaTeX, Jyutping….
    Diagram,
    Separator,
}

const fn item(
    label: R,
    icon: IconName,
    text: &'static str,
    select: &'static str,
    block: bool,
) -> InsertItem {
    InsertItem {
        label,
        icon,
        text,
        select,
        block,
        packages: &[],
    }
}

static LATEX: [InsertItem; 14] = [
    item(
        R::InsertSection,
        IconName::Hash,
        "\\section{Section title}",
        "Section title",
        true,
    ),
    item(
        R::InsertSubsection,
        IconName::Heading2,
        "\\subsection{Subsection title}",
        "Subsection title",
        true,
    ),
    item(
        R::InsertSubsubsection,
        IconName::Heading3,
        "\\subsubsection{Subsubsection title}",
        "Subsubsection title",
        true,
    ),
    item(
        R::InsertItemize,
        IconName::List,
        "\\begin{itemize}\n    \\item First item\n\\end{itemize}",
        "First item",
        true,
    ),
    item(
        R::InsertEnumerate,
        IconName::ListOrdered,
        "\\begin{enumerate}\n    \\item First item\n\\end{enumerate}",
        "First item",
        true,
    ),
    item(
        R::InsertEquation,
        IconName::Sigma,
        "\\begin{equation}\n    E = mc^2\n    \\label{eq:name}\n\\end{equation}",
        "E = mc^2",
        true,
    ),
    InsertItem {
        packages: &["algorithm", "algpseudocode"],
        ..item(
            R::InsertAlgorithm,
            IconName::Workflow,
            "\\begin{algorithm}[t]\n    \\caption{Algorithm name}\n    \\label{alg:name}\n    \\begin{algorithmic}[1]\n        \\State Initialise\n    \\end{algorithmic}\n\\end{algorithm}",
            "Algorithm name",
            true,
        )
    },
    InsertItem {
        packages: &["listings"],
        ..item(
            R::InsertCodeListing,
            IconName::CodeXml,
            "\\begin{lstlisting}[language=Python]\n# code here\n\\end{lstlisting}",
            "# code here",
            true,
        )
    },
    item(
        R::InsertCitation,
        IconName::Quote,
        "\\cite{key}",
        "key",
        false,
    ),
    item(
        R::InsertReference,
        IconName::Link,
        "\\ref{label}",
        "label",
        false,
    ),
    item(
        R::InsertLabel,
        IconName::Tag,
        "\\label{label}",
        "label",
        false,
    ),
    item(
        R::InsertFootnote,
        IconName::StickyNote,
        "\\footnote{Footnote text}",
        "Footnote text",
        false,
    ),
    item(
        R::InsertComment,
        IconName::MessageSquare,
        "% comment",
        "comment",
        false,
    ),
    InsertItem {
        packages: &["hyperref"],
        ..item(
            R::InsertLink,
            IconName::ExternalLink,
            "\\href{https://example.com}{text}",
            "text",
            false,
        )
    },
];

static TYPST: [InsertItem; 11] = [
    item(
        R::InsertHeading,
        IconName::Hash,
        "= Heading",
        "Heading",
        true,
    ),
    item(R::InsertEmphasis, IconName::Italic, "_text_", "text", false),
    item(R::InsertStrong, IconName::Bold, "*text*", "text", false),
    item(R::InsertList, IconName::List, "- item", "item", true),
    item(R::InsertMaths, IconName::Sigma, "$x$", "x", false),
    item(
        R::InsertBlockMaths,
        IconName::SquareFunction,
        "$ x $",
        "x",
        true,
    ),
    item(
        R::InsertCodeBlock,
        IconName::CodeXml,
        "```\ncode\n```",
        "code",
        true,
    ),
    item(R::InsertCitation, IconName::Quote, "@key", "key", false),
    item(R::InsertReference, IconName::Link, "@fig:x", "fig:x", false),
    item(
        R::InsertFootnote,
        IconName::StickyNote,
        "#footnote[Footnote text]",
        "Footnote text",
        false,
    ),
    item(
        R::InsertComment,
        IconName::MessageSquare,
        "// comment",
        "comment",
        false,
    ),
];

static MARKDOWN: [InsertItem; 12] = [
    item(
        R::InsertHeading,
        IconName::Hash,
        "## Heading",
        "Heading",
        true,
    ),
    item(R::InsertEmphasis, IconName::Italic, "_text_", "text", false),
    item(R::InsertStrong, IconName::Bold, "**text**", "text", false),
    item(R::InsertList, IconName::List, "- item", "item", true),
    item(R::InsertLink, IconName::Link, "[text](url)", "text", false),
    item(R::InsertMaths, IconName::Sigma, "$x$", "x", false),
    item(
        R::InsertBlockMaths,
        IconName::SquareFunction,
        "$$\nx\n$$",
        "x",
        true,
    ),
    item(R::InsertCitation, IconName::Quote, "[@key]", "key", false),
    item(
        R::InsertReference,
        IconName::Tag,
        "@fig:label",
        "fig:label",
        false,
    ),
    item(
        R::InsertFootnote,
        IconName::StickyNote,
        "^[Footnote text]",
        "Footnote text",
        false,
    ),
    item(
        R::InsertComment,
        IconName::MessageSquare,
        "<!-- comment -->",
        "comment",
        false,
    ),
    item(
        R::InsertCodeBlock,
        IconName::CodeXml,
        "```\ncode\n```",
        "code",
        true,
    ),
];

/// The Insert menu for a file in `language` (a BibTeX or plain file gets LaTeX's, as 2.8 did), in
/// 2.8's order. The user's own snippets go under it; the app adds them.
pub fn insert_entries(language: Option<Language>) -> Vec<InsertEntry> {
    use InsertEntry::{Diagram, Figure, Item, Separator, Table};
    let items = |slice: &'static [InsertItem]| slice.iter().map(Item);
    match language {
        Some(Language::Typst) => items(&TYPST)
            .chain([Separator, Figure, Table, Diagram])
            .collect(),
        Some(Language::Markdown) => items(&MARKDOWN)
            .chain([Separator, Figure, Table, Diagram])
            .collect(),
        _ => items(&LATEX[..3])
            .chain([Separator])
            .chain(items(&LATEX[3..7]))
            .chain([Separator, Figure, Table, Diagram])
            .chain(items(&LATEX[7..8]))
            .chain([Separator])
            .chain(items(&LATEX[8..14]))
            .collect(),
    }
}

/// The edit that puts `text` in place of `from..to` of `doc`, laid out as `layout` says, and the
/// range the inserted text takes afterwards. Later lines take the cursor line's indent.
pub fn layout_insert(
    doc: &str,
    from: usize,
    to: usize,
    text: &str,
    layout: InsertLayout,
) -> (Range<usize>, String) {
    let start = doc[..from].rfind('\n').map_or(0, |i| i + 1);
    let indent: String = doc[start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    match layout {
        InsertLayout::Float => (from..to, block_at(doc, from, to, text)),
        InsertLayout::Inline | InsertLayout::Block => {
            let mut insert = text.replace('\n', &format!("\n{indent}"));
            if layout == InsertLayout::Block {
                if from > 0 && !doc[..from].ends_with('\n') {
                    insert.insert(0, '\n');
                }
                if !insert.ends_with("\n\n") {
                    insert.push_str(if insert.ends_with('\n') { "\n" } else { "\n\n" });
                }
            }
            (from..to, insert)
        }
    }
}

/// The text that puts `block` on its own lines in place of `doc[from..to]`: every line at the
/// indent of the cursor's line, and what was before or after the cursor on that line kept on
/// lines of its own (2.8's `blockAt`).
pub fn block_at(doc: &str, from: usize, to: usize, block: &str) -> String {
    let start = doc[..from].rfind('\n').map_or(0, |i| i + 1);
    let end = doc[to..].find('\n').map_or(doc.len(), |i| to + i);
    let before = &doc[start..from];
    let indent: String = doc[start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    // the cursor sits in the line's indent: the block starts there, and the rest of the line
    // follows it as it was
    let in_indent = before.trim().is_empty();
    let lead = if in_indent {
        indent.get(before.len()..).unwrap_or("").to_owned()
    } else {
        format!("\n{indent}")
    };
    let trail = if doc[to..end].trim().is_empty() {
        String::new()
    } else {
        format!("\n{}", if in_indent { before } else { &indent })
    };
    format!(
        "{lead}{}{trail}",
        block
            .split('\n')
            .collect::<Vec<_>>()
            .join(&format!("\n{indent}"))
    )
}

/// Image files the Insert figure tool takes: what LaTeX reads as it is, and what it converts.
pub const FIGURE_EXTENSIONS: [&str; 13] = [
    "png", "jpg", "jpeg", "pdf", "eps", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "svg",
];

/// A file the Insert figure tool takes, by its extension.
pub fn is_figure_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| FIGURE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests;
