//! spectrum-diagram: the composer's frame (header, canvas, palette and inspector frames, preview,
//! saving, sheets, table import); each studio and the gallery have a submodule of their own.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

pub mod annotate;
pub mod circuits;
pub mod form;
pub mod gallery;
pub mod graphs;
pub mod maths;
pub mod plots;
pub mod structures;
pub mod tikzcd;
pub mod venn;

crate::area! {
    zh_hk;
    /// A string of this part of the composer.
    pub enum Key {
        /// The preview pane's title.
        CompiledPreview,
        /// The preview pane before the first compile.
        PreviewEmpty,
        /// The header's grid menu.
        Grid,
        /// A studio's name.
        StudioCircuits,
        /// A studio's name.
        StudioStructures,
        /// A studio's name.
        StudioMaths,
        /// A studio's name.
        StudioPlots,
        /// A studio's name.
        StudioGraphs,
        /// The header's save status.
        NotSaved,
        /// The header's save status.
        Saving,
        /// The header's save status.
        Saved,
        /// The header's Draw | Code switch.
        Draw,
        /// The header's Draw | Code switch.
        Code,
        /// The header's undo button.
        Undo,
        /// The header's redo button.
        Redo,
        /// The header's button for the drawing's conventions.
        Style,
        /// The header's compile button.
        CompileNow,
        /// The compile button's tooltip.
        CompileTip,
        /// The header's save button and menu item.
        Save,
        /// The header's insert button.
        Insert,
        /// The header's More menu.
        MoreActions,
        /// A More menu item.
        Compile,
        /// A More menu item.
        ImportTable,
        /// A More menu item.
        Copy,
        /// A More menu item.
        Paste,
        /// A More menu item.
        Duplicate,
        /// A More menu item.
        DeleteSelection,
        /// A More menu item.
        ExportPdf,
        /// A More menu item.
        ExportPng,
        /// A More menu item.
        ComposerSettings,
        /// A More menu item.
        NewDiagram,
        /// A More menu item.
        DeleteDiagram,
        /// A banner: the file went from the disk.
        DeletedOutside,
        /// The deleted-outside banner's button.
        SaveAgain,
        /// A banner: the file changed on the disk.
        ChangedOutside,
        /// The changed-outside banner's button.
        KeepThisVersion,
        /// The changed-outside banner's button.
        OpenChanged,
        /// A banner's button that rewrites the code from the canvas.
        Redraw,
        /// A banner: the code can't be drawn; `message` says why.
        Paused,
        /// A banner: the code can't be drawn at a line.
        PausedAtLine,
        /// A banner: the code was edited by hand.
        EditedByHand,
        /// A banner: the code was edited by hand.
        EditedOneRawLine,
        /// A banner: the code was edited by hand.
        EditedRawLines,
        /// The edited-by-hand banner's button.
        KeepAsCode,
        /// A banner over a Mermaid file.
        MermaidAsText,
        /// A banner: the studio can't draw all of this drawing.
        StudioPartial,
        /// A banner: the drawing's studio isn't in this build.
        StudioMissing,
        /// A banner: the file has no drawing.
        NoDrawing,
        /// The grid menu.
        GridMajorDots,
        /// The grid menu.
        GridMajorLines,
        /// The grid menu.
        GridLines,
        /// The grid menu.
        GridDots,
        /// The grid menu.
        Minimap,
        /// The grid menu.
        DarkCanvas,
        /// The canvas's zoom control.
        ZoomOut,
        /// The canvas's zoom control.
        ZoomIn,
        /// The canvas's zoom control.
        Fit,
        /// The Fit control's tooltip.
        FitHint,
        /// A diagram that can't be opened.
        CouldntOpen,
        /// The button under a diagram that can't be opened.
        DrawNewDiagram,
        /// Under the palette while the code can't be drawn.
        CodeReadsBack,
        /// The palette's button that opens the symbol sets.
        SymbolSetsButton,
        /// The inspector's fold of symbol sets.
        SymbolSetsFold,
        /// The selection's Delete button and Delete's confirm button.
        Delete,
        /// An inspector field's label.
        FieldLabel,
        /// The inspector's heading with nothing selected and a style.
        DrawingStyle,
        /// The inspector's heading over the selection.
        SelectedHeading,
        /// The inspector's heading with nothing selected.
        NothingSelected,
        /// The inspector with nothing selected.
        ClickAPart,
        /// The same where there are no parts on the left to pick.
        ClickAPartHere,
        /// The inspector's tag for code the canvas doesn't draw.
        RawLinePreserved,
        /// The inspector's tag for code the canvas doesn't draw.
        RawLinesPreserved,
        /// The inspector's foot: what the code is written in.
        Output,
        /// The palette's search field.
        FindAPart,
        /// The preview bar's hint.
        LiveTypst,
        /// The preview bar's hint.
        LiveMermaid,
        /// The preview bar's hint.
        LiveTex,
        /// The preview bar's hint in brackets.
        Hint,
        /// The preview bar's log switch.
        HideLog,
        /// The preview bar's log switch.
        ShowLog,
        /// A failed compile with no errors.
        NoPdf,
        /// An error's way into the code.
        ErrorLine,
        /// The preview's status.
        Compiling,
        /// The preview's status.
        CouldntCompile,
        /// The preview's status.
        CompiledWithError,
        /// The preview's status.
        CompiledWithErrors,
        /// The preview's status.
        SourceChanged,
        /// The preview when the symbols can't be drawn.
        SymbolsNeedTex,
        /// Drawing the preview fails.
        NoPage,
        /// Drawing the preview fails.
        DrewNothing,
        /// Drawing the preview fails.
        PreviewNotDrawn,
        /// Drawing the preview fails.
        PageNotDrawn,
        /// Drawing the symbols fails.
        NoSymbolsPdf,
        /// The composer’s window couldn’t be opened.
        CouldntOpenComposer,
        /// Drawing the symbols fails: no `pdfLaTeX` ({tex} is `MacTeX` or `MiKTeX`).
        SymbolsNeedPdfLatex,
        /// Drawing the symbols fails: the system’s reason.
        SymbolsNotWritten,
        /// Drawing the symbols fails.
        SymbolsTooLong,
        /// Drawing the symbols was stopped.
        SymbolsStopped,
        /// Drawing the symbols fails: {engine} is `pdfLaTeX` or Tectonic.
        EngineNoSymbolsPdf,
        /// Drawing the symbols fails.
        NoEnginesFound,
        /// Drawing the symbols fails: the reason.
        TexCouldntRun,
        /// Drawing the symbols fails.
        SymbolsPdfUnreadable,
        /// Opening a file that's gone.
        NoLongerInProject,
        /// Opening a file that isn't text.
        NotUtf8,
        /// Delete's question: the last of a list of files.
        ListAnd,
        /// Delete's question: between files in a list.
        ListComma,
        /// Delete's question: the folder that goes too.
        EmptiedFolder,
        /// Delete's question.
        DeleteMoves,
        /// Delete's question: a document still includes the diagram.
        StillIncludedOne,
        /// Delete's question: documents still include the diagram.
        StillIncludedMany,
        /// Where Delete moves files on macOS.
        Bin,
        /// Where Delete moves files on Windows.
        RecycleBin,
        /// A notice.
        CouldntSave,
        /// Under it when the window was being closed and the drawing couldn't be kept either.
        ClosingLosesChanges,
        /// That question's other button.
        CloseWithoutSaving,
        /// The preview's failure.
        SaveMermaidFirst,
        /// A notice's detail.
        MermaidChangedOnDisk,
        /// A notice.
        CouldntWriteMermaid,
        /// A notice.
        CompileBeforeExport,
        /// A notice.
        Exported,
        /// A notice.
        CouldntExport,
        /// Delete's question.
        DeleteQuestion,
        /// A notice.
        Deleted,
        /// A notice.
        CouldntDelete,
        /// A notice's detail.
        WaitMermaid,
        /// A notice's detail.
        MermaidCouldntRender,
        /// A notice's detail.
        SaveAndWaitMermaid,
        /// A notice.
        RenderBeforeInserting,
        /// A notice.
        RenderBeforeExporting,
        /// A notice after Insert.
        FigureReady,
        /// A table with no caption.
        NoCaption,
        /// A column with no name.
        ColumnN,
        /// Under a colour typed in the inspector.
        NotAColour,
        /// The colour well, to a screen reader.
        AnyColour,
        /// An optional column of a data file.
        NoColumn,
        /// Under a data file.
        NoDataFiles,
        /// On a plot's canvas, for a data file that can't be read.
        DataFileGone,
        /// On a plot's canvas, for a data file of many megabytes.
        DataFileTooBig,
        /// Under a data file.
        NoColumns,
        /// Import refused.
        ChooseTable,
        /// Import refused.
        PlotWaitsForCode,
        /// Import refused.
        PlotHandLines,
        /// Import refused.
        ChooseSeries,
        /// Import refused.
        PlotNoChangesHere,
        /// Import refused.
        PlotDataUnreadable,
        /// Import refused.
        PlotDataUnwritable,
        /// Import failed.
        ImportDidntReadBack,
        /// Import failed.
        PlotClosed,
        /// The import sheet's title.
        ImportATable,
        /// The import sheet while it reads the project.
        LookingForTables,
        /// The import sheet with nothing found.
        NoTables,
        /// The import sheet with nothing found.
        TablesListed,
        /// The import sheet's help.
        EachBecomesSeries,
        /// The import sheet over a plot with hand-written lines.
        HandLinesFirst,
        /// A table's document is open in the editor.
        OpenTag,
        /// A table's size.
        OneRow,
        /// A table's size.
        Rows,
        /// A table's size.
        OneColumn,
        /// A table's size.
        Columns,
        /// Under the table's first rows.
        MoreRows,
        /// The import sheet's switch.
        FirstRowNames,
        /// The import sheet's x menu.
        XFrom,
        /// The import sheet's series choices.
        SeriesForEach,
        /// The import sheet's tag.
        XWords,
        /// The import sheet's tag.
        XNumbers,
        /// The import sheet's help for words.
        PlottedAtTicks,
        /// The import sheet's help for numbers.
        EachRowAtX,
        /// The import sheet's button.
        Cancel,
        /// The import sheet's button.
        Import,
        /// What a symbol set adds to a document: nothing but TikZ.
        TikzOnly,
        /// What a symbol set adds to a document: a TikZ library.
        LibraryLoads,
        /// A TikZ library a clash names.
        TheLibrary,
        /// A package clash.
        ClashStanli,
        /// A package clash.
        ClashKinematikz,
        /// A package clash.
        ClashIec,
        /// A package clash.
        ClashQuantikz,
        /// A package clash.
        ClashChronology,
        /// A package clash Insert puts right.
        ClashPhysics,
        /// A symbol set's status.
        SetInUse,
        /// A symbol set's status.
        CheckingPreamble,
        /// A symbol set's status.
        ClashesWith,
        /// A symbol set's status.
        SetReady,
        /// Drawing the symbols fails.
        TexMissedSymbol,
        /// Banner over a circuit TeX couldn't draw the symbols of; `why` is a sentence.
        SymbolsNotDrawn,
        /// Button of that banner.
        TryAgain,
        /// The canvas waits for TikZ code without its document lines.
        NeedsDocumentLines,
        /// The canvas waits for code its studio doesn't read.
        NotThisStudio,
    }
}
