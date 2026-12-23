//! Why a conversion couldn't be done, from spectrum-convert (the Convert sheet and its notices).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;
crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// The title: the request can't be done.
        CantConvert,
        /// The title: pandoc or another tool failed.
        Stopped,
        /// The title: a file couldn't be read or written.
        FileTrouble,
        /// Converting a file that isn't LaTeX to Typst.
        OnlyLatex,
        /// Converting a file that isn't Typst to LaTeX.
        OnlyTypst,
        /// The document to convert is gone.
        NoDocument,
        /// A file of the document outside the project.
        OutsideProject,
        /// No pandoc: what to do.
        PandocMissing,
        /// A pandoc older than converting needs.
        PandocTooOld,
        /// pandoc failed without a word.
        PandocCouldntRead,
        /// …: with what it said.
        PandocCouldntReadWhy,
        /// …: with the file of the document and what it said.
        PandocCouldntReadFile,
        /// pandoc took over a minute on a file.
        PandocTooSlow,
        /// A file with brackets, lists or environments inside each other too many times over.
        TooDeep,
        /// A file with a table or a grid of over 1,000 columns or 100,000 cells.
        TooBig,
        /// No Typst to check the conversion with.
        TypstMissing,
        /// A .tex file that isn't a whole document.
        NoBegin,
        /// A presentation.
        Beamer,
        /// The conversion's record couldn't be written.
        RecordNotWritten,
        /// A file that couldn't be read (the system's reason follows).
        CouldntRead,
        /// A file that couldn't be written (the system's reason follows).
        CouldntWrite,
        /// No temporary folder to work in (the system's reason follows).
        NoWorkFolder,
        /// The new project couldn't be copied for the AI tidying (the system's reason follows).
        CouldntCopy,
        /// The AI tidying stopped: no answer.
        ModelTooSlow,
    }
}
