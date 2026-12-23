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
        Key::JoinSentences => "{first} {second}",
        Key::CouldntCreateFile => "Couldn’t create {path}: {why}",
        Key::CouldntSaveFile => "Couldn’t save {path}: {why}",
        Key::CouldntDeleteFile => "Couldn’t delete {path}: {why}",
        Key::CouldntOpenFile => "Couldn’t open {path}: {why}",
        Key::HostTooSlow => "{host} took too long to respond.",
        Key::HostUnreachable => "Couldn’t reach {host}.",
        Key::ServiceUnreachable => "Couldn’t reach the service.",
        Key::HostReturned => "{host} returned {status}.",
        Key::HostReturnedSaid => "{host} returned {status}: {said}",
        Key::HostLimiting => {
            "{host} is limiting requests, or the plan’s searches have run out: {said}"
        }
        Key::HostUnreadable => "{host} sent an answer that couldn’t be read.",
        Key::RedirectNotWeb => "That link redirects somewhere that isn’t a web address.",
        Key::RedirectTooMany => "That link redirects too many times.",
        Key::LinkNotHttp => "Only http and https links can be looked up.",
        Key::LinkHasPassword => {
            "Links containing a username or password aren’t sent to citation services."
        }
        Key::LinkIsLocal => {
            "That link points to this computer or the local network, so it wasn’t opened."
        }
        Key::PageRefused => {
            "That site didn’t return the page. Open it in a browser and paste the DOI instead."
        }
        Key::NoRecordForDoi => "No record found for DOI {doi}.",
        Key::DoiHttp => "Couldn’t fetch the details for DOI {doi} (HTTP {status}).",
        Key::ArxivHttp => "arXiv lookup failed (HTTP {status}).",
        Key::NoArxivPaper => "No arXiv paper found with ID {id}.",
        Key::LinkHttp => "Couldn’t open that link (HTTP {status}).",
        Key::LinkNotAPage => "That link isn’t a web page with citation details.",
        Key::PageNoCitation => "Couldn’t find citation details on that page.",
        Key::PageNoCitationFor => "Couldn’t find citation details for that page.",
        Key::CrossrefHttp => "Crossref search failed (HTTP {status}).",
        Key::NoWorks => "No matching works found.",
        Key::BookHttp => "The book search failed (HTTP {status}).",
        Key::NoBook => "No book found for ISBN {isbn}.",
        Key::NotOpenLibrary => "That isn’t an Open Library work.",
        Key::ArxivSearchHttp => "arXiv search failed: {status}",
        Key::AlreadyIn => "Already in {file} as {key}.",
        Key::ChooseWork => "Several works match. Choose the right one.",
        Key::BibNotValid => "That bibliography file isn’t valid.",
        Key::EntryUnreadable => "That entry couldn’t be read.",
        Key::PasteSomething => "Paste a DOI, link, arXiv ID or title.",
        Key::OnlyFirst => {
            "Only the first {count} references were processed. Paste the rest separately."
        }
        Key::NotAnIdentifier => "That isn’t a DOI, arXiv ID, ISBN or link.",
        Key::NewEntry => "New entry",
        Key::SourceWebPage => "From the web page",
        Key::SourceBibtex => "From the BibTeX you pasted",
        Key::SourceRis => "From the RIS you pasted",
        Key::KeyCharacters => "A key can’t hold spaces or any of {characters}",
        Key::KeyTaken => "{key} is already used in the project",
        Key::ChooseKind => "Choose an entry type",
        Key::NotAField => "Not a field name",
        Key::FieldTooLong => "Too long",
        Key::BraceUnmatched => "Each {open} needs its {close}",
        Key::NeedsTitle => "Give the entry a title",
        Key::NeedsKey => "{name} needs an API key",
        Key::SourceNeedsKey => "{name} needs your API key. Add it under + Sources.",
        Key::UnknownProvider => "Unknown search provider \"{name}\"",
        Key::UnknownSource => "Unknown source “{name}”.",
        Key::NoUsableResults => "No usable results.",
        Key::SetUpSearch => "Set up a search connection in Settings › Search & Web.",
        Key::DdgsTooSlow => "DDGS took too long to answer. Try again.",
        Key::DdgsNoPython => {
            "Python wasn’t found ({python}). Install Python 3, then: {python} -m pip install ddgs"
        }
        Key::DdgsCouldntRun => "Couldn’t run {python}: {why}",
        Key::DdgsMissing => {
            "DDGS isn’t installed for {python}. Install it with: {python} -m pip install ddgs"
        }
        Key::DdgsNothing => {
            "DDGS found nothing. The search engines behind it may be limiting requests: try again in a minute, or reword the search."
        }
        Key::DdgsFailed => "DDGS failed: {why}",
        Key::DdgsNoAnswer => "{python} gave no answer",
        Key::SelectText => "Select some text in the editor first.",
        Key::SuggestPlain => {
            "The model couldn’t be asked, so these are a plain search of the passage’s words, unranked. {why}"
        }
        Key::SuggestOpenAlex => {
            "Your search connections gave nothing, so OpenAlex was searched. {why}"
        }
        Key::ModelTooSlow => "The model took too long to answer.",
        Key::ModelUnreadable => "The model’s answer couldn’t be read.",
        Key::SortNeedsModel => "Set up a model in Settings › Models to sort the results.",
        Key::SessionGone => "That research session wasn’t found.",
        Key::ResultGone => "That result isn’t in this session.",
        Key::QuestionLength => "A question is 1 to 500 characters.",
        Key::ResultNoId => "This result has no DOI, arXiv ID or link to look up.",
        Key::PdfNeedsEmail => {
            "No open-access copy is known for this paper. Add your email in Settings › Search & Web so Spectrum can ask Unpaywall."
        }
        Key::PdfNone => "No open-access PDF was found for this paper.",
        Key::PdfNotDownloadable => {
            "The open-access copies found aren’t PDFs Spectrum can download. Open the paper’s page instead."
        }
        Key::NotInZotero => "{key} isn’t in your Zotero library.",
        Key::SwitchNow => "Now {standard} with {way}.",
        Key::SwitchAlready => "Already {standard} with {way}.",
        Key::SwitchTookOut => "Took out {list}.",
        Key::SwitchBiblatex => "BibLaTeX (Biber), style={style}",
        Key::SwitchBibtex => "natbib and BibTeX, {style}",
        Key::SwitchTypst => "style {style}",
        Key::SwitchByHandOne => "natbib has no {commands}: change it by hand.",
        Key::SwitchByHand => "natbib has no {commands}: change them by hand.",
        Key::SwitchInParts => {
            "In the files it includes, change \\parencite and \\autocite to \\citep, and \\textcite to \\citet."
        }
        Key::StyleNoBibtex => "{standard} has no BibTeX style. Choose BibLaTeX (Biber) to use it.",
        Key::SetupElsewhere => {
            "The bibliography is set up in {file}, which the main document reads. Change it there."
        }
        Key::NatbibLoaded => {
            "{name} loads natbib, and BibLaTeX doesn’t work beside it. Choose BibTeX (natbib) instead."
        }
        Key::ClassOwnStyle => "{name} sets its own citation style, so it can’t be changed here.",
    }
}
