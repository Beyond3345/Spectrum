//! The Spectrum agent's threads, kept as 2.8 keeps chats (`.spectrum/chats/<id>.json`, one file each,
//! `agent: true`), so a thread started in 2.8 goes on here and the other way round, and a pre-2.0 Edit
//! chat (proposed changes, not quick ones) continues in the workspace (AG28). What a message keeps is
//! 2.8's `ThreadMeta`; keys this build doesn't know are kept as they are. Blocking file IO.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::i18n::{Locale, Message as _};

/// 2.8's cap on one chat's file.
pub const MAX_CHAT_BYTES: usize = 5 * 1024 * 1024;

/// What the next message to a thread may hold of the last ones, for a run with no kept conversation.
const HISTORY: usize = 12;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default = "assistant_mode")]
    pub mode: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn assistant_mode() -> String {
    "assistant".into()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    /// "user" or "assistant".
    pub role: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeStatus {
    Applied,
    Rejected,
    Superseded,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredChange {
    pub file_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    /// 2.8 kept a large file's base as a patch from the proposal back to it; read as "the file now".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_patch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ChangeStatus>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Closed {
    pub file_path: String,
    pub status: ChangeStatus,
}

/// A "Before AI changes" checkpoint, shown where it was saved (a Restore row).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointMark {
    pub id: u64,
    pub number: u64,
    pub label: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredStep {
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default)]
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
    /// `{ text?, diff?: [path, old, new], image? }`, as 2.8's `show`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<Value>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredSaid {
    pub before: usize,
    pub text: String,
    #[serde(default)]
    pub user: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredUsage {
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub output: u64,
    #[serde(default)]
    pub cache_read: u64,
    #[serde(default)]
    pub cache_write: u64,
    #[serde(default)]
    pub context: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
}

/// What a turn ended with for the user to answer (2.8's `AgentAsk`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum StoredAsk {
    Question {
        question: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        dismissed: bool,
    },
    Plan {
        steps: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        dismissed: bool,
    },
    Next {
        path: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        dismissed: bool,
    },
}

impl StoredAsk {
    pub fn dismissed(&self) -> bool {
        match self {
            Self::Question { dismissed, .. }
            | Self::Plan { dismissed, .. }
            | Self::Next { dismissed, .. } => *dismissed,
        }
    }

    fn dismiss(&mut self) {
        match self {
            Self::Question { dismissed, .. }
            | Self::Plan { dismissed, .. }
            | Self::Next { dismissed, .. } => *dismissed = true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanItem {
    pub content: String,
    /// `pending`, `in_progress` or `completed`.
    pub status: String,
}

/// 2.8's `ThreadMeta`, and anything else a message keeps.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<StoredChange>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<Closed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub todos: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checkpoints: Vec<CheckpointMark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<StoredStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<StoredSaid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<StoredUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub error: bool,
    /// The run ended before its answer: "failed", "steps", "cut", "stopped" or "budget".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<StoredAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<Vec<PlanItem>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub each_file: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instructions: Vec<String>,
    /// Small copies of the pictures sent with a user's message (`data:` URLs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// Polish, Rewrite, Restructure and Translate in the Assistant: not an Edit chat's change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quick: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ChatMessage {
    pub fn new(user: bool, content: impl Into<String>, meta: Option<Meta>) -> Self {
        Self {
            role: if user { "user" } else { "assistant" }.into(),
            content: content.into(),
            created_at: now(),
            meta,
        }
    }

    pub fn user(&self) -> bool {
        self.role == "user"
    }

    pub fn meta(&self) -> Meta {
        self.meta.clone().unwrap_or_default()
    }
}

/// The time now as 2.8 dated messages (ISO 8601, UTC, milliseconds).
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// 2.8's chat ids: base-36 time, a dash, eight random base-36 characters.
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let radix = |mut n: u128| {
        let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let mut out = Vec::new();
        while n > 0 || out.is_empty() {
            out.push(char::from(digits[usize::try_from(n % 36).unwrap_or(0)]));
            n /= 36;
        }
        out.iter().rev().collect::<String>()
    };
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(ms);
    let random: String = radix(u128::from(h.finish())).chars().take(8).collect();
    format!("{}-{random}", radix(ms))
}

/// A thread as the threads menu lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    /// A pre-2.0 Edit chat, not marked `agent` yet: opening it adopts it.
    pub edit_chat: bool,
    /// A References chat (2.8's `mode: "references"`), shown with the cite mark in History.
    pub references: bool,
}

/// An Edit chat from before 2.0, whose suggested changes the workspace now looks after.
pub fn is_edit_chat(messages: &[ChatMessage]) -> bool {
    messages.iter().any(|m| {
        m.meta
            .as_ref()
            .is_some_and(|meta| !meta.changes.is_empty() && !meta.quick)
    })
}

pub fn chats_dir(root: &Path) -> PathBuf {
    root.join(".spectrum").join("chats")
}

fn chat_id_ok(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn chat_file(root: &Path, id: &str, locale: Locale) -> Result<PathBuf, String> {
    if chat_id_ok(id) {
        Ok(chats_dir(root).join(format!("{id}.json")))
    } else {
        Err(T::ThreadNameBad.text(locale).into())
    }
}

/// The agent's threads and the Edit chats, newest first (a sync app's conflict copy isn't listed twice);
/// an untitled one named in `locale`.
pub fn list(root: &Path, locale: Locale) -> Vec<Summary> {
    summaries(root, true, locale)
}

/// The Assistant's chats (2.8's Assistant and References chats), newest first (A7).
pub fn list_chats(root: &Path, locale: Locale) -> Vec<Summary> {
    summaries(root, false, locale)
}

/// Deletes a chat's file.
pub fn delete(root: &Path, id: &str, locale: Locale) -> Result<(), String> {
    match std::fs::remove_file(chat_file(root, id, locale)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn summaries(root: &Path, agent: bool, locale: Locale) -> Vec<Summary> {
    let mut out: Vec<Summary> = std::fs::read_dir(chats_dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".json")?;
            let thread: Thread = serde_json::from_slice(&std::fs::read(entry.path()).ok()?).ok()?;
            if thread.id != stem {
                return None;
            }
            let edit_chat = !thread.agent && is_edit_chat(&thread.messages);
            let theirs = if agent {
                thread.agent || edit_chat
            } else {
                !thread.agent && !edit_chat && !thread.messages.is_empty()
            };
            theirs.then(|| Summary {
                title: if thread.title.is_empty() {
                    if agent {
                        T::UntitledThread
                    } else {
                        T::UntitledChat
                    }
                    .text(locale)
                    .into()
                } else {
                    thread.title
                },
                updated_at: if thread.updated_at.is_empty() {
                    thread.created_at
                } else {
                    thread.updated_at
                },
                references: thread.mode == "references",
                id: thread.id,
                edit_chat,
            })
        })
        .collect();
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    out
}

pub fn load(root: &Path, id: &str, locale: Locale) -> Result<Thread, String> {
    let bytes = std::fs::read(chat_file(root, id, locale)?)
        .map_err(|_| T::ThreadGone.text(locale).to_owned())?;
    serde_json::from_slice(&bytes).map_err(|_| T::ThreadUnreadable.text(locale).to_owned())
}

/// Saves a thread. Saved elsewhere since `base` (another computer, through a sync app), the messages
/// there stay and this copy's new ones go after them, as chats only ever gain messages; the thread as
/// saved is returned.
pub fn save(
    root: &Path,
    thread: &Thread,
    base: Option<&str>,
    locale: Locale,
) -> Result<Thread, String> {
    let file = chat_file(root, &thread.id, locale)?;
    // a turn can end after its project was closed and moved or deleted: the folder isn't made again
    std::fs::metadata(root).map_err(|e| e.to_string())?;
    let mut thread = thread.clone();
    if let Ok(disk) = std::fs::read(&file).map(|b| serde_json::from_slice::<Thread>(&b))
        && let Ok(disk) = disk
        && disk.id == thread.id
        && Some(disk.updated_at.as_str()) != base
    {
        thread = merge(disk, thread);
    }
    let mut data = serde_json::to_vec(&thread).map_err(|e| e.to_string())?;
    if data.len() > MAX_CHAT_BYTES {
        shed_settled(&mut thread.messages);
        data = serde_json::to_vec(&thread).map_err(|e| e.to_string())?;
    }
    if data.len() > MAX_CHAT_BYTES {
        return Err(T::ThreadTooLarge.text(locale).into());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    spectrum_core::write_atomic(&file, &data).map_err(|e| e.notice().detail)?;
    Ok(thread)
}

/// Makes a thread smaller. A change that is no longer open (it has a status, or its file is changed or
/// closed again further on) keeps only what became of it, as [`close_changes`] leaves one: its texts are
/// never read again, and a long file proposed turn after turn is what fills a thread's file.
fn shed_settled(messages: &mut [ChatMessage]) {
    // where each file is last spoken of
    let mut last = std::collections::HashMap::new();
    for (ix, m) in messages.iter().enumerate() {
        let Some(meta) = &m.meta else { continue };
        let closed = meta.closed.iter().map(|c| &c.file_path);
        for path in meta.changes.iter().map(|c| &c.file_path).chain(closed) {
            last.insert(path.clone(), ix);
        }
    }
    for (ix, m) in messages.iter_mut().enumerate() {
        let Some(meta) = m.meta.as_mut() else {
            continue;
        };
        let changes = std::mem::take(&mut meta.changes);
        let paths: Vec<String> = changes.iter().map(|c| c.file_path.clone()).collect();
        for (at, c) in changes.into_iter().enumerate() {
            // of a file changed twice in one message, the second is the one read
            if paths[at + 1..].contains(&c.file_path) {
                continue;
            }
            let closed = meta.closed.iter().any(|x| x.file_path == c.file_path);
            if c.status.is_none() && !closed && last.get(&c.file_path) == Some(&ix) {
                meta.changes.push(c);
            } else if !closed {
                meta.closed.push(Closed {
                    status: c.status.unwrap_or(ChangeStatus::Superseded),
                    file_path: c.file_path,
                });
            }
        }
    }
}

/// The disk's copy with this one's messages it lacks after its own (2.8's `mergeChat`, by date and words).
fn merge(disk: Thread, mine: Thread) -> Thread {
    let key = |m: &ChatMessage| (m.role.clone(), m.created_at.clone(), m.content.clone());
    let have: std::collections::HashSet<_> = disk.messages.iter().map(key).collect();
    let mut messages = disk.messages;
    let mine_messages = mine.messages.clone();
    for m in mine_messages {
        if !have.contains(&key(&m)) {
            messages.push(m);
        }
    }
    Thread { messages, ..mine }
}

/// A new thread's title: its first message, cut short.
pub fn title_of(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    if line.chars().count() > 60 {
        format!("{}…", line.chars().take(59).collect::<String>())
    } else {
        line.to_owned()
    }
}

/// One file's latest proposal not applied or rejected yet. `original: None`: the proposal kept no base
/// (pre-2.0, or a large file's patch), so the file as it is now stands for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChange {
    pub path: String,
    pub original: Option<String>,
    pub proposed: String,
    pub deleted: bool,
}

/// The thread's open proposals, each file's latest.
pub fn open_changes(messages: &[ChatMessage]) -> Vec<OpenChange> {
    let mut open: BTreeMap<String, StoredChange> = BTreeMap::new();
    for m in messages {
        let Some(meta) = &m.meta else { continue };
        for c in &meta.changes {
            if c.status.is_some() {
                open.remove(&c.file_path);
            } else {
                open.insert(c.file_path.clone(), c.clone());
            }
        }
        for c in &meta.closed {
            open.remove(&c.file_path);
        }
    }
    open.into_values()
        .map(|c| OpenChange {
            original: c.original.filter(|_| c.original_patch.is_none()),
            proposed: c.proposed.unwrap_or_default(),
            deleted: c.deleted,
            path: c.file_path,
        })
        .filter(|c| c.deleted || c.original.as_deref() != Some(c.proposed.as_str()))
        .collect()
}

/// Closes the thread's open changes to `paths` with `status`; returns the last message closed in.
pub fn close_changes(
    messages: &mut [ChatMessage],
    paths: &[String],
    status: ChangeStatus,
) -> Option<usize> {
    let mut last = None;
    for (ix, m) in messages.iter_mut().enumerate() {
        let Some(meta) = m.meta.as_mut() else {
            continue;
        };
        if !meta
            .changes
            .iter()
            .any(|c| c.status.is_none() && paths.contains(&c.file_path))
        {
            continue;
        }
        last = Some(ix);
        let (open, shut): (Vec<_>, Vec<_>) = std::mem::take(&mut meta.changes)
            .into_iter()
            .partition(|c| c.status.is_none() && !paths.contains(&c.file_path));
        meta.closed.extend(shut.into_iter().map(|c| Closed {
            status: c.status.unwrap_or(status),
            file_path: c.file_path,
        }));
        meta.changes = open;
    }
    last
}

/// The thread's plan: the steps last approved as the turns since left them; `each_file` while the user
/// asked to see each file's changes before the next and steps are still open.
pub fn plan_of(messages: &[ChatMessage]) -> (Vec<PlanItem>, bool, bool) {
    let mut entries = Vec::new();
    let mut each_file = false;
    for m in messages {
        let Some(meta) = &m.meta else { continue };
        if let Some(plan) = &meta.plan {
            entries.clone_from(plan);
            if m.user() {
                each_file = meta.each_file;
            }
        }
        if matches!(
            &meta.ask,
            Some(StoredAsk::Next {
                dismissed: true,
                ..
            })
        ) {
            each_file = false;
        }
    }
    let open = entries.iter().any(|e| e.status != "completed");
    (entries, open, each_file && open)
}

/// What the agent is told when the user approves a plan.
pub fn plan_prompt(left: &[String], changed: bool) -> String {
    let mut out = format!(
        "The plan is approved{}: carry out its steps in order.",
        if changed {
            ", as the user changed it"
        } else {
            ""
        }
    );
    if !left.is_empty() {
        let _ = write!(
            out,
            " The user left out, so do not do: {}.",
            left.join("; ")
        );
    }
    out
}

/// What the thread says under a run that ended before its answer, beside Continue.
pub fn resume_hint(resume: &str) -> T {
    match resume {
        "steps" => T::ResumeSteps,
        "cut" => T::ResumeCut,
        "stopped" => T::ResumeStopped,
        "budget" => T::ResumeBudget,
        _ => T::ResumeFailed,
    }
}

/// What the next run is told of one that ended before its answer; "" after a finished one.
pub fn resume_note(meta: &Meta) -> String {
    let Some(resume) = &meta.resume else {
        return String::new();
    };
    let why = match resume.as_str() {
        "steps" => "Your last run stopped at its limit of 25 steps, before its answer.",
        "cut" => {
            "Your last answer was cut off by the output limit: go on from where it stops, without repeating it."
        }
        "stopped" => "The user stopped your last run before its answer.",
        "budget" => "Your last run stopped at its token budget, before its answer.",
        _ => "Your last run stopped before its answer, at a request to the model that failed.",
    };
    let steps: Vec<String> = meta
        .steps
        .iter()
        .filter(|s| s.ok)
        .map(|s| {
            [Some(s.tool.as_str()), s.about.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let mut parts = vec![why.to_owned()];
    if !steps.is_empty() {
        let from = steps.len().saturating_sub(40);
        parts.push(format!(
            "Steps it had finished: {}.",
            steps[from..].join("; ")
        ));
    }
    if !meta.changes.is_empty() {
        let files: Vec<&str> = meta.changes.iter().map(|c| c.file_path.as_str()).collect();
        parts.push(format!(
            "The changes it prepared ({}) are still open: read_file shows each file with them, and a new change builds on them.",
            files.join(", ")
        ));
    }
    if resume != "cut" {
        parts.push("Go on from there. Do not redo what is finished.".into());
    }
    parts.join(" ")
}

/// A turn's outcome as the thread keeps its reply: the words, and whether it shows as a failure.
pub fn turn_reply(
    ok: bool,
    reply: &str,
    stopped: bool,
    changed: bool,
    locale: spectrum_ui::Locale,
) -> (String, bool) {
    use spectrum_ui::Message as _;
    use spectrum_ui::i18n::agents::Key as T;
    if stopped {
        return if reply.trim().is_empty() {
            (T::StoppedBeforeFinished.text(locale).to_owned(), true)
        } else {
            (reply.to_owned(), false)
        };
    }
    if ok {
        let text = if !reply.is_empty() {
            reply.to_owned()
        } else if changed {
            "The changes are ready to review.".into()
        } else {
            "No changes were suggested.".into()
        };
        return (text, false);
    }
    let reply = if reply.is_empty() {
        T::AiRequestFailed.text(locale)
    } else {
        reply
    };
    (T::RequestFailed.fill(locale, &[("error", &reply)]), true)
}

/// The waiting question or plan: the thread's last message's, while not dismissed.
pub fn waiting_ask(messages: &[ChatMessage]) -> Option<StoredAsk> {
    messages
        .last()?
        .meta
        .as_ref()?
        .ask
        .clone()
        .filter(|a| !a.dismissed())
}

/// Closes the waiting question unanswered (its card's Cancel).
pub fn dismiss_ask(messages: &mut [ChatMessage]) {
    if let Some(ask) = messages
        .last_mut()
        .and_then(|m| m.meta.as_mut())
        .and_then(|m| m.ask.as_mut())
    {
        ask.dismiss();
    }
}

/// The thread's last texts, which a run without a kept conversation starts from.
pub fn history(messages: &[ChatMessage]) -> Vec<(bool, String)> {
    let said: Vec<_> = messages
        .iter()
        .filter(|m| !m.content.is_empty() && !m.meta.as_ref().is_some_and(|m| m.error))
        .map(|m| (!m.user(), m.content.clone()))
        .collect();
    said[said.len().saturating_sub(HISTORY)..].to_vec()
}

#[cfg(test)]
mod tests;
