//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::NoPdfYet => "No PDF yet",
        Key::Pages => "Pages",
        Key::PageThumbnails => "Page thumbnails",
        Key::ToggleSidebar => "Toggle sidebar",
        Key::ZoomOut => "Zoom out",
        Key::ZoomIn => "Zoom in",
        Key::FitWidth => "Fit width",
        Key::FitPage => "Fit page",
        Key::MoreActions => "More PDF actions",
        Key::FindInPdf => "Find in PDF",
        Key::TwoPageView => "Two-page view",
        Key::PresentationMode => "Presentation mode",
        Key::Searching => "Searching…",
        Key::NoMatches => "No matches",
        Key::FindCount => "{active} of {total}",
        Key::FindCountMore => "{active} of {total}+",
        Key::PreviousMatch => "Previous match",
        Key::NextMatch => "Next match",
        Key::CloseFind => "Close find",
        Key::Contents => "Contents",
        Key::Notes => "Notes",
        Key::NoHeadings => {
            "No headings yet. A PDF made with hyperref lists its own bookmarks here."
        }
        Key::FromSource => {
            "From the source. A PDF made with hyperref lists its own bookmarks here."
        }
        Key::Copy => "Copy",
        Key::SelectAllOnPage => "Select all on this page",
        Key::AddNoteHere => "Add a note here",
        Key::AddTodoHere => "Add to-do here",
        Key::SendPageToAgent => "Send page to agent",
        Key::SendNoteToAgent => "Send the note to the agent",
        Key::RemoveNote => "Remove note",
        Key::PageShort => "p. {page}",
        Key::NoNotes => "No notes on this PDF. Right-click a page to add one.",
        Key::SendToAgent => "Send to agent",
        Key::SendNotesTip => "Send the notes to the agent, each with where it points in the source",
        Key::ClearAll => "Clear all",
        Key::CompileToSee => "Compile to see the PDF here.",
        Key::ErrorNoLibrary => {
            "PDFium isn't installed (looked for {path}); run `cargo xtask fetch-pdfium`"
        }
        Key::ErrorLibrary => "Couldn't load PDFium from {path}: {detail}",
        Key::ErrorOpen => "Couldn't open {path}: {detail}",
        Key::ErrorRender => "Couldn't draw page {page}: {detail}",
        Key::ErrorText => "Couldn't read the text of page {page}: {detail}",
        Key::ErrorClosed => "The PDF is no longer open",
        Key::LinkElsewhere => "That link goes to another document",
        Key::LinkElsewhereDetail => {
            "Its PDF isn’t one of this project’s; open it from the page bar."
        }
        Key::NoDownloadsFolder => "There’s no Downloads folder.",
        Key::CopyFailed => "The PDF couldn’t be copied there.",
        Key::DownloadFailed => "Couldn’t download the PDF",
        Key::DownloadPdf => "Download PDF",
        Key::Live => "Live",
        Key::LiveStarting => "Tinymist is starting or has stopped; Live shows once it answers.",
        Key::LiveNeedsTinymist => {
            "Live needs Tinymist, which isn’t on this computer yet. Download it in Settings › Engines."
        }
        Key::LiveLayoutFailed => "Tinymist couldn’t lay the document out; the last layout shows.",
        Key::LiveLayoutError => "Tinymist couldn’t lay the document out: {error}",
        Key::LiveShowing => "Live: {doc} as you type, laid out by Tinymist",
        Key::BackToPdf => "Back to the PDF",
        Key::MarkdownPreviewing => "Preview of {doc} as you type",
        Key::ShowPdf => "Show the PDF",
        Key::HidePreview => "Hide the preview",
        Key::ShowPreview => "Show the preview",
        Key::LineNotInPdf => "Couldn’t find this line in the PDF.",
    }
}
