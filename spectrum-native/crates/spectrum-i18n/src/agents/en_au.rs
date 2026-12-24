//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        // The panels and words they share
        Key::Assistant => "Assistant",
        Key::Agent => "Agent",
        Key::LocalAgents => "Local agents",
        Key::Review => "Review",
        Key::ApplyAll => "Apply all",
        Key::Apply => "Apply",
        Key::Reject => "Reject",
        Key::Done => "Done",
        Key::NotNow => "Not now",
        Key::Stop => "Stop",
        Key::Send => "Send",
        Key::Working => "Working…",
        Key::Starting => "Starting…",
        Key::Stopping => "Stopping…",
        Key::ListSeparator => ", ",
        Key::ListMore => ", …",
        Key::Yes => "Yes",
        Key::No => "No",
        Key::ChooseShort => "Choose",
        Key::SettingsAgents => "Settings › Agents",
        // Local agents tab
        Key::LocalRan => "Ran {command}",
        Key::ATool => "A tool",
        Key::Direct => "Direct",
        Key::Isolated => "Isolated",
        Key::WorksOnCopy => "Works on a copy",
        Key::LocalModeTip => {
            "Isolated: the agent works on a copy and you review its changes; instruction files you haven’t allowed (AGENTS.md, CLAUDE.md and the like) are left out of it. Direct: it edits your project, with a checkpoint saved before each task, and reads them there."
        }
        Key::WindowsLimits => {
            "On Windows, local agents work on a copy of the project and you apply the changes you want: Direct editing and Spectrum’s tools (compile, outline, bibliography) are Mac-only."
        }
        Key::CouldNotStart => "The agent couldn’t be started.",
        Key::HostAllowed => "Allowed. The agent can reach it from now on.",
        Key::AskAgentForTask => {
            "Ask the agent for a task. It works on an isolated copy of the project; you apply the changes you want."
        }
        Key::AskNamedForTask => {
            "Ask {name} for a task. It works on an isolated copy of the project; you apply the changes you want."
        }
        Key::AgentNeedsInput => "The agent needs your input.",
        Key::NoLocalAgent => "No local agent is set up yet",
        Key::NoLocalAgentHelp => {
            "Claude Code, Codex, Gemini CLI and the other agents on this computer work here, in an isolated copy of the project. Set one up in Settings › Agents."
        }
        Key::SetUpAgents => "Set up agents…",
        Key::NewSession => "New session",
        Key::AllowStep => "Allow: {step}?",
        Key::AllowThisStep => "Allow: this step?",
        Key::Allow => "Allow",
        Key::ApprovePlanAsk => "The agent asks you to approve its plan.",
        Key::Approve => "Approve",
        Key::HostRefused => "The agent was refused {host}: it isn’t on its list of hosts.",
        Key::AllowIt => "Allow it",
        Key::AgentAsksQuestion => "The agent asks a question.",
        Key::Skip => "Skip",
        Key::AgentAsksDetails => "The agent asks for details.",
        Key::Decline => "Decline",
        Key::OneFileChanged => "1 file changed: {files}",
        Key::OneFileChangedInProject => "1 file changed in your project: {files}",
        Key::FilesChanged => "{n} files changed: {files}",
        Key::FilesChangedInProject => "{n} files changed in your project: {files}",
        Key::Mode => "Mode",
        Key::DirectHelp => {
            "The agent can change your project straight away. A checkpoint is saved before each task. It reads AGENTS.md and the other instruction files there, which Isolated leaves out."
        }
        // Local agents' forms
        Key::YourAnswer => "Your answer",
        Key::ChooseOrType => "Choose, or type your own answer",
        Key::ContinueAtUrl => "Continue at {url}. Only go on if you trust this agent and website.",
        Key::ContinuedOnWebsite => "I continued on the website",
        Key::Submit => "Submit",
        // Threads and chats
        Key::ThreadNameBad => "That thread’s name isn’t one Spectrum makes.",
        Key::ThreadGone => "That thread isn’t there any more.",
        Key::ThreadUnreadable => "That thread’s file can’t be read.",
        Key::UntitledThread => "Untitled thread",
        Key::UntitledChat => "Untitled chat",
        Key::ResumeSteps => "The agent stopped at its limit of 25 steps.",
        Key::ResumeCut => "The answer was cut off by the model’s output limit.",
        Key::ResumeStopped => "You stopped the agent. What it had done is kept.",
        Key::ResumeBudget => {
            "The agent stopped at the thread’s token budget. What it had done is kept."
        }
        Key::ResumeFailed => "The run stopped at a failed request. What it had done is kept.",
        // Agent workspace
        Key::TaskLiteratureSweep => "Literature sweep",
        Key::TaskRelatedWork => "Related work",
        Key::TaskCitationAudit => "Citation audit",
        Key::TaskManuscriptReview => "Manuscript review",
        Key::TaskVerifyClaims => "Verify claims",
        Key::EffortStatus => "Effort: {effort} • ${cost}",
        Key::Threads => "Threads",
        Key::NewThread => "New thread",
        Key::EditChatTitle => "{title} (Edit chat)",
        Key::SpectrumAgentTab => "Spectrum Agent",
        Key::LocalAgentsTab => "Local Agents",
        Key::ProposesChanges => {
            "The Spectrum agent proposes changes: nothing is written until you apply it"
        }
        Key::BackToPdf => "Back to the PDF",
        Key::StartHeading => "What would you like to do today?",
        Key::WorkingOn => "Working on “{name}”",
        Key::YouSaid => "You: {text}",
        Key::OnePicture => "1 picture",
        Key::Pictures => "{n} pictures",
        Key::Thinking => "Thinking",
        Key::SuggestedTodo => "Suggested to-do: {text}",
        Key::Add => "Add",
        Key::RememberLine => "Remember for this project: {line}",
        Key::CheckpointRow => "Checkpoint {number} · {label}",
        Key::Restore => "Restore",
        Key::Continue => "Continue",
        Key::Plan => "Plan",
        Key::PlanToTodos => "Save open steps as to-dos",
        Key::BuildBroken => "The document doesn’t build after the applied changes.",
        Key::FixWithAi => "Fix with AI",
        Key::AskPlaceholder => "Ask the agent, or type /",
        Key::AnswerPlaceholder => "Or answer in your own words",
        Key::EffortRecommended => "Recommended",
        Key::EffortFast => "Fast",
        Key::EffortNone => "None",
        Key::EffortMinimal => "Minimal",
        Key::EffortLow => "Low",
        Key::EffortMedium => "Medium",
        Key::EffortHigh => "High",
        Key::EffortXhigh => "X-high",
        Key::EffortMax => "Max",
        Key::OverlapsEdits => "overlaps your edits",
        Key::CompileLog => "Compile log",
        Key::OpenTodos => "{n} open to-dos",
        Key::Picture => "Picture",
        Key::RemovePicture => "Remove picture",
        Key::ModelAndEffort => "Model and effort",
        Key::ModelHeading => "Model",
        Key::EffortHeading => "Effort",
        Key::ManageModels => "Manage models…",
        Key::PlanTip => "Plan before editing: the agent reads, then asks you to approve a plan",
        Key::AddPictures => "Add pictures",
        Key::AddPicturesTip => "Add pictures (up to 4), or paste or drop them here",
        // The agent's usage row
        Key::DurationSeconds => "{s} s",
        Key::DurationMinutes => "{m} min {s} s",
        Key::DurationHours => "{h} h {m} min",
        Key::Under => "under {price}",
        Key::Tokens => "{n} tok",
        Key::OneTurn => "{n} turn",
        Key::Turns => "{n} turns",
        Key::OneStep => "{n} step",
        Key::Steps => "{n} steps",
        Key::TurnsRow => "Turns",
        Key::StepsRow => "Steps (tool calls)",
        Key::TimeWorking => "Time working",
        Key::AveragePerTurn => "Average per turn",
        Key::LastTurn => "Last turn",
        Key::ThreadStats => "Thread statistics",
        Key::CachePercent => "Cache {percent}%",
        Key::CacheHit => "Cache hit",
        Key::UncachedInput => "Uncached input",
        Key::CachedInput => "Cached input",
        Key::Output => "Output",
        Key::Estimated => "est. {amount}",
        Key::CostReported => "Cost, as the provider reports it",
        Key::EstimatedCost => "Estimated cost ({currency})",
        Key::EstimateNote => {
            "Estimated at your prices in Settings › Models, or models.dev’s in US dollars where you set none. The provider’s bill may differ."
        }
        Key::EstimateNoteCurrencies => {
            "Estimated at your prices in Settings › Models, or models.dev’s in US dollars where you set none, in the currency of each price and not added together. The provider’s bill may differ."
        }
        Key::NoCost => {
            "No cost is shown: set a price for {model} in Settings › Models to see an estimate."
        }
        Key::NoCostThisModel => {
            "No cost is shown: set a price for this model in Settings › Models to see an estimate."
        }
        Key::TokenUsage => "Token usage",
        Key::ContextUsed => "{percent}% of context used",
        Key::InTheContext => "In the context",
        Key::FreeSpace => "Free space",
        Key::ContextNearlyFull => "Nearly full: start a new thread for the next task.",
        Key::ContextNote => {
            "At the last turn’s last model call, of the window models.dev gives for the model."
        }
        // The Spectrum agent's transcript and cards
        Key::StepReadFile => "Read a file",
        Key::StepRead => "Read “{about}”",
        Key::StepListFiles => "List the project’s files",
        Key::StepListFilesIn => "List the files in “{about}”",
        Key::StepEditFile => "Edit a file",
        Key::StepEdit => "Edit “{about}”",
        Key::StepProposeChange => "Propose a change",
        Key::StepProposeChangeTo => "Propose a change to “{about}”",
        Key::StepProposeDeleteFile => "Propose deleting a file",
        Key::StepProposeDelete => "Propose deleting “{about}”",
        Key::StepCompile => "Compile the draft",
        Key::StepCompiled => "Compiled the draft: {line}",
        Key::StepReadLog => "Read the compile log",
        Key::StepSearchProject => "Search the project",
        Key::StepSearchProjectFor => "Search the project for “{about}”",
        Key::StepProjectMap => "Read the project’s map",
        Key::StepBibEntries => "List the bibliography",
        Key::StepSearchBib => "Search the bibliography",
        Key::StepSearchBibFor => "Search the bibliography for “{about}”",
        Key::StepSearchWeb => "Search the web",
        Key::StepSearchWebFor => "Search the web for “{about}”",
        Key::StepSearchLiterature => "Search the literature",
        Key::StepSearchLiteratureFor => "Search the literature for “{about}”",
        Key::StepGetBibtex => "Get BibTeX",
        Key::StepGetBibtexFor => "Get BibTeX for “{about}”",
        Key::StepCheckReferences => "Check the references against their sources",
        Key::StepReadPaper => "Read a paper",
        Key::StepRecordClaim => "Record a checked claim",
        Key::StepRecordClaimAt => "Record the claim at “{about}”",
        Key::StepLoadSkill => "Load a skill",
        Key::StepLoadSkillNamed => "Load the skill “{about}”",
        Key::StepReadSkillFile => "Read a skill’s file",
        Key::StepReadSkillFileNamed => "Read the skill file “{about}”",
        Key::StepListTodos => "List the to-dos",
        Key::StepSuggestTodo => "Suggest a to-do",
        Key::StepSuggestTodoNamed => "Suggest the to-do “{about}”",
        Key::StepLookAtPage => "Look at a page",
        Key::StepLookAtFigure => "Look at a figure",
        Key::StepLookAt => "Look at “{about}”",
        Key::YouStoppedHere => "You stopped the agent here.",
        Key::RetryIn => "The provider is busy. Retrying in {s} s, {attempt} of {of}…",
        Key::RetryNow => "The provider is busy. Trying again, {attempt} of {of}…",
        Key::StoppedBeforeFinished => "Stopped before the agent finished.",
        Key::RequestFailed => "Request failed: {error}",
        Key::AiRequestFailed => "The AI request failed.",
        Key::NoSettings => "Spectrum couldn’t find its settings.",
        Key::ChooseModel => "Choose a model for the agent in Settings › AI Providers.",
        Key::ReviewPlan => "Review the agent’s plan",
        Key::ApproveAndRun => "Approve and run",
        Key::ApproveEachFile => "Approve, ask before each file",
        Key::EditAsText => "Edit as text",
        Key::KeepPlanning => "Keep planning",
        Key::Answer => "Answer",
        Key::Cancel => "Cancel",
        Key::NextFileReady => {
            "The changes to {path} are ready. Review them, then go on to the next file."
        }
        Key::GoOn => "Go on",
        Key::StopHere => "Stop here",
        Key::DidNotCompile => "It didn’t compile.",
        Key::NoCompilersYet => "The compilers aren’t found yet.",
        Key::Before => "Before",
        Key::After => "After",
        Key::CompilingAsIs => "Compiling the project as it is…",
        Key::AsIsFailed => "The project as it is didn’t compile.",
        Key::CompilingWithChanges => "Compiling it with the changes…",
        Key::WithChangesFailed => "The project with the changes didn’t compile.",
        Key::SteerNow => "Steer now",
        Key::Steering => "Steering",
        Key::Queued => "Queued",
        Key::Remove => "Remove",
        // Assistant chats
        Key::ChatNotDeleted => "The chat couldn’t be deleted: {error}",
        Key::History => "History",
        Key::NoMatchingChats => "No matching chats",
        Key::NoChatsYet => "No chats yet",
        Key::NewChat => "New chat",
        Key::DeleteChat => "Delete chat",
        Key::DeleteChatAsk => "Delete “{title}”?",
        Key::DeleteChatDetail => {
            "The conversation is removed from this project. When the project is on GitHub, its history there keeps the earlier copies."
        }
        Key::Delete => "Delete",
        // Local sessions and their unfinished applies
        Key::Sessions => "Sessions",
        Key::PutBackOne => "Put back 1 file as it was before the interrupted apply.",
        Key::PutBackMany => "Put back {n} files as they were before the interrupted apply.",
        Key::ApplyInterruptedOne => {
            "Applying 1 file was interrupted ({names}). Recover what it held before, without overwriting newer edits?"
        }
        Key::ApplyInterruptedMany => {
            "Applying {n} files was interrupted ({names}). Recover what they held before, without overwriting newer edits?"
        }
        Key::RecoverOne => "Recover 1 file",
        Key::RecoverMany => "Recover {n} files",
        Key::KeepAsTheyAre => "Keep as they are",
        Key::NamesAndMore => "{names} and {n} more",
        // Use from another agent
        Key::CouldNotOffer => "Couldn’t offer the tools: {error}",
        Key::AnotherAgent => "Another agent",
        Key::AnotherAgentOn => "Another agent · on",
        Key::ToolsOffered => "This project’s tools are offered to another agent",
        Key::UseToolsElsewhere => "Use Spectrum’s tools from another agent",
        Key::UseFromAnotherAgent => "Use from another agent",
        Key::OutsideHelp => {
            "An agent you run yourself, such as Claude Code or Codex in a terminal or Cursor, can use Spectrum’s tools on this project: compile it, read its outline, labels and bibliography, search its text and the literature. That agent works on the project folder itself, outside Spectrum’s isolation."
        }
        Key::OfferTools => "Offer this project’s tools",
        Key::Offering => "Offering…",
        Key::OfferHint => {
            "Only to programs on this computer that have the secret below. The secret is new each time you turn this on, and ends when you turn it off or quit Spectrum."
        }
        Key::CopyCommand => "Copy command",
        Key::CursorAndOthers => "Cursor and other agents",
        Key::McpEntryHint => "The server’s entry for the agent’s MCP configuration file.",
        Key::CopyConfiguration => "Copy configuration",
        // Reviewing changes
        Key::AtTheTop => "At the top",
        Key::AfterLine => "After line {line}",
        Key::OneLine => "Line {line}",
        Key::LinesFromTo => "Lines {from} to {to}",
        Key::TrayOneFile => "1 file,",
        Key::TrayFiles => "{n} files,",
        Key::LocalReviewKeys => "J K to move · A apply · R reject",
        Key::ReviewKeys => "J K to move · A apply · R reject · E edit · Esc close",
        Key::KindMoved => "Moved",
        Key::KindNew => "New",
        Key::KindChanged => "Changed",
        Key::KindDelete => "Delete",
        Key::Binary => "Binary · {size}",
        Key::Bytes => "{n} bytes",
        Key::WouldDeleteBin => {
            "The agent would delete this file. It goes to the Bin, so you can get it back."
        }
        Key::WouldDeleteRecycleBin => {
            "The agent would delete this file. It goes to the Recycle Bin, so you can get it back."
        }
        Key::MoveToBin => "Move to the Bin",
        Key::MoveToRecycleBin => "Move to the Recycle Bin",
        Key::KeepTheFile => "Keep the file",
        Key::LineEndings => "Line endings: {from} → {to}",
        Key::ReviewChanges => "Review changes",
        Key::Changes => "Changes",
        Key::PdfBeforeAfter => "PDF before and after",
        Key::RejectAll => "Reject all",
        Key::ApplyEdit => "Apply edit",
        Key::KeepMine => "Keep mine",
        Key::UseTheAgents => "Use the agent’s",
        Key::TakeBoth => "Take both",
        Key::Edit => "Edit",
        Key::Accept => "Accept",
        Key::YouChangedToo => "You changed these lines too since the agent read them.",
        // Local agents' cards (spectrum-ai's agents::words, shown in Settings › Agents and the Local agents tab)
        Key::Unconfined => {
            "On Windows this agent runs with your normal access, because Windows’ sandbox can’t give Node programs their own pipes without opening your files. Spectrum’s own agent and the compilers stay isolated."
        }
        Key::DirectFellBack => {
            "Direct editing isn’t offered on Windows, so this session works on a copy. You apply the changes you want."
        }
        Key::TerminalApp => "Terminal",
        Key::AgoSomeTime => "some time ago",
        Key::AgoJustNow => "just now",
        Key::AgoMinute => "{n} minute ago",
        Key::AgoMinutes => "{n} minutes ago",
        Key::AgoHour => "{n} hour ago",
        Key::AgoHours => "{n} hours ago",
        Key::AgoDay => "{n} day ago",
        Key::AgoDays => "{n} days ago",
        Key::KeyWordApiKey => "API key",
        Key::KeyWordToken => "personal access token",
        Key::FoundReady => "it started in isolation and opened a session.",
        Key::FoundRefusedKey => "it refused the saved {key}.",
        Key::FoundRefusedLogin => "it refused the copied login.",
        Key::FoundSignInMethods => "it started and asked for a sign-in ({methods}).",
        Key::FoundSignIn => "it started and asked for a sign-in.",
        Key::FoundError => "it answered with an error.",
        Key::FoundTimeout => "it did not answer within 30 seconds.",
        Key::FoundExited => "it stopped before it answered.",
        Key::FoundNotAcp => "it did not answer as an ACP agent.",
        Key::FoundFailed => "it failed.",
        Key::LastTest => "Last Test, {ago}: {found}",
        Key::AppWithoutAgent => "{app} is installed, but its agent mode needs the {name} CLI.",
        Key::NoIsolation => "Agent isolation is not available on this computer.",
        Key::ChosenNotFound => "The program you chose was not found.",
        Key::NeedsNotFound => "Needs {name}, which was not found.",
        Key::NotFoundHere => "Not found on this computer.",
        Key::InstalledNeeds => "Installed {installed}, needs {needed}.",
        Key::InstallAdapterLine => "Install the ACP adapter to use {name} here.",
        Key::VersionTested => "Version {version}, tested {ago}",
        Key::TestedAgo => "Tested {ago}",
        Key::SessionOpenedTested => "A session opened, tested {ago}. No key or login yet.",
        Key::SetUpNotTested => "Set up, not tested yet.",
        Key::RefusedKey => "It refused the saved {key}.",
        Key::RefusedLogin => "It refused the copied login.",
        Key::AskedSignIn => "It asked for a sign-in.",
        Key::FoundSignInCopyOrKey => "Found. Sign in, copy the login or add a key.",
        Key::FoundAddKey => "Found. Add its {key}.",
        Key::StepPlanned => "{name} will connect through its official platform in a later release.",
        Key::StepNativeExe => {
            "Windows isolation starts only native .exe programs. Choose the agent’s .exe, or install it with its Windows installer."
        }
        Key::StepChosenGone => {
            "{command} was not found. Choose {name}’s program again, or press Find automatically."
        }
        Key::StepInstallFirst => "Install {name} first.",
        Key::StepInstallFirstThenAdapter => "Install {name} first, then install the adapter.",
        Key::StepAppInstallIt => "{line} Install it, then press Check again.",
        Key::StepInstallCheck => "Install {name}, then press Check again.",
        Key::StepUpdateAdapter => {
            "This version of Spectrum uses {name}’s adapter {needed}, and {installed} is installed. Update it to use {name} here. Spectrum tests it again afterwards."
        }
        Key::StepRefusedKey => {
            "{name} refused the saved {key}. Paste a new one, then press Save key."
        }
        Key::StepRefusedLoginCommand => {
            "{name} refused the copied login: it may have expired or been signed out. Run the sign-in command in {terminal} again, then press Copy existing login."
        }
        Key::StepRefusedLogin => {
            "{name} refused the copied login: it may have expired or been signed out. Sign in again, then press Copy existing login."
        }
        Key::StepLoginFound => "A {name} login was found on this computer. Copy it into Spectrum.",
        Key::StepSignInThenTest => {
            "Sign in, copy the login or add a key, then press Test. Some agents work without one."
        }
        Key::StepSignInApp => "Sign in inside the {name} app, then press Copy existing login.",
        Key::StepRunSignInOrKey => {
            "Run the sign-in command in {terminal}, then press Copy existing login, or add your {key}."
        }
        Key::StepRunSignIn => {
            "Run the sign-in command in {terminal}, then press Copy existing login."
        }
        Key::StepAddKey => "Add your {name} {key}, then press Save key.",
        Key::StepOpenedKeyOrLogin => {
            "{name} started and opened a session, but Spectrum has no key or login for it, so a task may ask for a sign-in. Add your {key} or copy its login."
        }
        Key::StepOpenedKey => {
            "{name} started and opened a session, but Spectrum has no key or login for it, so a task may ask for a sign-in. Add your {key}."
        }
        Key::StepPressTest => "Press Test to check that {name} starts in isolation.",
        Key::StepPressTestStarts => "Press Test to check that {name} starts.",
        Key::StepTimeout => {
            "{name} did not answer within 30 seconds. Check that it starts in {terminal}, then press Test again."
        }
        Key::StepExited => {
            "{name} stopped before it answered. See Details. If it needs another folder, add it under Advanced."
        }
        Key::NoMessage => "no message",
        Key::StepAnsweredError => "{name} answered with an error: {detail}",
        Key::FullStop => ".",
        Key::StepNotAcp => {
            "This program did not answer as an ACP agent. Choose the right program or check the launcher arguments."
        }
        Key::StepKimiArchived => {
            "This is the archived Kimi CLI. Install Kimi Code, run kimi migrate, then press Test."
        }
        Key::SourceNotFound => "Not found",
        Key::SourceChosen => "Chosen by you",
        Key::SourceSpectrum => "Installed by Spectrum",
        Key::SourceApp => "Found in the {app} app",
        Key::SourceFoundAuto => "Found automatically",
        Key::SourceFoundIn => "Found in {place}",
        Key::PlannedWorkBuddy => {
            "WorkBuddy needs a registered application secret that cannot live in a desktop app, so it will connect through its official platform with remote support in a later release."
        }
        Key::WindowsOpenCode => {
            "OpenCode 2 starts a local server on a port it chooses itself, which Windows isolation does not open. It works on a Mac."
        }
        Key::ExperimentalQoder => {
            "The ACP registry has paused Qoder because its ACP start failed in some releases. Test checks the version you have."
        }
        Key::ExperimentalPi => {
            "Uses a community adapter. Pi edits files and runs commands itself, so Spectrum does not show them as they happen, and Spectrum’s tools do not reach it."
        }
        Key::ExperimentalZCode => {
            "Uses a community adapter that drives ZCode’s internal app server. The adapter also installs about 330 MB of packages from other publishers, including a community DeepSeek harness. Spectrum always starts it in build mode, as its own default lets it act without asking."
        }
        Key::ChipPlanned => "Planned",
        Key::ChipUnavailable => "Unavailable",
        Key::ChipNotInstalled => "Not installed",
        Key::ChipUpdateNeeded => "Update needed",
        Key::ChipAdapterNeeded => "Adapter needed",
        Key::ChipReady => "Ready",
        Key::ChipSessionOpened => "Session opened",
        Key::ChipSignInNeeded => "Sign-in needed",
        Key::ChipTestFailed => "Test failed",
        Key::ChipNotTested => "Not tested",
        Key::GroupSetUp => "Set up",
        Key::GroupFinish => "Finish setting up",
        Key::GroupUnavailableWindows => "Unavailable on Windows",
        Key::SupportSupported => "Supported",
        Key::SupportUntested => "Untested",
        Key::SupportSupportedMeaning => "Used for real tasks inside Spectrum’s isolation.",
        Key::SupportUntestedMeaning => {
            "Spectrum can start it, but it has not been used for real tasks in isolation."
        }
        // The workspace's agent and Assistant, the Assistant panel, instructions
        Key::SelectedLine => "{lines} line selected",
        Key::SelectedLines => "{lines} lines selected",
        Key::SelectedNameLine => "{name} · {lines} line selected",
        Key::SelectedNameLines => "{name} · {lines} lines selected",
        Key::AddedTodo => "Added a to-do",
        Key::AddedTodos => "Added {n} to-dos",
        Key::RestoreAsk => "Restore the project to before these AI changes?",
        Key::RestoreDetail => {
            "Your files go back to how they were at this checkpoint. What’s there now is saved as a checkpoint first, so you can come back to it."
        }
        Key::RestoredCheckpoint => "Restored the checkpoint",
        Key::CouldNotWrite => "Couldn’t write {path}",
        Key::AgentIsWorking => "The agent is working",
        Key::ReviewWhenFinished => "Review these changes once it has finished.",
        Key::PartChanged => "That part changed since the suggestion",
        Key::AskAgain => "Ask the Assistant again for a change to the text as it is now.",
        Key::EffortDefault => "Default",
        Key::EffortMed => "Med",
        Key::ReferencesHelper => "References Helper",
        Key::Close => "Close",
        Key::Latest => "Latest",
        Key::EndSessionTitle => "End this session?",
        Key::EndSessionBody => {
            "What the agent changed and you haven’t applied is dropped. Your project stays as it is."
        }
        Key::EndSession => "End session",
        Key::CompareStale => "The changes or the files are different now.",
        Key::CompileAgain => "Compile again",
        Key::FieldRequired => "Required",
        Key::FieldNumber => "A number",
        Key::FieldWholeNumber => "A whole number",
        Key::FieldOneOf => "Choose from the list",
        Key::Translate => "Translate",
        Key::Scope => "Scope",
        Key::ScopeSelection => "Selection or current file",
        Key::ScopeProject => "Whole project (Spectrum agent)",
        Key::Polish => "Polish",
        Key::Rewrite => "Rewrite",
        Key::Restructure => "Restructure",
        Key::ExplainErrors => "Explain errors",
        Key::ThinkingNow => "Thinking…",
        Key::PreparingChanges => "Preparing changes…",
        Key::CutOff => "Answer cut off by the output limit.",
        Key::ContinueInAgent => "Continue in Spectrum agent",
        Key::DoesNotBuild => "The document doesn’t build after the applied changes.",
        Key::AssistantEmpty => {
            "Ask about the open file, its selection or the compile log. Changes show in the editor for you to accept or reject."
        }
        Key::ReviewSideBySide => "Review side by side",
        Key::AssistantPlaceholder => "Ask about this file, or pick a quick action above",
        Key::SearchChats => "Search chats",
        Key::OpenFileFirst => "Open a file first.",
        Key::NoCompileLog => "There’s no compile log yet. Compile first.",
        Key::Stopped => "Stopped.",
        Key::NoChangesOffered => "The answer had no changes to offer.",
        Key::EmptyAnswer => "The model sent an empty answer.",
        Key::PlacedOne => "1 change in {file}, shown in the editor to accept or reject.",
        Key::PlacedMany => "{n} changes in {file}, shown in the editor to accept or reject.",
        Key::UnplacedOne => {
            "1 change couldn’t be placed: the text it changes isn’t in {file} as it is now."
        }
        Key::UnplacedMany => {
            "{n} changes couldn’t be placed: the text they change isn’t in {file} as it is now."
        }
        Key::TwoSentences => "{first} {second}",
        Key::AlreadySettled => "These changes are already settled.",
        Key::MovedOne => "1 change moved to the agent’s review, beside the PDF.",
        Key::MovedMany => "{n} changes moved to the agent’s review, beside the PDF.",
        Key::CreateFileAsk => "Create {file}?",
        Key::CreateFileDetail => {
            "A short file at the top of the project for your standing instructions to agents: spelling, style, what never to touch. The assistant and the Spectrum agent are given it with every request, and most local agents read it themselves. It’s yours to edit."
        }
        Key::Create => "Create",
        Key::DefaultInstructions => "Default instructions",
        Key::EditPersonas => "Edit personas…",
        Key::CreateAgentsMdTip => {
            "Create AGENTS.md: your standing instructions to agents in this project"
        }
        Key::AgentsMdInUseAssistant => {
            "AGENTS.md is in use: the assistant is given it with every request"
        }
        Key::AgentsMdInUseAgent => "AGENTS.md is in use: the agent is given it with every request",
        Key::AgentsMdUnusedAssistant => {
            "AGENTS.md came with the project or changed outside Spectrum: it isn’t given to the assistant until you use it"
        }
        Key::AgentsMdUnusedAgent => {
            "AGENTS.md came with the project or changed outside Spectrum: it isn’t given to the agent until you use it"
        }
        Key::UseIt => "Use it",
        Key::SkillChipTip => "This skill goes with the next message; click to drop it",
        Key::MemoryTip => {
            "Project instructions and memory: AGENTS.md, remembered lines, other agents’ files"
        }
        Key::Memory => "Memory",
        Key::NoSkillsOn => "No skills are on in this project. Switch them on in Settings › Skills.",
        Key::NoSkillNamed => "No skill has that name.",
        Key::ReviewBarLabel => {
            "Review the Assistant’s changes: J and K move, A accepts, R rejects, E edits, Escape goes back to the text. {n} shown."
        }
        Key::OneChangeToReview => "1 change to review",
        Key::ChangesToReview => "{n} changes to review",
        Key::KeyMove => "move",
        Key::KeyAccept => "accept",
        Key::KeyReject => "reject",
        Key::KeyEdit => "edit",
        Key::TheSpectrumAgent => "the Spectrum agent",
        Key::ListAnd => "{rest} and {last}",
        Key::MemoryPlaceholder => "A line for the assistant and the agent to remember",
        Key::NoneYet => "None yet",
        Key::InUse => "In use",
        Key::NotInUse => "Not in use",
        Key::AgentsMdNoneHelp => {
            "A short file at the top of the project for your standing instructions to agents: spelling, style, what never to touch."
        }
        Key::AgentsMdInUseHelp => {
            "Given to the assistant and the Spectrum agent with every request; most local agents read it themselves."
        }
        Key::AgentsMdUnusedHelp => {
            "It came with the project or changed outside Spectrum, so it isn’t given to the assistant until you’ve read it and chosen Use it."
        }
        Key::Open => "Open",
        Key::OnlyFirstChars => "Only its first {n} characters are given.",
        Key::RememberedHeading => "REMEMBERED FOR THIS PROJECT · {n} OF {max}",
        Key::MemoryHelp => {
            "Kept on this computer only, one line of up to {max} characters each. A line the agent suggests is kept only when you add it."
        }
        Key::Save => "Save",
        Key::OtherFilesHeading => "OTHER AGENTS’ INSTRUCTION FILES",
        Key::NoOtherFiles => {
            "This project has none (CLAUDE.md, GEMINI.md, Copilot’s and Cursor’s rules, .agents, .pi, .qoder and the like)."
        }
        Key::OtherFilesHelp => {
            "Local agents read these files as instructions. They came with the project or changed outside Spectrum, so an Isolated session leaves them out of the agent’s copy until you allow them as they are; a change asks again."
        }
        Key::OtherFilesHelpWaiting => {
            "Local agents read these files as instructions. They came with the project or changed outside Spectrum, so an Isolated session leaves them out of the agent’s copy until you allow them as they are; a change asks again. {n} waiting for your choice."
        }
        Key::LeaveAllOut => "Leave all out",
        Key::AllowAll => "Allow all",
        Key::FileAllowed => "Allowed",
        Key::FileLeftOut => "Left out",
        Key::FileNew => "New",
        Key::ReadBy => "Read by {names}",
        Key::LeaveOut => "Leave out",
        Key::Reading => "Reading…",
        Key::ProjectInstructions => "Project instructions",
        Key::ThreadTooLarge => "This thread is too large to save (over 5 MB). Start a new thread.",
        Key::PictureLeftOut => "Not every picture was added",
        Key::PictureUnreadable => "A picture is a PNG, JPEG, WebP or GIF of up to 5 MB.",
        Key::PicturesTooMany => "Up to 4 pictures go with a message.",
        Key::Added => "Added",
        Key::EffortOnly => "Effort: {effort}",
        Key::RepeatedOne => {
            "The text of 1 change is in {file} more than once: check that it’s in the right place."
        }
        Key::RepeatedMany => {
            "The text of {n} changes is in {file} more than once: check that they’re in the right place."
        }
    }
}
