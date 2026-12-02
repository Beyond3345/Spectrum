//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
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
    }
}
