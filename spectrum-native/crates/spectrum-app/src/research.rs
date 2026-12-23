//! Research in the sidebar (Blueprint 6; 2.8's `ResearchPanel.tsx`): Search across the enabled sources with
//! the user's pinned pills and a `+ Sources` popover (discipline presets, the zero-key extras, the key sources
//! with their keys in the keystore), saved sessions with Keep/Drop and Add to .bib, Find citations for
//! selection and the agent tasks; the Claims Ledger; and Zotero (status, permission, cite, library search,
//! the project's collection). The logic is spectrum-references'; this is its window.

pub(crate) mod services;
mod sources;
#[cfg(test)]
mod tests;
mod view;
mod zotero;

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription,
    Task, Window,
};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_i18n::research::Key as R;
use spectrum_references::research::{
    ResearchQuery, ResearchSession, ResearchTask, Services, SessionChange, SessionSummary,
    add_results, delete_session, get_session, list_sessions, search_research, update_session,
};
use spectrum_references::{ClaimRow, LibraryItem, Suggested, Zotero, ZoteroStatus};
use spectrum_ui::input::{InputEvent, InputState};
use spectrum_ui::{Tone, show_notice, tr, tr_fill};

use crate::rows::RowKeys;
use crate::runtime::spawn_tokio;

/// The Research tab's "Pin in Settings": Settings opens on Search & Web, where "Research sources" picks
/// and orders the pinned pills (`researchPinnedSources`).
pub fn pin_in_settings(window: &mut Window, cx: &mut App) {
    cx.set_global(crate::settings::OpenAt(
        crate::settings::catalogue::Pane::Search,
    ));
    window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
}

/// The selected text in the editor, for Find citations for selection.
pub type SelectionFn = Rc<dyn Fn(&App) -> Option<String>>;

pub enum ResearchEvent {
    /// Cite these keys at the cursor, as the open document writes citations.
    Cite(Vec<String>),
    /// Entries went into the project's `.bib` (the Zotero collection follows).
    BibWritten { added: Vec<String> },
    /// A sync of the project's Zotero collection ended.
    ZoteroSynced(spectrum_references::SyncOutcome),
    /// Show a claim's line.
    Jump { file: String, line: u32 },
    /// Open a project file (a PDF a claim was checked in).
    Open(PathBuf),
    /// Run an agent task with the open session.
    Task(ResearchTask),
    /// A claim to revisit, as a to-do linked to its line (RS10).
    AddTodo {
        text: String,
        file: String,
        line: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Search,
    Claims,
    Zotero,
}

/// Which results the open session lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    All,
    Kept,
    Dropped,
    Undecided,
}

impl Show {
    const ALL: [Self; 4] = [Self::All, Self::Kept, Self::Dropped, Self::Undecided];

    /// Its chip's words, a template with the `{count}`.
    fn label(self) -> R {
        match self {
            Self::All => R::ResearchShowAll,
            Self::Kept => R::ResearchShowKept,
            Self::Dropped => R::ResearchShowDropped,
            Self::Undecided => R::ResearchShowUndecided,
        }
    }

    fn shows(self, decision: &str) -> bool {
        match self {
            Self::All => true,
            Self::Kept => decision == "keep",
            Self::Dropped => decision == "drop",
            Self::Undecided => decision.is_empty(),
        }
    }
}

// independent switches of the panel, not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct ResearchPanel {
    focus_handle: FocusHandle,
    root: PathBuf,
    paths: Option<AppPaths>,
    pub(crate) tab: Tab,
    question: Entity<InputState>,
    year_from: Entity<InputState>,
    year_to: Entity<InputState>,
    preprints: bool,
    triage: bool,
    /// `researchPinnedSources`, in the user's order.
    pub(crate) pinned: Vec<String>,
    /// The sources this search asks.
    pub(crate) chosen: BTreeSet<String>,
    /// Key sources whose key is set.
    pub(crate) keyed: BTreeSet<String>,
    pub(crate) sources_open: bool,
    /// The key source whose key is being typed.
    key_entry: Option<(&'static str, Entity<InputState>)>,
    pub(crate) sessions: Vec<SessionSummary>,
    pub(crate) session: Option<ResearchSession>,
    /// How many choices and reasons are being saved.
    saving: usize,
    /// Reads the session being opened.
    opening: Task<()>,
    show: Show,
    /// What runs: "search", "add", "suggest", or a result's id and action.
    busy: Option<String>,
    pub(crate) status: String,
    pub(crate) claims: Vec<ClaimRow>,
    worst: bool,
    zotero: Zotero,
    zotero_status: Option<ZoteroStatus>,
    zotero_query: Entity<InputState>,
    library: Vec<LibraryItem>,
    zotero_note: String,
    suggestions: Option<(Suggested, BTreeSet<usize>)>,
    /// A decided result's reason box, by result id, with the decision it was made for.
    pub(crate) reasons: HashMap<String, (String, Entity<InputState>, Subscription)>,
    selection: SelectionFn,
    /// The keys of the results, or of the sessions and suggestions, top to bottom; and the scroll.
    rows: RowKeys,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ResearchEvent> for ResearchPanel {}

impl Focusable for ResearchPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn year(input: &Entity<InputState>, cx: &App) -> Result<Option<i32>, ()> {
    let text = input.read(cx).value().trim().to_owned();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<i32>()
        .ok()
        .filter(|y| (1000..=9999).contains(y))
        .map(Some)
        .ok_or(())
}

impl ResearchPanel {
    pub fn new(
        root: PathBuf,
        paths: Option<AppPaths>,
        selection: SelectionFn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let question = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(cx, R::ResearchQuestionPlaceholder))
        });
        let year_from =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(cx, R::ResearchYearFrom)));
        let year_to =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(cx, R::ResearchYearTo)));
        let zotero_query = cx
            .new(|cx| InputState::new(window, cx).placeholder(tr(cx, R::ZoteroSearchPlaceholder)));
        let subscriptions = vec![
            cx.subscribe_in(&question, window, |this, _, e: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = e {
                    this.search(cx);
                }
            }),
            cx.subscribe_in(&zotero_query, window, |this, _, e: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = e {
                    this.search_library(cx);
                }
            }),
        ];
        let defaults = spectrum_references::research::sources::DEFAULT_PINNED;
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            zotero: services::zotero(paths.as_ref()),
            root,
            paths,
            tab: Tab::Search,
            question,
            year_from,
            year_to,
            preprints: true,
            triage: false,
            pinned: defaults.iter().map(|s| (*s).to_owned()).collect(),
            chosen: defaults.iter().map(|s| (*s).to_owned()).collect(),
            keyed: BTreeSet::new(),
            sources_open: false,
            key_entry: None,
            sessions: Vec::new(),
            session: None,
            saving: 0,
            opening: Task::ready(()),
            show: Show::All,
            busy: None,
            status: String::new(),
            claims: Vec::new(),
            worst: true,
            zotero_status: None,
            zotero_query,
            library: Vec::new(),
            zotero_note: String::new(),
            suggestions: None,
            reasons: HashMap::new(),
            selection,
            rows: RowKeys::default(),
            _subscriptions: subscriptions,
        };
        this.reload(cx);
        this
    }

    /// Reads the sessions, the claims, the pinned sources and which key sources have keys.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (root, paths) = (self.root.clone(), self.paths.clone());
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let loaded = services::load(paths.as_ref());
                    let pinned =
                        spectrum_references::research::sources::pinned_sources(&loaded.settings);
                    let keyed: BTreeSet<String> = loaded.keys.source_keys.into_keys().collect();
                    (
                        list_sessions(&root),
                        spectrum_references::list_claims(&root),
                        pinned,
                        keyed,
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (sessions, claims, pinned, keyed) = read;
                this.sessions = sessions;
                this.claims = claims;
                if this.pinned != pinned {
                    this.chosen = pinned.iter().cloned().collect();
                    this.pinned = pinned;
                }
                this.keyed = keyed;
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens or closes the `+ Sources` popover.
    pub fn set_sources_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.sources_open = open;
        cx.notify();
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        if tab == Tab::Zotero && self.zotero_status.is_none() {
            self.zotero_refresh(cx);
        }
        cx.notify();
    }

    fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    /// The chosen sources that can search now (a key source only with its key).
    fn ready_sources(&self) -> Vec<String> {
        spectrum_references::research::sources::all_sources()
            .iter()
            .filter(|s| {
                self.chosen.contains(s.id()) && (!s.needs_key() || self.keyed.contains(s.id()))
            })
            .map(|s| s.id().to_owned())
            .collect()
    }

    /// Searches the question into the open session (a new one when none is open).
    pub fn search(&mut self, cx: &mut Context<Self>) {
        let question = self.question.read(cx).value().trim().to_owned();
        let sources = self.ready_sources();
        if question.is_empty() || sources.is_empty() || self.is_busy() {
            if sources.is_empty() {
                self.status = tr(cx, R::ResearchChooseSource).into();
                cx.notify();
            }
            return;
        }
        let (Ok(year_from), Ok(year_to)) = (year(&self.year_from, cx), year(&self.year_to, cx))
        else {
            self.status = tr(cx, R::ResearchYearsInvalid).into();
            cx.notify();
            return;
        };
        if let (Some(a), Some(b)) = (year_from, year_to)
            && a > b
        {
            self.status = tr(cx, R::ResearchYearsInvalid).into();
            cx.notify();
            return;
        }
        let query = ResearchQuery {
            question,
            sources,
            year_from,
            year_to,
            preprints: self.preprints,
            triage: self.triage,
            session_id: self.session.as_ref().map(|s| s.id.clone()),
        };
        self.busy = Some("search".into());
        self.status = tr(cx, R::ResearchSearching).into();
        cx.notify();
        let (root, paths, zotero) = (self.root.clone(), self.paths.clone(), self.zotero.clone());
        let asked_in = query.session_id.clone();
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .map_err(|e| e.to_string())?;
                let services = Services {
                    resolver: &loaded.resolver,
                    search: loaded.search.as_ref(),
                    zotero: Some(&zotero),
                    model: loaded.search_model.as_ref(),
                };
                search_research(&root, &query, &loaded.keys, services)
                    .await
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match out {
                    // gone elsewhere meanwhile: the list has the new results
                    Ok(_) if !this.shows(asked_in.as_deref()) => {
                        this.status.clear();
                        this.reload(cx);
                    }
                    Ok(session) => {
                        let failed = session.runs.last().map_or(0, |r| {
                            r.per_source.values().filter(|s| s.error.is_some()).count()
                        });
                        let found = counted(
                            cx,
                            session.results.len(),
                            R::ResearchResultsOne,
                            R::ResearchResultsMany,
                        );
                        this.status = if failed > 0 {
                            let failed =
                                counted(cx, failed, R::ResearchFailedOne, R::ResearchFailedMany);
                            sentences(cx, &[found, failed])
                        } else {
                            found
                        };
                        this.session = Some(session);
                        this.show = Show::All;
                        this.reload(cx);
                    }
                    Err(e) => this.status = tr_fill(cx, R::ResearchSearchFailed, &[("error", &e)]),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether the open session is still `id` (`None`: the list of them).
    fn shows(&self, id: Option<&str>) -> bool {
        self.session.as_ref().map(|s| s.id.as_str()) == id
    }

    pub fn open_session(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.status.clear();
        self.show = Show::All;
        let Some(id) = id else {
            self.session = None;
            self.opening = Task::ready(());
            cx.notify();
            return;
        };
        let root = self.root.clone();
        self.opening = cx.spawn(async move |this, cx| {
            let got = cx
                .background_executor()
                .spawn(async move { get_session(&root, &id) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match got {
                    Ok(s) => this.session = Some(s),
                    Err(e) => this.status = e.to_string(),
                }
                cx.notify();
            });
        });
    }

    fn delete_session(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let root = self.root.clone();
        let [title, body, delete] = [
            R::ResearchDeleteSessionTitle,
            R::ResearchDeleteSessionBody,
            R::ResearchDelete,
        ]
        .map(|k| tr(cx, k).into());
        spectrum_ui::confirm(window, cx, title, body, delete, move |_, cx| {
            let id = id.clone();
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = delete_session(&root, &id) {
                    this.status = e.to_string();
                }
                if this.session.as_ref().is_some_and(|s| s.id == id) {
                    this.session = None;
                }
                this.reload(cx);
                cx.notify();
            });
        });
    }

    /// Keep or Drop (the same again clears it), saved at once.
    fn decide(&mut self, id: &str, decision: &str, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(r) = session.results.iter_mut().find(|r| r.id == id) else {
            return;
        };
        let next = if r.decision == decision {
            None
        } else {
            Some(decision.to_owned())
        };
        next.clone().unwrap_or_default().clone_into(&mut r.decision);
        self.save_field(id, "decision", next, cx);
    }

    /// One field of a result, saved.
    fn save_field(&mut self, id: &str, field: &str, value: Option<String>, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        let change = SessionChange {
            question: None,
            results: vec![(
                id.to_owned(),
                [(field.to_owned(), value)].into_iter().collect(),
            )],
        };
        let (root, sid) = (self.root.clone(), session.id.clone());
        let saved_in = sid.clone();
        self.saving += 1;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move { update_session(&root, &sid, &change).await })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update(cx, |this, cx| {
                this.saving -= 1;
                match out {
                    // the answer to the last save has every choice made since; a session left stays left
                    Ok(s) if this.saving == 0 && this.shows(Some(&saved_in)) => {
                        this.session = Some(s);
                    }
                    Ok(_) => {}
                    Err(e) => this.status = tr_fill(cx, R::ResearchSaveFailed, &[("error", &e)]),
                }
                this.reload(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The decided results' reason boxes (“Why keep it?”), made as they're shown; saved on Enter or leaving.
    pub(crate) fn sync_reasons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let decided: Vec<(String, String, String)> = self
            .session
            .as_ref()
            .map(|s| {
                s.results
                    .iter()
                    .filter(|r| !r.decision.is_empty())
                    .map(|r| (r.id.clone(), r.decision.clone(), r.reason.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.reasons
            .retain(|id, (d, ..)| decided.iter().any(|(i, dd, _)| i == id && dd == d));
        for (id, decision, reason) in decided {
            if self.reasons.contains_key(&id) {
                continue;
            }
            let hint = tr(
                cx,
                if decision == "keep" {
                    R::ResearchWhyKeep
                } else {
                    R::ResearchWhyDrop
                },
            );
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .default_value(reason)
            });
            let rid = id.clone();
            let sub = cx.subscribe_in(&input, window, move |this, input, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    let text: String = input.read(cx).value().trim().chars().take(2000).collect();
                    let Some(r) = this
                        .session
                        .as_mut()
                        .and_then(|s| s.results.iter_mut().find(|r| r.id == rid))
                    else {
                        return;
                    };
                    if r.reason != text {
                        text.clone_into(&mut r.reason);
                        let value = (!text.is_empty()).then_some(text);
                        this.save_field(&rid.clone(), "reason", value, cx);
                    }
                }
            });
            self.reasons.insert(id, (decision, input, sub));
        }
    }

    /// Open note (`research/notes/<stem>.md`, made the first time) or Get PDF (`research/papers/`).
    fn keep_file(&mut self, id: &str, pdf: bool, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        if self.is_busy() {
            return;
        }
        self.busy = Some(format!("{id}:{}", if pdf { "pdf" } else { "note" }));
        self.status.clear();
        cx.notify();
        let (root, paths) = (self.root.clone(), self.paths.clone());
        let (sid, rid) = (session.id.clone(), id.to_owned());
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                let kept = if pdf {
                    let loaded =
                        tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                            .await
                            .map_err(|e| e.to_string())?;
                    let email = loaded.settings.unpaywall_email.trim().to_owned();
                    spectrum_references::research::fetch_pdf(
                        &loaded.resolver.http,
                        &root,
                        &sid,
                        &rid,
                        &email,
                    )
                    .await
                } else {
                    spectrum_references::research::open_note(&root, &sid, &rid).await
                };
                kept.map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match out {
                    Ok(kept) if pdf => {
                        this.status = if kept.existing {
                            tr_fill(cx, R::ResearchPdfExists, &[("path", &kept.path)])
                        } else {
                            tr_fill(cx, R::ResearchPdfSaved, &[("path", &kept.path)])
                        };
                    }
                    Ok(kept) => cx.emit(ResearchEvent::Open(PathBuf::from(kept.path))),
                    Err(e) => this.status = e,
                }
                this.reload(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Adds results to the `.bib` (the kept ones not in it when `ids` is `None`); `cite` cites them after.
    fn add(&mut self, ids: Option<Vec<String>>, cite: bool, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        if self.is_busy() {
            return;
        }
        self.busy = Some(match &ids {
            Some(ids) if cite => format!("{}:cite", ids.join(",")),
            _ => "add".into(),
        });
        cx.notify();
        let (root, paths, zotero, sid) = (
            self.root.clone(),
            self.paths.clone(),
            self.zotero.clone(),
            session.id.clone(),
        );
        let added_in = sid.clone();
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .map_err(|e| e.to_string())?;
                let services = Services {
                    resolver: &loaded.resolver,
                    search: loaded.search.as_ref(),
                    zotero: Some(&zotero),
                    model: loaded.model.as_ref(),
                };
                add_results(&root, &sid, ids.as_deref(), "", services)
                    .await
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match out {
                    Ok((results, resolved, session)) => {
                        let title = |id: &str| {
                            session.results.iter().find(|r| r.id == id).map_or_else(
                                || id.to_owned(),
                                |r| tr_fill(cx, R::ResearchQuoted, &[("text", &r.title)]),
                            )
                        };
                        let added: Vec<String> = resolved.added();
                        let failed: Vec<String> = results
                            .iter()
                            .filter(|r| r.key.is_empty())
                            .map(|r| {
                                let item = title(&r.id);
                                if r.message.is_empty() {
                                    item
                                } else {
                                    with_reason(cx, &item, &r.message)
                                }
                            })
                            .collect();
                        let mut notes = Vec::new();
                        if !added.is_empty() {
                            notes.push(tr_fill(
                                cx,
                                R::ResearchAddedTo,
                                &[("keys", &added.join(", ")), ("file", &resolved.bib_file)],
                            ));
                        }
                        if !failed.is_empty() {
                            notes.push(couldnt_add(cx, &failed));
                        }
                        if results.iter().any(|r| !r.key.is_empty()) && !resolved.bib_included {
                            notes.push(tr_fill(
                                cx,
                                R::ResearchBibNotIncluded,
                                &[("file", &resolved.bib_file)],
                            ));
                        }
                        this.status = sentences(cx, &notes);
                        if !added.is_empty() {
                            cx.emit(ResearchEvent::BibWritten { added });
                        }
                        let keys: Vec<String> = results
                            .iter()
                            .filter(|r| !r.key.is_empty())
                            .map(|r| r.key.clone())
                            .collect();
                        if cite && !keys.is_empty() {
                            cx.emit(ResearchEvent::Cite(keys));
                        }
                        if this.shows(Some(&added_in)) {
                            this.session = Some(session);
                        }
                    }
                    Err(e) => this.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Cites a result at the cursor: under its key when the `.bib` has it, else added first.
    fn cite(&mut self, id: &str, cx: &mut Context<Self>) {
        let known = self
            .session
            .as_ref()
            .and_then(|s| s.results.iter().find(|r| r.id == id))
            .map(|r| r.in_bib.clone())
            .unwrap_or_default();
        if known.is_empty() {
            self.add(Some(vec![id.to_owned()]), true, cx);
        } else {
            cx.emit(ResearchEvent::Cite(vec![known]));
        }
    }

    /// Find citations for selection: candidate papers for the editor's selection.
    pub fn find_citations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(passage) = (self.selection)(cx).filter(|s| !s.trim().is_empty()) else {
            let notice = UserNotice::new(
                tr(cx, R::ResearchSelectTextTitle),
                tr(cx, R::ResearchSelectTextBody),
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        };
        if self.is_busy() {
            return;
        }
        self.busy = Some("suggest".into());
        self.suggestions = None;
        self.status = tr(cx, R::ResearchLookingForPapers).into();
        cx.notify();
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .map_err(|e| e.to_string())?;
                spectrum_references::suggest_citations(
                    &loaded.resolver,
                    loaded.search.as_ref(),
                    loaded.search_model.as_ref(),
                    &passage,
                    5,
                )
                .await
                .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match out {
                    Ok(found) => {
                        let none = found
                            .papers
                            .is_empty()
                            .then(|| tr(cx, R::ResearchNoPapers).to_owned());
                        let parts: Vec<String> = found
                            .note
                            .clone()
                            .into_iter()
                            .map(|n| n.trim().to_owned())
                            .chain(none)
                            .collect();
                        this.status = sentences(cx, &parts);
                        let all = (0..found.papers.len()).collect();
                        this.suggestions = Some((found, all));
                    }
                    Err(e) => this.status = tr_fill(cx, R::ResearchSearchFailed, &[("error", &e)]),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The picked suggestions into the `.bib` through the resolver, then cited.
    fn add_suggestions(&mut self, cx: &mut Context<Self>) {
        let Some((found, picked)) = &self.suggestions else {
            return;
        };
        let lookups: Vec<(String, String)> = found
            .papers
            .iter()
            .enumerate()
            .filter(|(i, _)| picked.contains(i))
            .map(|(_, p)| (p.title.clone(), p.lookup().to_owned()))
            .collect();
        if lookups.is_empty() || self.is_busy() {
            return;
        }
        self.busy = Some("add".into());
        self.status = tr(cx, R::ResearchAddingToBib).into();
        cx.notify();
        let (root, paths) = (self.root.clone(), self.paths.clone());
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .map_err(|e| e.to_string())?;
                let (mut keys, mut added, mut failed) = (Vec::new(), Vec::new(), Vec::new());
                for (title, lookup) in lookups {
                    if lookup.is_empty() {
                        failed.push((title, None));
                        continue;
                    }
                    match spectrum_references::add_reference(
                        &loaded.resolver,
                        &root,
                        &lookup,
                        "",
                        false,
                    )
                    .await
                    {
                        Ok(res) => {
                            for r in res.results {
                                if !r.key.is_empty()
                                    && matches!(
                                        r.status,
                                        spectrum_references::Status::Added
                                            | spectrum_references::Status::Duplicate
                                    )
                                {
                                    if r.status == spectrum_references::Status::Added {
                                        added.push(r.key.clone());
                                    }
                                    if !keys.contains(&r.key) {
                                        keys.push(r.key);
                                    }
                                } else {
                                    failed.push((title.clone(), Some(r.message)));
                                }
                            }
                        }
                        Err(e) => failed.push((title, Some(e.to_string()))),
                    }
                }
                Ok::<_, String>((keys, added, failed))
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match out {
                    Ok((keys, added, failed)) => {
                        let mut notes = vec![if keys.is_empty() {
                            tr(cx, R::ResearchNothingAdded).to_owned()
                        } else {
                            tr_fill(cx, R::ResearchCited, &[("keys", &keys.join(", "))])
                        }];
                        let failed: Vec<String> = failed
                            .iter()
                            .map(|(title, why)| {
                                let why = why
                                    .clone()
                                    .unwrap_or_else(|| tr(cx, R::ResearchNoLookup).to_owned());
                                let item = tr_fill(cx, R::ResearchQuoted, &[("text", title)]);
                                with_reason(cx, &item, &why)
                            })
                            .collect();
                        if !failed.is_empty() {
                            notes.push(couldnt_add(cx, &failed));
                        }
                        this.status = sentences(cx, &notes);
                        if !added.is_empty() {
                            cx.emit(ResearchEvent::BibWritten { added });
                        }
                        if !keys.is_empty() {
                            cx.emit(ResearchEvent::Cite(keys));
                        }
                        this.suggestions = None;
                    }
                    Err(e) => this.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// An agent task, with the open session.
    #[allow(clippy::unused_self)] // a method so the view's menus reach it like the others
    fn task(&mut self, task: ResearchTask, cx: &mut Context<Self>) {
        cx.emit(ResearchEvent::Task(task));
    }

    fn delete_claim(&mut self, id: &str, cx: &mut Context<Self>) {
        self.claims.retain(|c| c.id != id);
        if let Err(e) = spectrum_references::delete_claim(&self.root, id) {
            self.status = tr_fill(cx, R::ResearchDeleteClaimFailed, &[("error", &e)]);
            self.reload(cx);
        }
        cx.notify();
    }
}

/// A count's words: `one` for 1, else `many` with the `{count}`.
pub(crate) fn counted(cx: &App, n: usize, one: R, many: R) -> String {
    if n == 1 {
        tr(cx, one).to_owned()
    } else {
        tr_fill(cx, many, &[("count", &n)])
    }
}

/// Status sentences one after the other, as the UI's language joins them.
fn sentences(cx: &App, parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .fold(String::new(), |acc, p| {
            if acc.is_empty() {
                p.clone()
            } else {
                tr_fill(cx, R::ResearchSentences, &[("first", &acc), ("second", p)])
            }
        })
}

fn with_reason(cx: &App, item: &str, reason: &str) -> String {
    tr_fill(
        cx,
        R::ResearchWithReason,
        &[("item", &item), ("reason", &reason)],
    )
}

fn couldnt_add(cx: &App, failed: &[String]) -> String {
    let items = failed.join(tr(cx, R::ResearchListSeparator));
    tr_fill(cx, R::ResearchCouldntAdd, &[("items", &items)])
}
