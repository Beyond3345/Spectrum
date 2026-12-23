//! Research, References, Insights, To-dos, Checkpoints and Versions, Insert floats, GitHub and
//! Git, Review, Convert and Jyutping.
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
        /// The sidebar's Research tab.
        Research,
        /// The References list.
        References,
        /// The sidebar's To-dos tab.
        Todos,
        /// Checkpoints, the saved states of a project.
        Checkpoints,
        /// Tools › Versions.
        Versions,

        // ── group A: Research and References (research/*, references/*) ──
        /// Research › a session's filter chip with its count.
        ResearchShowAll,
        /// Research › a session's filter chip: kept results.
        ResearchShowKept,
        /// Research › a session's filter chip: dropped results.
        ResearchShowDropped,
        /// Research › a session's filter chip: results not yet decided.
        ResearchShowUndecided,
        /// Research › the question box's placeholder.
        ResearchQuestionPlaceholder,
        /// Research › the first year box's placeholder.
        ResearchYearFrom,
        /// Research › the last year box's placeholder.
        ResearchYearTo,
        /// Research › status when no source is on.
        ResearchChooseSource,
        /// Research › status when the years can't be read.
        ResearchYearsInvalid,
        /// Research › status while searching.
        ResearchSearching,
        /// Research › status after a search: one result.
        ResearchResultsOne,
        /// Research › status after a search: the results.
        ResearchResultsMany,
        /// Research › status after a search: one source failed.
        ResearchFailedOne,
        /// Research › status after a search: sources that failed.
        ResearchFailedMany,
        /// Research and References › two status sentences one after the other.
        ResearchSentences,
        /// Research › status when a search fails.
        ResearchSearchFailed,
        /// Research › confirm deleting a session: title.
        ResearchDeleteSessionTitle,
        /// Research › confirm deleting a session: what happens.
        ResearchDeleteSessionBody,
        /// Research › Delete (the confirm button, a claim's button).
        ResearchDelete,
        /// Research › status when a decision can't be saved.
        ResearchSaveFailed,
        /// Research › a kept result's reason box.
        ResearchWhyKeep,
        /// Research › a dropped result's reason box.
        ResearchWhyDrop,
        /// Research › Get PDF when the PDF is already there.
        ResearchPdfExists,
        /// Research › Get PDF done.
        ResearchPdfSaved,
        /// Research and References › keys written into a .bib file.
        ResearchAddedTo,
        /// Research › results that couldn't go into the .bib.
        ResearchCouldntAdd,
        /// Research › the .bib isn't in the main file yet.
        ResearchBibNotIncluded,
        /// Research and References › a paper's title or a pasted text, quoted.
        ResearchQuoted,
        /// Research › an item that failed, with why.
        ResearchWithReason,
        /// Research › why a suggested paper couldn't be added.
        ResearchNoLookup,
        /// Research › between failed items in a list.
        ResearchListSeparator,
        /// Research › Find citations for selection with nothing selected: title.
        ResearchSelectTextTitle,
        /// Research › Find citations for selection with nothing selected: what to do.
        ResearchSelectTextBody,
        /// Research › status while suggesting papers.
        ResearchLookingForPapers,
        /// Research › no papers suggested.
        ResearchNoPapers,
        /// Research › status while adding suggestions.
        ResearchAddingToBib,
        /// Research › nothing went into the .bib.
        ResearchNothingAdded,
        /// Research › suggestions cited.
        ResearchCited,
        /// Research › a claim couldn't be deleted.
        ResearchDeleteClaimFailed,
        /// Research › a result's first author and the rest.
        ResearchEtAl,
        /// Research › a result's DOI checked.
        ResearchDoiVerified,
        /// Research › a claim's rating badge.
        ResearchRatingSupported,
        /// Research › a claim's rating badge.
        ResearchRatingPartly,
        /// Research › a claim's rating badge.
        ResearchRatingUnsupported,
        /// Research › a claim's rating badge.
        ResearchRatingNeedsCite,
        /// Research › a claim's rating badge.
        ResearchRatingNotCheckable,
        /// Research › Claims Ledger's counts.
        ResearchCountSupported,
        /// Research › Claims Ledger's counts.
        ResearchCountPartly,
        /// Research › Claims Ledger's counts.
        ResearchCountUnsupported,
        /// Research › Claims Ledger's counts.
        ResearchCountNeedsSource,
        /// Research › Claims Ledger's counts.
        ResearchCountNotCheckable,
        /// Research › where a claim was checked.
        ResearchReadAbstract,
        /// Research › where a claim was checked.
        ResearchReadFull,
        /// Research › where a claim was checked, with the page.
        ResearchReadFullPage,
        /// Research › the Preprints switch.
        ResearchPreprints,
        /// Research › the Sort with AI switch.
        ResearchSortWithAi,
        /// Research › the Search button and tab.
        ResearchSearch,
        /// Research › the Search button with a session open.
        ResearchSearchAgain,
        /// Research › Deep research (button and menu item).
        ResearchDeepResearch,
        /// Research › Deep research with no question.
        ResearchTypeQuestion,
        /// Research › a result's citation count badge.
        ResearchCitedCount,
        /// Research › a result's open access badge.
        ResearchOpenAccess,
        /// Research › a result's preprint badge.
        ResearchPreprint,
        /// Research › a result's badge: already in the .bib under this key.
        ResearchInBib,
        /// Research › a result's Cite while citing.
        ResearchCiting,
        /// Research and References › cite something not yet in the .bib.
        ResearchCiteNew,
        /// Research › cite something in the .bib; Zotero › Cite.
        ResearchCite,
        /// Research › the AI's suggestion to keep, with why.
        ResearchSuggestKeep,
        /// Research › the AI's suggestion to drop, with why.
        ResearchSuggestDrop,
        /// Research › a result's Keep switch.
        ResearchKeep,
        /// Research › a result's Drop switch.
        ResearchDrop,
        /// Research › Open note while opening.
        ResearchOpening,
        /// Research › a result's Open note.
        ResearchOpenNote,
        /// Research › Get PDF while fetching.
        ResearchGettingPdf,
        /// Research › a result's Get PDF.
        ResearchGetPdf,
        /// Research › the ledger card's heading.
        ResearchLedgerVerify,
        /// Research › the ledger card with no claims.
        ResearchLedgerEmpty,
        /// Research › a session's last run: a source that failed.
        ResearchSourceFailed,
        /// Research › the session menu's tooltip.
        ResearchSessionActions,
        /// Research › Draft related work.
        ResearchDraftRelatedWork,
        /// Research › Verify claims.
        ResearchVerifyClaims,
        /// Research › the session menu's Delete session….
        ResearchDeleteSessionMenu,
        /// Research › back to every session.
        ResearchAllSessions,
        /// Research › a session's searches and when.
        ResearchRunsOne,
        /// Research › a session's searches and when.
        ResearchRunsMany,
        /// Research › a session's searches, then each source's count.
        ResearchRunsWithSources,
        /// Research › add the kept paper to the .bib.
        ResearchAddKeptOne,
        /// Research › add the kept papers to the .bib.
        ResearchAddKeptMany,
        /// Research › a session with no results.
        ResearchNothingFound,
        /// Research › a filter with no results.
        ResearchNoResultsHere,
        /// Research › the queries Find citations used.
        ResearchSearchedFor,
        /// Research › add the picked suggestions and cite them.
        ResearchAddAndCite,
        /// Research › a saved session's kept papers.
        ResearchKeptCount,
        /// Research › a saved session's delete tooltip.
        ResearchDeleteSession,
        /// Research › the workflows heading.
        ResearchWorkflows,
        /// Research and References › Find citations for selection.
        ResearchFindCitations,
        /// Research › the saved sessions heading.
        ResearchSessions,
        /// Research › no saved sessions yet.
        ResearchSessionsEmpty,
        /// Research › a claim's Add to-do tooltip.
        ResearchAddTodo,
        /// Research › the Claims Ledger tab and heading.
        ResearchClaimsLedger,
        /// Research › the Claims Ledger tab's heading.
        ResearchClaimsLedgerHeading,
        /// Research › Refresh the ledger.
        ResearchRefresh,
        /// Research › the Claims Ledger with no claims.
        ResearchClaimsEmpty,
        /// Research › the ledger's sort switch.
        ResearchProblemsFirst,
        /// Research › copy the ledger as a Markdown table.
        ResearchCopyAsTable,
        /// Research › the ledger was copied.
        ResearchCopiedTable,
        /// Research › how many sources are pinned.
        ResearchPinned,
        /// Research › open Settings to pin sources.
        ResearchPinInSettings,
        /// Research › a claim became a to-do.
        ResearchAddedTodo,
        /// Research › a key source's key box.
        SourceApiKey,
        /// Research › a source's key couldn't be kept.
        SourceKeyFailed,
        /// Research › how many sources are searched; opens the list of them.
        SourceMore,
        /// Research › a key source with its key set.
        SourceKeySet,
        /// Research › add a source's key.
        SourceAddKey,
        /// Research › unpin a source.
        SourceUnpin,
        /// Research › pin a source.
        SourcePin,
        /// Research › where a source's key is kept.
        SourceKeyHelp,
        /// Research › save a source's key.
        SourceSaveKey,
        /// Research › Cancel (a key, Zotero's prompt).
        SourceCancel,
        /// Research › the presets heading.
        SourcePresetsHeading,
        /// Research › the zero-key sources heading.
        SourceZeroKeyHeading,
        /// Research › the key sources heading.
        SourceOptionalKeyHeading,
        /// Research › what pinning does.
        SourcePinHelp,
        /// Research › a discipline preset.
        SourcePresetGeneral,
        /// Research › a discipline preset.
        SourcePresetCsEng,
        /// Research › a discipline preset.
        SourcePresetPhysicsAstro,
        /// Research › a discipline preset.
        SourcePresetBiomed,
        /// Research › a discipline preset.
        SourcePresetBooksHumanities,
        /// Research › a discipline preset.
        SourcePresetDatasetsCode,
        /// Research › the web search source.
        SourceWeb,
        /// Zotero › the library search box.
        ZoteroSearchPlaceholder,
        /// Zotero › not allowed to keep a collection.
        ZoteroSyncOff,
        /// Zotero › nothing to sync.
        ZoteroSyncEmpty,
        /// Zotero › the collection synced.
        ZoteroSynced,
        /// Zotero › waiting for the user to allow Spectrum.
        ZoteroWaiting,
        /// Zotero › Zotero didn't allow Spectrum.
        ZoteroDenied,
        /// Zotero › Better BibTeX's picker is open.
        ZoteroPicking,
        /// Zotero › searching the library.
        ZoteroSearching,
        /// Zotero › nothing matches.
        ZoteroNoMatch,
        /// Zotero › Zotero's version and its local API.
        ZoteroVersion,
        /// Zotero › the local API is on.
        ZoteroApiOn,
        /// Zotero › the local API is off.
        ZoteroApiOff,
        /// Zotero › Zotero has no local API.
        ZoteroApiMissing,
        /// Zotero › Better BibTeX isn't there.
        ZoteroNoBetterBibtex,
        /// Zotero › Spectrum may keep collections.
        ZoteroAllowed,
        /// Zotero › Spectrum may not write yet.
        ZoteroNotAllowed,
        /// Zotero › looking for Zotero.
        ZoteroLooking,
        /// Zotero › Zotero is running.
        ZoteroOpen,
        /// Zotero › Zotero isn't running.
        ZoteroNotOpen,
        /// A notice: a citation from Zotero couldn't be added (Insert › Citation from Zotero).
        ZoteroCouldntAdd,
        /// …: Zotero gave nothing.
        ZoteroNoEntry,
        /// Zotero › check Zotero again.
        ZoteroCheckAgain,
        /// Zotero › ask Zotero to allow Spectrum.
        ZoteroAllow,
        /// Zotero › Better BibTeX's picker.
        ZoteroCiteFrom,
        /// Zotero › sync the project's collection.
        ZoteroSync,
        ZoteroSyncFailed,
        /// Zotero › forget Zotero's key.
        ZoteroDisconnect,
        /// References › the resolve box's placeholder.
        RefInputPlaceholder,
        /// References › what changing the standard would do.
        RefOnStandardChange,
        /// References › what the last change did.
        RefLastStandardChange,
        /// References › a document on its own style.
        RefOwnStyle,
        /// References › status while resolving.
        RefLookingUp,
        /// References › the .bib already has the reference.
        RefAlreadyHas,
        /// References › added to a .bib the main file doesn't include.
        RefAddedNotIncluded,
        /// References › the author field's label.
        RefAuthorsLabel,
        /// References › the default standard's name.
        RefDefaultStandard,
        /// References › no quick model set.
        RefNoModel,
        /// References › the Assistant tag.
        RefTabAssistant,
        /// References › the References Helper tag.
        RefTabHelper,
        /// References › the quick model's label.
        RefQuickModel,
        /// References › Auto-insert \cite.
        RefAutoInsert,
        /// References › Auto-insert is on.
        RefOn,
        /// References › Auto-insert is off.
        RefOff,
        /// References › close the helper.
        RefClose,
        /// References › the document's style isn't a standard.
        RefNowStyle,
        /// References › a standard BibTeX can't write.
        RefNeedsBiblatex,
        /// References › the STANDARD band's label.
        RefStandardLabel,
        /// References › what switching the standard does, around the code word.
        RefAutoRewrites,
        /// References › BibLaTeX or BibTeX.
        RefWritesWith,
        /// References › a standard change that changes nothing.
        RefNothingToChange,
        /// References › the resolve box's heading.
        RefResolveHeading,
        /// References › Resolve while resolving.
        RefResolving,
        /// References › resolve what's pasted.
        RefResolve,
        /// References › start an entry by hand.
        RefNewEntry,
        /// References › what resolving does, with the model and the .bib as code words.
        RefChecksNote,
        /// References › the .bib named in the note when the project has none.
        RefDefaultBib,
        /// References › the samples' label.
        RefTryInput,
        /// References › a sample input.
        RefSampleIsbn,
        /// References › a sample input.
        RefSampleApa,
        /// References › a sample input.
        RefSampleManual,
        /// References › a sample input.
        RefSampleBibtex,
        /// References › a reference added.
        RefAddedLine,
        /// References › a reference already in the .bib.
        RefAlreadyIn,
        /// References › pick one of several matches.
        RefWhich,
        /// References › a lookup that failed, with why.
        RefNotFoundLine,
        /// References › nothing found.
        RefNotFound,
        /// References › a book's editions menu.
        RefEditions,
        /// References › a draft ready to add.
        RefNewBadge,
        /// References › a draft made by hand.
        RefSourceManual,
        /// References › a draft not found online.
        RefNotFoundOnline,
        /// References › where a draft came from (the project's .bib).
        RefFrom,
        /// References › where a draft was found.
        RefFoundOn,
        /// References › no cite locator.
        RefLocatorNone,
        /// References › a cite locator.
        RefLocatorPage,
        /// References › a cite locator.
        RefLocatorPages,
        /// References › a cite locator.
        RefLocatorChapter,
        /// References › a cite locator.
        RefLocatorSection,
        /// References › the cite locator's label.
        RefCiteLocator,
        /// References › add the draft and cite it.
        RefAddToCite,
        /// References › add the draft.
        RefAddTo,
        /// References › the quick types' label.
        RefType,
        /// References › hide the fields.
        RefFieldsOpen,
        /// References › show the fields.
        RefEditFields,
        /// References › copy the entry.
        RefCopy,
        /// References › no drafts yet.
        RefEmpty,
        /// References › keys added with nowhere to cite them (title).
        RefAdded,
        /// References › keys added with nowhere to cite them.
        RefOpenDocToCite,
        /// References › no main document to set up.
        RefNoMainTitle,
        /// References › no main document to set up: what to do.
        RefNoMainBody,
        /// References › the citation standard changed.
        RefStandardSet,
        /// References › an entry type.
        RefTypeArticle,
        /// References › an entry type.
        RefTypeInproceedings,
        /// References › an entry type.
        RefTypeBook,
        /// References › an entry type.
        RefTypeInbook,
        /// References › an entry type.
        RefTypeIncollection,
        /// References › an entry type.
        RefTypeManual,
        /// References › an entry type.
        RefTypeSoftware,
        /// References › an entry type.
        RefTypeOnline,
        /// References › an entry type.
        RefTypeReport,
        /// References › an entry type.
        RefTypeThesis,
        /// References › an entry type.
        RefTypeMisc,
        /// References › a field's label.
        RefFieldEditor,
        /// References › a field's label.
        RefFieldTitle,
        /// References › a field's label.
        RefFieldJournal,
        /// References › a field's label.
        RefFieldBooktitle,
        /// References › a field's label.
        RefFieldChapter,
        /// References › a field's label.
        RefFieldEdition,
        /// References › a field's label.
        RefFieldVersion,
        /// References › a field's label.
        RefFieldKind,
        /// References › a field's label.
        RefFieldYear,
        /// References › a field's label.
        RefFieldDate,
        /// References › a field's label.
        RefFieldOrganisation,
        /// References › a field's label.
        RefFieldVolume,
        /// References › a field's label.
        RefFieldNumber,
        /// References › a field's label.
        RefFieldSeries,
        /// References › a field's label.
        RefFieldPages,
        /// References › a field's label.
        RefFieldPublisher,
        /// References › a field's label.
        RefFieldInstitution,
        /// References › a field's label.
        RefFieldSchool,
        /// References › a field's label.
        RefFieldPlace,
        /// References › a field's label.
        RefFieldHowPublished,
        /// References › a field's label.
        RefFieldUrl,
        /// References › a field's label.
        RefFieldAccessed,
        /// References › a field's label.
        RefFieldNote,
        // ── end group A ──

        // ── group B: Insights, To-dos, Checkpoints and Versions ──
        /// Insights' title bar.
        InsightsTitle,
        /// Insights' title: the open to-dos.
        InsightsOpenCount,
        /// Insights' Overview tab.
        InsightsTabOverview,
        /// Insights' Headings tab and tile.
        InsightsTabHeadings,
        /// Insights' Figures tab and tile.
        InsightsTabFigures,
        /// Insights' Tables tab and tile.
        InsightsTabTables,
        /// Insights' Equations tab and tile.
        InsightsTabEquations,
        /// Insights' Labels tab and tile.
        InsightsTabLabels,
        /// Insights' Citations tab and tile.
        InsightsTabCitations,
        /// Insights' empty Headings tab.
        InsightsNoHeadings,
        /// Insights' empty Figures tab.
        InsightsNoFigures,
        /// Insights' empty Tables tab.
        InsightsNoTables,
        /// Insights' empty Equations tab.
        InsightsNoEquations,
        /// Insights' empty Labels tab.
        InsightsNoLabels,
        /// Insights' empty Citations tab.
        InsightsNothingCited,
        /// Insights' empty To-dos tab.
        InsightsNoTodos,
        /// Insights' problems: one reference to no label.
        InsightsProblemUnresolvedOne,
        /// Insights' problems: references to no label.
        InsightsProblemUnresolvedMany,
        /// Insights' problems: one citation not in the .bib.
        InsightsProblemMissingOne,
        /// Insights' problems: citations not in the .bib.
        InsightsProblemMissingMany,
        /// Insights' problems: one label defined twice.
        InsightsProblemTwiceOne,
        /// Insights' problems: labels defined twice.
        InsightsProblemTwiceMany,
        /// Insights' problems: one label never referred to.
        InsightsProblemUnusedOne,
        /// Insights' problems: labels never referred to.
        InsightsProblemUnusedMany,
        /// Insights' problems: between the items of a list.
        InsightsListJoin,
        /// Insights' problems: the list's last item.
        InsightsListLast,
        /// Insights' overview: the problems found.
        InsightsFound,
        /// Insights: why a LaTeX count is an estimate (Windows).
        InsightsEstimateWindows,
        /// Insights: why a LaTeX count is an estimate (macOS).
        InsightsEstimateMac,
        /// Insights: texcount failed.
        InsightsEstimateFailed,
        /// Insights: texcount failed (Windows, with the Perl hint).
        InsightsEstimateFailedWindows,
        /// Insights: why texcount failed, it ran too long.
        InsightsTexcountTimedOut,
        /// Insights: why texcount failed, a file it couldn't read.
        InsightsTexcountUnread,
        /// Insights: why texcount failed, when it said nothing.
        InsightsTexcountFailed,
        /// Insights' word note: texcount's count.
        InsightsCountedTexcount,
        /// Insights' word note: Tinymist's count.
        InsightsCountedTinymist,
        /// Insights' word note: Tinymist's count with CJK characters.
        InsightsCountedTinymistCjk,
        /// Insights' word note: a Typst estimate.
        InsightsEstimatedTypst,
        /// Insights' word note: Markdown's own count.
        InsightsCountedProse,
        /// Insights' Words tile and section.
        InsightsWords,
        /// Insights' Read time tile.
        InsightsReadMinutes,
        /// Insights' Read time tile label.
        InsightsReadTime,
        /// Insights' word detail.
        InsightsWordsInText,
        /// Insights' word detail.
        InsightsWordsInHeadings,
        /// Insights' word detail.
        InsightsWordsOutsideText,
        /// Insights' word detail.
        InsightsInlineMaths,
        /// Insights' word detail.
        InsightsDisplayedMaths,
        /// Insights' submission metadata section.
        InsightsSubmissionMetadata,
        /// Insights' Copy button.
        InsightsCopy,
        /// Insights: the notice after Copy.
        InsightsCopiedMetadata,
        /// Insights' metadata: the title.
        InsightsMetaTitle,
        /// Insights' metadata: the authors.
        InsightsMetaAuthors,
        /// Insights' metadata: the keywords.
        InsightsMetaKeywords,
        /// Insights' metadata: the date.
        InsightsMetaDate,
        /// Insights' metadata: no abstract.
        InsightsNoAbstract,
        /// Insights' Citations: a key not in the .bib.
        InsightsNotInBib,
        /// Insights' Citations: cited once.
        InsightsCitedOnce,
        /// Insights' Citations: cited n times.
        InsightsCitedTimes,
        /// Insights' lists: a float with no caption.
        InsightsNoCaption,
        /// Insights' lists: a row's page.
        InsightsPage,
        /// Insights' Labels: a label never referred to.
        InsightsFlagUnused,
        /// Insights' Labels: a label defined twice.
        InsightsFlagDuplicate,
        /// Insights' footer before a compile.
        InsightsCompileForNumbers,
        /// Insights' footer after a compile.
        InsightsNumbersFromCompile,
        /// Insights' footer: the source changed since.
        InsightsSourceChanged,
        /// Insights' Refresh button while counting.
        InsightsCounting,
        /// Insights' Refresh button.
        InsightsRefresh,
        /// Insights with no document.
        InsightsNoDocument,
        /// Insights while it reads.
        InsightsReading,
        /// To-dos: the add field's placeholder.
        TodoAddPlaceholder,
        /// To-dos: the add field's placeholder with a group chosen.
        TodoAddToGroup,
        /// To-dos: the search field's placeholder.
        TodoSearchPlaceholder,
        /// To-dos: the add-to-group menu's label.
        TodoChooseGroup,
        /// To-dos: the add-to-group menu's heading.
        TodoAddTo,
        /// To-dos: the add button's tooltip.
        TodoAddTip,
        /// To-dos: the Open filter.
        TodoShowOpen,
        /// To-dos: the Done filter.
        TodoShowDone,
        /// To-dos: the All filter.
        TodoShowAll,
        /// To-dos: the Undo toast after deleting one.
        TodoDeletedOne,
        /// To-dos: the Undo toast after deleting several.
        TodoDeletedMany,
        /// To-dos: moved within no group.
        TodoMovedPlace,
        /// To-dos: moved within a group.
        TodoMovedPlaceIn,
        /// To-dos: moved to another group.
        TodoMovedTo,
        /// To-dos: moved out of its group.
        TodoMovedToNoGroup,
        /// To-dos: a note field's placeholder.
        TodoNotePlaceholder,
        /// To-dos: the Add a to-do prompt's placeholder.
        TodoPlaceholder,
        /// To-dos: the group name field's placeholder.
        TodoGroupNamePlaceholder,
        /// To-dos: a group name already taken.
        TodoGroupExists,
        /// To-dos: a group name already taken, what to do.
        TodoChooseAnotherName,
        /// To-dos: the Undo toast after deleting a group.
        TodoGroupDeleted,
        /// To-dos: a failed save.
        TodoCouldntSave,
        /// To-dos: a failed delete.
        TodoCouldntDelete,
        /// To-dos: a failed add.
        TodoCouldntAdd,
        /// To-dos: a failed group change.
        TodoCouldntChangeGroups,
        /// To-dos: a tick's label.
        TodoMarkDone,
        /// To-dos: a ticked tick's label.
        TodoMarkNotDone,
        /// To-dos: a row's menu label.
        TodoActions,
        /// To-dos: a row's menu, Edit.
        TodoEdit,
        /// To-dos: a row's menu, and the PDF's Add a note prompt.
        TodoAddNote,
        /// To-dos: a row's menu, Send to agent.
        TodoSendToAgent,
        /// To-dos: row and group menus, Move up.
        TodoMoveUp,
        /// To-dos: row and group menus, Move down.
        TodoMoveDown,
        /// To-dos: a row's menu, the Move to heading.
        TodoMoveTo,
        /// To-dos: the no-group entry in menus.
        TodoNoGroup,
        /// To-dos: a row's menu and the notes confirm, Delete.
        TodoDelete,
        /// To-dos: a note's tooltip when shown whole.
        TodoShowLess,
        /// To-dos: a note's tooltip when clamped.
        TodoShowWholeNote,
        /// To-dos: a mark in the source's tooltip.
        TodoSourceTip,
        /// To-dos: a link to a page of the main PDF.
        TodoPage,
        /// To-dos: a link to a page of another PDF.
        TodoFilePage,
        /// To-dos: a group's menu label.
        TodoGroupActions,
        /// To-dos: a group's menu, Rename.
        TodoRename,
        /// To-dos: a group's menu, the Colour heading.
        TodoColour,
        /// To-dos: a group's menu, Delete group.
        TodoDeleteGroup,
        /// To-dos: the drop zone for no group.
        TodoDropNoGroup,
        /// To-dos: a group with nothing open.
        TodoNothingOpen,
        /// To-dos: an empty group.
        TodoNothingYet,
        /// To-dos: Clear done.
        TodoClearDone,
        /// To-dos: the starter groups card.
        TodoStarterGroups,
        /// To-dos: New group.
        TodoNewGroup,
        /// To-dos: the marks in the source section.
        TodoFromComments,
        /// To-dos: the marks in the source section's help.
        TodoFromCommentsHelp,
        /// To-dos: no to-dos at all.
        TodoEmptyNone,
        /// To-dos: a search that finds nothing.
        TodoEmptySearch,
        /// To-dos: nothing done yet.
        TodoEmptyDone,
        /// To-dos: nothing open.
        TodoEmptyAllDone,
        /// To-dos: a link to a line's words.
        TodoLinkLine,
        /// To-dos: a link to lines' words.
        TodoLinkLines,
        /// To-dos: a link whose words were removed.
        TodoLinkLineRemoved,
        /// To-dos: a link whose words were removed.
        TodoLinkLinesRemoved,
        /// To-dos: a link whose words changed.
        TodoLinkLineChanged,
        /// To-dos: a link whose words changed.
        TodoLinkLinesChanged,
        /// To-dos: a group colour.
        TodoHueRed,
        /// To-dos: a group colour.
        TodoHueOrange,
        /// To-dos: a group colour.
        TodoHueAmber,
        /// To-dos: a group colour.
        TodoHueYellow,
        /// To-dos: a group colour.
        TodoHueGreen,
        /// To-dos: a group colour.
        TodoHueMint,
        /// To-dos: a group colour.
        TodoHueTeal,
        /// To-dos: a group colour.
        TodoHueCyan,
        /// To-dos: a group colour.
        TodoHueBlue,
        /// To-dos: a group colour.
        TodoHueIndigo,
        /// To-dos: a group colour.
        TodoHuePurple,
        /// To-dos: the Add a to-do prompt's line.
        TodoWhereLine,
        /// To-dos: the Add a to-do prompt's lines.
        TodoWhereLines,
        /// To-dos: a link to a file not in the project.
        TodoCouldntOpenLine,
        /// To-dos: a link to a file not in the project, why.
        TodoNotProjectFile,
        /// To-dos: a link to a missing reference.
        TodoCouldntFindReference,
        /// To-dos: a link to a missing reference, why.
        TodoReferenceNotInProject,
        /// To-dos: the notice after the prompt adds one.
        TodoAdded,
        /// To-dos: the Add a to-do prompt's title.
        TodoAddATodo,
        /// To-dos: confirm clearing a PDF's one note.
        TodoDeleteNotesOne,
        /// To-dos: confirm clearing a PDF's notes.
        TodoDeleteNotesMany,
        /// To-dos: confirm clearing a PDF's notes, detail.
        TodoNotesRemoved,
        /// To-dos: the Undo toast after deleting a note.
        TodoDeletedNote,
        /// To-dos: the Undo toast after deleting notes.
        TodoDeletedNotes,
        /// To-dos: the prompt's Cancel.
        TodoCancel,
        /// To-dos: the prompt's Add.
        TodoAdd,
        /// To-dos: a PDF note's failed save.
        TodoCouldntSaveNote,
        /// To-dos: a PDF note's failed delete.
        TodoCouldntDeleteNote,
        /// Tools › Versions: Save checkpoint while saving.
        CheckpointSaving,
        /// Tools › Versions: Save checkpoint.
        CheckpointSave,
        /// Tools › Versions: the label field's placeholder.
        CheckpointLabelPlaceholder,
        /// Tools › Versions: a checkpoint's menu label.
        CheckpointActions,
        /// Tools › Versions: a checkpoint's menu.
        CheckpointCompareCurrent,
        /// Tools › Versions: a checkpoint's menu.
        CheckpointWhatChanged,
        /// Tools › Versions: a checkpoint's menu.
        CheckpointRestoreThis,
        /// Tools › Versions: a checkpoint's menu.
        CheckpointRename,
        /// Tools › Versions: a checkpoint's menu.
        CheckpointDeleteMenu,
        /// Tools › Versions: the clean-up menu.
        CheckpointCleanup,
        /// Tools › Versions: the clean-up menu.
        CheckpointOlderWeek,
        /// Tools › Versions: the clean-up menu.
        CheckpointOlderMonth,
        /// Tools › Versions: the clean-up menu.
        CheckpointOlderThreeMonths,
        /// Tools › Versions: the clean-up menu.
        CheckpointOlderYear,
        /// Tools › Versions: the clean-up question.
        CheckpointDeleteOlderWeek,
        /// Tools › Versions: the clean-up question.
        CheckpointDeleteOlderMonth,
        /// Tools › Versions: the clean-up question.
        CheckpointDeleteOlderThreeMonths,
        /// Tools › Versions: the clean-up question.
        CheckpointDeleteOlderYear,
        /// Tools › Versions: the clean-up found none.
        CheckpointNoneOlderWeek,
        /// Tools › Versions: the clean-up found none.
        CheckpointNoneOlderMonth,
        /// Tools › Versions: the clean-up found none.
        CheckpointNoneOlderThreeMonths,
        /// Tools › Versions: the clean-up found none.
        CheckpointNoneOlderYear,
        /// Tools › Versions: the clean-up question's detail.
        CheckpointDeleteOlderDetail,
        /// Tools › Versions: the clean-up failed.
        CheckpointCouldntDeleteMany,
        /// Tools › Versions: the clean-up deleted one.
        CheckpointDeletedOne,
        /// Tools › Versions: the clean-up deleted several.
        CheckpointDeletedMany,
        /// Tools › Versions: while the list reads.
        CheckpointReading,
        /// Tools › Versions: no checkpoints.
        CheckpointNone,
        /// Tools › Versions: the list's count.
        CheckpointCountOne,
        /// Tools › Versions: the list's count.
        CheckpointCountMany,
        /// Tools › Versions: the help line.
        CheckpointHelp,
        /// Tools › Versions: an unlabelled checkpoint's title.
        CheckpointFirst,
        /// Tools › Versions: an unlabelled checkpoint's title.
        CheckpointEdited,
        /// Tools › Versions: an unlabelled checkpoint's title.
        CheckpointUpdatedOne,
        /// Tools › Versions: an unlabelled checkpoint's title.
        CheckpointUpdatedMany,
        /// Tools › Versions: a checkpoint's reason badge.
        CheckpointBeforeAi,
        /// Tools › Versions: a checkpoint's reason badge.
        CheckpointBeforeRestore,
        /// Tools › Versions: a checkpoint's reason badge.
        CheckpointBeforeTemplate,
        /// Tools › Versions: a checkpoint's reason badge.
        CheckpointAfterCompile,
        /// Tools › Versions: the day headings, a chrono format.
        CheckpointDayFormat,
        /// Tools › Versions: a failed rename.
        CheckpointCouldntRename,
        /// Tools › Versions: Delete…'s question.
        CheckpointDeleteQuestion,
        /// Tools › Versions: Delete…'s detail.
        CheckpointDeleteDetail,
        /// Tools › Versions: the Delete buttons.
        CheckpointDelete,
        /// Tools › Versions: a failed delete.
        CheckpointCouldntDelete,
        /// Tools › Versions: Restore's question.
        CheckpointRestoreQuestion,
        /// Tools › Versions: Restore's detail.
        CheckpointRestoreDetail,
        /// Tools › Versions: the Restore buttons.
        CheckpointRestore,
        /// Tools › Versions: Restore this file's question.
        CheckpointRestoreFileQuestion,
        /// Tools › Versions: Restore this file's detail.
        CheckpointRestoreFileDetail,
        /// Tools › Versions: the compare sheet, no line differs.
        CheckpointSameText,
        /// Tools › Versions: the compare sheet's gap.
        CheckpointSameLineOne,
        /// Tools › Versions: the compare sheet's gap.
        CheckpointSameLines,
        /// Tools › Versions: the compare sheet, a file reading.
        CheckpointReadingFile,
        /// Tools › Versions: the compare sheet, a binary file.
        CheckpointBinary,
        /// Tools › Versions: the compare sheet, a file not kept.
        CheckpointUntracked,
        /// Tools › Versions: the compare sheet's status.
        CheckpointStatusAdded,
        /// Tools › Versions: the compare sheet's status.
        CheckpointStatusRemoved,
        /// Tools › Versions: the compare sheet's status.
        CheckpointStatusChanged,
        /// Tools › Versions: the compare sheet's status.
        CheckpointStatusNotTracked,
        /// Tools › Versions: the compare sheet, the current side.
        CheckpointCurrent,
        /// Tools › Versions: the compare sheet, the side before the first.
        CheckpointBefore,
        /// Tools › Versions: the compare sheet's Restore this file.
        CheckpointRestoreFile,
        /// Tools › Versions: the compare sheet's title.
        CheckpointCompareTitle,
        /// Tools › Versions: the What changed sheet's title.
        CheckpointChangesTitle,
        /// Tools › Versions: the compare sheet while it reads.
        CheckpointReadingOne,
        /// Tools › Versions: the compare sheet, nothing differs.
        CheckpointNoDifferences,
        /// Tools › Versions: the What changed sheet, nothing changed.
        CheckpointNoFileChanges,
        /// Tools › Versions: the compare sheet's Done.
        CheckpointDone,
        /// Tools › Versions: a compile's checkpoint failed.
        CheckpointCompileFailed,
        /// Tools › Versions: between left-out files' names.
        CheckpointNamesJoin,
        /// Tools › Versions: left-out files beyond the first three.
        CheckpointNamesMore,
        /// Tools › Versions: a compile's checkpoint left files out.
        CheckpointLeftOut,
        /// Tools › Versions: the pre-2.1 layout move moved one file.
        CheckpointMovedOne,
        /// Tools › Versions: the pre-2.1 layout move moved files.
        CheckpointMovedMany,
        /// Tools › Versions: Save checkpoint failed.
        CheckpointCouldntSave,
        /// Tools › Versions: Save checkpoint with nothing new.
        CheckpointNothingChanged,
        /// Tools › Versions: Save checkpoint with nothing new, a label typed.
        CheckpointNothingChangedTitle,
        /// Tools › Versions: Save checkpoint's toast.
        CheckpointSaved,
        /// Tools › Versions: Save checkpoint's toast, a file left out.
        CheckpointSavedSkippedOne,
        /// Tools › Versions: Save checkpoint's toast, files left out.
        CheckpointSavedSkippedMany,
        /// Tools › Versions: the toast's Name it.
        CheckpointNameIt,
        /// Tools › Versions: label the latest checkpoint instead.
        CheckpointLabelInstead,
        /// Tools › Versions: label the latest checkpoint instead, the button.
        CheckpointAddLabel,
        /// Tools › Versions: the latest checkpoint labelled.
        CheckpointLabelled,
        /// Tools › Versions: after a restore.
        CheckpointRestored,
        /// Tools › Versions: after a restore that kept files aside.
        CheckpointRestoredKept,
        /// Tools › Versions: a restored checkpoint, by number.
        CheckpointNumber,
        /// Tools › Versions: a failed restore.
        CheckpointCouldntRestore,
        // ── end group B ──

        // ── group C: Insert figure and table, Review ──
        /// Insert at cursor with nothing to insert: the notice's title.
        InsertNothingYet,
        /// Copy source on the Figure tab.
        InsertCopiedFigure,
        /// Copy source on the Table tab.
        InsertCopiedTable,
        /// The top bar's language chip when nothing needs a package.
        InsertNoPackages,
        /// The top bar's language chip with the packages it adds.
        InsertAutoPackages,
        /// The panel's Figure tab.
        InsertTabFigure,
        /// The panel's Table tab.
        InsertTabTable,
        /// The top bar's Copy source button.
        InsertCopySource,
        /// The top bar's Insert at cursor button.
        InsertAtCursor,
        /// The close button's tooltip.
        InsertCloseTip,
        /// The fold over the editable source.
        InsertGeneratedSource,
        /// Beside the source fold: the packages a table adds.
        InsertAutoAdds,
        /// Hides the options' key.
        InsertHideKey,
        /// Shows the options' key.
        InsertShowKey,
        /// Figure or Table with no document open.
        InsertNeedsDocument,
        /// The Caption field.
        InsertCaption,
        /// The Label field.
        InsertLabel,
        /// Under an empty Label: the label it gets.
        InsertAutomatic,
        /// The PLACEMENT box's heading.
        InsertPlacementHeading,
        /// Typst placement: in the text.
        InsertPlaceInText,
        /// Typst placement: top.
        InsertPlaceTop,
        /// Typst placement: bottom.
        InsertPlaceBottom,
        /// Typst placement: top or bottom.
        InsertPlaceTopOrBottom,
        /// The PLACEMENT box's tick.
        InsertSpanColumns,
        /// The key: a term.
        InsertKeyFiles,
        /// The key: what it means.
        InsertKeyFilesText,
        /// The key: a term.
        InsertKeyLayouts,
        /// The key: what it means.
        InsertKeyLayoutsText,
        /// The key: a term.
        InsertKeyLetters,
        /// The key: what it means.
        InsertKeyLettersText,
        /// The key: a term.
        InsertKeySeparate,
        /// The key: what it means.
        InsertKeySeparateText,
        /// The key: a term.
        InsertKeyTops,
        /// The key: what it means.
        InsertKeyTopsText,
        /// The key: a term.
        InsertKeySize,
        /// The key: what it means.
        InsertKeySizeText,
        /// The key: a term.
        InsertKeyCrop,
        /// The key: what it means.
        InsertKeyCropText,
        /// The key: a term.
        InsertKeyAlt,
        /// The key: what it means.
        InsertKeyAltText,
        /// The key: a term (a package's name).
        InsertKeyGraphicx,
        /// The key: what it means.
        InsertKeyGraphicxText,
        /// The key: a term.
        InsertKeyGrid,
        /// The key: what it means.
        InsertKeyGridText,
        /// The key: a term (an environment's name).
        InsertKeyTabular,
        /// The key: what it means.
        InsertKeyTabularText,
        /// The key: a term (an environment's name).
        InsertKeyTabularx,
        /// The key: what it means.
        InsertKeyTabularxText,
        /// The key: a term (an environment's name).
        InsertKeyXltabular,
        /// The key: what it means.
        InsertKeyXltabularText,
        /// The key: a term.
        InsertKeyAlign,
        /// The key: what it means.
        InsertKeyAlignText,
        /// The key: a term (a column type and its package).
        InsertKeySiunitx,
        /// The key: what it means.
        InsertKeySiunitxText,
        /// The key: a term.
        InsertKeyLines,
        /// The key: what it means.
        InsertKeyLinesText,
        /// The key: a term.
        InsertKeyMerged,
        /// The key: what it means.
        InsertKeyMergedText,
        /// The key: a term.
        InsertKeyShortRule,
        /// The key: what it means.
        InsertKeyShortRuleText,
        /// The key: a term.
        InsertKeyBreaks,
        /// The key: what it means.
        InsertKeyBreaksText,
        /// The key: a term.
        InsertKeyEscape,
        /// The key: what it means.
        InsertKeyEscapeText,
        /// The key: a term.
        InsertKeyPlacement,
        /// The key: what Placement means; `{letters}` is the list of letters and their meanings.
        InsertKeyPlacementText,
        /// One letter and its meaning in the Placement key.
        InsertKeyPlacementItem,
        /// Between two letters in the Placement key.
        InsertKeyPlacementSeparator,
        /// Placement letter H.
        InsertPlaceH,
        /// Placement letter h.
        InsertPlaceHere,
        /// Placement letter t.
        InsertPlaceT,
        /// Placement letter b.
        InsertPlaceB,
        /// Placement letter p.
        InsertPlaceP,
        /// Placement letter !.
        InsertPlaceBang,
        /// A Typst version that can't show a PDF image.
        FigurePdfRefused,
        /// The Caption field's placeholder.
        FigureCaptionHint,
        /// The Label field's placeholder.
        FigureLabelHint,
        /// The Alt text field's placeholder.
        FigureAltHint,
        /// A picked image's own caption field.
        FigurePanelCaptionHint,
        /// A picked image's own alt text field.
        FigurePanelAltHint,
        /// Nothing picked yet.
        FigureNeedsImage,
        /// A diagram with no picture beside it.
        FigureDiagramNotCompiled,
        /// Inserted one project image.
        FigureDoneOne,
        /// Inserted several project images.
        FigureDoneImages,
        /// Saved one new image and inserted it.
        FigureDoneSavedOne,
        /// Saved several new images and inserted them.
        FigureDoneSaved,
        /// The file dialog's button.
        FigureChoosePrompt,
        /// The drop zone while an image is read.
        FigureReading,
        /// The drop zone; `{paste}` is the paste shortcut.
        FigureDropHint,
        /// Under the drop zone; `{code}` is figures/ in code type.
        FigureSavedIn,
        /// A tile's kind: a new image.
        FigureTileNew,
        /// A layout chip.
        FigureLayoutSingle,
        /// A layout chip.
        FigureLayoutSub,
        /// A layout chip.
        FigureLayoutGrid,
        /// A layout chip.
        FigureLayoutSeparate,
        /// The tile picker's heading.
        FigureProjectHeading,
        /// How many tiles are picked.
        FigureSelected,
        /// The tile picker with nothing in it.
        FigureNoneInProject,
        /// The layouts box's heading.
        FigureMultiLayout,
        /// The layouts box's tick.
        FigureAlignTops,
        /// The grid's column count.
        FigureColumns,
        /// Sub-figures' letters tick.
        FigureLetters,
        /// The Alt text field's label.
        FigureAltField,
        /// Alt text filled in.
        FigureAltReady,
        /// Alt text missing in Typst.
        FigureAltNeeded,
        /// Alt text missing outside Typst.
        FigureAltUsedByTypst,
        /// The size mode: a share of the line.
        FigureSizeShare,
        /// The size mode: a width.
        FigureSizeWidth,
        /// The size mode: a height.
        FigureSizeHeight,
        /// The size mode: a scale.
        FigureSizeScale,
        /// The size menu: Share.
        FigureSizeShareItem,
        /// The size menu: Width.
        FigureSizeWidthItem,
        /// The size menu: Height.
        FigureSizeHeightItem,
        /// The size box's heading.
        FigureSizeCrop,
        /// The size box's tick.
        FigureFitBox,
        /// The size box's tick.
        FigureCropEdges,
        /// A crop edge.
        FigureTrimLeft,
        /// A crop edge.
        FigureTrimBottom,
        /// A crop edge.
        FigureTrimRight,
        /// A crop edge.
        FigureTrimTop,
        /// An image that couldn't be read.
        FigureImageUnreadable,
        /// A pasted image that couldn't be read.
        FigureImageUnreadableUnnamed,
        /// A file that isn't an image.
        FigureNotImage,
        /// A pasted thing that isn't an image.
        FigureNotImageUnnamed,
        /// A photo turned upright.
        FigureTurnedUpright,
        /// An image converted from its format.
        FigureConvertedFrom,
        /// An image converted.
        FigureConverted,
        /// An EPS image.
        FigureEps,
        /// An EPS image with the main file in a folder.
        FigureEpsDir,
        /// A file that couldn't be read.
        FigureCouldntRead,
        /// The table notes field's placeholder.
        TableNotesHint,
        /// The Caption field's placeholder.
        TableCaptionHint,
        /// The Label field's placeholder.
        TableLabelHint,
        /// Inserted a table.
        TableDone,
        /// The environment menu.
        TableEnvMenu,
        /// The chosen line preset.
        TablePreset,
        /// A line preset (a package's name).
        TablePresetBooktabs,
        /// A line preset.
        TablePresetGrid,
        /// A line preset.
        TablePresetMinimal,
        /// A line preset.
        TablePresetNone,
        /// The top bar's paste chip.
        TablePasteCsv,
        /// A column's alignment bar.
        TableColumn,
        /// The X column type, chosen.
        TableAlignFill,
        /// Adds a row.
        TableAddRow,
        /// Adds a column.
        TableAddCol,
        /// Removes a row.
        TableRemoveRow,
        /// Removes a column.
        TableRemoveCol,
        /// Merges right.
        TableMerge,
        /// Merges down.
        TableMergeDown,
        /// Unmerges.
        TableUnmerge,
        /// A short rule under the cell.
        TableShortRule,
        /// A line above the cell.
        TableLineAbove,
        /// A line below the cell.
        TableLineBelow,
        /// A line before the cell.
        TableLineBefore,
        /// A line after the cell.
        TableLineAfter,
        /// Line breaks in cells.
        TableLineBreak,
        /// Beside the grid's buttons.
        TableRuleHint,
        /// Paste CSV with nothing to paste.
        TablePasteHint,
        TableClipped,
        /// The Header row tick.
        TableHeaderRow,
        /// The escape tick.
        TableEscape,
        /// What the table becomes; `{code}` is #table in code type.
        TableOutputs,
        /// The Caption field's label; `{code}` is the style file.
        TableCaptionField,
        /// The Multi-page field.
        TableMultiPage,
        /// The Multi-page tick; `{code}` is xltabular.
        TableRepeatsHeader,
        /// The Table notes tick.
        TableNotes,
        /// The float tick.
        TableInFloat,
        /// A figure's images couldn't be saved.
        InsertFigureFailed,
        /// Packages for a main file with no \begin{document}; `{begin}` is that command.
        InsertNoBeginDocument,
        /// Packages added to the main file.
        InsertAddedPackages,
        /// The toolbar's Insert button and menu.
        InsertMenu,
        /// The Insert menu with no file open.
        InsertMenuNeedsFile,
        /// The Insert menu: Figure.
        InsertMenuFigure,
        /// The Insert menu: Table.
        InsertMenuTable,
        /// The Insert menu: Draw a diagram.
        InsertMenuDiagram,
        /// The Insert menu: Jyutping.
        InsertMenuJyutping,
        /// The Insert menu (LaTeX): \section.
        InsertSection,
        /// The Insert menu (LaTeX): \subsection.
        InsertSubsection,
        /// The Insert menu (LaTeX): \subsubsection.
        InsertSubsubsection,
        /// The Insert menu (LaTeX): a bulleted list.
        InsertItemize,
        /// The Insert menu (LaTeX): a numbered list.
        InsertEnumerate,
        /// The Insert menu (LaTeX): an equation.
        InsertEquation,
        /// The Insert menu (LaTeX): an algorithm.
        InsertAlgorithm,
        /// The Insert menu (LaTeX): a code listing.
        InsertCodeListing,
        /// The Insert menu: a citation.
        InsertCitation,
        /// The Insert menu: a cross-reference.
        InsertReference,
        /// The Insert menu: a footnote.
        InsertFootnote,
        /// The Insert menu: a comment.
        InsertComment,
        /// The Insert menu: a link.
        InsertLink,
        /// The Insert menu (Typst, Markdown): a heading.
        InsertHeading,
        /// The Insert menu (Typst, Markdown): emphasis.
        InsertEmphasis,
        /// The Insert menu (Typst, Markdown): strong emphasis.
        InsertStrong,
        /// The Insert menu (Typst, Markdown): a list.
        InsertList,
        /// The Insert menu (Typst, Markdown): inline maths.
        InsertMaths,
        /// The Insert menu (Typst, Markdown): display maths.
        InsertBlockMaths,
        /// The Insert menu (Markdown): a code block.
        InsertCodeBlock,
        /// Tools › Review's title.
        ReviewTitle,
        /// A row: Compile and layout.
        ReviewCompile,
        /// A row: References and assets.
        ReviewReferences,
        /// A row: Verify citations.
        ReviewVerify,
        /// A row: Privacy and blind review.
        ReviewPrivacy,
        /// A row: Submission readiness.
        ReviewSubmission,
        /// A row: Accessibility.
        ReviewAccessibility,
        /// A row: AI review.
        ReviewAi,
        /// A row's few words in brackets.
        ReviewBriefCompile,
        /// A row's few words in brackets.
        ReviewBriefReferencesLatex,
        /// A row's few words in brackets.
        ReviewBriefReferences,
        /// A row's few words in brackets.
        ReviewBriefVerify,
        /// A row's few words in brackets.
        ReviewBriefPrivacy,
        /// A row's few words in brackets.
        ReviewBriefSubmission,
        /// A row's few words in brackets.
        ReviewBriefAccessibility,
        /// A row's few words in brackets.
        ReviewBriefAi,
        /// What a row checks.
        ReviewAboutCompile,
        /// What a row checks.
        ReviewAboutReferences,
        /// What a row checks.
        ReviewAboutVerify,
        /// What a row checks.
        ReviewAboutPrivacy,
        /// What a row checks.
        ReviewAboutSubmission,
        /// What a row checks.
        ReviewAboutAccessibility,
        /// What a row checks.
        ReviewAboutAi,
        /// A tag naming what a row checks.
        ReviewTagTexErrors,
        /// A tag naming what a row checks.
        ReviewTagCompileErrors,
        /// A tag naming what a row checks.
        ReviewTagMargin,
        /// A tag naming what a row checks.
        ReviewTagUnresolved,
        /// A tag naming what a row checks.
        ReviewTagGlyphs,
        /// A tag naming what a row checks.
        ReviewTagPageSize,
        /// A tag naming what a row checks.
        ReviewTagEdge,
        /// A tag naming what a row checks (Typst's syntax).
        ReviewTagTypstCites,
        /// A tag naming what a row checks.
        ReviewTagDuplicateLabels,
        /// A tag naming what a row checks.
        ReviewTagBibFields,
        /// A tag naming what a row checks.
        ReviewTagTypstImages,
        /// A tag naming what a row checks.
        ReviewTagMarkdownCites,
        /// A tag naming what a row checks.
        ReviewTagImages,
        /// A tag naming what a row checks.
        ReviewTagFileLinks,
        /// A tag naming what a row checks.
        ReviewTagUndefined,
        /// A tag naming what a row checks.
        ReviewTagUnreferenced,
        /// A tag naming what a row checks.
        ReviewTagCrossref,
        /// A tag naming what a row checks.
        ReviewTagArxiv,
        /// A tag naming what a row checks.
        ReviewTagDetails,
        /// A tag naming what a row checks.
        ReviewTagRetractions,
        /// A tag naming what a row checks.
        ReviewTagKeys,
        /// A tag naming what a row checks.
        ReviewTagTodo,
        /// A tag naming what a row checks.
        ReviewTagMetadata,
        /// A tag naming what a row checks.
        ReviewTagLatexTodo,
        /// A tag naming what a row checks.
        ReviewTagHighlights,
        /// A tag naming what a row checks.
        ReviewTagFonts,
        /// A tag naming what a row checks.
        ReviewTagPdfVersion,
        /// A tag naming what a row checks.
        ReviewTagCase,
        /// A tag naming what a row checks.
        ReviewTagAbsolute,
        /// A tag naming what a row checks.
        ReviewTagBookmarks,
        /// A tag naming what a row checks.
        ReviewTagHeadings,
        /// A tag naming what a row checks.
        ReviewTagAbstract,
        /// A tag naming what a row checks.
        ReviewTagPdfTitle,
        /// A tag naming what a row checks.
        ReviewTagNoText,
        /// A tag naming what a row checks.
        ReviewTagLinks,
        /// A tag naming what a row checks.
        ReviewTagPdfTags,
        /// A tag naming what a row checks.
        ReviewTagLogic,
        /// A tag naming what a row checks.
        ReviewTagNotation,
        /// A tag naming what a row checks.
        ReviewTagCitationNeeded,
        /// A tag naming what a row checks.
        ReviewTagLines,
        /// A row's step: saving.
        ReviewSaving,
        /// A run stopped.
        ReviewStopped,
        /// A group stopped before its PDF checks.
        ReviewStoppedBeforePdf,
        /// A status count.
        ReviewErrorOne,
        /// A status count.
        ReviewErrorMany,
        /// A status count.
        ReviewWarningOne,
        /// A status count.
        ReviewWarningMany,
        /// A status count.
        ReviewNoteOne,
        /// A status count.
        ReviewNoteMany,
        /// A status count: the AI review's major points.
        ReviewMajorCount,
        /// A status count: the AI review's minor points.
        ReviewMinorCount,
        /// A row's status.
        ReviewNotChecked,
        /// Verify citations' status: retracted entries.
        ReviewCountRetracted,
        /// Verify citations' status: entries not found.
        ReviewCountNotFound,
        /// Verify citations' status: an entry that differs.
        ReviewCountDiffersOne,
        /// Verify citations' status: entries that differ.
        ReviewCountDiffersMany,
        /// Verify citations' status: entries not checked.
        ReviewCountNotChecked,
        /// Verify citations' status: entries found.
        ReviewCountFound,
        /// A row's status.
        ReviewPass,
        /// A row's status.
        ReviewFailed,
        /// A row's status.
        ReviewRunning,
        /// A row's status.
        ReviewNotRun,
        /// Verify citations' step.
        ReviewLookingUp,
        /// Verify citations failed.
        ReviewLookupFailed,
        /// The AI review's step.
        ReviewAiStep,
        /// The AI review's step in parts; `{part}` says which.
        ReviewAiPart,
        /// The AI review's request failed.
        ReviewRequestFailed,
        /// A row's step.
        ReviewReadingSource,
        /// A row's step.
        ReviewReadingPdf,
        /// A row's step.
        ReviewCompilingForPdf,
        /// A row's step.
        ReviewCompiling,
        /// The PDF checks after a stopped compile.
        ReviewCompileStopped,
        /// The project couldn't be read again.
        ReviewProjectUnreadable,
        /// Verify citations: an entry's status.
        ReviewRetracted,
        /// Verify citations: an entry's status.
        ReviewNotFound,
        /// Verify citations: an entry's status.
        ReviewDiffers,
        /// Verify citations: an entry's status.
        ReviewFound,
        /// A finding's severity.
        ReviewSeverityError,
        /// A finding's severity.
        ReviewSeverityWarning,
        /// A finding's severity.
        ReviewSeverityNote,
        /// An AI point's severity.
        ReviewSeverityMajor,
        /// An AI point's severity.
        ReviewSeverityMinor,
        /// The AI review's notes heading.
        ReviewSeverityNotes,
        /// The title bar with no document.
        ReviewNoDocument,
        /// Clears the results.
        ReviewReset,
        /// Stops the run.
        ReviewStop,
        /// Runs every row.
        ReviewRunAll,
        /// Runs one row.
        ReviewRun,
        /// The status line: when it last ran.
        ReviewLastRun,
        /// The status line: the source changed since.
        ReviewSourceChanged,
        /// Copies the report.
        ReviewCopyReport,
        /// The report copied.
        ReviewCopiedReport,
        /// Privacy's switch.
        ReviewDoubleBlind,
        /// Accessibility's switch.
        ReviewTagsOption,
        /// The AI review with no model.
        ReviewNeedsModel,
        /// Fixes one finding with AI.
        ReviewFixWithAi,
        /// Sends findings to the agent.
        ReviewSendToAgent,
        /// Dismisses a finding.
        ReviewDismiss,
        /// A finding's page.
        ReviewPage,
        /// The screen reader view.
        ReviewScreenReader,
        /// Fixes every finding with AI.
        ReviewFixAll,
        /// A group with nothing found.
        ReviewNoProblems,
        /// Verify citations: a field that differs.
        ReviewFieldDiffers,
        /// Verify citations: a retraction notice and where it came from.
        ReviewRetractionFrom,
        /// Verify citations: where the record was read.
        ReviewReadAt,
        /// Verify citations: one entry as it is.
        ReviewFoundOne,
        /// Verify citations: entries as they are.
        ReviewFoundMany,
        /// Verify citations with nothing to check.
        ReviewNoEntries,
        /// The AI review with nothing raised.
        ReviewNoPoints,
        /// An AI point: shows it in the PDF.
        ReviewShowInPdf,
        /// An AI point with no place.
        ReviewLocationNotFound,
        /// The AI review's report fold.
        ReviewReport,
        /// The report's strengths.
        ReviewStrengths,
        /// The report's limits.
        ReviewLimits,
        /// The screen reader view: a page with no text.
        ReviewReaderEmpty,
        /// The screen reader view's line.
        ReviewReaderIntro,
        /// The screen reader view: the page before.
        ReviewPrevious,
        /// The screen reader view: the page after.
        ReviewNext,
        /// Closes the screen reader view.
        ReviewDone,
        /// The screen reader view's page.
        ReviewPageOf,
        /// Shows a dismissed row again.
        ReviewRestoreOne,
        /// Shows dismissed rows again.
        ReviewRestoreMany,
        /// Review with no document.
        ReviewEmpty,
        // ── end group C ──

        // ── group D: GitHub and Git, Convert, Jyutping, grammar panel, Logs and Tools ──
        /// Tools panel: the Logs tab.
        ToolsTabLogs,
        /// Tools panel: the Review tab.
        ToolsTabReview,
        /// Tools panel: Close at the end of the tab bar.
        ToolsClose,
        /// Tools › Logs summary: a compile running with an engine.
        LogsCompilingWith,
        /// Tools › Logs summary: a compile running.
        LogsCompiling,
        /// Tools › Logs summary before the first compile.
        LogsNotCompiled,
        /// Tools › Logs summary: one error.
        LogsErrorsOne,
        /// Tools › Logs summary: errors other than one.
        LogsErrorsMany,
        /// Tools › Logs summary: one warning.
        LogsWarningsOne,
        /// Tools › Logs summary: warnings other than one.
        LogsWarningsMany,
        /// Tools › Logs summary: the errors and warnings counts together.
        LogsFound,
        /// Tools › Logs summary: the last compile succeeded.
        LogsCompiledWith,
        /// Tools › Logs summary: the last compile failed.
        LogsStoppedWithErrors,
        /// Tools › Logs summary: the compile was stopped.
        LogsCompileStopped,
        /// Tools › Logs summary: the compile timed out.
        LogsCompileTimedOut,
        /// Tools › Logs status line while a compile starts.
        LogsStarting,
        /// Tools › Logs: the errors group's heading.
        LogsGroupErrors,
        /// Tools › Logs: the warnings group's heading.
        LogsGroupWarnings,
        /// Tools › Logs: the bad boxes group's heading.
        LogsGroupBoxes,
        /// Tools › Logs: a row's kind, an error.
        LogsLabelError,
        /// Tools › Logs: a row's kind, a warning.
        LogsLabelWarning,
        /// Tools › Logs: a row's kind, a bad box.
        LogsLabelBox,
        /// Tools › Logs: a row's place when the log names no file.
        LogsLine,
        /// Tools › Logs: a row's Fix with AI link.
        LogsFixWithAi,
        /// Tools › Logs: the All filter with its count.
        LogsFilterAll,
        /// Tools › Logs: the Errors filter with its count.
        LogsFilterErrors,
        /// Tools › Logs: the Warnings filter with its count.
        LogsFilterWarnings,
        /// Tools › Logs: the Boxes filter with its count.
        LogsFilterBoxes,
        /// Tools › Logs: Fix all with AI.
        LogsFixAllWithAi,
        /// Tools › Logs: switch between interpreted and original engine errors.
        LogsOriginal,
        /// Tools › Logs: the Full log switch.
        LogsFullLog,
        /// Tools › Logs: the full log before any compile.
        LogsRawEmpty,
        /// Tools › Logs: the list while compiling.
        LogsEmptyCompiling,
        /// Tools › Logs: the list before any compile.
        LogsEmptyNever,
        /// Tools › Logs: a clean compile.
        LogsEmptyClean,
        /// Tools › Logs: the filter matches nothing.
        LogsEmptyFiltered,
        /// Tools › Logs and over the PDF: Tectonic needs Biber.
        LogsBiberNeeded,
        /// Tools › Logs: Biber downloading.
        LogsBiberDownloading,
        /// Tools › Logs: download Biber and compile again.
        LogsBiberDownload,
        /// Grammar panel: its title.
        GrammarTitle,
        /// Grammar panel: the file when it has no name yet.
        GrammarThisFile,
        /// Grammar panel: Check again (button and tooltip).
        GrammarCheckAgain,
        /// Grammar panel: the close button's tooltip.
        GrammarCloseShowPdf,
        /// Grammar panel: checking with LanguageTool.
        GrammarCheckingLanguageTool,
        /// Grammar panel: checking a file.
        GrammarCheckingFile,
        /// Grammar panel: cancel the LanguageTool check.
        GrammarCancel,
        /// Grammar panel: the check was cancelled.
        GrammarCancelled,
        /// Grammar panel: the open file can't be checked.
        GrammarUnsupported,
        /// Grammar panel: edited during the check.
        GrammarFileChanged,
        /// Grammar panel: nothing found.
        GrammarNoIssues,
        /// Grammar panel: the count badge, one issue.
        GrammarIssuesOne,
        /// Grammar panel: the count badge, issues other than one.
        GrammarIssuesMany,
        /// Grammar panel: a note's Open Settings button.
        GrammarOpenSettings,
        /// Grammar panel: a note's download button.
        GrammarDownloadLanguageTool,
        /// Grammar panel: a fix that can't be applied automatically.
        GrammarSuggested,
        /// Grammar panel: Ignore an issue.
        GrammarIgnore,
        /// Grammar panel: Ignore an issue's rule.
        GrammarIgnoreRule,
        /// Grammar panel: Ignore rule's tooltip.
        GrammarStopFlagging,
        /// Grammar panel footer: the style switch's label.
        GrammarIncludeStyle,
        /// Grammar panel footer: beside the style switch.
        GrammarStyleSuggestions,
        /// Grammar panel footer: the serial comma menu's label.
        GrammarSerialComma,
        /// Grammar panel footer: serial comma, flag it.
        GrammarOxfordFlag,
        /// Grammar panel footer: serial comma, require it.
        GrammarOxfordRequire,
        /// Grammar panel footer: serial comma, don't check.
        GrammarOxfordOff,
        /// Grammar notes: one paragraph.
        GrammarParagraphsOne,
        /// Grammar notes: paragraphs other than one.
        GrammarParagraphsMany,
        /// Grammar notes: a language with no checker.
        GrammarNoChecker,
        /// Grammar notes: LanguageTool is off.
        GrammarNeedsLanguageTool,
        /// Grammar notes: LanguageTool isn't downloaded.
        GrammarNotDownloaded,
        /// Grammar notes: LanguageTool stopped without saying why.
        GrammarStoppedEarly,
        /// Grammar notes: a language and what happened to its check.
        GrammarLanguageMessage,
        /// Grammar notes: how many parts a failed check got through.
        GrammarPartsChecked,
        /// Grammar notes: a cancelled LanguageTool check.
        GrammarCancelledParts,
        /// Grammar notes: Harper checked in LanguageTool's place.
        GrammarFallback,
        /// Grammar notes: Harper checked, LanguageTool off.
        GrammarFallbackOff,
        /// Grammar notes: Harper checked, LanguageTool not downloaded.
        GrammarFallbackNotDownloaded,
        /// Grammar panel: a fix that removes the text.
        GrammarFixRemove,
        /// Grammar panel: a fix that adds text.
        GrammarFixAdd,
        /// Grammar panel: a fix that replaces the text.
        GrammarFixReplace,
        /// Notice: LanguageTool downloading.
        GrammarDownloadingLanguageTool,
        /// Notice: where LanguageTool's download shows.
        GrammarDownloadingWhere,
        /// Notice: the ignored rule couldn't be saved.
        GrammarCouldntSave,
        /// Grammar issue kind.
        GrammarKindAgreement,
        /// Grammar issue kind.
        GrammarKindWordBoundary,
        /// Grammar issue kind.
        GrammarKindCapitalisation,
        /// Grammar issue kind.
        GrammarKindWordChoice,
        /// Grammar issue kind.
        GrammarKindClarity,
        /// Grammar issue kind.
        GrammarKindFormatting,
        /// Grammar issue kind.
        GrammarKindGrammar,
        /// Grammar issue kind.
        GrammarKindNonstandard,
        /// Grammar issue kind.
        GrammarKindPunctuation,
        /// Grammar issue kind.
        GrammarKindReadability,
        /// Grammar issue kind.
        GrammarKindRedundancy,
        /// Grammar issue kind.
        GrammarKindRegionalWord,
        /// Grammar issue kind.
        GrammarKindRepetition,
        /// Grammar issue kind.
        GrammarKindSpelling,
        /// Grammar issue kind.
        GrammarKindStyle,
        /// Grammar issue kind.
        GrammarKindTypo,
        /// Grammar issue kind.
        GrammarKindUsage,
        /// Grammar issue kind.
        GrammarKindWordOrder,
        /// A project menu: convert a LaTeX project to Typst.
        ConvertMenuToTypst,
        /// A project menu: convert a Typst project to LaTeX.
        ConvertMenuToLatex,
        /// Convert sheet checks: the new project compiles.
        ConvertCompiles,
        /// Convert sheet checks: the first compile error.
        ConvertNotCompiling,
        /// Convert sheet checks: in place of an unnamed compile error.
        ConvertSeeLogs,
        /// Convert sheet checks.
        ConvertNoLabels,
        /// Convert sheet checks.
        ConvertLabelsKept,
        /// Convert sheet checks: cross-references.
        ConvertNoReferences,
        /// Convert sheet checks: cross-references.
        ConvertReferencesKept,
        /// Convert sheet checks.
        ConvertNoCitations,
        /// Convert sheet checks.
        ConvertCitationsKept,
        /// Convert sheet checks: one numbered equation.
        ConvertEquationsOne,
        /// Convert sheet checks: numbered equations other than one.
        ConvertEquationsMany,
        /// Convert sheet checks: the equations count changed.
        ConvertEquationsAfter,
        /// Convert sheet checks: a count that couldn't be read.
        ConvertUnknown,
        /// Convert sheet checks: no figures, tables or the like.
        ConvertNoFloats,
        /// Convert sheet checks: between float counts.
        ConvertListSeparator,
        /// Convert sheet checks: a float kind's count changed.
        ConvertFloatsBeforeAfter,
        /// Convert sheet checks.
        ConvertFigureOne,
        /// Convert sheet checks.
        ConvertFigureMany,
        /// Convert sheet checks: the kind, before a colon.
        ConvertFigures,
        /// Convert sheet checks.
        ConvertSubfigureOne,
        /// Convert sheet checks.
        ConvertSubfigureMany,
        /// Convert sheet checks: the kind, before a colon.
        ConvertSubfigures,
        /// Convert sheet checks.
        ConvertTableOne,
        /// Convert sheet checks.
        ConvertTableMany,
        /// Convert sheet checks: the kind, before a colon.
        ConvertTables,
        /// Convert sheet checks: a code listing.
        ConvertListingOne,
        /// Convert sheet checks: code listings.
        ConvertListingMany,
        /// Convert sheet checks: the kind, before a colon.
        ConvertListings,
        /// Convert sheet checks.
        ConvertAlgorithmOne,
        /// Convert sheet checks.
        ConvertAlgorithmMany,
        /// Convert sheet checks: the kind, before a colon.
        ConvertAlgorithms,
        /// Convert sheet checks.
        ConvertTheoremOne,
        /// Convert sheet checks.
        ConvertTheoremMany,
        /// Convert sheet checks: the kind, before a colon.
        ConvertTheorems,
        /// Convert sheet checks: how much of the text came through.
        ConvertWords,
        /// Convert sheet checks: the words that didn't come through, a list.
        ConvertWordsLost,
        /// Convert sheet: an error before converting.
        ConvertFoldersUnknown,
        /// Convert sheet: an error before converting.
        ConvertNoEngines,
        /// Toast: a conversion finished after its sheet closed.
        ConvertMadeToast,
        /// Toast: the AI's edits were dropped with the sheet.
        ConvertEditsNotKept,
        /// Toast: a conversion failed after its sheet closed.
        ConvertCouldntMake,
        /// Convert sheet: its title when done.
        ConvertMadeTitle,
        /// Convert sheet: everything came through.
        ConvertDoneAll,
        /// Convert sheet: something didn't come through.
        ConvertDoneSome,
        /// Convert sheet's tidy line: one flagged part.
        ConvertFlaggedOne,
        /// Convert sheet's tidy line: flagged parts other than one.
        ConvertFlaggedMany,
        /// Convert sheet's tidy line.
        ConvertTidied,
        /// Convert sheet's tidy line: some parts stay as converted.
        ConvertTidiedSomeKept,
        /// Convert sheet's tidy line: some parts left for another time.
        ConvertTidiedSomeLeft,
        /// Convert sheet's tidy line: some kept, some left.
        ConvertTidiedKeptAndLeft,
        /// Convert sheet's tidy line: the run stopped.
        ConvertTidyStopped,
        /// Convert sheet's tidy line: edits to review.
        ConvertTidyReview,
        /// Convert sheet: Close.
        ConvertClose,
        /// Convert sheet: open the review of the AI's edits.
        ConvertReviewEdits,
        /// Convert sheet: open what it made.
        ConvertOpenNew,
        /// Convert sheet: its title before converting.
        ConvertAskTitle,
        /// Convert sheet: what converting does (to Typst).
        ConvertIntro,
        /// Convert sheet: what converting does (to LaTeX).
        ConvertIntroLatex,
        /// Convert sheet: Cancel.
        ConvertCancel,
        /// Convert sheet: the button while converting.
        ConvertConverting,
        /// Convert sheet: start converting.
        ConvertGo,
        /// Convert sheet: no pandoc.
        ConvertDownloadPandoc,
        /// Convert sheet: a step.
        ConvertStepReading,
        /// Convert sheet: a step.
        ConvertStepConverting,
        /// Convert sheet: a step.
        ConvertStepChecking,
        /// Convert sheet: a step with its count.
        ConvertStepPictures,
        /// Convert sheet: the AI tidying step with its count.
        ConvertStepTidying,
        /// Convert sheet: the tidy switch's badge.
        ConvertExperimental,
        /// Convert sheet: the AI tidying switch.
        ConvertTidySwitch,
        /// Convert sheet: what the AI tidying does.
        ConvertTidyHelp,
        /// Notice: a converted file was edited before the AI's edit was written.
        ConvertChangedSince,
        /// Notice: the AI's edit was skipped.
        ConvertEditLeftOut,
        /// Notice: a file couldn't be written.
        ConvertCouldntWrite,
        /// AI edits review: accept one edit.
        ConvertAccept,
        /// AI edits review: reject one edit.
        ConvertReject,
        /// AI edits review: what accepting does.
        ConvertReviewHelp,
        /// AI edits review.
        ConvertRejectAll,
        /// AI edits review.
        ConvertAcceptAll,
        /// AI edits review: close it.
        ConvertDone,
        /// AI edits review: its title.
        ConvertReviewTitle,
        /// Jyutping sheet: its title.
        JyutpingTitle,
        /// Jyutping sheet: the mode, off.
        JyutpingModeOff,
        /// Jyutping sheet: the mode, added when compiling.
        JyutpingModeAuto,
        /// Jyutping sheet: the mode, written in the .tex file.
        JyutpingModeManual,
        /// Jyutping sheet: mode Off.
        JyutpingOffHelp,
        /// Jyutping sheet: mode Apply when compiling.
        JyutpingAutoHelp,
        /// Jyutping sheet: rewrite the package lines in the preamble.
        JyutpingUpdatePreamble,
        /// Jyutping sheet: add the package to the preamble.
        JyutpingAddPreamble,
        /// Jyutping sheet: take the package out of the preamble.
        JyutpingRemovePreamble,
        /// Jyutping sheet: wrap the selection in a jyutpingscope.
        JyutpingWrapScope,
        /// Jyutping sheet: wrap the selection in the starred command.
        JyutpingWrapStar,
        /// Jyutping sheet: insert a jyutpingscope at the cursor.
        JyutpingInsertScope,
        /// Jyutping sheet: mode In the .tex file.
        JyutpingManualHelp,
        /// Jyutping sheet: a font for traditional characters.
        JyutpingFontTraditional,
        /// Jyutping sheet: a font for simplified characters.
        JyutpingFontSimplified,
        /// Jyutping sheet: pick a font not in the list.
        JyutpingOtherFont,
        /// Jyutping sheet: the font list couldn't be read.
        JyutpingFontsFailed,
        /// Jyutping sheet: the font list loading.
        JyutpingLoading,
        /// Jyutping sheet: the Chinese font row.
        JyutpingChineseFont,
        /// Jyutping sheet: under the Chinese font.
        JyutpingFontHelp,
        /// Jyutping sheet: the preview compiling.
        JyutpingCompiling,
        /// Jyutping sheet: the preview before it's drawn.
        JyutpingPreviewEmpty,
        /// Jyutping sheet: the preview row.
        JyutpingPreview,
        /// Jyutping sheet: the preview didn't compile.
        JyutpingPreviewFailed,
        /// Jyutping sheet: the preview failed without saying why.
        JyutpingPreviewDidntCompile,
        /// Jyutping sheet option.
        JyutpingSize,
        /// Jyutping sheet option help.
        JyutpingSizeHelp,
        /// Jyutping sheet option.
        JyutpingHeight,
        /// Jyutping sheet option help.
        JyutpingHeightHelp,
        /// Jyutping sheet option.
        JyutpingSpacing,
        /// Jyutping sheet option help.
        JyutpingSpacingHelp,
        /// Jyutping sheet option.
        JyutpingFont,
        /// Jyutping sheet option help.
        JyutpingFontOptionHelp,
        /// Jyutping sheet: the Jyutping font field's placeholder.
        JyutpingFontPlaceholder,
        /// Jyutping sheet option.
        JyutpingFormat,
        /// Jyutping sheet option help.
        JyutpingFormatHelp,
        /// Jyutping sheet option.
        JyutpingGuessed,
        /// Jyutping sheet option help.
        JyutpingGuessedHelp,
        /// Jyutping sheet: the options heading.
        JyutpingOptions,
        /// Jyutping sheet option.
        JyutpingCellWidth,
        /// Jyutping sheet: a choice, Auto.
        JyutpingAuto,
        /// Jyutping sheet: cell width, Natural.
        JyutpingNatural,
        /// Jyutping sheet: cell width, Fixed.
        JyutpingFixed,
        /// Jyutping sheet option help.
        JyutpingCellWidthHelp,
        /// Jyutping sheet option.
        JyutpingScript,
        /// Jyutping sheet: script, Simplified.
        JyutpingScriptSimplified,
        /// Jyutping sheet: script, Traditional.
        JyutpingScriptTraditional,
        /// Jyutping sheet option help.
        JyutpingScriptHelp,
        /// Jyutping sheet option.
        JyutpingLazy,
        /// Jyutping sheet: a choice, Off.
        JyutpingOff,
        /// Jyutping sheet: a choice, On.
        JyutpingOn,
        /// Jyutping sheet: lazy sounds, All.
        JyutpingAll,
        /// Jyutping sheet option help.
        JyutpingLazyHelp,
        /// Jyutping sheet option.
        JyutpingAlignment,
        /// Jyutping sheet: alignment, Justify.
        JyutpingJustify,
        /// Jyutping sheet: alignment, Left.
        JyutpingLeft,
        /// Jyutping sheet: alignment, Centre.
        JyutpingCentre,
        /// Jyutping sheet: alignment, Right.
        JyutpingRight,
        /// Jyutping sheet option help.
        JyutpingAlignmentHelp,
        /// Jyutping sheet option.
        JyutpingFancy,
        /// Jyutping sheet option help.
        JyutpingFancyHelp,
        /// Jyutping sheet option.
        JyutpingLineBreaks,
        /// Jyutping sheet option help.
        JyutpingLineBreaksHelp,
        /// Jyutping sheet option.
        JyutpingDebug,
        /// Jyutping sheet option help.
        JyutpingDebugHelp,
        /// Jyutping sheet: the package's version and where it's from, then the engine.
        JyutpingInfo,
        /// Jyutping sheet: the package comes from the user's folder.
        JyutpingFromFolder,
        /// Jyutping sheet: the package is Spectrum's own.
        JyutpingBuiltIn,
        /// Jyutping sheet: the package couldn't be found.
        JyutpingPackageMissing,
        /// Jyutping sheet: Spectrum's copy is missing.
        JyutpingCopyMissing,
        /// Jyutping sheet: reset every option.
        JyutpingReset,
        /// Jyutping sheet: close it.
        JyutpingDone,
        /// Notice: no document to add Jyutping to.
        JyutpingNoDocument,
        /// Notice: the preamble couldn't be changed.
        JyutpingCouldntChangePreamble,
        /// Logs: the compile with Jyutping needs XeLaTeX or LuaLaTeX.
        JyutpingEngineError,
        /// GitHub: one file.
        GitFilesOne,
        /// GitHub: files other than one.
        GitFilesMany,
        /// GitHub: one conflict.
        GitConflictsOne,
        /// GitHub: conflicts other than one.
        GitConflictsMany,
        /// GitHub: one commit.
        GitCommitsOne,
        /// GitHub: commits other than one.
        GitCommitsMany,
        /// Comparing a conflict copy: one unchanged line.
        GitLinesOne,
        /// Comparing a conflict copy: unchanged lines other than one.
        GitLinesMany,
        /// Notice: a pull brought nothing.
        GitUpToDate,
        /// Notice: what a pull brought.
        GitFromGitHub,
        /// Notice: what a pull brought, with one conflicted copy.
        GitFromGitHubOneCopy,
        /// Notice: what a pull brought, with conflicted copies.
        GitFromGitHubCopies,
        /// Notice: Sync finished, before what it brought.
        GitSyncedLead,
        /// Notice: Link finished, before what it brought.
        GitLinkedLead,
        /// GitHub: commits not on GitHub yet.
        GitToBackUp,
        /// GitHub: commits on GitHub not here yet.
        GitToPull,
        /// Question: link a project with its repository.
        GitLinkTitle,
        /// Question: what Link would bring.
        GitLinkBody,
        /// Question's button: Link.
        GitLink,
        /// Question: a pull would delete many files.
        GitDeleteFilesTitle,
        /// Question: why a pull would delete files.
        GitDeleteFilesBody,
        /// Question's button: Delete.
        GitDelete,
        /// Notice: personal files go to GitHub too.
        GitPersonalBackedUp,
        /// Notice: a backup finished.
        GitBackedUp,
        /// Notice: a backup left some files out.
        GitBackedUpLeavingOut,
        /// Notice: the project is a Git repository now.
        GitInitialised,
        /// Question: the project is in a sync app's folder.
        GitInSyncFolder,
        /// Question: the project is in a named sync app's folder.
        GitInSyncApp,
        /// Question: move the project out of the sync app's folder.
        GitMoveTitle,
        /// Question: what moving does.
        GitMoveBody,
        /// Question's button: move.
        GitMoveButton,
        /// Notice: the project was moved.
        GitMoved,
        /// Notice: the move failed.
        GitCouldntMove,
        /// Question: back the project up to a new repository.
        GitBackUpTitle,
        /// Question: what backing up does.
        GitBackUpBody,
        /// Question's button: Back up.
        GitBackUp,
        /// Tools › GitHub: open Settings › GitHub.
        GitSettingsButton,
        /// Tools › GitHub: a repository Spectrum won't touch.
        GitRefusal,
        /// Tools › GitHub: the project is in a sync app.
        GitInApp,
        /// Tools › GitHub: why a project in a sync app isn't backed up.
        GitSyncAppWarning,
        /// Tools › GitHub: move the project.
        GitMoveHere,
        /// Tools › GitHub: the last backup was a while ago.
        GitNotBackedUpSince,
        /// Tools › GitHub: never backed up.
        GitNotBackedUpYet,
        /// Tools › GitHub: signed out.
        GitKeepOnGitHub,
        /// Tools › GitHub: signed out.
        GitSignInFirst,
        /// Tools › GitHub: nothing to back up or pull.
        GitPanelUpToDate,
        /// Tools › GitHub: what a backup left out.
        GitNotOnGitHub,
        /// Tools › GitHub: when GitHub last changed.
        GitLastChange,
        /// Tools › GitHub: Sync.
        GitSync,
        /// Tools › GitHub: Pull.
        GitPull,
        /// Tools › GitHub: Back up with a label.
        GitBackUpEllipsis,
        /// Tools › GitHub: open the repository's page.
        GitOpenOnGitHub,
        /// Tools › GitHub: a shared repository.
        GitShared,
        /// Tools › GitHub: what stays off a shared repository.
        GitSharedBody,
        /// Tools › GitHub: back up personal files.
        GitBackThemUp,
        /// Tools › GitHub: leave personal files out.
        GitLeaveThemOut,
        /// Tools › GitHub: the project is on GitHub from another computer.
        GitLinkBodyPanel,
        /// Tools › GitHub: Link.
        GitLinkEllipsis,
        /// Tools › GitHub: the project is a copy of a repository.
        GitCopyOf,
        /// Tools › GitHub: back up to a new repository (button and title).
        GitBackUpToGitHub,
        /// Tools › GitHub: make a repository without GitHub.
        GitInitialiseOnly,
        /// Tools › GitHub: what Back up to GitHub does.
        GitCreateBody,
        /// Tools › GitHub: a repository on this computer only.
        GitOrLocal,
        /// Tools › GitHub: Initialise.
        GitInitialise,
        /// Tools › GitHub: a task running.
        GitSyncing,
        /// Tools › GitHub: a task running.
        GitPulling,
        /// Tools › GitHub: a task running.
        GitBackingUp,
        /// Tools › GitHub: a task running.
        GitLinking,
        /// Tools › GitHub: a task running.
        GitMoving,
        /// Tools › GitHub: a task running.
        GitWorking,
        /// Tools › GitHub: reading GitHub.
        GitChecking,
        /// Tools › GitHub: read again.
        GitCheckAgain,
        /// Tools › GitHub: reading the repository.
        GitReading,
        /// Tools › GitHub: what goes to GitHub and what stays.
        GitWhatGoes,
        /// Banner: a conflicted copy.
        GitConflictCopyOf,
        /// Banner: conflicted copies.
        GitConflictCopyOfMore,
        /// Notice: the copy couldn't take its original's place.
        GitCouldntUseCopy,
        /// Notice: GitHub couldn't be reached on opening.
        GitCouldntCheck,
        /// Question: use the conflicted copy.
        GitUseCopyTitle,
        /// Question: what using the copy does.
        GitUseCopyBody,
        /// Use this copy (question, banner and compare sheet).
        GitUseCopy,
        /// Notice: the copy took its original's place.
        GitCopyUsed,
        /// Notice: the copy was moved to the Bin (macOS).
        GitMovedToBin,
        /// Notice: the copy was moved to the Recycle Bin (Windows).
        GitMovedToRecycleBin,
        /// Question: delete the copy for good.
        GitDeleteCopyTitle,
        /// Question: the copy couldn't go to the Bin (macOS).
        GitBinFailed,
        /// Question: the copy couldn't go to the Recycle Bin (Windows).
        GitRecycleBinFailed,
        /// Notice: the copy couldn't be deleted.
        GitCouldntDeleteCopy,
        /// Banner: compare the copy with its original.
        GitCompare,
        /// Banner and compare sheet: delete the copy.
        GitDeleteCopy,
        /// Notice: can't move while compiling.
        GitCompiling,
        /// Back up… sheet: the label's placeholder.
        GitLabelPlaceholder,
        /// Compare sheet: unchanged lines between changes.
        GitLinesSame,
        /// Compare sheet: nothing differs.
        GitSameText,
        /// Back up… sheet.
        GitLabelHelp,
        /// GitHub sheets: Cancel.
        GitCancel,
        /// GitHub sheets: Close.
        GitClose,
        /// Compare sheet: its title.
        GitCompareTitle,
        // ── end group D ──
        /// The font menu, when the font set isn't one that is there.
        JyutpingFontNotFound,
        /// Under the preview, when the font lacks some of its characters.
        JyutpingMissingCharacters,
    }
}
