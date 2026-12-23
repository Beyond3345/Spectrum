//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // strings that read the same; one table
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::Research => "Research",
        Key::References => "References",
        Key::Todos => "To-dos",
        Key::Checkpoints => "Checkpoints",
        Key::Versions => "Versions",

        // ── group A: Research and References (research/*, references/*) ──
        Key::ResearchShowAll => "All {count}",
        Key::ResearchShowKept => "Kept {count}",
        Key::ResearchShowDropped => "Dropped {count}",
        Key::ResearchShowUndecided => "To decide {count}",
        Key::ResearchQuestionPlaceholder => "What are you looking for?",
        Key::ResearchYearFrom => "From",
        Key::ResearchYearTo => "To",
        Key::ResearchChooseSource => "Choose a source to search.",
        Key::ResearchYearsInvalid => "Type each year in full, the first no later than the second.",
        Key::ResearchSearching => "Searching…",
        Key::ResearchResultsOne => "1 result in this session.",
        Key::ResearchResultsMany => "{count} results in this session.",
        Key::ResearchFailedOne => "1 source failed; see the search log.",
        Key::ResearchFailedMany => "{count} sources failed; see the search log.",
        Key::ResearchSentences => "{first} {second}",
        Key::ResearchSearchFailed => "Search failed: {error}",
        Key::ResearchDeleteSessionTitle => "Delete this session?",
        Key::ResearchDeleteSessionBody => {
            "The session’s searches and decisions are removed from this project. Notes, PDFs and .bib entries stay."
        }
        Key::ResearchDelete => "Delete",
        Key::ResearchSaveFailed => "Couldn’t save the change: {error}",
        Key::ResearchWhyKeep => "Why keep it? (optional)",
        Key::ResearchWhyDrop => "Why drop it? (optional)",
        Key::ResearchPdfExists => "{path} is already in the project.",
        Key::ResearchPdfSaved => "Saved {path}.",
        Key::ResearchAddedTo => "Added {keys} to {file}.",
        Key::ResearchCouldntAdd => "Couldn’t add {items}.",
        Key::ResearchBibNotIncluded => "{file} isn’t included in the main file yet.",
        Key::ResearchQuoted => "“{text}”",
        Key::ResearchWithReason => "{item} ({reason})",
        Key::ResearchNoLookup => "no DOI, arXiv ID or link",
        Key::ResearchListSeparator => "; ",
        Key::ResearchSelectTextTitle => "Select some text first",
        Key::ResearchSelectTextBody => {
            "Select a passage in the editor, and the AI looks for papers that support it."
        }
        Key::ResearchLookingForPapers => "Looking for papers…",
        Key::ResearchNoPapers => "No suitable papers found.",
        Key::ResearchAddingToBib => "Adding to the bibliography…",
        Key::ResearchNothingAdded => "Nothing was added.",
        Key::ResearchCited => "Cited {keys}.",
        Key::ResearchDeleteClaimFailed => "Couldn’t delete the claim: {error}",
        Key::ResearchEtAl => "{author} et al.",
        Key::ResearchDoiVerified => "DOI verified",
        Key::ResearchRatingSupported => "Supported",
        Key::ResearchRatingPartly => "Partly",
        Key::ResearchRatingUnsupported => "Unsupported",
        Key::ResearchRatingNeedsCite => "Needs cite",
        Key::ResearchRatingNotCheckable => "Not checkable",
        Key::ResearchCountSupported => "{count} supported",
        Key::ResearchCountPartly => "{count} partly supported",
        Key::ResearchCountUnsupported => "{count} unsupported",
        Key::ResearchCountNeedsSource => "{count} needs a source",
        Key::ResearchCountNotCheckable => "{count} not checkable",
        Key::ResearchReadAbstract => "Abstract only",
        Key::ResearchReadFull => "Full text",
        Key::ResearchReadFullPage => "Full text, page {page}",
        Key::ResearchPreprints => "Preprints",
        Key::ResearchSortWithAi => "Sort with AI",
        Key::ResearchSearch => "Search",
        Key::ResearchSearchAgain => "Search again",
        Key::ResearchDeepResearch => "Deep research",
        Key::ResearchTypeQuestion => "Type a question first.",
        Key::ResearchCitedCount => "{count} cited",
        Key::ResearchOpenAccess => "Open access",
        Key::ResearchPreprint => "Preprint",
        Key::ResearchInBib => "In .bib · {key}",
        Key::ResearchCiting => "Citing…",
        Key::ResearchCiteNew => "+ Cite",
        Key::ResearchCite => "Cite",
        Key::ResearchSuggestKeep => "Keep? {why}",
        Key::ResearchSuggestDrop => "Drop? {why}",
        Key::ResearchKeep => "Keep",
        Key::ResearchDrop => "Drop",
        Key::ResearchOpening => "Opening…",
        Key::ResearchOpenNote => "Open note",
        Key::ResearchGettingPdf => "Getting PDF…",
        Key::ResearchGetPdf => "Get PDF",
        Key::ResearchLedgerVerify => "CLAIMS LEDGER (VERIFY CLAIMS)",
        Key::ResearchLedgerEmpty => {
            "No claims checked yet. Verify claims checks the open file against its sources."
        }
        Key::ResearchSourceFailed => "{source} failed",
        Key::ResearchSessionActions => "Session actions",
        Key::ResearchDraftRelatedWork => "Draft related work",
        Key::ResearchVerifyClaims => "Verify claims",
        Key::ResearchDeleteSessionMenu => "Delete session…",
        Key::ResearchAllSessions => "‹ All sessions",
        Key::ResearchRunsOne => "1 search, last {when}",
        Key::ResearchRunsMany => "{count} searches, last {when}",
        Key::ResearchRunsWithSources => "{runs}. {sources}",
        Key::ResearchAddKeptOne => "Add 1 kept paper to .bib",
        Key::ResearchAddKeptMany => "Add {count} kept papers to .bib",
        Key::ResearchNothingFound => "Nothing found. Try other words, or more sources.",
        Key::ResearchNoResultsHere => "No results here.",
        Key::ResearchSearchedFor => "Searched for: {queries}",
        Key::ResearchAddAndCite => "Add to .bib and cite",
        Key::ResearchKeptCount => "{count} kept",
        Key::ResearchDeleteSession => "Delete session",
        Key::ResearchWorkflows => "WORKFLOWS",
        Key::ResearchFindCitations => "Find citations for selection",
        Key::ResearchSessions => "SESSIONS",
        Key::ResearchSessionsEmpty => {
            "Each question you search is kept here as a session, with its results and your decisions."
        }
        Key::ResearchAddTodo => "Add to-do",
        Key::ResearchClaimsLedger => "Claims Ledger",
        Key::ResearchClaimsLedgerHeading => "CLAIMS LEDGER",
        Key::ResearchRefresh => "Refresh",
        Key::ResearchClaimsEmpty => {
            "Verify claims checks each claim in the open file against the source it cites, and records what it found here."
        }
        Key::ResearchProblemsFirst => "Problems first",
        Key::ResearchCopyAsTable => "Copy as table",
        Key::ResearchCopiedTable => "Copied the claims as a table.",
        Key::ResearchPinned => "Pinned: {pinned} of {shown} •",
        Key::ResearchPinInSettings => "Pin in Settings",
        Key::ResearchAddedTodo => "Added a to-do",
        Key::SourceApiKey => "{source} API key",
        Key::SourceKeyFailed => "Couldn’t keep the key",
        Key::SourceMore => "Sources: {count} {arrow}",
        Key::SourceKeySet => "Key ✓",
        Key::SourceAddKey => "Add key…",
        Key::SourceUnpin => "Unpin",
        Key::SourcePin => "Pin",
        Key::SourceKeyHelp => {
            "{source}: the key stays in this computer’s keychain. Leave it empty to forget it."
        }
        Key::SourceSaveKey => "Save key",
        Key::SourceCancel => "Cancel",
        Key::SourcePresetsHeading => "PRESETS",
        Key::SourceZeroKeyHeading => "NO KEY NEEDED",
        Key::SourceOptionalKeyHeading => "NEEDS A KEY",
        Key::SourcePinHelp => {
            "Pin keeps a source among the pills; Settings › Search & Web orders them."
        }
        Key::SourcePresetGeneral => "General",
        Key::SourcePresetCsEng => "CS & Eng",
        Key::SourcePresetPhysicsAstro => "Physics & Astro",
        Key::SourcePresetBiomed => "Biomed",
        Key::SourcePresetBooksHumanities => "Books & Humanities",
        Key::SourcePresetDatasetsCode => "Datasets & Code",
        Key::SourceWeb => "Web",
        Key::ZoteroSearchPlaceholder => "Search Zotero",
        Key::ZoteroSyncOff => "Allow Spectrum in Zotero to keep a collection for this project.",
        Key::ZoteroSyncEmpty => "Nothing to keep in Zotero yet.",
        Key::ZoteroSynced => {
            "Spectrum › {collection} is up to date ({added} added, {created} new in Zotero)."
        }
        Key::ZoteroWaiting => "Waiting for you in Zotero…",
        Key::ZoteroDenied => "Zotero didn’t allow Spectrum",
        Key::ZoteroPicking => "Pick the references in Zotero…",
        Key::ZoteroSearching => "Searching your library…",
        Key::ZoteroNoMatch => "Nothing in your library matches.",
        Key::ZoteroVersion => "Zotero {version} · local API {api}",
        Key::ZoteroApiOn => "on",
        Key::ZoteroApiOff => "off",
        Key::ZoteroApiMissing => "missing",
        Key::ZoteroNoBetterBibtex => "Better BibTeX isn’t installed",
        Key::ZoteroAllowed => "Spectrum is allowed to keep collections",
        Key::ZoteroNotAllowed => "Spectrum isn’t allowed to write yet",
        Key::ZoteroLooking => "Looking for Zotero…",
        Key::ZoteroOpen => "Zotero is open",
        Key::ZoteroNotOpen => "Zotero isn’t open",
        Key::ZoteroCouldntAdd => "Couldn’t add it from Zotero",
        Key::ZoteroNoEntry => "Zotero didn’t give an entry for it.",
        Key::ZoteroCheckAgain => "Check again",
        Key::ZoteroAllow => "Allow Spectrum in Zotero…",
        Key::ZoteroCiteFrom => "Cite from Zotero…",
        Key::ZoteroSync => "Sync collection",
        Key::ZoteroSyncFailed => "The Zotero collection wasn’t updated",
        Key::ZoteroDisconnect => "Disconnect",
        Key::RefInputPlaceholder => "DOI, arXiv ID, link or text",
        Key::RefOnStandardChange => "ON STANDARD CHANGE (E.G. {from} → {to}):",
        Key::RefLastStandardChange => "LAST STANDARD CHANGE ({from} → {to}):",
        Key::RefOwnStyle => "YOUR OWN STYLE",
        Key::RefLookingUp => "Looking it up…",
        Key::RefAlreadyHas => "{file} already has it as {key}.",
        Key::RefAddedNotIncluded => {
            "Added {key} to {file}, which the main file doesn’t include yet."
        }
        Key::RefAuthorsLabel => "Authors (separated by “and”)",
        Key::RefDefaultStandard => "{standard} (Default)",
        Key::RefNoModel => "none set",
        Key::RefTabAssistant => "Assistant",
        Key::RefTabHelper => "References Helper",
        Key::RefQuickModel => "Quick model:",
        Key::RefAutoInsert => "Auto-insert",
        Key::RefOn => ": On",
        Key::RefOff => ": Off",
        Key::RefClose => "Close",
        Key::RefNowStyle => "Now: {style} (not one of these)",
        Key::RefNeedsBiblatex => "needs BibLaTeX",
        Key::RefStandardLabel => "STANDARD:",
        Key::RefAutoRewrites => "✓ Auto-rewrites {code} & removes stale bib code",
        Key::RefWritesWith => "WRITES WITH",
        Key::RefNothingToChange => "(nothing to change)",
        Key::RefResolveHeading => "RESOLVE DOI, ARXIV ID, URL OR TEXT",
        Key::RefResolving => "Resolving…",
        Key::RefResolve => "Resolve to BibTeX",
        Key::RefNewEntry => "New entry",
        Key::RefChecksNote => {
            "Checks Crossref, arXiv & Semantic Scholar first; uses the fast {model} model to clean titles, keys & missing fields and detect duplicates in {bib}"
        }
        Key::RefDefaultBib => "refs.bib.",
        Key::RefTryInput => "Try input:",
        Key::RefSampleIsbn => "ISBN book",
        Key::RefSampleApa => "Formatted APA citation",
        Key::RefSampleManual => "Hardware manual (@manual)",
        Key::RefSampleBibtex => "Pasted BibTeX",
        Key::RefAddedLine => "Added {key} to {file}",
        Key::RefAlreadyIn => "Already in {file} as {key}",
        Key::RefWhich => "Which “{input}”?",
        Key::RefNotFoundLine => "{input}: {reason}",
        Key::RefNotFound => "not found",
        Key::RefEditions => "Edition ({count}) ▾",
        Key::RefNewBadge => "✓ New",
        Key::RefSourceManual => "New entry",
        Key::RefNotFoundOnline => "Not found online · kept as pasted",
        Key::RefFrom => "From {source}",
        Key::RefFoundOn => "Found on {source}",
        Key::RefLocatorNone => "None",
        Key::RefLocatorPage => "Page (p.)",
        Key::RefLocatorPages => "Pages (pp.)",
        Key::RefLocatorChapter => "Chapter (Ch.)",
        Key::RefLocatorSection => "Section (§)",
        Key::RefCiteLocator => "Cite locator",
        Key::RefAddToCite => "Add to {file} & \\cite",
        Key::RefAddTo => "Add to {file}",
        Key::RefType => "Type:",
        Key::RefFieldsOpen => "Fields ▴",
        Key::RefEditFields => "Edit fields ▾",
        Key::RefCopy => "Copy",
        Key::RefEmpty => {
            "Each reference found shows here as a card to check before it goes in the .bib."
        }
        Key::RefAdded => "Added {keys}",
        Key::RefOpenDocToCite => {
            "Open a document and click where the citation goes, then cite it again."
        }
        Key::RefNoMainTitle => "No main document",
        Key::RefNoMainBody => {
            "Set the project's main file, or open the document whose bibliography to set up."
        }
        Key::RefStandardSet => "Citation standard: {standard}",
        Key::RefTypeArticle => "Article",
        Key::RefTypeInproceedings => "Conference paper",
        Key::RefTypeBook => "Book",
        Key::RefTypeInbook => "Part of a book",
        Key::RefTypeIncollection => "Chapter in a collection",
        Key::RefTypeManual => "Manual or datasheet",
        Key::RefTypeSoftware => "Software",
        Key::RefTypeOnline => "Web page",
        Key::RefTypeReport => "Report or standard",
        Key::RefTypeThesis => "Thesis",
        Key::RefTypeMisc => "Other",
        Key::RefFieldEditor => "Editors",
        Key::RefFieldTitle => "Title",
        Key::RefFieldJournal => "Journal",
        Key::RefFieldBooktitle => "Book or proceedings",
        Key::RefFieldChapter => "Chapter",
        Key::RefFieldEdition => "Edition",
        Key::RefFieldVersion => "Version",
        Key::RefFieldKind => "Kind",
        Key::RefFieldYear => "Year",
        Key::RefFieldDate => "Date",
        Key::RefFieldOrganisation => "Organisation",
        Key::RefFieldVolume => "Volume",
        Key::RefFieldNumber => "Number",
        Key::RefFieldSeries => "Series",
        Key::RefFieldPages => "Pages",
        Key::RefFieldPublisher => "Publisher",
        Key::RefFieldInstitution => "Institution",
        Key::RefFieldSchool => "School",
        Key::RefFieldPlace => "Place",
        Key::RefFieldHowPublished => "How published",
        Key::RefFieldUrl => "URL",
        Key::RefFieldAccessed => "Accessed",
        Key::RefFieldNote => "Note",
        // ── end group A ──

        // ── group B: Insights, To-dos, Checkpoints and Versions ──
        Key::InsightsTitle => "Document Insights",
        Key::InsightsOpenCount => "{n} open",
        Key::InsightsTabOverview => "Overview",
        Key::InsightsTabHeadings => "Headings",
        Key::InsightsTabFigures => "Figures",
        Key::InsightsTabTables => "Tables",
        Key::InsightsTabEquations => "Equations",
        Key::InsightsTabLabels => "Labels",
        Key::InsightsTabCitations => "Citations",
        Key::InsightsNoHeadings => "No headings yet",
        Key::InsightsNoFigures => "No captioned figures yet",
        Key::InsightsNoTables => "No captioned tables yet",
        Key::InsightsNoEquations => "No numbered equations yet",
        Key::InsightsNoLabels => "No labels yet",
        Key::InsightsNothingCited => "Nothing cited yet",
        Key::InsightsNoTodos => "No to-dos in the source",
        Key::InsightsProblemUnresolvedOne => "1 reference to no label",
        Key::InsightsProblemUnresolvedMany => "{n} references to no label",
        Key::InsightsProblemMissingOne => "1 citation not in the .bib",
        Key::InsightsProblemMissingMany => "{n} citations not in the .bib",
        Key::InsightsProblemTwiceOne => "1 label defined more than once",
        Key::InsightsProblemTwiceMany => "{n} labels defined more than once",
        Key::InsightsProblemUnusedOne => "1 label never referred to",
        Key::InsightsProblemUnusedMany => "{n} labels never referred to",
        Key::InsightsListJoin => ", ",
        Key::InsightsListLast => "{rest} and {last}",
        Key::InsightsFound => "Found {problems}.",
        Key::InsightsEstimateWindows => {
            "Estimated: install TeX Live or MiKTeX for exact counts with texcount."
        }
        Key::InsightsEstimateMac => "Estimated: install MacTeX for exact counts with texcount.",
        Key::InsightsEstimateFailed => "Estimated: texcount failed ({why}).",
        Key::InsightsEstimateFailedWindows => {
            "Estimated: texcount failed ({why}). texcount needs Perl: TeX Live brings its own, and MiKTeX needs Strawberry Perl and the texcount package."
        }
        Key::InsightsTexcountTimedOut => "It took longer than 20 seconds and was stopped.",
        Key::InsightsTexcountUnread => "It could not read {name}.",
        Key::InsightsTexcountFailed => "It failed.",
        Key::InsightsCountedTexcount => "Counted with texcount from {doc}.",
        Key::InsightsCountedTinymist => {
            "Counted by Tinymist in the PDF of {doc}: {chars} characters."
        }
        Key::InsightsCountedTinymistCjk => {
            "Counted by Tinymist in the PDF of {doc}: {chars} characters, {cjk} CJK."
        }
        Key::InsightsEstimatedTypst => {
            "Estimated from the source; Tinymist counts the PDF once it has compiled it."
        }
        Key::InsightsCountedProse => {
            "Counted in {doc}: the prose alone, without the front matter, code, maths and citations."
        }
        Key::InsightsWords => "Words",
        Key::InsightsReadMinutes => "{n} min",
        Key::InsightsReadTime => "Read time",
        Key::InsightsWordsInText => "Words in text",
        Key::InsightsWordsInHeadings => "Words in headings",
        Key::InsightsWordsOutsideText => "Words outside text",
        Key::InsightsInlineMaths => "Inline maths",
        Key::InsightsDisplayedMaths => "Displayed maths",
        Key::InsightsSubmissionMetadata => "Submission metadata",
        Key::InsightsCopy => "Copy",
        Key::InsightsCopiedMetadata => "Copied the submission metadata",
        Key::InsightsMetaTitle => "Title",
        Key::InsightsMetaAuthors => "Authors",
        Key::InsightsMetaKeywords => "Keywords",
        Key::InsightsMetaDate => "Date",
        Key::InsightsNoAbstract => "No abstract yet",
        Key::InsightsNotInBib => "Not in the .bib",
        Key::InsightsCitedOnce => "once",
        Key::InsightsCitedTimes => "{n} times",
        Key::InsightsNoCaption => "No caption",
        Key::InsightsPage => "p. {page}",
        Key::InsightsFlagUnused => "Unused",
        Key::InsightsFlagDuplicate => "Duplicate",
        Key::InsightsCompileForNumbers => "Compile to see numbers and pages.",
        Key::InsightsNumbersFromCompile => "Numbers and pages come from the last compile.",
        Key::InsightsSourceChanged => "The source has changed since.",
        Key::InsightsCounting => "Counting…",
        Key::InsightsRefresh => "Refresh",
        Key::InsightsNoDocument => {
            "Set a main file, or open a LaTeX, Typst or Markdown document, to see its insights."
        }
        Key::InsightsReading => "Reading the document…",
        Key::TodoAddPlaceholder => "Add a to-do…",
        Key::TodoAddToGroup => "Add to {group}…",
        Key::TodoSearchPlaceholder => "Search to-dos",
        Key::TodoChooseGroup => "Choose a group to add to",
        Key::TodoAddTo => "Add to",
        Key::TodoAddTip => "Add to-do (Return)",
        Key::TodoShowOpen => "Open",
        Key::TodoShowDone => "Done",
        Key::TodoShowAll => "All",
        Key::TodoDeletedOne => "Deleted the to-do",
        Key::TodoDeletedMany => "Deleted {n} to-dos",
        Key::TodoMovedPlace => "Moved “{text}” to place {place} of {count}",
        Key::TodoMovedPlaceIn => "Moved “{text}” to place {place} of {count} in {group}",
        Key::TodoMovedTo => "Moved “{text}” to {group}",
        Key::TodoMovedToNoGroup => "Moved “{text}” to no group",
        Key::TodoNotePlaceholder => "Note",
        Key::TodoPlaceholder => "To-do",
        Key::TodoGroupNamePlaceholder => "Group name",
        Key::TodoGroupExists => "There’s a group called “{name}” already",
        Key::TodoChooseAnotherName => "Choose another name.",
        Key::TodoGroupDeleted => "Deleted the group “{name}”. Its to-dos have no group now.",
        Key::TodoCouldntSave => "Couldn’t save the to-do",
        Key::TodoCouldntDelete => "Couldn’t delete the to-do",
        Key::TodoCouldntAdd => "Couldn’t add the to-do",
        Key::TodoCouldntChangeGroups => "Couldn’t change the to-do groups",
        Key::TodoMarkDone => "Mark “{text}” as done",
        Key::TodoMarkNotDone => "Mark “{text}” as not done",
        Key::TodoActions => "To-do actions",
        Key::TodoEdit => "Edit",
        Key::TodoAddNote => "Add a note",
        Key::TodoSendToAgent => "Send to agent",
        Key::TodoMoveUp => "Move up",
        Key::TodoMoveDown => "Move down",
        Key::TodoMoveTo => "Move to",
        Key::TodoNoGroup => "No group",
        Key::TodoDelete => "Delete",
        Key::TodoShowLess => "Show less",
        Key::TodoShowWholeNote => "Show the whole note",
        Key::TodoSourceTip => "{what} in {file}, line {line}",
        Key::TodoPage => "Page {page}",
        Key::TodoFilePage => "{name}, page {page}",
        Key::TodoGroupActions => "Group actions",
        Key::TodoRename => "Rename…",
        Key::TodoColour => "Colour",
        Key::TodoDeleteGroup => "Delete group",
        Key::TodoDropNoGroup => "Drop here for no group",
        Key::TodoNothingOpen => "Nothing open here.",
        Key::TodoNothingYet => "Nothing here yet. Drag a to-do here to move it.",
        Key::TodoClearDone => "Clear done",
        Key::TodoStarterGroups => "Starter groups",
        Key::TodoNewGroup => "New group",
        Key::TodoFromComments => "From comments in your files",
        Key::TodoFromCommentsHelp => {
            "From % TODO and \\todo in LaTeX, // TODO in Typst and <!-- TODO --> in Markdown. Delete the comment to tick it off."
        }
        Key::TodoEmptyNone => {
            "Type a task above, or right-click any line in the editor or a PDF page to link a to-do."
        }
        Key::TodoEmptySearch => "No to-dos match “{search}”.",
        Key::TodoEmptyDone => "Nothing ticked off yet.",
        Key::TodoEmptyAllDone => "All done. Ticked ones are under Done.",
        Key::TodoLinkLine => "{name}, line {line}: “{words}”",
        Key::TodoLinkLines => "{name}, lines {start} to {end}: “{words}”",
        Key::TodoLinkLineRemoved => "{name}, line {line}: text removed",
        Key::TodoLinkLinesRemoved => "{name}, lines {start} to {end}: text removed",
        Key::TodoLinkLineChanged => "{name}, line {line}: text changed",
        Key::TodoLinkLinesChanged => "{name}, lines {start} to {end}: text changed",
        Key::TodoHueRed => "Red",
        Key::TodoHueOrange => "Orange",
        Key::TodoHueAmber => "Amber",
        Key::TodoHueYellow => "Yellow",
        Key::TodoHueGreen => "Green",
        Key::TodoHueMint => "Mint",
        Key::TodoHueTeal => "Teal",
        Key::TodoHueCyan => "Cyan",
        Key::TodoHueBlue => "Blue",
        Key::TodoHueIndigo => "Indigo",
        Key::TodoHuePurple => "Purple",
        Key::TodoWhereLine => "{name}, line {line}",
        Key::TodoWhereLines => "{name}, lines {start} to {end}",
        Key::TodoCouldntOpenLine => "Couldn’t open the to-do’s line",
        Key::TodoNotProjectFile => "{file} isn’t one of this project’s files.",
        Key::TodoCouldntFindReference => "Couldn’t find the reference",
        Key::TodoReferenceNotInProject => "It isn’t in this project.",
        Key::TodoAdded => "Added “{text}” to your to-dos",
        Key::TodoAddATodo => "Add a to-do",
        Key::TodoDeleteNotesOne => "Delete the 1 note on this PDF?",
        Key::TodoDeleteNotesMany => "Delete the {n} notes on this PDF?",
        Key::TodoNotesRemoved => "They’re removed from the project.",
        Key::TodoDeletedNote => "Deleted the note",
        Key::TodoDeletedNotes => "Deleted {n} notes",
        Key::TodoCancel => "Cancel",
        Key::TodoAdd => "Add",
        Key::TodoCouldntSaveNote => "Couldn’t save the note",
        Key::TodoCouldntDeleteNote => "Couldn’t delete the note",
        Key::CheckpointSaving => "Saving…",
        Key::CheckpointSave => "Save checkpoint",
        Key::CheckpointLabelPlaceholder => "Label (optional), e.g. Submitted draft",
        Key::CheckpointActions => "Checkpoint actions",
        Key::CheckpointCompareCurrent => "Compare with current",
        Key::CheckpointWhatChanged => "What changed",
        Key::CheckpointRestoreThis => "Restore this checkpoint…",
        Key::CheckpointRename => "Rename…",
        Key::CheckpointDeleteMenu => "Delete…",
        Key::CheckpointCleanup => "Delete automatic checkpoints older than…",
        Key::CheckpointOlderWeek => "Older than a week",
        Key::CheckpointOlderMonth => "Older than a month",
        Key::CheckpointOlderThreeMonths => "Older than three months",
        Key::CheckpointOlderYear => "Older than a year",
        Key::CheckpointDeleteOlderWeek => "Delete automatic checkpoints older than a week?",
        Key::CheckpointDeleteOlderMonth => "Delete automatic checkpoints older than a month?",
        Key::CheckpointDeleteOlderThreeMonths => {
            "Delete automatic checkpoints older than three months?"
        }
        Key::CheckpointDeleteOlderYear => "Delete automatic checkpoints older than a year?",
        Key::CheckpointNoneOlderWeek => "No automatic checkpoints are older than a week.",
        Key::CheckpointNoneOlderMonth => "No automatic checkpoints are older than a month.",
        Key::CheckpointNoneOlderThreeMonths => {
            "No automatic checkpoints are older than three months."
        }
        Key::CheckpointNoneOlderYear => "No automatic checkpoints are older than a year.",
        Key::CheckpointDeleteOlderDetail => {
            "The checkpoints saved after compiling go. Ones you saved and the “Before …” ones stay, and your files are not changed."
        }
        Key::CheckpointCouldntDeleteMany => "Couldn’t delete the checkpoints",
        Key::CheckpointDeletedOne => "Deleted 1 automatic checkpoint",
        Key::CheckpointDeletedMany => "Deleted {n} automatic checkpoints",
        Key::CheckpointReading => "Reading the checkpoints…",
        Key::CheckpointNone => "No checkpoints yet",
        Key::CheckpointCountOne => "1 checkpoint",
        Key::CheckpointCountMany => "{n} checkpoints",
        Key::CheckpointHelp => {
            "Checkpoints are kept on this computer in the project’s hidden .spectrum folder. One is also saved automatically before AI changes, restores and template changes, and after each successful compile when Settings › Checkpoints says so."
        }
        Key::CheckpointFirst => "First checkpoint",
        Key::CheckpointEdited => "Edited {file}",
        Key::CheckpointUpdatedOne => "Updated 1 file",
        Key::CheckpointUpdatedMany => "Updated {n} files",
        Key::CheckpointBeforeAi => "Before AI changes",
        Key::CheckpointBeforeRestore => "Before restore",
        Key::CheckpointBeforeTemplate => "Before template change",
        Key::CheckpointAfterCompile => "After compile",
        Key::CheckpointDayFormat => "%-d %b %Y",
        Key::CheckpointCouldntRename => "Couldn’t rename the checkpoint",
        Key::CheckpointDeleteQuestion => "Delete checkpoint {number}?",
        Key::CheckpointDeleteDetail => {
            "This checkpoint is removed from the history. Your files are not changed."
        }
        Key::CheckpointDelete => "Delete",
        Key::CheckpointCouldntDelete => "Couldn’t delete the checkpoint",
        Key::CheckpointRestoreQuestion => "Restore checkpoint {number}?",
        Key::CheckpointRestoreDetail => {
            "Every file goes back to how it was at this checkpoint. A checkpoint of the current state is saved first, so this can be undone."
        }
        Key::CheckpointRestore => "Restore",
        Key::CheckpointRestoreFileQuestion => "Restore {path} from checkpoint {number}?",
        Key::CheckpointRestoreFileDetail => {
            "The file goes back to how it was at this checkpoint. A checkpoint of the current state is saved first."
        }
        Key::CheckpointSameText => "The text is the same on both sides.",
        Key::CheckpointSameLineOne => "1 line the same",
        Key::CheckpointSameLines => "{n} lines the same",
        Key::CheckpointReadingFile => "Reading…",
        Key::CheckpointBinary => "Binary file — no preview.",
        Key::CheckpointUntracked => {
            "Checkpoints don’t keep this file (it’s too big or can’t be read), so there’s no preview. Restoring it keeps the current file as “(before restore)”."
        }
        Key::CheckpointStatusAdded => "Added",
        Key::CheckpointStatusRemoved => "Removed",
        Key::CheckpointStatusChanged => "Changed",
        Key::CheckpointStatusNotTracked => "Not tracked",
        Key::CheckpointCurrent => "Current",
        Key::CheckpointBefore => "Before",
        Key::CheckpointRestoreFile => "Restore this file",
        Key::CheckpointCompareTitle => "Checkpoint {number} compared with the current files",
        Key::CheckpointChangesTitle => "What changed in checkpoint {number}",
        Key::CheckpointReadingOne => "Reading the checkpoint…",
        Key::CheckpointNoDifferences => "No differences — the files match this checkpoint.",
        Key::CheckpointNoFileChanges => "No file changes.",
        Key::CheckpointDone => "Done",
        Key::CheckpointCompileFailed => "Couldn’t save a checkpoint after compiling: {error}",
        Key::CheckpointNamesJoin => ", ",
        Key::CheckpointNamesMore => "{names} and {n} more",
        Key::CheckpointLeftOut => {
            "The checkpoint after compiling left out {names}, which can’t be saved (too large or unreadable)."
        }
        Key::CheckpointMovedOne => {
            "Spectrum now keeps the composer’s diagrams in diagrams/ and inserted images in figures/, so 1 file was moved there. To undo this, restore the checkpoint “{checkpoint}”."
        }
        Key::CheckpointMovedMany => {
            "Spectrum now keeps the composer’s diagrams in diagrams/ and inserted images in figures/, so {n} files were moved there. To undo this, restore the checkpoint “{checkpoint}”."
        }
        Key::CheckpointCouldntSave => "Couldn’t save a checkpoint",
        Key::CheckpointNothingChanged => "Nothing has changed since the last checkpoint.",
        Key::CheckpointNothingChangedTitle => "Nothing has changed since the last checkpoint",
        Key::CheckpointSaved => "Saved checkpoint {number}.",
        Key::CheckpointSavedSkippedOne => {
            "Saved checkpoint {number}. {file} was too large or unreadable to keep."
        }
        Key::CheckpointSavedSkippedMany => {
            "Saved checkpoint {number}. {n} files were too large or unreadable to keep."
        }
        Key::CheckpointNameIt => "Name it",
        Key::CheckpointLabelInstead => "Label checkpoint {number} “{label}” instead?",
        Key::CheckpointAddLabel => "Add label",
        Key::CheckpointLabelled => "Labelled checkpoint {number} “{label}”",
        Key::CheckpointRestored => "Restored {what}",
        Key::CheckpointRestoredKept => "Restored {what}. Kept your current {files} beside it.",
        Key::CheckpointNumber => "checkpoint {number}",
        Key::CheckpointCouldntRestore => "Couldn’t restore",
        // ── end group B ──

        // ── group C: Insert figure and table, Review ──
        Key::InsertNothingYet => "Nothing to insert yet",
        Key::InsertCopiedFigure => "Copied the figure.",
        Key::InsertCopiedTable => "Copied the table.",
        Key::InsertNoPackages => "{language} • no packages needed",
        Key::InsertAutoPackages => "{language} • auto-packages: {packages}",
        Key::InsertTabFigure => "Figure",
        Key::InsertTabTable => "Table",
        Key::InsertCopySource => "Copy source",
        Key::InsertAtCursor => "Insert at cursor",
        Key::InsertCloseTip => "Close (Esc)",
        Key::InsertGeneratedSource => "Generated source (editable)",
        Key::InsertAutoAdds => "Auto-adds {packages}",
        Key::InsertHideKey => "Hide the key",
        Key::InsertShowKey => "What these options mean?",
        Key::InsertNeedsDocument => "Open a document in the editor to insert into it.",
        Key::InsertCaption => "Caption",
        Key::InsertLabel => "Label",
        Key::InsertAutomatic => "Automatic: {label}",
        Key::InsertPlacementHeading => "PLACEMENT",
        Key::InsertPlaceInText => "In the text",
        Key::InsertPlaceTop => "Top",
        Key::InsertPlaceBottom => "Bottom",
        Key::InsertPlaceTopOrBottom => "Top or bottom",
        Key::InsertSpanColumns => "Span both columns",
        Key::InsertKeyFiles => "Files",
        Key::InsertKeyFilesText => {
            "The image is saved in figures/, never over a file that’s there. PNG, JPEG, PDF and EPS go in as they are; HEIC photos are converted to JPEG, and GIF, WebP, BMP, TIFF and SVG to PNG, which LaTeX can read."
        }
        Key::InsertKeyLayouts => "Single, sub-figures, grid and separate",
        Key::InsertKeyLayoutsText => {
            "Single puts one image in a figure. Sub-figures put the images picked in one row, sharing the line; a grid puts them in rows of the chosen number of columns. The order is the order you pick them in: click a tile again to take it out, and again to put it last."
        }
        Key::InsertKeyLetters => "(a), (b): sub-figures",
        Key::InsertKeyLettersText => {
            "One figure with one number and caption, whose images are lettered (a), (b) with a short caption each, through the subcaption package (the maintained way; subfig and subfigure clash with it). With cleveref, \\cref on an image’s label prints “Figure 2a”. Untick the letters for one caption alone."
        }
        Key::InsertKeySeparate => "Separate figures",
        Key::InsertKeySeparateText => {
            "Each image is a full figure with its own number, caption and label, side by side in one float. No extra package."
        }
        Key::InsertKeyTops => "Line up along tops",
        Key::InsertKeyTopsText => {
            "How images of different heights line up in a row: along their tops, or (unticked) their bottoms, which keeps the captions under them level."
        }
        Key::InsertKeySize => "Size",
        Key::InsertKeySizeText => {
            "Share sets the width as a part of the line, or of the image’s panel in a row. Width and Height set an exact size in millimetres and keep the shape. Fit in box makes it as big as fits in a width and height without stretching (keepaspectratio). Scale multiplies the image’s own size."
        }
        Key::InsertKeyCrop => "Crop edges",
        Key::InsertKeyCropText => {
            "Cuts millimetres off each edge with trim and clip, for white space or a border in a screenshot. The file itself is not changed."
        }
        Key::InsertKeyAlt => "Alt text",
        Key::InsertKeyAltText => {
            "What the image shows, for someone who can’t see it. Typst writes it into the PDF, which PDF/UA-1 needs."
        }
        Key::InsertKeyGraphicx => "graphicx",
        Key::InsertKeyGraphicxText => {
            "The standard package for \\includegraphics, added to every LaTeX document a figure goes into. A composer diagram goes in with \\includestandalone and the standalone package."
        }
        Key::InsertKeyGrid => "The grid",
        Key::InsertKeyGridText => {
            "Return moves down, adding a row at the bottom. Rows copied from Excel, Numbers or a CSV file and pasted into a cell fill the grid from there, as does Paste CSV. Click between two rows or two columns, or along an edge, to add or remove a line."
        }
        Key::InsertKeyTabular => "tabular",
        Key::InsertKeyTabularText => {
            "LaTeX’s own table: each column as wide as its widest cell. Best for short entries and numbers. No package."
        }
        Key::InsertKeyTabularx => "tabularx",
        Key::InsertKeyTabularxText => {
            "A table exactly as wide as the line. Its Fill (X) columns share out the width left over and wrap their text, so it suits sentences. Uses the tabularx package, which is added."
        }
        Key::InsertKeyXltabular => "xltabular",
        Key::InsertKeyXltabularText => {
            "Like tabularx, but it can run over several pages: the header rows repeat at the top of each page. It holds its own caption, so it does not float. Uses the xltabular package, which is added."
        }
        Key::InsertKeyAlign => "L, C, R and X",
        Key::InsertKeyAlignText => {
            "How the text in a column lines up. Fill (X) is for tabularx and xltabular: the column takes the spare width and wraps."
        }
        Key::InsertKeySiunitx => "S (siunitx)",
        Key::InsertKeySiunitxText => {
            "Lines numbers up on their decimal point, so 12.5 sits over 3.25. Spectrum works out the column’s table-format from the numbers typed. Type numbers plainly, without commas; headings stay text."
        }
        Key::InsertKeyLines => "Booktabs, Grid, Minimal and None",
        Key::InsertKeyLinesText => {
            "Booktabs draws the rules journals use (\\toprule, \\midrule, \\bottomrule) and no vertical lines. Grid draws \\hline under every row and lines between columns. Minimal draws plain lines at the top, under the header and at the bottom. None draws none."
        }
        Key::InsertKeyMerged => "Merged cells",
        Key::InsertKeyMergedText => {
            "Merge joins the cell with the one beside it (\\multicolumn, built in); Merge down with the one below (\\multirow, from the multirow package, which is added). A line that would cross a merged cell stops either side of it."
        }
        Key::InsertKeyShortRule => "Short rule",
        Key::InsertKeyShortRuleText => {
            "A rule under only the cell’s columns, as under a heading over a group of them: \\cmidrule with booktabs, \\cline otherwise."
        }
        Key::InsertKeyBreaks => "Line breaks and notes",
        Key::InsertKeyBreaksText => {
            "With Line break on, a \\\\ in a cell starts a new line inside it, through makecell. Table notes go under the table and as wide as it, through threeparttable: mark a cell with \\tnote{a} and start the note’s line with a:."
        }
        Key::InsertKeyEscape => "Escape special characters",
        Key::InsertKeyEscapeText => {
            "Lets & % # _ and the like print as themselves in cells. Turn it off to type LaTeX commands that use them."
        }
        Key::InsertKeyPlacement => "Placement",
        Key::InsertKeyPlacementText => {
            "Where LaTeX may put it: {letters}. With no letter, LaTeX uses tbp. Span both columns uses figure* or table*, at the top of a page or on a page of floats only. In Typst the float goes in the text, at the top or the bottom."
        }
        Key::InsertKeyPlacementItem => "{letter} {meaning}",
        Key::InsertKeyPlacementSeparator => "; ",
        Key::InsertPlaceH => {
            "exactly here, no longer floating (needs the float package, which is added)"
        }
        Key::InsertPlaceHere => "roughly here in the text, if there is room on the page",
        Key::InsertPlaceT => "at the top of a page",
        Key::InsertPlaceB => "at the bottom of a page",
        Key::InsertPlaceP => "on a separate page that holds only floats",
        Key::InsertPlaceBang => {
            "ignore LaTeX’s limits on how many floats a page holds and how much of it they fill"
        }
        Key::FigurePdfRefused => {
            "Typst {version} can’t show PDF images. Choose Typst 0.14 or later in the compile menu."
        }
        Key::FigureCaptionHint => "What the figure shows.",
        Key::FigureLabelHint => "fig:name",
        Key::FigureAltHint => "Describe the image for someone who can’t see it.",
        Key::FigurePanelCaptionHint => "Its own caption",
        Key::FigurePanelAltHint => "Alt text",
        Key::FigureNeedsImage => {
            "Drop, paste or choose an image, or pick one of the project’s figures."
        }
        Key::FigureDiagramNotCompiled => {
            "{path} has no PDF or PNG beside it yet: compile the diagram first."
        }
        Key::FigureDoneOne => "Inserted {path} as a figure.",
        Key::FigureDoneImages => "Inserted {count} images as a figure.",
        Key::FigureDoneSavedOne => "Saved {path} and inserted the figure.",
        Key::FigureDoneSaved => "Saved {count} images in figures/ and inserted the figure.",
        Key::FigureChoosePrompt => "Insert",
        Key::FigureReading => "Reading the image…",
        Key::FigureDropHint => "Drop, paste ({paste}), or choose image(s)",
        Key::FigureSavedIn => {
            "Saved in {code} without overwriting • HEIC / WebP / SVG auto-converted for pdfLaTeX"
        }
        Key::FigureTileNew => "New",
        Key::FigureLayoutSingle => "Single",
        Key::FigureLayoutSub => "Sub-figures (a)(b)",
        Key::FigureLayoutGrid => "Grid (2–4 cols)",
        Key::FigureLayoutSeparate => "Separate figures",
        Key::FigureProjectHeading => "PROJECT FIGURES & DIAGRAMS (CLICK TO PICK / REORDER)",
        Key::FigureSelected => "{count} selected",
        Key::FigureNoneInProject => "No figures in the project yet.",
        Key::FigureMultiLayout => "Multi-image layout",
        Key::FigureAlignTops => "Line up along tops",
        Key::FigureColumns => "Columns",
        Key::FigureLetters => "Letter the images (a), (b) under one caption",
        Key::FigureAltField => "Alt text (accessibility • Typst PDF/UA-1)",
        Key::FigureAltReady => "Ready",
        Key::FigureAltNeeded => "Needed for PDF/UA-1",
        Key::FigureAltUsedByTypst => "Used by Typst",
        Key::FigureSizeShare => "Share",
        Key::FigureSizeWidth => "Width",
        Key::FigureSizeHeight => "Height",
        Key::FigureSizeScale => "Scale",
        Key::FigureSizeShareItem => "Share of the line",
        Key::FigureSizeWidthItem => "Width (mm)",
        Key::FigureSizeHeightItem => "Height (mm)",
        Key::FigureSizeCrop => "SIZE & CROP",
        Key::FigureFitBox => "Fit in box",
        Key::FigureCropEdges => "Crop edges",
        Key::FigureTrimLeft => "Left",
        Key::FigureTrimBottom => "Bottom",
        Key::FigureTrimRight => "Right",
        Key::FigureTrimTop => "Top",
        Key::FigureImageUnreadable => "Couldn’t read {name}. Save it as PNG or JPEG and try again.",
        Key::FigureImageUnreadableUnnamed => {
            "Couldn’t read that image. Save it as PNG or JPEG and try again."
        }
        Key::FigureNotImage => {
            "{name} isn’t an image. Use PNG, JPEG, PDF, EPS, GIF, WebP, HEIC, BMP, TIFF or SVG."
        }
        Key::FigureNotImageUnnamed => {
            "that image isn’t an image. Use PNG, JPEG, PDF, EPS, GIF, WebP, HEIC, BMP, TIFF or SVG."
        }
        Key::FigureTurnedUpright => {
            "Turned upright as it shows here: pdfLaTeX ignores the camera’s rotation tag."
        }
        Key::FigureConvertedFrom => "Converted from {from} to {format}, which LaTeX can read.",
        Key::FigureConverted => "Converted to {format}, which LaTeX can read.",
        Key::FigureEps => {
            "EPS goes in as it is: pdfLaTeX converts it with epstopdf when it compiles."
        }
        Key::FigureEpsDir => {
            "EPS won’t compile from figures/ while the main file is in {dir}/: save it as PDF or PNG first."
        }
        Key::FigureCouldntRead => "Couldn’t read {name}.",
        Key::TableNotesHint => "a: A note under the table, matched by \\tnote{a}",
        Key::TableCaptionHint => "What the table shows.",
        Key::TableLabelHint => "tab:name",
        Key::TableDone => "Inserted the table.",
        Key::TableEnvMenu => "Env: {env} ▾",
        Key::TablePreset => "Preset: {name}",
        Key::TablePresetBooktabs => "Booktabs",
        Key::TablePresetGrid => "Grid",
        Key::TablePresetMinimal => "Minimal",
        Key::TablePresetNone => "None",
        Key::TablePasteCsv => "Paste CSV / Excel",
        Key::TableColumn => "Col {n}:",
        Key::TableAlignFill => "X (Fill)",
        Key::TableAddRow => "+ Row",
        Key::TableAddCol => "+ Col",
        Key::TableRemoveRow => "− Row",
        Key::TableRemoveCol => "− Col",
        Key::TableMerge => "Merge (\\multicolumn)",
        Key::TableMergeDown => "Merge down (\\multirow)",
        Key::TableUnmerge => "Unmerge",
        Key::TableShortRule => "Short rule (\\cmidrule)",
        Key::TableLineAbove => "Line above",
        Key::TableLineBelow => "Line below",
        Key::TableLineBefore => "Line before",
        Key::TableLineAfter => "Line after",
        Key::TableLineBreak => "Line break (makecell)",
        Key::TableRuleHint => "Click between rows/cols to toggle rules",
        Key::TablePasteHint => {
            "Copy rows from Excel, Numbers or a CSV file, then paste them into a cell."
        }
        Key::TableClipped => {
            "The grid takes {rows} rows and {cols} columns, so the rest wasn’t pasted."
        }
        Key::TableHeaderRow => "Header row",
        Key::TableEscape => "Escape special chars",
        Key::TableOutputs => "LaTeX / Typst {code} / Markdown pipe",
        Key::TableCaptionField => "Caption (placed above the table)",
        Key::TableMultiPage => "Multi-page",
        Key::TableRepeatsHeader => "{code} repeats header",
        Key::TableNotes => "Table notes",
        Key::TableInFloat => "In a float with its caption and label",
        Key::InsertFigureFailed => "Couldn’t add the figure",
        Key::InsertNoBeginDocument => "{name} has no {begin}, so add {packages} yourself.",
        Key::InsertAddedPackages => "Added {packages} to {name}.",
        Key::InsertMenu => "Insert",
        Key::InsertMenuNeedsFile => "Open a file to insert into it",
        Key::InsertMenuFigure => "Figure…",
        Key::InsertMenuTable => "Table…",
        Key::InsertMenuDiagram => "Draw a diagram…",
        Key::InsertMenuJyutping => "Jyutping…",
        Key::InsertSection => "Section",
        Key::InsertSubsection => "Subsection",
        Key::InsertSubsubsection => "Subsubsection",
        Key::InsertItemize => "Itemize",
        Key::InsertEnumerate => "Enumerate",
        Key::InsertEquation => "Equation",
        Key::InsertAlgorithm => "Algorithm",
        Key::InsertCodeListing => "Code listing",
        Key::InsertCitation => "Citation",
        Key::InsertReference => "Reference",
        Key::InsertFootnote => "Footnote",
        Key::InsertComment => "Comment",
        Key::InsertLink => "Link",
        Key::InsertHeading => "Heading",
        Key::InsertEmphasis => "Emphasis",
        Key::InsertStrong => "Strong",
        Key::InsertList => "List",
        Key::InsertMaths => "Maths",
        Key::InsertBlockMaths => "Block maths",
        Key::InsertCodeBlock => "Code block",
        Key::ReviewTitle => "Review",
        Key::ReviewCompile => "Compile and layout",
        Key::ReviewReferences => "References and assets",
        Key::ReviewVerify => "Verify citations",
        Key::ReviewPrivacy => "Privacy and blind review",
        Key::ReviewSubmission => "Submission readiness",
        Key::ReviewAccessibility => "Accessibility",
        Key::ReviewAi => "AI review",
        Key::ReviewBriefCompile => "(errors, overfull boxes, ??)",
        Key::ReviewBriefReferencesLatex => "(undefined / unused, images)",
        Key::ReviewBriefReferences => "(citations, labels, images)",
        Key::ReviewBriefVerify => "(Crossref, arXiv, OpenAlex)",
        Key::ReviewBriefPrivacy => "(keys, notes, blind check)",
        Key::ReviewBriefSubmission => "(fonts, PDF version, paths)",
        Key::ReviewBriefAccessibility => "(title, language, PDF/UA)",
        Key::ReviewBriefAi => "(a referee’s read)",
        Key::ReviewAboutCompile => {
            "Reads the build log and the PDF for typesetting and layout problems."
        }
        Key::ReviewAboutReferences => {
            "Citations, cross-references, the bibliography and image paths, from the source alone (no compile)."
        }
        Key::ReviewAboutVerify => {
            "Looks each bibliography entry up online to catch wrong details and retractions."
        }
        Key::ReviewAboutPrivacy => {
            "Scans the project for leaked keys, draft notes left in and what names the authors."
        }
        Key::ReviewAboutSubmission => {
            "What venues and arXiv refuse: fonts, the PDF version, portable paths, bookmarks and heading order."
        }
        Key::ReviewAboutAccessibility => {
            "What a screen reader gets from the PDF: its title and language, pages with no text and vague links."
        }
        Key::ReviewAboutAi => {
            "A read-only referee pass by your main model for logic, notation, missing citations and clarity."
        }
        Key::ReviewTagTexErrors => "TeX errors",
        Key::ReviewTagCompileErrors => "Compile errors",
        Key::ReviewTagMargin => "Lines past the margin",
        Key::ReviewTagUnresolved => "Unresolved ??",
        Key::ReviewTagGlyphs => "Missing glyphs",
        Key::ReviewTagPageSize => "Page size mismatch",
        Key::ReviewTagEdge => "Text past the edge",
        Key::ReviewTagTypstCites => "@ref and #cite",
        Key::ReviewTagDuplicateLabels => "Duplicate labels",
        Key::ReviewTagBibFields => "Missing BibTeX fields",
        Key::ReviewTagTypstImages => "Missing #image files",
        Key::ReviewTagMarkdownCites => "[@key] citations",
        Key::ReviewTagImages => "Missing images",
        Key::ReviewTagFileLinks => "Links to files",
        Key::ReviewTagUndefined => "Undefined \\cite and \\ref",
        Key::ReviewTagUnreferenced => "Unreferenced figures",
        Key::ReviewTagCrossref => "Crossref and DOI",
        Key::ReviewTagArxiv => "arXiv and OpenAlex",
        Key::ReviewTagDetails => "Title, author and year",
        Key::ReviewTagRetractions => "Retractions",
        Key::ReviewTagKeys => "Leaked keys and .env files",
        Key::ReviewTagTodo => "TODO notes",
        Key::ReviewTagMetadata => "Author and PDF metadata",
        Key::ReviewTagLatexTodo => "\\todo and TODO notes",
        Key::ReviewTagHighlights => "\\hl highlights",
        Key::ReviewTagFonts => "Embedded and Type 3 fonts",
        Key::ReviewTagPdfVersion => "PDF version",
        Key::ReviewTagCase => "Case-sensitive paths",
        Key::ReviewTagAbsolute => "Absolute paths",
        Key::ReviewTagBookmarks => "Bookmarks and text under 6pt",
        Key::ReviewTagHeadings => "Heading levels",
        Key::ReviewTagAbstract => "Abstract and keywords",
        Key::ReviewTagPdfTitle => "PDF title and language",
        Key::ReviewTagNoText => "Pages with no text",
        Key::ReviewTagLinks => "Vague link text",
        Key::ReviewTagPdfTags => "PDF tags and alt text",
        Key::ReviewTagLogic => "Logic and claims",
        Key::ReviewTagNotation => "Notation and data",
        Key::ReviewTagCitationNeeded => "Citation needed",
        Key::ReviewTagLines => "Points tied to a line",
        Key::ReviewSaving => "Saving…",
        Key::ReviewStopped => "Stopped.",
        Key::ReviewStoppedBeforePdf => "Stopped before the PDF checks ran.",
        Key::ReviewErrorOne => "{count} error",
        Key::ReviewErrorMany => "{count} errors",
        Key::ReviewWarningOne => "{count} warning",
        Key::ReviewWarningMany => "{count} warnings",
        Key::ReviewNoteOne => "{count} note",
        Key::ReviewNoteMany => "{count} notes",
        Key::ReviewMajorCount => "{count} major",
        Key::ReviewMinorCount => "{count} minor",
        Key::ReviewNotChecked => "Not checked",
        Key::ReviewCountRetracted => "{count} retracted",
        Key::ReviewCountNotFound => "{count} not found",
        Key::ReviewCountDiffersOne => "{count} differs",
        Key::ReviewCountDiffersMany => "{count} differ",
        Key::ReviewCountNotChecked => "{count} not checked",
        Key::ReviewCountFound => "{count} found",
        Key::ReviewPass => "Pass",
        Key::ReviewFailed => "Failed",
        Key::ReviewRunning => "Running…",
        Key::ReviewNotRun => "Not run",
        Key::ReviewLookingUp => "Looking up the references…",
        Key::ReviewLookupFailed => "The references couldn’t be looked up: {error}",
        Key::ReviewAiStep => "AI review…",
        Key::ReviewAiPart => "AI review, {part}…",
        Key::ReviewRequestFailed => "The request failed: {error}",
        Key::ReviewReadingSource => "Reading the source…",
        Key::ReviewReadingPdf => "Reading the PDF…",
        Key::ReviewCompilingForPdf => "Compiling for the PDF checks…",
        Key::ReviewCompiling => "Compiling…",
        Key::ReviewCompileStopped => "The compile was stopped, so the PDF checks didn’t run.",
        Key::ReviewProjectUnreadable => "The project couldn’t be read again.",
        Key::ReviewRetracted => "Retracted",
        Key::ReviewNotFound => "Not found",
        Key::ReviewDiffers => "Differs",
        Key::ReviewFound => "Found",
        Key::ReviewSeverityError => "Error",
        Key::ReviewSeverityWarning => "Warning",
        Key::ReviewSeverityNote => "Note",
        Key::ReviewSeverityMajor => "Major",
        Key::ReviewSeverityMinor => "Minor",
        Key::ReviewSeverityNotes => "Notes",
        Key::ReviewNoDocument => "no document to review",
        Key::ReviewReset => "Reset",
        Key::ReviewStop => "Stop",
        Key::ReviewRunAll => "Run all",
        Key::ReviewRun => "Run",
        Key::ReviewLastRun => "Last run {when}",
        Key::ReviewSourceChanged => "source changed",
        Key::ReviewCopyReport => "Copy report",
        Key::ReviewCopiedReport => "Copied the report",
        Key::ReviewDoubleBlind => {
            "Double-blind review: the authors, \\thanks, affiliations, the acknowledgements and the PDF’s Author field count too"
        }
        Key::ReviewTagsOption => {
            "Tags and alt text: a tagged PDF and alt text on every image (off by default, as standard LaTeX templates fail them for every figure)"
        }
        Key::ReviewNeedsModel => "Set up a model in Settings › Providers first.",
        Key::ReviewFixWithAi => "Fix with AI",
        Key::ReviewSendToAgent => "Send to agent",
        Key::ReviewDismiss => "Dismiss",
        Key::ReviewPage => "Page {page}",
        Key::ReviewScreenReader => "Screen reader view",
        Key::ReviewFixAll => "Fix all with AI",
        Key::ReviewNoProblems => "No problems found",
        Key::ReviewFieldDiffers => "{field}: “{bib}” in the .bib, “{record}” in the record",
        Key::ReviewRetractionFrom => "{label}, from {source}",
        Key::ReviewReadAt => "Read at {source}",
        Key::ReviewFoundOne => "1 entry was found as it is.",
        Key::ReviewFoundMany => "{count} entries were found as they are.",
        Key::ReviewNoEntries => "No entries to check",
        Key::ReviewNoPoints => "No points raised",
        Key::ReviewShowInPdf => "Show in PDF",
        Key::ReviewLocationNotFound => "Location not found",
        Key::ReviewReport => "Report",
        Key::ReviewStrengths => "Strengths",
        Key::ReviewLimits => "Limits of this review",
        Key::ReviewReaderEmpty => "No text a screen reader can read on this page",
        Key::ReviewReaderIntro => {
            "The text a screen reader gets from {pdf}, in the order it comes. Text missing here, or out of order, is missing or out of order for screen readers too."
        }
        Key::ReviewPrevious => "Previous",
        Key::ReviewNext => "Next",
        Key::ReviewDone => "Done",
        Key::ReviewPageOf => "Page {page} of {count}",
        Key::ReviewRestoreOne => "Show {count} dismissed row again",
        Key::ReviewRestoreMany => "Show {count} dismissed rows again",
        Key::ReviewEmpty => {
            "Set a main file, or open a LaTeX, Typst or Markdown document, to review it."
        }
        // ── end group C ──

        // ── group D: GitHub and Git, Convert, Jyutping, grammar panel, Logs and Tools ──
        Key::ToolsTabLogs => "Logs",
        Key::ToolsTabReview => "Review",
        Key::ToolsClose => "Close",
        Key::LogsCompilingWith => "Compiling with {engine}…",
        Key::LogsCompiling => "Compiling…",
        Key::LogsNotCompiled => "Not compiled yet",
        Key::LogsErrorsOne => "1 error",
        Key::LogsErrorsMany => "{count} errors",
        Key::LogsWarningsOne => "1 warning",
        Key::LogsWarningsMany => "{count} warnings",
        Key::LogsFound => "{errors}, {warnings}",
        Key::LogsCompiledWith => "Compiled with {engine} · {found}",
        Key::LogsStoppedWithErrors => "{engine} stopped with errors · {found}",
        Key::LogsCompileStopped => "The compile was stopped",
        Key::LogsCompileTimedOut => "The compile took too long and was stopped",
        Key::LogsStarting => "Starting…",
        Key::LogsGroupErrors => "Errors",
        Key::LogsGroupWarnings => "Warnings",
        Key::LogsGroupBoxes => "Overfull and underfull boxes",
        Key::LogsLabelError => "Error",
        Key::LogsLabelWarning => "Warning",
        Key::LogsLabelBox => "Box",
        Key::LogsLine => "line {line}",
        Key::LogsFixWithAi => "Fix with AI",
        Key::LogsFilterAll => "All {count}",
        Key::LogsFilterErrors => "Errors {count}",
        Key::LogsFilterWarnings => "Warnings {count}",
        Key::LogsFilterBoxes => "Boxes {count}",
        Key::LogsFixAllWithAi => "Fix all with AI",
        Key::LogsOriginal => "Original",
        Key::LogsFullLog => "Full log",
        Key::LogsRawEmpty => "The whole log shows here after a compile.",
        Key::LogsEmptyCompiling => "The errors and warnings show here when it finishes.",
        Key::LogsEmptyNever => "Compile to see the errors and warnings here.",
        Key::LogsEmptyClean => "No errors or warnings.",
        Key::LogsEmptyFiltered => "None of these in the last compile.",
        Key::LogsBiberNeeded => {
            "This document’s bibliography uses biblatex with Biber. The built-in Tectonic needs its own Biber for that, and Spectrum couldn’t download it by itself."
        }
        Key::LogsBiberDownloading => "Downloading Biber…",
        Key::LogsBiberDownload => "Download Biber and compile",
        Key::GrammarTitle => "Grammar",
        Key::GrammarThisFile => "this file",
        Key::GrammarCheckAgain => "Check again",
        Key::GrammarCloseShowPdf => "Close and show the PDF",
        Key::GrammarCheckingLanguageTool => {
            "Checking with LanguageTool… A long file can take a minute."
        }
        Key::GrammarCheckingFile => "Checking {file}…",
        Key::GrammarCancel => "Cancel",
        Key::GrammarCancelled => "Cancelled.",
        Key::GrammarUnsupported => {
            "Grammar checking works on LaTeX, Typst, Markdown and .txt files. Open one to check it."
        }
        Key::GrammarFileChanged => "The file changed during the check.",
        Key::GrammarNoIssues => "No grammar issues found in {file}.",
        Key::GrammarIssuesOne => "1 issue",
        Key::GrammarIssuesMany => "{count} issues",
        Key::GrammarOpenSettings => "Open Settings",
        Key::GrammarDownloadLanguageTool => "Download (about 300 MB)",
        Key::GrammarSuggested => "Suggested: {fix}, edit by hand around the markup.",
        Key::GrammarIgnore => "Ignore",
        Key::GrammarIgnoreRule => "Ignore rule",
        Key::GrammarStopFlagging => "Stop flagging “{rule}” in this project",
        Key::GrammarIncludeStyle => "Include style suggestions",
        Key::GrammarStyleSuggestions => "Style suggestions",
        Key::GrammarSerialComma => "Serial comma",
        Key::GrammarOxfordFlag => "Flag it",
        Key::GrammarOxfordRequire => "Require it",
        Key::GrammarOxfordOff => "Don’t check",
        Key::GrammarParagraphsOne => "1 paragraph",
        Key::GrammarParagraphsMany => "{count} paragraphs",
        Key::GrammarNoChecker => {
            "Not checked: {paragraphs} of {language}, which has no grammar checker."
        }
        Key::GrammarNeedsLanguageTool => {
            "{language} needs LanguageTool. Turn it on in Settings › Spelling & grammar."
        }
        Key::GrammarNotDownloaded => "LanguageTool is not downloaded yet.",
        Key::GrammarStoppedEarly => "LanguageTool stopped before it finished.",
        Key::GrammarLanguageMessage => "{language}: {message}",
        Key::GrammarPartsChecked => "{message} {done} of {parts} parts checked.",
        Key::GrammarCancelledParts => "Cancelled: {done} of {parts} parts checked.",
        Key::GrammarFallback => "LanguageTool couldn’t check {language}, so Harper did.",
        Key::GrammarFallbackOff => {
            "LanguageTool couldn’t check {language}, so Harper did (LanguageTool is off)."
        }
        Key::GrammarFallbackNotDownloaded => {
            "LanguageTool couldn’t check {language}, so Harper did (LanguageTool is not downloaded yet)."
        }
        Key::GrammarFixRemove => "Remove",
        Key::GrammarFixAdd => "Add “{text}”",
        Key::GrammarFixReplace => "“{text}”",
        Key::GrammarDownloadingLanguageTool => "Downloading LanguageTool",
        Key::GrammarDownloadingWhere => "Settings › Spelling & grammar shows how far it has got.",
        Key::GrammarCouldntSave => "Couldn’t save that",
        Key::GrammarKindAgreement => "Agreement",
        Key::GrammarKindWordBoundary => "Word boundary",
        Key::GrammarKindCapitalisation => "Capitalisation",
        Key::GrammarKindWordChoice => "Word choice",
        Key::GrammarKindClarity => "Clarity",
        Key::GrammarKindFormatting => "Formatting",
        Key::GrammarKindGrammar => "Grammar",
        Key::GrammarKindNonstandard => "Nonstandard",
        Key::GrammarKindPunctuation => "Punctuation",
        Key::GrammarKindReadability => "Readability",
        Key::GrammarKindRedundancy => "Redundancy",
        Key::GrammarKindRegionalWord => "Regional word",
        Key::GrammarKindRepetition => "Repetition",
        Key::GrammarKindSpelling => "Spelling",
        Key::GrammarKindStyle => "Style",
        Key::GrammarKindTypo => "Typo",
        Key::GrammarKindUsage => "Usage",
        Key::GrammarKindWordOrder => "Word order",
        Key::ConvertMenuToTypst => "Convert to Typst project…",
        Key::ConvertMenuToLatex => "Convert to LaTeX project…",
        Key::ConvertCompiles => "It compiles.",
        Key::ConvertNotCompiling => "It doesn’t compile yet: {first}.",
        Key::ConvertSeeLogs => "see Logs",
        Key::ConvertNoLabels => "No labels",
        Key::ConvertLabelsKept => "{kept} of {source} labels kept",
        Key::ConvertNoReferences => "No references",
        Key::ConvertReferencesKept => "{kept} of {source} references kept",
        Key::ConvertNoCitations => "No citations",
        Key::ConvertCitationsKept => "{kept} of {source} citations kept",
        Key::ConvertEquationsOne => "1 numbered equation",
        Key::ConvertEquationsMany => "{count} numbered equations",
        Key::ConvertEquationsAfter => "{equations}, {after} after converting",
        Key::ConvertUnknown => "unknown",
        Key::ConvertNoFloats => "No floats",
        Key::ConvertListSeparator => ", ",
        Key::ConvertFloatsBeforeAfter => "{kinds}: {before} before, {after} after",
        Key::ConvertFigureOne => "1 figure",
        Key::ConvertFigureMany => "{count} figures",
        Key::ConvertFigures => "figures",
        Key::ConvertSubfigureOne => "1 subfigure",
        Key::ConvertSubfigureMany => "{count} subfigures",
        Key::ConvertSubfigures => "subfigures",
        Key::ConvertTableOne => "1 table",
        Key::ConvertTableMany => "{count} tables",
        Key::ConvertTables => "tables",
        Key::ConvertListingOne => "1 listing",
        Key::ConvertListingMany => "{count} listings",
        Key::ConvertListings => "listings",
        Key::ConvertAlgorithmOne => "1 algorithm",
        Key::ConvertAlgorithmMany => "{count} algorithms",
        Key::ConvertAlgorithms => "algorithms",
        Key::ConvertTheoremOne => "1 theorem",
        Key::ConvertTheoremMany => "{count} theorems",
        Key::ConvertTheorems => "theorems",
        Key::ConvertWords => "{percent} per cent of the words",
        Key::ConvertWordsLost => "Missing words: {words}",
        Key::ConvertFoldersUnknown => "Spectrum’s folders aren’t known yet.",
        Key::ConvertNoEngines => "Spectrum couldn’t read its list of engines.",
        Key::ConvertMadeToast => "Made {name}.",
        Key::ConvertEditsNotKept => {
            "The AI’s edits weren’t kept: they’re reviewed in the sheet, which was closed."
        }
        Key::ConvertCouldntMake => "Couldn’t make a {target} project",
        Key::ConvertMadeTitle => "Made {name}",
        Key::ConvertDoneAll => {
            "Everything the original had came through. See conversion/notes.md in the new project for the pictures kept as PDF and what was approximated."
        }
        Key::ConvertDoneSome => {
            "Some of the original did not come through. See conversion/notes.md in the new project for the pictures kept as PDF and what was approximated."
        }
        Key::ConvertFlaggedOne => "1 flagged part",
        Key::ConvertFlaggedMany => "{count} flagged parts",
        Key::ConvertTidied => "The AI model tidied {done} of {parts}.",
        Key::ConvertTidiedSomeKept => {
            "The AI model tidied {done} of {parts}; {kept} stay as converted, with a TODO comment."
        }
        Key::ConvertTidiedSomeLeft => {
            "The AI model tidied {done} of {parts}, and {left} more were left for another time."
        }
        Key::ConvertTidiedKeptAndLeft => {
            "The AI model tidied {done} of {parts}; {kept} stay as converted, with a TODO comment, and {left} more were left for another time."
        }
        Key::ConvertTidyStopped => "{line} It stopped: {error}",
        Key::ConvertTidyReview => "{line} Review the edits before you keep them.",
        Key::ConvertClose => "Close",
        Key::ConvertReviewEdits => "Review the AI’s edits…",
        Key::ConvertOpenNew => "Open new project",
        Key::ConvertAskTitle => "Convert to a {target} project?",
        Key::ConvertIntro => {
            "Spectrum makes a new {target} project from this {source}. This project stays as it is. Pictures are compiled to PDF with their source kept beside them, and conversion/notes.md in the new project lists anything to check."
        }
        Key::ConvertIntroLatex => {
            "Spectrum makes a new {target} project from this {source}. This project stays as it is. Pictures are compiled to PDF with their source kept beside them, and conversion/notes.md in the new project lists anything to check. The LaTeX is checked by compiling it with your LaTeX engine."
        }
        Key::ConvertCancel => "Cancel",
        Key::ConvertConverting => "Converting…",
        Key::ConvertGo => "Convert",
        Key::ConvertDownloadPandoc => "Download pandoc in Settings…",
        Key::ConvertStepReading => "Reading",
        Key::ConvertStepConverting => "Converting",
        Key::ConvertStepChecking => "Checking",
        Key::ConvertStepPictures => "Pictures ({done} of {count})",
        Key::ConvertStepTidying => "Tidying ({done} of {count} regions)",
        Key::ConvertExperimental => "Experimental",
        Key::ConvertTidySwitch => "Tidy flagged parts with the AI model",
        Key::ConvertTidyHelp => {
            "Your quick model (Settings › Models) rewrites each part the rules could only approximate (a title page, a CV header, a table), one at a time, and Spectrum checks every answer keeps the words, labels, references and maths and still compiles before using it. You review the edits afterwards."
        }
        Key::ConvertChangedSince => "{file} changed since the conversion",
        Key::ConvertEditLeftOut => "Its edit was left out, so nothing of yours is overwritten.",
        Key::ConvertCouldntWrite => "Couldn’t write {file}",
        Key::ConvertAccept => "Accept",
        Key::ConvertReject => "Reject",
        Key::ConvertReviewHelp => {
            "Nothing here is in the new project yet: an edit you accept is written into it, and one you reject leaves the part as converted."
        }
        Key::ConvertRejectAll => "Reject all",
        Key::ConvertAcceptAll => "Accept all",
        Key::ConvertDone => "Done",
        Key::ConvertReviewTitle => "Review the AI’s edits",
        Key::JyutpingTitle => "Jyutping",
        Key::JyutpingModeOff => "Off",
        Key::JyutpingModeAuto => "Apply when compiling",
        Key::JyutpingModeManual => "In the .tex file",
        Key::JyutpingOffHelp => "Spectrum doesn’t add Jyutping to this project.",
        Key::JyutpingAutoHelp => {
            "Spectrum adds Jyutping to the Chinese text each time it compiles. Your .tex files don’t change."
        }
        Key::JyutpingUpdatePreamble => "Update preamble",
        Key::JyutpingAddPreamble => "Add to preamble",
        Key::JyutpingRemovePreamble => "Remove from preamble",
        Key::JyutpingWrapScope => "Wrap selection in scope",
        Key::JyutpingWrapStar => "Wrap selection in \\xjyutping*",
        Key::JyutpingInsertScope => "Insert scope at cursor",
        Key::JyutpingManualHelp => {
            "The package goes in your preamble with these options and font. Put the Chinese text in a jyutpingscope or \\xjyutping*{…}."
        }
        Key::JyutpingFontTraditional => "Traditional",
        Key::JyutpingFontSimplified => "Simplified",
        Key::JyutpingOtherFont => "Other font installed on this computer…",
        Key::JyutpingFontsFailed => "Couldn’t list the fonts",
        Key::JyutpingLoading => "Loading…",
        Key::JyutpingChineseFont => "Chinese font",
        Key::JyutpingFontHelp => {
            "Spectrum’s fonts are open source and load by themselves. CJK support turns on as the document needs it."
        }
        Key::JyutpingCompiling => "Compiling…",
        Key::JyutpingPreviewEmpty => "The line shows here with its Jyutping.",
        Key::JyutpingPreview => "Preview",
        Key::JyutpingPreviewFailed => "Couldn’t compile the preview: {why}",
        Key::JyutpingPreviewDidntCompile => "The preview didn’t compile.",
        Key::JyutpingSize => "Size",
        Key::JyutpingSizeHelp => "Size of the Jyutping next to the text.",
        Key::JyutpingHeight => "Height",
        Key::JyutpingHeightHelp => "Height of the Jyutping above the character.",
        Key::JyutpingSpacing => "Spacing",
        Key::JyutpingSpacingHelp => "Space between characters. The stretch lets lines justify.",
        Key::JyutpingFont => "Jyutping font",
        Key::JyutpingFontOptionHelp => "Font of the Jyutping.",
        Key::JyutpingFontPlaceholder => "Font name, such as Songti TC",
        Key::JyutpingFormat => "Format",
        Key::JyutpingFormatHelp => "Extra formatting, such as \\color{gray}.",
        Key::JyutpingGuessed => "Guessed readings",
        Key::JyutpingGuessedHelp => "Formatting for guessed readings, to proofread them.",
        Key::JyutpingOptions => "OPTIONS",
        Key::JyutpingCellWidth => "Cell width",
        Key::JyutpingAuto => "Auto",
        Key::JyutpingNatural => "Natural",
        Key::JyutpingFixed => "Fixed",
        Key::JyutpingCellWidthHelp => {
            "Auto fits the longest Jyutping in the block, Natural makes each cell as wide as it needs and Fixed gives a grid."
        }
        Key::JyutpingScript => "Script",
        Key::JyutpingScriptSimplified => "Simplified",
        Key::JyutpingScriptTraditional => "Traditional",
        Key::JyutpingScriptHelp => {
            "Auto judges each paragraph. Simplified suits a document in simplified characters throughout."
        }
        Key::JyutpingLazy => "Lazy sounds (懶音)",
        Key::JyutpingOff => "Off",
        Key::JyutpingOn => "On",
        Key::JyutpingAll => "All",
        Key::JyutpingLazyHelp => {
            "On turns n- into l- and drops ng- (你 lei5, 我 o5). All also turns -ng into -n and -k into -t."
        }
        Key::JyutpingAlignment => "Alignment",
        Key::JyutpingJustify => "Justify",
        Key::JyutpingLeft => "Left",
        Key::JyutpingCentre => "Centre",
        Key::JyutpingRight => "Right",
        Key::JyutpingAlignmentHelp => "How the lines of a scope are set.",
        Key::JyutpingFancy => "Fancy tones",
        Key::JyutpingFancyHelp => "Tones drawn as pitch strokes, as in Visual Jyutping.",
        Key::JyutpingLineBreaks => "Keep line breaks",
        Key::JyutpingLineBreaksHelp => "Keeps the lines of the source, for verse and lyrics.",
        Key::JyutpingDebug => "Debug",
        Key::JyutpingDebugHelp => "Logs how each run of text was read.",
        Key::JyutpingInfo => "xjyutping {version}, {source}. {engine}.",
        Key::JyutpingFromFolder => "from your folder",
        Key::JyutpingBuiltIn => "built in",
        Key::JyutpingPackageMissing => "Couldn’t find the xjyutping package: {error}",
        Key::JyutpingCopyMissing => "Spectrum’s copy of xjyutping is missing.",
        Key::JyutpingReset => "Reset to defaults",
        Key::JyutpingDone => "Done",
        Key::JyutpingNoDocument => "There’s no document to add Jyutping to",
        Key::JyutpingCouldntChangePreamble => "Couldn’t change the preamble",
        Key::JyutpingEngineError => {
            "Jyutping (xjyutping) needs XeLaTeX or LuaLaTeX from a TeX installation, and the built-in Tectonic’s LaTeX is too old for it. Install MacTeX, TeX Live or MiKTeX, or choose its folder in Settings › Engines › LaTeX."
        }
        Key::GitFilesOne => "1 file",
        Key::GitFilesMany => "{count} files",
        Key::GitConflictsOne => "1 conflict",
        Key::GitConflictsMany => "{count} conflicts",
        Key::GitCommitsOne => "1 commit",
        Key::GitCommitsMany => "{count} commits",
        Key::GitLinesOne => "1 line",
        Key::GitLinesMany => "{count} lines",
        Key::GitUpToDate => "Up to date with GitHub.",
        Key::GitFromGitHub => "{files} from GitHub.",
        Key::GitFromGitHubOneCopy => "{files} from GitHub, with 1 conflicted copy beside your own.",
        Key::GitFromGitHubCopies => {
            "{files} from GitHub, with {count} conflicted copies beside your own."
        }
        Key::GitSyncedLead => "Synced “{name}”. {summary}",
        Key::GitLinkedLead => "Linked “{name}”. {summary}",
        Key::GitToBackUp => "{commits} to back up",
        Key::GitToPull => "{commits} to pull",
        Key::GitLinkTitle => "Link “{name}” with GitHub?",
        Key::GitLinkBody => {
            "{files} from GitHub, {conflicts}. A file changed on both computers keeps this computer’s copy, with GitHub’s beside it. A checkpoint is saved first."
        }
        Key::GitLink => "Link",
        Key::GitDeleteFilesTitle => "Delete {files}?",
        Key::GitDeleteFilesBody => {
            "They’re gone from the project on GitHub, which is more than usual at once. A checkpoint is saved first, so Tools › Versions can bring them back."
        }
        Key::GitDelete => "Delete",
        Key::GitPersonalBackedUp => "Chats, to-dos, notes and research go to GitHub too.",
        Key::GitBackedUp => "Backed up “{name}” to GitHub.",
        Key::GitBackedUpLeavingOut => "Backed up “{name}”, leaving out {left}.",
        Key::GitInitialised => "This project is a Git repository now.",
        Key::GitInSyncFolder => "This project is in a sync app’s folder.",
        Key::GitInSyncApp => "This project is in {app}, and sync apps damage Git repositories.",
        Key::GitMoveTitle => "Move this project to this computer?",
        Key::GitMoveBody => {
            "{why} Spectrum copies it into your projects folder and works on it there. The copy in the sync app’s folder stays as it is."
        }
        Key::GitMoveButton => "Move to this computer",
        Key::GitMoved => {
            "Moved “{name}” to this computer. Spectrum opens it from there from now on."
        }
        Key::GitCouldntMove => "Couldn’t move the project: {error}",
        Key::GitBackUpTitle => "Back up “{name}” to GitHub?",
        Key::GitBackUpBody => {
            "Spectrum makes a private repository for it on your GitHub and keeps it up to date from then on, so your other computers can get it."
        }
        Key::GitBackUp => "Back up",
        Key::GitSettingsButton => "Settings › GitHub…",
        Key::GitRefusal => "Spectrum leaves this repository alone",
        Key::GitInApp => "In {app}",
        Key::GitSyncAppWarning => {
            "Sync apps damage Git repositories, so Spectrum won’t back this project up to GitHub from {app}. Move it to this computer first: Spectrum copies it into your projects folder, and the copy in {app} stays as it is."
        }
        Key::GitMoveHere => "Move to this computer…",
        Key::GitNotBackedUpSince => "Not backed up since {when}",
        Key::GitNotBackedUpYet => "Not backed up yet",
        Key::GitKeepOnGitHub => "Keep this project on GitHub",
        Key::GitSignInFirst => {
            "Projects go between your computers through GitHub. Sign in to GitHub first."
        }
        Key::GitPanelUpToDate => "Up to date with GitHub",
        Key::GitNotOnGitHub => "Not on GitHub: {left}",
        Key::GitLastChange => "{detail} · Last change on GitHub {when}",
        Key::GitSync => "Sync",
        Key::GitPull => "Pull",
        Key::GitBackUpEllipsis => "Back up…",
        Key::GitOpenOnGitHub => "Open on GitHub",
        Key::GitShared => "Shared repository",
        Key::GitSharedBody => {
            "{name} is public or has other collaborators, so this project’s chats, to-dos, PDF notes and research sessions stay on your computers. Back them up there too?"
        }
        Key::GitBackThemUp => "Back them up",
        Key::GitLeaveThemOut => "Leave them out",
        Key::GitLinkBodyPanel => {
            "This project is on GitHub as {name}, from your other computer. Link it to bring the two together: Spectrum shows what would come from GitHub before it writes anything."
        }
        Key::GitLinkEllipsis => "Link…",
        Key::GitCopyOf => "This is a copy of the project on GitHub as {repo}. ",
        Key::GitBackUpToGitHub => "Back up to GitHub",
        Key::GitInitialiseOnly => "Initialise only",
        Key::GitCreateBody => {
            "{copy}Spectrum makes a private repository for this project on your GitHub and keeps it up to date: it pulls when you open the project and backs up a minute after you stop typing."
        }
        Key::GitOrLocal => "Or make it a Git repository on this computer only:",
        Key::GitInitialise => "Initialise",
        Key::GitSyncing => "Syncing…",
        Key::GitPulling => "Pulling…",
        Key::GitBackingUp => "Backing up…",
        Key::GitLinking => "Linking…",
        Key::GitMoving => "Moving…",
        Key::GitWorking => "Working…",
        Key::GitChecking => "Checking GitHub…",
        Key::GitCheckAgain => "Check again",
        Key::GitReading => "Reading the repository…",
        Key::GitWhatGoes => {
            "GitHub gets the sources, figures and .bib, with the project’s settings, chats, to-dos, PDF notes and research. Checkpoints, compiled PDFs, TeX’s build files, files that look like keys and files over 100 MB stay on this computer."
        }
        Key::GitConflictCopyOf => "Conflict copy of {file}",
        Key::GitConflictCopyOfMore => "Conflict copy of {file} (and {count} more)",
        Key::GitCouldntUseCopy => "Couldn’t use the copy",
        Key::GitCouldntCheck => "Couldn’t check GitHub, so this may not be the latest.",
        Key::GitUseCopyTitle => "Use “{name}”?",
        Key::GitUseCopyBody => {
            "It takes the place of {file}, and the copy goes. A checkpoint is saved first, so this can be undone."
        }
        Key::GitUseCopy => "Use this copy",
        Key::GitCopyUsed => "{name} now has the copy’s contents",
        Key::GitMovedToBin => "Moved “{name}” to the Bin.",
        Key::GitMovedToRecycleBin => "Moved “{name}” to the Recycle Bin.",
        Key::GitDeleteCopyTitle => "Delete “{name}”?",
        Key::GitBinFailed => {
            "It couldn’t be moved to the Bin ({why}). Deleting it can’t be undone."
        }
        Key::GitRecycleBinFailed => {
            "It couldn’t be moved to the Recycle Bin ({why}). Deleting it can’t be undone."
        }
        Key::GitCouldntDeleteCopy => "Couldn’t delete the copy: {error}",
        Key::GitCompare => "Compare",
        Key::GitDeleteCopy => "Delete copy",
        Key::GitCompiling => "“{name}” is compiling. Try again once that’s finished.",
        Key::GitLabelPlaceholder => "e.g. Sent to my supervisor",
        Key::GitLinesSame => "{lines} the same",
        Key::GitSameText => "The copy and the original hold the same text.",
        Key::GitLabelHelp => "A label for this backup, if you like.",
        Key::GitCancel => "Cancel",
        Key::GitClose => "Close",
        Key::GitCompareTitle => "{file} and its conflict copy",
        // ── end group D ──
        Key::JyutpingFontNotFound => "Font not found",
        Key::JyutpingMissingCharacters => {
            "The Chinese font has no {characters}, so the preview leaves them out. Try another font."
        }
    }
}
