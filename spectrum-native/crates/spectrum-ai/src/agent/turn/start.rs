//! How a turn starts: what it takes over from the thread, and its own folder.

#[allow(
    clippy::wildcard_imports,
    reason = "a part of the turn's own module, split off by size"
)]
use super::*;

pub(super) fn refused_turn(reply: &str) -> TurnResult {
    TurnResult {
        ok: false,
        reply: reply.to_owned(),
        changes: Vec::new(),
        todos: Vec::new(),
        steps: Vec::new(),
        says: Vec::new(),
        ms: 0,
        incomplete: None,
        usage: None,
        build: None,
        unsent: Vec::new(),
        ask: None,
        plan: Vec::new(),
        instructions: Vec::new(),
    }
}

/// The approved plan's steps, as the turn takes them.
pub(super) fn plan_entries(turn: &Turn) -> Vec<PlanEntry> {
    turn.plan
        .iter()
        .filter(|e| !e.content.trim().is_empty())
        .take(MAX_PLAN_STEPS * 2)
        .map(|e| PlanEntry {
            content: e.content.trim().chars().take(MAX_PLAN_STEP).collect(),
            completed: e.completed,
        })
        .collect()
}

/// The thread's last texts, for a turn with no kept conversation.
pub(super) fn history_messages(turn: &Turn) -> Vec<Message> {
    let recent = turn.history.len().saturating_sub(12);
    turn.history[recent..]
        .iter()
        .map(|m| {
            if m.assistant {
                Message::Assistant(AssistantMessage {
                    text: m.text.clone(),
                    ..AssistantMessage::default()
                })
            } else {
                Message::user(m.text.clone())
            }
        })
        .collect()
}

/// This run's own folder, with what its tools read there: (the folder, the temporary one to remove after).
pub(super) fn run_folder(
    turn: &Turn,
    context: &crate::agent::ToolContext,
) -> (Option<PathBuf>, Option<PathBuf>) {
    // this run's own folder
    let own_state = (turn.state_dir.is_none() && turn.project_root.is_some() && !turn.read_only)
        .then(|| std::env::temp_dir().join(format!("spectrum-agent-run-{}", unique_id())));
    let state_dir = turn.state_dir.clone().or_else(|| own_state.clone());
    if let Some(dir) = state_dir.as_ref().filter(|_| !turn.read_only) {
        let _ = crate::workspace::private_dir(dir);
        let _ = std::fs::write(
            dir.join("context.json"),
            serde_json::to_vec(context).unwrap_or_default(),
        );
        // the log of the user's own last compile, which get_log answers with until the agent compiles
        if let Some(log) = turn.compile_log.as_ref().filter(|l| !l.is_empty()) {
            let _ = std::fs::write(dir.join("last.log"), log);
            let _ = std::fs::remove_file(dir.join("last.json"));
        }
    }
    (state_dir, own_state)
}

/// What a turn takes over from the thread's earlier ones.
pub(super) struct Carried {
    /// The conversation so far, while it is the same model's and still fits.
    pub(super) earlier: Option<Vec<Message>>,
    pub(super) proposals: Proposals,
    /// The proposals of earlier turns the user has applied or rejected since.
    pub(super) closed: Vec<String>,
    pub(super) ended: Option<Incomplete>,
    /// The thread has a conversation, whether or not this turn can go on in it.
    pub(super) kept: bool,
}

pub(super) fn carried(
    turn: &Turn,
    key: &str,
    conversation: Option<&Conversation>,
    root: &std::path::Path,
    emit: &(dyn Fn(AgentEvent) + Send + Sync),
) -> Carried {
    // the conversation: the thread's own from its earlier turns, while it is the same model's and still fits
    let kept = conversation.filter(|c| !turn.read_only && !c.messages.is_empty());
    let mut earlier = kept.filter(|c| c.key == key).map(|c| c.messages.clone());
    if earlier
        .as_ref()
        .is_some_and(|messages| size_of(messages) > MAX_CONVERSATION)
    {
        earlier = None;
        emit(AgentEvent::Notice { message: "This conversation grew too long to send whole, so the agent goes on from its messages alone and may read some files again.".into() });
    }
    let partial = if earlier.is_some() {
        kept.map(|c| c.partial.clone()).unwrap_or_default()
    } else {
        HashMap::new()
    };
    let proposals = Proposals::new(
        root,
        if turn.read_only { &[] } else { &turn.drafts },
        partial,
        turn.each_file,
    );
    // the proposals of earlier turns the user has applied or rejected since
    let closed: Vec<String> = kept
        .filter(|_| earlier.is_some())
        .map(|c| {
            c.open
                .iter()
                .filter(|rel| !proposals.drafts.contains_key(*rel))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let ended = kept.and_then(|c| c.ended);
    Carried {
        earlier,
        proposals,
        closed,
        ended,
        kept: kept.is_some(),
    }
}

/// The tools of the user's MCP servers they allowed in this thread; the one the last turn asked about joins
/// them when the user's answer is Allow.
pub(super) fn allowed_tools(
    conversation: &mut Option<&mut Conversation>,
    interactive: bool,
    prompt: &str,
) -> std::collections::HashSet<String> {
    let mut allowed = conversation
        .as_deref()
        .filter(|_| interactive)
        .map(|c| c.mcp_allowed.clone())
        .unwrap_or_default();
    if let Some(waiting) = conversation
        .as_deref_mut()
        .and_then(|c| c.mcp_waiting.take())
        && prompt.trim().eq_ignore_ascii_case("allow")
    {
        allowed.insert(waiting);
    }
    allowed
}
