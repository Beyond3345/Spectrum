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
    }
}
