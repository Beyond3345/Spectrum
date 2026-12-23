//! Notices from spectrum-references (`RefError`, Zotero, lookups, sources, dedupe).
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
        /// A prompt waiting in Zotero was cancelled.
        Cancelled,
        /// …: the title.
        CancelledTitle,
        /// A lookup that found nothing: the title.
        NotFoundTitle,
        /// A pasted link refused: the title.
        LinkNotOpened,
        /// A lookup or search that failed: the title.
        LookupFailed,
        /// A request that can't be done as asked: the title.
        CantDoThat,
        /// A references file that couldn't be written: the title.
        CouldntSave,
        /// Zotero refused Spectrum's key: the action.
        AllowInZotero,
        /// Zotero isn't running.
        ZoteroNotOpen,
        /// Done: an entry picked in completion went into the .bib.
        AddedFromZotero,
        /// Zotero's local API is off (its setting stays in English, as Zotero shows it).
        ZoteroApiOff,
        /// Zotero no longer takes Spectrum's key.
        ZoteroKeyRefused,
        /// Zotero before 10: reading works, collections don't.
        ZoteroNeedsTen,
        /// …when Zotero didn't give its version.
        ZoteroNeedsTenUnknown,
        /// Zotero took too long.
        ZoteroTooSlow,
        /// Zotero answered with an HTTP error.
        ZoteroHttp,
        /// Better BibTeX didn't answer.
        BetterBibtexSilent,
        /// Zotero refused a write.
        ZoteroRefusedChange,
        /// …with its reason.
        ZoteroRefusedChangeDetail,
        /// The user didn't allow Spectrum in Zotero.
        ZoteroDidntAllow,
        /// Zotero couldn't give permission.
        ZoteroNoPermission,
        /// Zotero's answer had no key.
        ZoteroNoKey,
        /// Zotero couldn't export an item.
        ZoteroCouldntExport,
        /// The citation picker answered with an HTTP error.
        ZoteroPickerHttp,
        /// An item no longer in the library.
        ZoteroItemGone,
        /// An entry that couldn't go in the `.bib`.
        CouldntWriteTo,
        /// …: the file isn't UTF-8, so nothing is added to it. Follows `CouldntWriteTo`'s colon.
        BibNotUtf8,
        /// Zotero didn't make the project's collection.
        ZoteroNoCollection,
        /// An item that kept changing while it was added.
        ZoteroKeptChanging,
        /// When Zotero gives no reason.
        NoReason,
        /// A sync with one entry refused.
        ZoteroDidntTakeOne,
        /// A sync with entries refused.
        ZoteroDidntTake,
        /// Two sentences, one after the other.
        JoinSentences,
        /// A file or folder that couldn't be made; `why` is the system's words.
        CouldntCreateFile,
        /// A file that couldn't be written.
        CouldntSaveFile,
        /// A file that couldn't be deleted.
        CouldntDeleteFile,
        /// A file that couldn't be opened.
        CouldntOpenFile,
        /// A service that took too long.
        HostTooSlow,
        /// A service that couldn't be reached.
        HostUnreachable,
        /// …when its name isn't known.
        ServiceUnreachable,
        /// A service's HTTP error.
        HostReturned,
        /// …with its own words.
        HostReturnedSaid,
        /// A service refusing for now.
        HostLimiting,
        /// An answer that isn't what the service says it sends.
        HostUnreadable,
        /// A link that redirects to something other than http.
        RedirectNotWeb,
        /// A link that keeps redirecting.
        RedirectTooMany,
        /// A link that isn't a web address.
        LinkNotHttp,
        /// A link that would send a password.
        LinkHasPassword,
        /// A link to this computer or the network it is on.
        LinkIsLocal,
        /// A site that answers programs with a check for people.
        PageRefused,
        /// A DOI no registry has.
        NoRecordForDoi,
        /// A DOI lookup that failed.
        DoiHttp,
        /// An arXiv lookup that failed.
        ArxivHttp,
        /// An arXiv ID arXiv doesn't have.
        NoArxivPaper,
        /// A page that answered with an error.
        LinkHttp,
        /// A link to a file, not a page.
        LinkNotAPage,
        /// A page with nothing to cite in it.
        PageNoCitation,
        /// …nor a search with anything about it.
        PageNoCitationFor,
        /// A Crossref search that failed.
        CrossrefHttp,
        /// A search with no results.
        NoWorks,
        /// A book search that failed.
        BookHttp,
        /// An ISBN no catalogue has.
        NoBook,
        /// An editions lookup for something else.
        NotOpenLibrary,
        /// An arXiv search that failed.
        ArxivSearchHttp,
        /// The Add list: the work is in a `.bib` already.
        AlreadyIn,
        /// The Add list: more than one candidate.
        ChooseWork,
        /// A `.bib` path that isn't one of the project's.
        BibNotValid,
        /// The Add list: BibTeX that doesn't parse.
        EntryUnreadable,
        /// Add with nothing typed.
        PasteSomething,
        /// The Add list: more than one go takes.
        OnlyFirst,
        /// A lookup of plain words.
        NotAnIdentifier,
        /// The Add list: an entry typed by hand.
        NewEntry,
        /// Where a record came from.
        SourceWebPage,
        /// Where a record came from.
        SourceBibtex,
        /// Where a record came from.
        SourceRis,
        /// An entry's key.
        KeyCharacters,
        /// An entry's key.
        KeyTaken,
        /// An entry's type.
        ChooseKind,
        /// An entry's field.
        NotAField,
        /// An entry's field.
        FieldTooLong,
        /// An entry's field.
        BraceUnmatched,
        /// An entry's title.
        NeedsTitle,
        /// A search connection with no key.
        NeedsKey,
        /// A Research source with no key.
        SourceNeedsKey,
        /// A search connection of another version.
        UnknownProvider,
        /// A Research source of another version.
        UnknownSource,
        /// A search connection that gave nothing.
        NoUsableResults,
        /// A search with no connection.
        SetUpSearch,
        /// The DDGS search.
        DdgsTooSlow,
        /// The DDGS search; `python` is the program's path.
        DdgsNoPython,
        /// The DDGS search.
        DdgsCouldntRun,
        /// The DDGS search: its Python package.
        DdgsMissing,
        /// The DDGS search.
        DdgsNothing,
        /// The DDGS search, with its words.
        DdgsFailed,
        /// …when it said nothing.
        DdgsNoAnswer,
        /// Find citations with nothing selected.
        SelectText,
        /// Find citations: the model's part failed.
        SuggestPlain,
        /// Find citations: the search connections failed.
        SuggestOpenAlex,
        /// A question to the model.
        ModelTooSlow,
        /// The model's sorting of results.
        ModelUnreadable,
        /// Sorting results without a model.
        SortNeedsModel,
        /// A research session that isn't there.
        SessionGone,
        /// A result that isn't in its session.
        ResultGone,
        /// A research question.
        QuestionLength,
        /// Adding a result that names nothing.
        ResultNoId,
        /// Get PDF.
        PdfNeedsEmail,
        /// Get PDF.
        PdfNone,
        /// Get PDF.
        PdfNotDownloadable,
        /// A key no item has.
        NotInZotero,
        /// The citation standard set; `way` is the packages and style.
        SwitchNow,
        /// …when nothing changed.
        SwitchAlready,
        /// The old standard's commands that went.
        SwitchTookOut,
        /// `way`: biblatex.
        SwitchBiblatex,
        /// `way`: natbib.
        SwitchBibtex,
        /// `way`: a Typst style.
        SwitchTypst,
        /// A biblatex command with no natbib equal.
        SwitchByHandOne,
        /// …more than one.
        SwitchByHand,
        /// The citation commands of included files.
        SwitchInParts,
        /// MLA with BibTeX.
        StyleNoBibtex,
        /// A bibliography set up in an included file.
        SetupElsewhere,
        /// BibLaTeX for a class that loads natbib.
        NatbibLoaded,
        /// A class whose citation style is fixed.
        ClassOwnStyle,
    }
}
