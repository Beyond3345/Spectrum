//! Notices from spectrum-compile (`CompileError`, engine downloads, SyncTeX).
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
        /// A compile that couldn't use a file: the title.
        CompileIoTitle,
        /// engines.json can't be read: the title.
        EnginesDamaged,
        /// …: what to do.
        Reinstall,
        /// A program the compile needs is missing: the title.
        NotAvailable,
        /// …: the detail.
        NotFound,
        /// …: what to do.
        InstallOrChoose,
        /// An engine download that couldn't write a file: the title.
        EngineCouldntInstall,
        /// An engine download that failed: the title.
        EngineNotInstalled,
        /// An engine version with no build for this computer.
        DlUnavailable,
        /// A Typst version that isn't one.
        DlBadVersion,
        /// Remove on the built-in Typst.
        DlBuiltIn,
        /// An engine download that failed.
        DlFailed,
        /// An engine download the user stopped.
        DlCancelled,
        /// An engine download with the wrong checksum.
        DlChecksum,
        /// An engine download that can't be unpacked.
        DlUnreadable,
        /// An engine download without its program.
        DlNoProgram,
        /// An engine download with no build for this Mac.
        DlNoSlice,
        /// A compile the user stopped.
        CompileStopped,
        /// A compile that ran too long.
        CompileTimedOut,
        /// A compile that printed without end.
        CompilePrintsTooMuch,
        /// A figure preview over the size limit.
        TooLongToPreview,
        /// A compile that made no PDF.
        NoPdf,
        /// Auto found no LaTeX engine; `{tex}` is `MiKTeX` or `MacTeX`.
        NoLatexEngine,
        /// A project carrying a tectonic-biber program.
        TectonicBiberFile,
        /// Tectonic couldn't download packages.
        TectonicOffline,
        /// Log note: Biber for Tectonic couldn't be downloaded.
        BiblatexNote,
        /// Log note: Tectonic's biblatex and the installed Biber differ.
        BiblatexVersionNote,
        /// A pinned Typst version not downloaded.
        TypstNotInstalled,
        /// No Typst in this copy.
        TypstMissing,
        /// Typst couldn't be started.
        TypstFailed,
        /// A main file outside the project.
        MainOutside,
        /// A main file named with a leading dash.
        MainDash,
        /// A main file that doesn't exist.
        MainMissing,
        /// A % !TEX root naming no project file.
        TexRootMissing,
        /// The build folder couldn't be emptied.
        BuildNotCleared,
        /// The build folder couldn't be made.
        BuildNotMade,
        /// Markdown without pandoc.
        PandocMissing,
        /// pandoc failed on the Markdown.
        PandocUnreadable,
        /// A front matter include: naming no project file.
        IncludeMissing,
        /// A Markdown citation with no bibliography entry.
        CitationMissing,
        /// Log note: a linked document compiled first.
        LinkedFirst,
        /// Log warning: a linked document didn't compile.
        LinkedFailed,
        /// Compile status: before the engine says anything.
        StatusStarting,
        /// Compile status: Tectonic's first download.
        StatusDownloadingOne,
        /// Compile status: Tectonic's downloads.
        StatusDownloading,
        /// Compile status: a first compile's many downloads.
        StatusDownloadingFirst,
        /// Compile status.
        StatusTexAgain,
        /// Compile status.
        StatusTex,
        /// Compile status: a tool.
        StatusRunning,
        /// Compile status: latexmk's rule and run.
        StatusRunningRun,
        /// Compile status.
        StatusWriting,
        /// Compile status.
        StatusMiktexInstalling,
        /// Compile status.
        StatusMiktexList,
        /// Compile status.
        StatusMiktexPackage,
        /// Compile status: a TeX pass.
        PassStarting,
        /// Compile status: a TeX pass reading a file.
        PassReading,
        /// …with one page out.
        PassReadingPage,
        /// …with pages out.
        PassReadingPages,
        /// Compile status: one page out.
        PassPage,
        /// Compile status: pages out.
        PassPages,
        /// System check: a tool that fails, with its first line.
        CheckBroken,
        /// System check: a tool that fails.
        CheckBrokenBare,
        /// System check hint (Windows).
        HintTexcountWindows,
        /// System check hint (Mac).
        HintTexcountMac,
        /// System check hint (Windows).
        HintTectonicWindows,
        /// System check hint (Windows).
        HintTexWindows,
        /// System check: the row's name.
        BiberForTectonic,
        /// System check: Biber not downloaded, another on the PATH.
        BiberOther,
        /// System check: Biber not downloaded.
        NotDownloaded,
        /// System check hint.
        DownloadBiber,
        /// System check: Python without ddgs.
        NoDdgs,
        /// System check: no Python.
        NoPython,
        /// System check hint.
        InstallPython,
        /// Log: the sandbox refused files or programs ({things} is a list).
        SandboxUsing,
        /// Log: the sandbox refused the network.
        SandboxNetwork,
        /// Log: the sandbox refused files and the network.
        SandboxBoth,
        /// Log: the sandbox refused something unnamed.
        SandboxSomething,
        /// Log: a document needing full shell escape.
        ShellEscape,
        /// …to run commands ({commands} is a list).
        ShellEscapeRun,
        /// Log: TeX refused to write outside the build folder.
        NotWritten,
        /// Log: how to allow it.
        TrustHint,
        /// A quoted item in a log list.
        ListItem,
        /// Between items in a log list.
        ListSeparator,
        /// Log note: Typst couldn't download a package.
        TypstPackageNote,
        /// Log note: Typst ran past the limit.
        TypstStoppedAfter,
        /// Log warning: the PDF couldn't be written.
        PdfNotWritten,
        /// Log note: Markdown with CJK text compiled with XeLaTeX or LuaLaTeX.
        CjkEngine,
    }
}
