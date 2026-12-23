//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // strings that read the same; one table
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::CompiledPreview => "Compiled Preview",
        Key::PreviewEmpty => "The compiled diagram shows here.",
        Key::Grid => "Grid",
        Key::StudioCircuits => "Circuits",
        Key::StudioStructures => "Structures & Mechanics",
        Key::StudioMaths => "Maths & Geometry",
        Key::StudioPlots => "Plots & Data",
        Key::StudioGraphs => "Graphs & Flow",
        Key::NotSaved => "Not saved",
        Key::Saving => "Saving…",
        Key::Saved => "Saved",
        Key::Draw => "Draw",
        Key::Code => "Code",
        Key::Undo => "Undo",
        Key::Redo => "Redo",
        Key::Style => "Style",
        Key::CompileNow => "▶ Compile",
        Key::CompileTip => "Compile the preview now",
        Key::Save => "Save",
        Key::Insert => "Insert",
        Key::MoreActions => "More diagram actions",
        Key::Compile => "Compile",
        Key::ImportTable => "Import table…",
        Key::Copy => "Copy",
        Key::Paste => "Paste",
        Key::Duplicate => "Duplicate",
        Key::DeleteSelection => "Delete the selection",
        Key::ExportPdf => "Export as PDF…",
        Key::ExportPng => "Export as PNG image…",
        Key::ComposerSettings => "Diagram composer settings…",
        Key::NewDiagram => "New diagram…",
        Key::DeleteDiagram => "Delete this diagram…",
        Key::DeletedOutside => "{name} was deleted outside the composer.",
        Key::SaveAgain => "Save it again",
        Key::ChangedOutside => "{name} was changed outside the composer.",
        Key::KeepThisVersion => "Keep this version",
        Key::OpenChanged => "Open the changed file",
        Key::Redraw => "Redraw from the canvas (replaces your edits)",
        Key::Paused => "The canvas is waiting for the code: {message}",
        Key::PausedAtLine => "The canvas is waiting for the code: {message} (line {line})",
        Key::EditedByHand => "Edited by hand: the canvas follows the code.",
        Key::EditedOneRawLine => "Edited by hand: + 1 raw line preserved, as it is.",
        Key::EditedRawLines => "Edited by hand: + {n} raw lines preserved, as they are.",
        Key::KeepAsCode => "Keep as code",
        Key::MermaidAsText => "Mermaid diagrams are written as text and rendered to the preview.",
        Key::StudioPartial => {
            "{studio} doesn’t draw everything in this drawing yet, so it opens as code. The drawing is kept as it is."
        }
        Key::StudioMissing => {
            "{studio} isn’t in this build yet, so this drawing opens as code. The drawing is kept as it is."
        }
        Key::NoDrawing => "This file has no drawing Spectrum can open, so it opens as code.",
        Key::GridMajorDots => "Dots, a larger dot every few",
        Key::GridMajorLines => "Dots, a line every few",
        Key::GridLines => "Grid lines",
        Key::GridDots => "Dots only",
        Key::Minimap => "Minimap",
        Key::DarkCanvas => "Dark canvas",
        Key::ZoomOut => "Zoom out",
        Key::ZoomIn => "Zoom in",
        Key::Fit => "Fit",
        Key::FitHint => "Fit to the window",
        Key::CouldntOpen => "Couldn’t open {rel}",
        Key::DrawNewDiagram => "Draw a new diagram",
        Key::CodeReadsBack => "The canvas takes changes again once the code reads back.",
        Key::SymbolSetsButton => "Symbol sets…",
        Key::SymbolSetsFold => "Symbol sets",
        Key::Delete => "Delete",
        Key::FieldLabel => "{label}:",
        Key::DrawingStyle => "DRAWING STYLE",
        Key::SelectedHeading => "SELECTED: {name}",
        Key::NothingSelected => "NOTHING SELECTED",
        Key::ClickAPartHere => "Click a part to change it.",
        Key::ClickAPart => {
            "Click a part to change it, or pick one on the left and click the canvas to place it."
        }
        Key::RawLinePreserved => "1 line is kept as code. The canvas doesn’t show it.",
        Key::RawLinesPreserved => "{n} lines are kept as code. The canvas doesn’t show them.",
        Key::Output => "Output: {output}",
        Key::FindAPart => "Find a part…",
        Key::LiveTypst => "live, through Typst",
        Key::LiveMermaid => "live, through Mermaid",
        Key::LiveTex => "live, through your document’s TeX",
        Key::Hint => "({hint})",
        Key::HideLog => "Hide the log ▴",
        Key::ShowLog => "Show the log ▾",
        Key::NoPdf => "No PDF was produced.",
        Key::ErrorLine => "line {line}",
        Key::Compiling => "Compiling…",
        Key::CouldntCompile => "Couldn’t compile",
        Key::CompiledWithError => "Compiled with an error",
        Key::CompiledWithErrors => "Compiled with {n} errors",
        Key::SourceChanged => "Source changed",
        Key::SymbolsNeedTex => "The symbols need TeX, which isn’t available here.",
        Key::NoPage => "The preview has no page.",
        Key::DrewNothing => "The preview drew nothing.",
        Key::PreviewNotDrawn => "The preview couldn’t be drawn.",
        Key::PageNotDrawn => "The page couldn’t be drawn.",
        Key::NoSymbolsPdf => "TeX made no PDF of the symbols.",
        Key::CouldntOpenComposer => "Couldn’t open the diagram composer",
        Key::SymbolsNeedPdfLatex => {
            "The symbols need pdfLaTeX, which isn’t installed. Install {tex} or TeX Live, or choose its folder in Settings › Engines › LaTeX."
        }
        Key::SymbolsNotWritten => "The symbols couldn’t be written: {why}",
        Key::SymbolsTooLong => "Drawing the symbols took too long, so it was stopped.",
        Key::SymbolsStopped => "Drawing the symbols was stopped.",
        Key::EngineNoSymbolsPdf => "{engine} made no PDF of the symbols.",
        Key::NoEnginesFound => "Spectrum couldn’t find its engines.",
        Key::TexCouldntRun => "TeX couldn’t run: {why}",
        Key::SymbolsPdfUnreadable => "The symbols’ PDF couldn’t be read. {error}",
        Key::NoLongerInProject => "It’s no longer in the project.",
        Key::NotUtf8 => "It isn’t text Spectrum can read (not UTF-8).",
        Key::ListAnd => "{rest} and {last}",
        Key::ListComma => ", ",
        Key::EmptiedFolder => ", and the {folder}/ folder, which has nothing else in it",
        Key::DeleteMoves => "This moves {files}{folder} to the {bin}.",
        Key::StillIncludedOne => {
            " {users} still includes it, and won’t compile until that line is removed."
        }
        Key::StillIncludedMany => {
            " {users} still include it, and won’t compile until that line is removed."
        }
        Key::Bin => "Bin",
        Key::RecycleBin => "Recycle Bin",
        Key::CouldntSave => "Couldn’t save {name}",
        Key::ClosingLosesChanges => {
            "{reason}\n\nIf you close the window now, your changes since the last save are lost."
        }
        Key::CloseWithoutSaving => "Close without saving",
        Key::SaveMermaidFirst => "Save the current Mermaid source before rendering.",
        Key::MermaidChangedOnDisk => {
            "The Mermaid source changed on disk. Reload it and render again."
        }
        Key::CouldntWriteMermaid => "Couldn’t write the Mermaid figure",
        Key::CompileBeforeExport => "Compile the current diagram successfully before exporting.",
        Key::Exported => "Exported {name}.",
        Key::CouldntExport => "Couldn’t export {name}",
        Key::DeleteQuestion => "Delete “{name}”?",
        Key::Deleted => "Deleted {name}.",
        Key::CouldntDelete => "Couldn’t delete {name}",
        Key::WaitMermaid => "Wait for the Mermaid preview to finish.",
        Key::MermaidCouldntRender => "Mermaid couldn’t render this diagram.",
        Key::SaveAndWaitMermaid => "Save the current Mermaid source and wait for its preview.",
        Key::RenderBeforeInserting => "Render the current Mermaid diagram before inserting.",
        Key::RenderBeforeExporting => "Render the current Mermaid diagram before exporting.",
        Key::FigureReady => "The figure is ready in Insert figure.",
        Key::NoCaption => "No caption",
        Key::ColumnN => "Column {n}",
        Key::NotAColour => {
            "Not a colour. Type #1f4e9c, a name such as red, or a mix such as blue!15."
        }
        Key::AnyColour => "Any colour",
        Key::NoColumn => "None",
        Key::DataFileGone => "{file} isn’t in the project, so it isn’t drawn here",
        Key::DataFileTooBig => "{file} is too big to draw here. The preview shows it.",
        Key::NoDataFiles => "No .csv, .tsv, .dat or .txt files in the project.",
        Key::NoColumns => {
            "No columns found. A .csv is read split by commas or semicolons, a .tsv by tabs and other files by spaces."
        }
        Key::ChooseTable => "Choose a table first.",
        Key::PlotWaitsForCode => "This plot can’t take changes until its code reads back.",
        Key::PlotHandLines => {
            "This plot keeps hand-written lines. Run Redraw from the canvas before importing, or they would be lost."
        }
        Key::ChooseSeries => "Choose at least one series column.",
        Key::PlotNoChangesHere => "This plot can’t take changes here.",
        Key::PlotDataUnreadable => "This plot’s data can’t be read: {error}",
        Key::PlotDataUnwritable => "This plot’s data can’t be written: {error}",
        Key::ImportDidntReadBack => "The imported table’s code didn’t read back onto the canvas.",
        Key::PlotClosed => "The plot is no longer open.",
        Key::ImportATable => "Import a table",
        Key::LookingForTables => "Looking for tables…",
        Key::NoTables => "No tables in the project’s documents.",
        Key::TablesListed => {
            "Tables in its TeX, Typst, Markdown, CSV and TSV files are listed here."
        }
        Key::EachBecomesSeries => {
            "Each becomes a series of points you can change like any other. An x column of words is plotted at 1, 2, 3 with the words as its ticks, as bars for one series. The plot doesn’t follow later changes to the table."
        }
        Key::HandLinesFirst => {
            "This plot keeps hand-written lines: run Redraw from the canvas first, or importing would lose them."
        }
        Key::OpenTag => "open",
        Key::OneRow => "1 row",
        Key::Rows => "{n} rows",
        Key::OneColumn => "1 column",
        Key::Columns => "{n} columns",
        Key::MoreRows => "and {n} more rows",
        Key::FirstRowNames => "The first row names the columns",
        Key::XFrom => "x from",
        Key::SeriesForEach => "A series for each of",
        Key::XWords => "x: words",
        Key::XNumbers => "x: numbers",
        Key::PlottedAtTicks => {
            "Plotted at 1, 2, 3, the words as its ticks; a single series draws bars."
        }
        Key::EachRowAtX => "Each row is plotted at the x value beside it.",
        Key::Cancel => "Cancel",
        Key::Import => "Import",
        Key::TikzOnly => "TikZ only",
        Key::LibraryLoads => "{name} library",
        Key::TheLibrary => "the {name} library",
        Key::ClashStanli => "Springs draw wrongly when stanli is loaded.",
        Key::ClashKinematikz => "kinematikz changes circuitikz’s ground symbol.",
        Key::ClashIec => {
            "The circuits.ee.IEC library changes circuitikz’s parts. Load it before circuitikz, or insert the figure as an image."
        }
        Key::ClashQuantikz => "quantikz restyles every tikz-cd diagram, this one included.",
        Key::ClashChronology => {
            "chronology and siunitx cannot load together. Write the value without a unit, or insert the figure as an image."
        }
        Key::ClashPhysics => {
            "physics has its own \\qty, so Insert writes the figure’s values with siunitx’s \\SI instead."
        }
        Key::SetInUse => "In use in this drawing",
        Key::CheckingPreamble => "Checking your preamble…",
        Key::ClashesWith => "Clashes with {with} in your preamble",
        Key::SetReady => "Ready",
        Key::SymbolsNotDrawn => "Some symbols are only dashed boxes here. {why}",
        Key::TryAgain => "Try again",
        Key::TexMissedSymbol => "TeX did not draw every requested symbol.",
        Key::NeedsDocumentLines => {
            "The file needs \\begin{document} and \\end{document} on lines of their own."
        }
        Key::NotThisStudio => "Not a drawing this studio reads.",
    }
}
