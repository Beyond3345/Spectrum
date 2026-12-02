//! The Assistant, the Agent and the local agents.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

crate::area! {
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
    }
}
