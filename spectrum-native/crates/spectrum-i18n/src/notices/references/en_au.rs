//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::Cancelled => "Cancelled.",
        Key::CancelledTitle => "Cancelled",
        Key::NotFoundTitle => "Not found",
        Key::LinkNotOpened => "Link not opened",
        Key::LookupFailed => "Lookup failed",
        Key::CantDoThat => "Can’t do that",
        Key::CouldntSave => "Couldn’t save",
        Key::AllowInZotero => "Allow Spectrum in Zotero",
        Key::ZoteroNotOpen => "Zotero isn’t open. Start Zotero, then try again.",
        Key::AddedFromZotero => "Added {key} to {bib} from Zotero",
        Key::ZoteroApiOff => {
            "Zotero’s local API is off. In Zotero’s Settings › Advanced, tick “Allow other applications on this computer to communicate with Zotero”."
        }
        Key::ZoteroKeyRefused => {
            "Zotero no longer accepts Spectrum’s permission. Allow Spectrum again in Settings › Zotero, and choose Always Allow."
        }
        Key::ZoteroNeedsTen => {
            "Zotero {version} lets Spectrum read your library. Keeping a collection for each project needs Zotero 10."
        }
        Key::ZoteroNeedsTenUnknown => {
            "This version of Zotero lets Spectrum read your library. Keeping a collection for each project needs Zotero 10."
        }
        Key::ZoteroTooSlow => "Zotero took too long to answer.",
        Key::ZoteroHttp => "Zotero answered HTTP {status}.",
        Key::BetterBibtexSilent => "Better BibTeX didn’t answer.",
        Key::ZoteroRefusedChange => "Zotero refused the change (HTTP {status}).",
        Key::ZoteroRefusedChangeDetail => "Zotero refused the change (HTTP {status}: {detail}).",
        Key::ZoteroDidntAllow => {
            "Zotero didn’t allow Spectrum. Try again, and choose Always Allow."
        }
        Key::ZoteroNoPermission => "Zotero couldn’t give Spectrum permission (HTTP {status}).",
        Key::ZoteroNoKey => "Zotero’s answer had no permission in it.",
        Key::ZoteroCouldntExport => "Zotero couldn’t export “{item}” (HTTP {status}).",
        Key::ZoteroPickerHttp => "Zotero’s citation picker answered HTTP {status}.",
        Key::ZoteroItemGone => "That item isn’t in your Zotero library any more.",
        Key::CouldntWriteTo => "Couldn’t write to {file}: {why}",
        Key::BibNotUtf8 => {
            "it isn’t saved as UTF-8 (older files are often Latin-1), so nothing was added. Convert it to UTF-8 first."
        }
        Key::ZoteroNoCollection => "Zotero didn’t make the collection: {why}.",
        Key::ZoteroKeptChanging => {
            "Zotero kept changing an item while Spectrum added it to the collection. It’s tried again next time."
        }
        Key::NoReason => "no reason given",
        Key::ZoteroDidntTakeOne => "Zotero didn’t take 1 entry: {why}.",
        Key::ZoteroDidntTake => "Zotero didn’t take {count} entries: {why}.",
    }
}
