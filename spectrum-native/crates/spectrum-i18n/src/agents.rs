//! The Assistant, the Agent and the local agents.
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
        // The panels and words they share
        /// The Assistant panel's name.
        Assistant,
        /// The Agent panel's name.
        Agent,
        /// The local agents' tab.
        LocalAgents,
        /// A button that opens the changes to review.
        Review,
        /// A button that applies every change.
        ApplyAll,
        /// A button that applies one file or hunk.
        Apply,
        /// A button that rejects a change or a plan.
        Reject,
        /// A button that closes a card.
        Done,
        /// A button that puts the changes aside.
        NotNow,
        /// The composer's Stop.
        Stop,
        /// The composer's Send.
        Send,
        /// A run's status while it works.
        Working,
        /// A run's status while it starts.
        Starting,
        /// A run's status while it stops.
        Stopping,
        /// Between the names in a list of files.
        ListSeparator,
        /// After a list of files cut short.
        ListMore,
        /// A form's yes or no.
        Yes,
        /// A form's yes or no.
        No,
        /// A menu with nothing chosen yet.
        ChooseShort,
        /// A link to Settings › Agents.
        SettingsAgents,
        // Local agents tab
        /// A local agent's terminal command, in its transcript.
        LocalRan,
        /// A local agent's tool card with no title.
        ATool,
        /// The Direct mode chip and label.
        Direct,
        /// The Isolated mode chip and label.
        Isolated,
        /// Windows: Isolated's label for an agent that runs with the user's normal access.
        WorksOnCopy,
        /// The Isolated and Direct chips' tooltip.
        LocalModeTip,
        /// Windows: the mode label's tooltip, where Direct isn't offered.
        WindowsLimits,
        /// A local session that couldn't start.
        CouldNotStart,
        /// After allowing a host the agent was refused.
        HostAllowed,
        /// An empty local session, no agent picked.
        AskAgentForTask,
        /// An empty local session with its agent.
        AskNamedForTask,
        /// A local agent's question with no words.
        AgentNeedsInput,
        /// The Local agents tab with none set up: its heading.
        NoLocalAgent,
        /// The Local agents tab with none set up: its line.
        NoLocalAgentHelp,
        /// The Local agents tab with none set up: its button.
        SetUpAgents,
        /// The Local agents row: start over.
        NewSession,
        /// A local agent asks to run a step.
        AllowStep,
        /// A local agent asks to run a step with no name.
        AllowThisStep,
        /// A permission's answer with no name.
        Allow,
        /// A local agent's plan to approve.
        ApprovePlanAsk,
        /// A plan's answer.
        Approve,
        /// A host a local agent was refused.
        HostRefused,
        /// A refused host's answer.
        AllowIt,
        /// A local agent's question with no words.
        AgentAsksQuestion,
        /// A question's answer.
        Skip,
        /// A local agent's form with no words.
        AgentAsksDetails,
        /// A form's answer.
        Decline,
        /// A local session's changes: one file.
        OneFileChanged,
        /// A Direct session's changes: one file.
        OneFileChangedInProject,
        /// A local session's changes.
        FilesChanged,
        /// A Direct session's changes.
        FilesChangedInProject,
        /// A local agent's mode menu with nothing chosen.
        Mode,
        /// Under the composer when Direct is chosen.
        DirectHelp,
        // Local agents' forms
        /// A form field with no label.
        YourAnswer,
        /// A form's choice field that also takes words.
        ChooseOrType,
        /// A form that continues on a website.
        ContinueAtUrl,
        /// A website form's answer.
        ContinuedOnWebsite,
        /// A form's answer.
        Submit,
        // Threads and chats
        /// Opening a thread whose file name Spectrum didn't make.
        ThreadNameBad,
        /// Opening a thread whose file has gone.
        ThreadGone,
        /// Opening a thread whose file can't be read.
        ThreadUnreadable,
        /// An agent thread with no title, in the threads menu.
        UntitledThread,
        /// An Assistant chat with no title, in History.
        UntitledChat,
        /// Beside Continue: a run that stopped at its step limit.
        ResumeSteps,
        /// Beside Continue: an answer cut off.
        ResumeCut,
        /// Beside Continue: a run the user stopped.
        ResumeStopped,
        /// Beside Continue: a run that reached the token budget.
        ResumeBudget,
        /// Beside Continue: a run that stopped at a failed request.
        ResumeFailed,
        // Agent workspace
        /// A start-screen task.
        TaskLiteratureSweep,
        /// A start-screen task.
        TaskRelatedWork,
        /// A start-screen task.
        TaskCitationAudit,
        /// A start-screen task.
        TaskManuscriptReview,
        /// A start-screen task.
        TaskVerifyClaims,
        /// The header's status: the effort and the thread's cost so far.
        EffortStatus,
        /// The header's threads menu.
        Threads,
        /// The threads menu and the header's new-thread button.
        NewThread,
        /// A pre-2.0 Edit chat in the threads menu.
        EditChatTitle,
        /// The header's tab.
        SpectrumAgentTab,
        /// The header's tab.
        LocalAgentsTab,
        /// The header's lock: its tooltip.
        ProposesChanges,
        /// The header's PDF button.
        BackToPdf,
        /// The start screen's heading.
        StartHeading,
        /// The start screen: the project's name.
        WorkingOn,
        /// The user's message in a thread; the words before {text} are bold.
        YouSaid,
        /// Under a message with one picture.
        OnePicture,
        /// Under a message with pictures.
        Pictures,
        /// A folded thought.
        Thinking,
        /// A to-do the agent suggests.
        SuggestedTodo,
        /// A button that adds a suggestion.
        Add,
        /// A line the agent suggests remembering.
        RememberLine,
        /// A checkpoint in the thread; its label stays as saved.
        CheckpointRow,
        /// A checkpoint's button.
        Restore,
        /// Beside a run that ended early.
        Continue,
        /// The plan card's heading and the composer's Plan chip.
        Plan,
        /// The plan card's button.
        PlanToTodos,
        /// After applied changes break the build.
        BuildBroken,
        /// After applied changes break the build.
        FixWithAi,
        /// The agent's message box.
        AskPlaceholder,
        /// A question card's own-words box.
        AnswerPlaceholder,
        /// An effort level.
        EffortRecommended,
        /// An effort level.
        EffortFast,
        /// An effort level.
        EffortNone,
        /// An effort level.
        EffortMinimal,
        /// An effort level.
        EffortLow,
        /// An effort level.
        EffortMedium,
        /// An effort level.
        EffortHigh,
        /// An effort level.
        EffortXhigh,
        /// An effort level.
        EffortMax,
        /// A change that overlaps the user's own edits.
        OverlapsEdits,
        /// The composer's compile log chip.
        CompileLog,
        /// The composer's to-dos chip.
        OpenTodos,
        /// A picture with no name.
        Picture,
        /// A picture chip's ×.
        RemovePicture,
        /// The model and effort menu.
        ModelAndEffort,
        /// The model and effort menu's heading.
        ModelHeading,
        /// The model and effort menu's heading.
        EffortHeading,
        /// The model and effort menu's last item.
        ManageModels,
        /// The composer's Plan chip.
        PlanTip,
        /// The composer's picture button.
        AddPictures,
        /// The composer's picture button.
        AddPicturesTip,
        // The agent's usage row
        /// A time taken, under a minute.
        DurationSeconds,
        /// A time taken, under an hour.
        DurationMinutes,
        /// A time taken.
        DurationHours,
        /// A cost below the currency's smallest unit.
        Under,
        /// A count of tokens.
        Tokens,
        /// The usage chip: turns.
        OneTurn,
        /// The usage chip: turns.
        Turns,
        /// The usage chip: steps.
        OneStep,
        /// The usage chip: steps.
        Steps,
        /// The usage chip's tooltip row.
        TurnsRow,
        /// The usage chip's tooltip row.
        StepsRow,
        /// The usage chip's tooltip row.
        TimeWorking,
        /// The usage chip's tooltip row.
        AveragePerTurn,
        /// The usage chip's tooltip row.
        LastTurn,
        /// The usage chip's tooltip heading.
        ThreadStats,
        /// The tokens chip: the share read from the cache.
        CachePercent,
        /// The tokens chip's tooltip row.
        CacheHit,
        /// The tokens chip's tooltip row.
        UncachedInput,
        /// The tokens chip's tooltip row.
        CachedInput,
        /// The tokens chip's tooltip row.
        Output,
        /// The tokens chip: an estimated cost.
        Estimated,
        /// The tokens chip's tooltip row.
        CostReported,
        /// The tokens chip's tooltip row.
        EstimatedCost,
        /// The tokens chip's tooltip note.
        EstimateNote,
        /// The tokens chip's tooltip note, several currencies.
        EstimateNoteCurrencies,
        /// The tokens chip's tooltip note: no price.
        NoCost,
        /// The tokens chip's tooltip note: no price.
        NoCostThisModel,
        /// The tokens chip's tooltip heading.
        TokenUsage,
        /// The context chip's tooltip heading.
        ContextUsed,
        /// The context chip's tooltip row.
        InTheContext,
        /// The context chip's tooltip row.
        FreeSpace,
        /// The context chip's tooltip note.
        ContextNearlyFull,
        /// The context chip's tooltip note.
        ContextNote,
        // The Spectrum agent's transcript and cards
        /// A tool card's title.
        StepReadFile,
        /// A tool card's title: what it read.
        StepRead,
        /// A tool card's title.
        StepListFiles,
        /// A tool card's title: a folder.
        StepListFilesIn,
        /// A tool card's title.
        StepEditFile,
        /// A tool card's title: a file.
        StepEdit,
        /// A tool card's title.
        StepProposeChange,
        /// A tool card's title: a file.
        StepProposeChangeTo,
        /// A tool card's title.
        StepProposeDeleteFile,
        /// A tool card's title: a file.
        StepProposeDelete,
        /// A tool card's title.
        StepCompile,
        /// A tool card's title: the compile's first line.
        StepCompiled,
        /// A tool card's title.
        StepReadLog,
        /// A tool card's title.
        StepSearchProject,
        /// A tool card's title: the words.
        StepSearchProjectFor,
        /// A tool card's title.
        StepProjectMap,
        /// A tool card's title.
        StepBibEntries,
        /// A tool card's title.
        StepSearchBib,
        /// A tool card's title: the words.
        StepSearchBibFor,
        /// A tool card's title.
        StepSearchWeb,
        /// A tool card's title: the words.
        StepSearchWebFor,
        /// A tool card's title.
        StepSearchLiterature,
        /// A tool card's title: the words.
        StepSearchLiteratureFor,
        /// A tool card's title.
        StepGetBibtex,
        /// A tool card's title: the work.
        StepGetBibtexFor,
        /// A tool card's title.
        StepCheckReferences,
        /// A tool card's title.
        StepReadPaper,
        /// A tool card's title.
        StepRecordClaim,
        /// A tool card's title: where.
        StepRecordClaimAt,
        /// A tool card's title.
        StepLoadSkill,
        /// A tool card's title: the skill.
        StepLoadSkillNamed,
        /// A tool card's title.
        StepReadSkillFile,
        /// A tool card's title: the file.
        StepReadSkillFileNamed,
        /// A tool card's title.
        StepListTodos,
        /// A tool card's title.
        StepSuggestTodo,
        /// A tool card's title: the to-do.
        StepSuggestTodoNamed,
        /// A tool card's title.
        StepLookAtPage,
        /// A tool card's title.
        StepLookAtFigure,
        /// A tool card's title: a page or figure.
        StepLookAt,
        /// A notice where the user stopped a turn.
        YouStoppedHere,
        /// While the agent waits to try a busy provider again.
        RetryIn,
        /// While the agent tries a busy provider again.
        RetryNow,
        /// A turn stopped with nothing said.
        StoppedBeforeFinished,
        /// A turn that failed: the error follows.
        RequestFailed,
        /// A failed turn's error with no words.
        AiRequestFailed,
        /// A turn couldn't start.
        NoSettings,
        /// A turn couldn't start.
        ChooseModel,
        /// The plan card's heading.
        ReviewPlan,
        /// The plan card's button.
        ApproveAndRun,
        /// The plan card's button.
        ApproveEachFile,
        /// The plan card's button.
        EditAsText,
        /// The plan card's button.
        KeepPlanning,
        /// The question card's button.
        Answer,
        /// A button that closes a card unanswered.
        Cancel,
        /// The card before the next file.
        NextFileReady,
        /// The card's button: on to the next file.
        GoOn,
        /// The card's button.
        StopHere,
        /// Why a side of the comparison has no pages.
        DidNotCompile,
        /// Why the comparison has no pages.
        NoCompilersYet,
        /// The comparison's column.
        Before,
        /// The comparison's column.
        After,
        /// The comparison's column while it compiles.
        CompilingAsIs,
        /// The comparison's column.
        AsIsFailed,
        /// The comparison's column while it compiles.
        CompilingWithChanges,
        /// The comparison's column.
        WithChangesFailed,
        /// A queued message's button.
        SteerNow,
        /// A queued message's state.
        Steering,
        /// A queued message's state.
        Queued,
        /// A queued message's button.
        Remove,
        // Assistant chats
        /// A chat that couldn't be deleted.
        ChatNotDeleted,
        /// The Assistant's History menu.
        History,
        /// History's search with no match.
        NoMatchingChats,
        /// History with no chats.
        NoChatsYet,
        /// History's button.
        NewChat,
        /// A chat's × in History.
        DeleteChat,
        /// Deleting a chat: the question.
        DeleteChatAsk,
        /// Deleting a chat: the detail.
        DeleteChatDetail,
        /// Deleting a chat: the button.
        Delete,
        // Local sessions and their unfinished applies
        /// The Local agents row's past sessions menu.
        Sessions,
        /// After recovering an interrupted apply of one file.
        PutBackOne,
        /// After recovering an interrupted apply.
        PutBackMany,
        /// An interrupted apply of one file.
        ApplyInterruptedOne,
        /// An interrupted apply.
        ApplyInterruptedMany,
        /// An interrupted apply's button.
        RecoverOne,
        /// An interrupted apply's button.
        RecoverMany,
        /// An interrupted apply's button.
        KeepAsTheyAre,
        /// A list of files cut short: the first names and how many more.
        NamesAndMore,
        // Use from another agent
        /// Offering the tools failed.
        CouldNotOffer,
        /// The Local agents row's button.
        AnotherAgent,
        /// The Local agents row's button while the tools are offered.
        AnotherAgentOn,
        /// The button's tooltip while the tools are offered.
        ToolsOffered,
        /// The button's tooltip.
        UseToolsElsewhere,
        /// The card's heading.
        UseFromAnotherAgent,
        /// The card's line.
        OutsideHelp,
        /// The card's switch.
        OfferTools,
        /// The card's switch while it turns on.
        Offering,
        /// Under the card's switch.
        OfferHint,
        /// Copies a command.
        CopyCommand,
        /// The card's heading.
        CursorAndOthers,
        /// The card's line.
        McpEntryHint,
        /// Copies the configuration.
        CopyConfiguration,
        // Reviewing changes
        /// Where a change is: before the file's first line.
        AtTheTop,
        /// Where a change is: lines added after a line.
        AfterLine,
        /// Where a change is: one line.
        OneLine,
        /// Where a change is: several lines.
        LinesFromTo,
        /// The changes tray, before +added −removed.
        TrayOneFile,
        /// The changes tray, before +added −removed.
        TrayFiles,
        /// A local review's keys.
        LocalReviewKeys,
        /// The review's keys.
        ReviewKeys,
        /// A file's tag in the review.
        KindMoved,
        /// A file's tag in the review.
        KindNew,
        /// A file's tag in the review.
        KindChanged,
        /// A file's tag in the review: the agent would delete it.
        KindDelete,
        /// A binary file in a local review.
        Binary,
        /// A small binary file's size.
        Bytes,
        /// A deletion in the review (macOS).
        WouldDeleteBin,
        /// A deletion in the review (Windows).
        WouldDeleteRecycleBin,
        /// A deletion's button (macOS).
        MoveToBin,
        /// A deletion's button (Windows).
        MoveToRecycleBin,
        /// A deletion's button.
        KeepTheFile,
        /// A change of line endings (LF, CRLF).
        LineEndings,
        /// The review's heading.
        ReviewChanges,
        /// The review's switch back from the PDF comparison.
        Changes,
        /// The review's switch to the PDF comparison.
        PdfBeforeAfter,
        /// The review's button.
        RejectAll,
        /// A hunk being edited: apply the edit.
        ApplyEdit,
        /// A hunk that overlaps the user's edits.
        KeepMine,
        /// A hunk that overlaps the user's edits.
        UseTheAgents,
        /// A hunk that overlaps the user's edits.
        TakeBoth,
        /// A hunk's Edit.
        Edit,
        /// A hunk's Accept.
        Accept,
        /// A hunk that overlaps the user's edits.
        YouChangedToo,
        // Local agents' cards (spectrum-ai's agents::words, shown in Settings › Agents and the Local agents tab)
        /// Windows: a Node-based agent's notice.
        Unconfined,
        /// Windows: a session started with Direct, which isn't offered there.
        DirectFellBack,
        /// macOS's Terminal, where a sign-in command is run.
        TerminalApp,
        /// A time that can't be read.
        AgoSomeTime,
        /// A time under a minute ago.
        AgoJustNow,
        /// A time one minute ago.
        AgoMinute,
        /// A time minutes ago.
        AgoMinutes,
        /// A time one hour ago.
        AgoHour,
        /// A time hours ago.
        AgoHours,
        /// A time one day ago.
        AgoDay,
        /// A time days ago.
        AgoDays,
        /// What an agent's key is called, inside a sentence.
        KeyWordApiKey,
        /// What an agent's key is called when it's a token, inside a sentence.
        KeyWordToken,
        /// What the last Test found (after Last Test's colon).
        FoundReady,
        /// What the last Test found.
        FoundRefusedKey,
        /// What the last Test found.
        FoundRefusedLogin,
        /// What the last Test found: the sign-in methods it offered.
        FoundSignInMethods,
        /// What the last Test found.
        FoundSignIn,
        /// What the last Test found.
        FoundError,
        /// What the last Test found.
        FoundTimeout,
        /// What the last Test found.
        FoundExited,
        /// What the last Test found.
        FoundNotAcp,
        /// What the last Test found.
        FoundFailed,
        /// An agent's Last Test row.
        LastTest,
        /// An agent whose app is installed but not its CLI.
        AppWithoutAgent,
        /// A card's line.
        NoIsolation,
        /// A card's line.
        ChosenNotFound,
        /// A card's line: a program it needs.
        NeedsNotFound,
        /// A card's line.
        NotFoundHere,
        /// A card's line: the adapter's version installed and needed.
        InstalledNeeds,
        /// A card's line and next step.
        InstallAdapterLine,
        /// A ready card's line.
        VersionTested,
        /// A ready card's line.
        TestedAgo,
        /// A card's line.
        SessionOpenedTested,
        /// A card's line.
        SetUpNotTested,
        /// A card's line.
        RefusedKey,
        /// A card's line.
        RefusedLogin,
        /// A card's line.
        AskedSignIn,
        /// A card's line.
        FoundSignInCopyOrKey,
        /// A card's line.
        FoundAddKey,
        /// A planned agent's next step.
        StepPlanned,
        /// Windows: a next step.
        StepNativeExe,
        /// A next step: the chosen program has gone.
        StepChosenGone,
        /// A next step: a program it needs first; an install command may follow.
        StepInstallFirst,
        /// A next step: a program it needs first; an install command may follow.
        StepInstallFirstThenAdapter,
        /// A next step after the app-without-agent line.
        StepAppInstallIt,
        /// A next step.
        StepInstallCheck,
        /// A next step.
        StepUpdateAdapter,
        /// A next step.
        StepRefusedKey,
        /// A next step.
        StepRefusedLoginCommand,
        /// A next step.
        StepRefusedLogin,
        /// A next step.
        StepLoginFound,
        /// A next step.
        StepSignInThenTest,
        /// A next step.
        StepSignInApp,
        /// A next step.
        StepRunSignInOrKey,
        /// A next step.
        StepRunSignIn,
        /// A next step.
        StepAddKey,
        /// A next step.
        StepOpenedKeyOrLogin,
        /// A next step.
        StepOpenedKey,
        /// A next step.
        StepPressTest,
        /// A next step, for an agent that runs with the user's normal access (Windows, Node-based).
        StepPressTestStarts,
        /// A next step.
        StepTimeout,
        /// A next step.
        StepExited,
        /// An agent's error with no words.
        NoMessage,
        /// A next step: the agent's own error words follow the colon.
        StepAnsweredError,
        /// Ends an agent's error words that have no stop of their own.
        FullStop,
        /// A next step.
        StepNotAcp,
        /// A next step.
        StepKimiArchived,
        /// Where the program came from.
        SourceNotFound,
        /// Where the program came from.
        SourceChosen,
        /// Where the program came from.
        SourceSpectrum,
        /// Where the program came from.
        SourceApp,
        /// Where the program came from.
        SourceFoundAuto,
        /// Where the program came from: a folder.
        SourceFoundIn,
        /// The planned agent's card: why it can't be used yet.
        PlannedWorkBuddy,
        /// `OpenCode` 2's card on Windows: why it is off there.
        WindowsOpenCode,
        /// Qoder's card: why it is experimental.
        ExperimentalQoder,
        /// Pi's card: why it is experimental.
        ExperimentalPi,
        /// `ZCode`'s card: why it is experimental.
        ExperimentalZCode,
        /// A card's state chip and a group's heading.
        ChipPlanned,
        /// A card's state chip and a group's heading.
        ChipUnavailable,
        /// A card's state chip and a group's heading.
        ChipNotInstalled,
        /// A card's state chip.
        ChipUpdateNeeded,
        /// A card's state chip.
        ChipAdapterNeeded,
        /// A card's state chip.
        ChipReady,
        /// A card's state chip.
        ChipSessionOpened,
        /// A card's state chip.
        ChipSignInNeeded,
        /// A card's state chip.
        ChipTestFailed,
        /// A card's state chip.
        ChipNotTested,
        /// A group's heading.
        GroupSetUp,
        /// A group's heading.
        GroupFinish,
        /// A group's heading (Windows).
        GroupUnavailableWindows,
        /// How far Spectrum vouches for an agent.
        SupportSupported,
        /// How far Spectrum vouches for an agent.
        SupportUntested,
        /// What Supported means.
        SupportSupportedMeaning,
        /// What Untested means.
        SupportUntestedMeaning,
        // The workspace's agent and Assistant, the Assistant panel, instructions
        /// The agent's selection chip.
        SelectedLine,
        /// The agent's selection chip.
        SelectedLines,
        /// The Assistant's selection chip.
        SelectedNameLine,
        /// The Assistant's selection chip.
        SelectedNameLines,
        /// A notice.
        AddedTodo,
        /// A notice.
        AddedTodos,
        /// Asks before restoring a checkpoint.
        RestoreAsk,
        /// Asks before restoring a checkpoint.
        RestoreDetail,
        /// A notice.
        RestoredCheckpoint,
        /// A notice: a file the agent's change couldn't write.
        CouldNotWrite,
        /// A notice.
        AgentIsWorking,
        /// A notice's line.
        ReviewWhenFinished,
        /// A notice.
        PartChanged,
        /// A notice's line.
        AskAgain,
        /// The Assistant's effort word.
        EffortDefault,
        /// The Assistant's effort word.
        EffortMed,
        /// The Assistant panel's second tab.
        ReferencesHelper,
        /// Closes the panel.
        Close,
        Latest,
        EndSessionTitle,
        EndSessionBody,
        EndSession,
        CompareStale,
        CompileAgain,
        FieldRequired,
        FieldNumber,
        FieldWholeNumber,
        FieldOneOf,
        /// The Assistant's quick action menu.
        Translate,
        /// The Translate menu's heading.
        Scope,
        /// The Translate menu's item.
        ScopeSelection,
        /// The Translate menu's item.
        ScopeProject,
        /// A quick action.
        Polish,
        /// A quick action.
        Rewrite,
        /// A quick action.
        Restructure,
        /// A quick action.
        ExplainErrors,
        /// While the answer hasn't started.
        ThinkingNow,
        /// While the answer writes its changes.
        PreparingChanges,
        /// Under an answer that was cut short.
        CutOff,
        /// The Assistant's button.
        ContinueInAgent,
        /// The fix card's line.
        DoesNotBuild,
        /// The Assistant before a chat.
        AssistantEmpty,
        /// Under an answer's changes.
        ReviewSideBySide,
        /// The Assistant's message box.
        AssistantPlaceholder,
        /// The history's search box.
        SearchChats,
        /// The Assistant's error.
        OpenFileFirst,
        /// The Assistant's error.
        NoCompileLog,
        /// An answer stopped before it said anything.
        Stopped,
        /// Under an answer.
        NoChangesOffered,
        /// The Assistant's error.
        EmptyAnswer,
        /// Under an answer.
        PlacedOne,
        /// Under an answer.
        PlacedMany,
        /// Under an answer.
        UnplacedOne,
        /// Under an answer.
        UnplacedMany,
        /// Two sentences one after the other.
        TwoSentences,
        /// Under an answer.
        AlreadySettled,
        /// Under an answer.
        MovedOne,
        /// Under an answer.
        MovedMany,
        /// Asks before creating the instructions file.
        CreateFileAsk,
        /// Asks before creating the instructions file.
        CreateFileDetail,
        /// Creates the instructions file.
        Create,
        /// The persona chip with no persona.
        DefaultInstructions,
        /// The persona menu's item.
        EditPersonas,
        /// The AGENTS.md chip's tooltip.
        CreateAgentsMdTip,
        /// The Assistant's AGENTS.md chip's tooltip.
        AgentsMdInUseAssistant,
        /// The agent's AGENTS.md chip's tooltip.
        AgentsMdInUseAgent,
        /// The Assistant's AGENTS.md chip's tooltip.
        AgentsMdUnusedAssistant,
        /// The agent's AGENTS.md chip's tooltip.
        AgentsMdUnusedAgent,
        /// Approves AGENTS.md.
        UseIt,
        /// The skill chip's tooltip.
        SkillChipTip,
        /// The Memory chip's tooltip.
        MemoryTip,
        /// The Memory chip.
        Memory,
        /// The / menu with no skills.
        NoSkillsOn,
        /// The / menu with no match.
        NoSkillNamed,
        /// The Assistant's review bar, for a screen reader.
        ReviewBarLabel,
        /// The Assistant's review bar.
        OneChangeToReview,
        /// The Assistant's review bar.
        ChangesToReview,
        /// The review bar: what J K do.
        KeyMove,
        /// The review bar: what A does.
        KeyAccept,
        /// The review bar: what R does.
        KeyReject,
        /// The review bar: what E does.
        KeyEdit,
        /// An agent that reads a file.
        TheSpectrumAgent,
        /// Names joined: the last after “and”.
        ListAnd,
        /// The box for a new remembered line.
        MemoryPlaceholder,
        /// AGENTS.md's state.
        NoneYet,
        /// AGENTS.md's state.
        InUse,
        /// AGENTS.md's state.
        NotInUse,
        /// AGENTS.md's row.
        AgentsMdNoneHelp,
        /// AGENTS.md's row.
        AgentsMdInUseHelp,
        /// AGENTS.md's row.
        AgentsMdUnusedHelp,
        /// Opens AGENTS.md.
        Open,
        /// AGENTS.md is too long.
        OnlyFirstChars,
        /// The remembered lines' heading.
        RememberedHeading,
        /// Under the heading.
        MemoryHelp,
        /// Saves a remembered line.
        Save,
        /// The other agents' files' heading.
        OtherFilesHeading,
        /// Under the heading.
        NoOtherFiles,
        /// Under the heading.
        OtherFilesHelp,
        /// Under the heading, with files waiting.
        OtherFilesHelpWaiting,
        /// Leaves every file out.
        LeaveAllOut,
        /// Allows every file.
        AllowAll,
        /// A file's state.
        FileAllowed,
        /// A file's state.
        FileLeftOut,
        /// A file's state.
        FileNew,
        /// Which agents read a file.
        ReadBy,
        /// Leaves one file out.
        LeaveOut,
        /// While the sheet reads.
        Reading,
        /// The sheet's title.
        ProjectInstructions,
        /// A thread that couldn't be saved.
        ThreadTooLarge,
        /// A picture for the message that was left out.
        PictureLeftOut,
        /// Why a picture was left out.
        PictureUnreadable,
        /// Why a picture was left out.
        PicturesTooMany,
        /// In place of Add, once pressed.
        Added,
        /// The header while no cost is known.
        EffortOnly,
        /// A change whose text is in the file more than once.
        RepeatedOne,
        /// Changes whose text is in the file more than once.
        RepeatedMany,
    }
}
