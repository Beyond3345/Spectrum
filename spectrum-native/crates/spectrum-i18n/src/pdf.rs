//! spectrum-pdf: the PDF pane's bar, sidebar, Find, notes, page menu and messages, and the parts of
//! the bar the app adds (the document switcher, Live, the Markdown preview, Download).
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// The PDF bar before the first compile.
        NoPdfYet,
        /// The sidebar's page list.
        Pages,
        /// The bar's menu: show the page list.
        PageThumbnails,
        /// The bar's sidebar button.
        ToggleSidebar,
        /// The bar's minus button and its menu item.
        ZoomOut,
        /// The bar's plus button and its menu item.
        ZoomIn,
        /// The bar's fit switch and menu: the page's width fills the pane.
        FitWidth,
        /// The bar's fit switch and menu: the whole page shows.
        FitPage,
        /// The bar's … menu button.
        MoreActions,
        /// The bar's menu item, and the Find field when empty.
        FindInPdf,
        /// The bar's menu: two pages side by side.
        TwoPageView,
        /// The bar's menu: full-screen slides.
        PresentationMode,
        /// Find's count while it searches.
        Searching,
        /// Find's count when nothing matches.
        NoMatches,
        /// Find's count.
        FindCount,
        /// Find's count when it stopped at its limit.
        FindCountMore,
        /// Find's up arrow.
        PreviousMatch,
        /// Find's down arrow.
        NextMatch,
        /// Find's ×.
        CloseFind,
        /// The sidebar's headings tab.
        Contents,
        /// The sidebar's notes tab.
        Notes,
        /// Contents with no headings.
        NoHeadings,
        /// Contents read from the source rather than the PDF.
        FromSource,
        /// The page menu: copy the selected text.
        Copy,
        /// The page menu.
        SelectAllOnPage,
        /// The page menu.
        AddNoteHere,
        /// The page menu.
        AddTodoHere,
        /// The page menu.
        SendPageToAgent,
        /// A note's row in Notes: its agent button.
        SendNoteToAgent,
        /// A note's row in Notes: its ×.
        RemoveNote,
        /// A note's page in Notes.
        PageShort,
        /// Notes with none.
        NoNotes,
        /// Notes' pill that sends every note.
        SendToAgent,
        /// That pill, on hover.
        SendNotesTip,
        /// Notes' pill that deletes every note.
        ClearAll,
        /// The pane before there's a PDF.
        CompileToSee,
        /// The pane when PDFium is missing (a developer build).
        ErrorNoLibrary,
        /// The pane when PDFium doesn't load.
        ErrorLibrary,
        /// The pane when the PDF doesn't open.
        ErrorOpen,
        /// The pane when a page can't be drawn.
        ErrorRender,
        /// The pane when a page's text can't be read.
        ErrorText,
        /// The pane when the PDF was closed under it.
        ErrorClosed,
        /// A notice: a link into a document that isn't the project's.
        LinkElsewhere,
        /// That notice's detail.
        LinkElsewhereDetail,
        /// Why Download PDF failed.
        NoDownloadsFolder,
        /// Why Download PDF failed.
        CopyFailed,
        /// A notice's title.
        DownloadFailed,
        /// The bar's download button.
        DownloadPdf,
        /// The bar's Live pill for a Typst document.
        Live,
        /// Live's bar while Tinymist isn't answering.
        LiveStarting,
        /// Live's bar when Tinymist isn't installed.
        LiveNeedsTinymist,
        /// Live's bar when Tinymist gave no layout.
        LiveLayoutFailed,
        /// Live's bar when Tinymist failed.
        LiveLayoutError,
        /// Live's bar while it works.
        LiveShowing,
        /// Live's bar: turn it off.
        BackToPdf,
        /// The Markdown preview's bar.
        MarkdownPreviewing,
        /// The Markdown preview's bar: back to the PDF.
        ShowPdf,
        /// The bar's eye button with the Markdown preview showing.
        HidePreview,
        /// The bar's eye button for a Markdown file.
        ShowPreview,
        /// Source to PDF when the line isn't found in the PDF.
        LineNotInPdf,
    }
}
