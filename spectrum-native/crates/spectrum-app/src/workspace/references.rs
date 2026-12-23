//! Research and the Reference Helper in the workspace: the Research panel in the sidebar's Research tab, the
//! Reference Helper beside the Assistant at the foot of the editor column, a citation put in after the
//! selection as the open document writes it, the Citation Standard written into the main document as one
//! undoable edit, and the project's Zotero collection kept in step after adds.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, Focusable as _, IntoElement, Subscription, Task,
    Window,
};
use spectrum_core::UserNotice;
use spectrum_editor::{Edit, SelectionSet, Transaction};
use spectrum_i18n::research::Key as R;
use spectrum_references::{
    CitationStandard, CiteSyntax, DocLanguage, Locator, SyncOptions, SyncOutcome, citation_command,
    detect_setup, format_citation, one_edit, setup_files, switch_standard,
};
use spectrum_theme::SidebarTab;
use spectrum_ui::{Tone, show_notice, tr, tr_fill};

use super::compile::slashed;
use super::{FileKind, Jump, WorkspaceEvent, WorkspaceView};
use crate::actions::ToggleReferences;
use crate::references::{ReferenceHelper, ReferencesEvent};
use crate::research::{ResearchEvent, ResearchPanel, services};
use crate::runtime::spawn_tokio;

/// How long typing in the main document pauses before its bibliography setup is read again.
const SETUP_PAUSE: Duration = Duration::from_millis(600);

/// The Research panel and the Reference Helper, each made when first shown.
#[derive(Default)]
pub(super) struct Refs {
    pub research: Option<Entity<ResearchPanel>>,
    pub helper: Option<Entity<ReferenceHelper>>,
    /// The foot of the editor column shows the Reference Helper rather than the Assistant.
    pub helper_shown: bool,
    pub open: bool,
    subscriptions: Vec<Subscription>,
    /// Reads the main document's setup again once typing in it pauses.
    setup_task: Option<Task<()>>,
    /// The Zotero sync's fault last told of: said once, not at every try, until a sync works.
    zotero_failed: Option<String>,
}

fn is_document(rel: &Path) -> bool {
    rel.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| {
            matches!(
                e.as_str(),
                "tex" | "ltx" | "typ" | "md" | "markdown" | "qmd" | "rmd"
            )
        })
}

impl WorkspaceView {
    /// The Research panel (made on first use).
    pub fn research(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ResearchPanel> {
        if let Some(r) = &self.refs.research {
            return r.clone();
        }
        let weak = cx.entity().downgrade();
        let selection = std::rc::Rc::new(move |cx: &gpui_kit::App| {
            let w = weak.upgrade()?;
            let w = w.read(cx);
            let doc = w.active()?;
            let range = doc.editor.read(cx).selections().primary().range();
            (!range.is_empty()).then(|| doc.document.read(cx).buffer().slice(range).to_string())
        });
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let root = self.root.clone();
        let panel = cx.new(|cx| ResearchPanel::new(root, paths, selection, window, cx));
        let sub = cx.subscribe_in(&panel, window, Self::on_research_event);
        self.refs.subscriptions.push(sub);
        self.refs.research = Some(panel.clone());
        panel
    }

    /// The Reference Helper (made on first use), its setup read from the main document.
    pub fn reference_helper(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ReferenceHelper> {
        if let Some(h) = &self.refs.helper {
            return h.clone();
        }
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let root = self.root.clone();
        let helper = cx.new(|cx| ReferenceHelper::new(root, paths, window, cx));
        let sub = cx.subscribe_in(&helper, window, Self::on_references_event);
        self.refs.subscriptions.push(sub);
        self.refs.helper = Some(helper.clone());
        helper
    }

    /// Shows the sidebar's Research tab.
    pub fn show_research(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ResearchPanel> {
        self.tab = SidebarTab::Research;
        self.sidebar_open = true;
        cx.notify();
        self.research(window, cx)
    }

    pub fn reference_helper_open(&self) -> bool {
        self.refs.open && self.refs.helper_shown
    }

    /// Shows the foot of the editor column with the Reference Helper (or the Assistant) in it.
    pub fn show_reference_helper(
        &mut self,
        shown: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if shown {
            let helper = self.reference_helper(window, cx);
            self.read_setup(cx);
            helper.update(cx, |h, cx| h.focus_input(window, cx));
            self.refs.open = true;
            self.refs.helper_shown = true;
        } else {
            self.refs.helper_shown = false;
            self.refs.open = false;
            if !self.assistant_open() {
                self.set_assistant_open(true, window, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn on_toggle_references(
        &mut self,
        _: &ToggleReferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = !self.reference_helper_open();
        if shown {
            self.show_reference_helper(true, window, cx);
        } else {
            self.refs.open = false;
            cx.notify();
        }
    }

    pub(super) fn sidebar_tab_changed(
        &mut self,
        tab: SidebarTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if tab == SidebarTab::Research {
            self.research(window, cx);
        }
    }

    /// The foot of the editor column: the Assistant or the Reference Helper. Each draws the two tabs in
    /// its own header (Blueprints 5 and 6B).
    pub(super) fn bottom_slot(&self, _: &mut Context<Self>) -> Option<AnyElement> {
        if self.refs.open && self.refs.helper_shown {
            return self.refs.helper.clone().map(IntoElement::into_any_element);
        }
        self.assistant
            .as_ref()
            .filter(|a| a.open)
            .map(|a| a.panel.clone().into_any_element())
    }

    fn on_research_event(
        &mut self,
        _: &Entity<ResearchPanel>,
        event: &ResearchEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ResearchEvent::Cite(keys) => self.insert_citation(keys.clone(), None, window, cx),
            ResearchEvent::BibWritten { added } => self.bib_written(added.clone(), cx),
            ResearchEvent::ZoteroSynced(outcome) => self.zotero_synced(outcome, cx),
            ResearchEvent::Jump { file, line } => {
                let line = usize::try_from(line.saturating_sub(1)).unwrap_or(0);
                self.jump_to(Path::new(file), Jump::Line(line), window, cx);
            }
            ResearchEvent::Open(rel) => self.open(rel, window, cx),
            ResearchEvent::Task(task) => self.research_task(task.clone(), window, cx),
            ResearchEvent::AddTodo { text, file, line } => {
                let link = spectrum_core::todos::TodoLink::Line(spectrum_core::todos::LineLink {
                    file: file.clone(),
                    line: *line,
                    ..spectrum_core::todos::LineLink::default()
                });
                let added = self.todos.store.update(cx, |s, cx| {
                    s.add(
                        text,
                        Some(link),
                        None,
                        spectrum_core::todos::Placement::Added,
                        cx,
                    )
                });
                if added.is_some() {
                    let notice = UserNotice::new(tr(cx, R::ResearchAddedTodo), "");
                    show_notice(window, cx, &notice, Tone::Success);
                }
            }
        }
    }

    /// Research's agent task (RS9): the agent workspace opens with it in the message box, its skill, persona
    /// and Plan picked, and the research session read to go with it.
    fn research_task(
        &mut self,
        task: spectrum_references::research::ResearchTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let research = match task.research.clone() {
                Some(id) => {
                    cx.background_spawn(async move {
                        spectrum_references::research::get_session(&root, &id)
                            .ok()
                            .map(|s| spectrum_references::research::session_context(&s))
                    })
                    .await
                }
                None => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.set_agent_open(true, window, cx);
                if let Some(agent) = &this.agent {
                    agent.panel.update(cx, |p, cx| {
                        p.take_task(
                            &task.prompt,
                            task.skill,
                            task.persona,
                            task.plan,
                            research,
                            window,
                            cx,
                        );
                    });
                }
            });
        })
        .detach();
    }

    fn on_references_event(
        &mut self,
        _: &Entity<ReferenceHelper>,
        event: &ReferencesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ReferencesEvent::Cite { keys, locator } => {
                self.insert_citation(keys.clone(), locator.clone(), window, cx);
            }
            ReferencesEvent::BibWritten { added } => self.bib_written(added.clone(), cx),
            ReferencesEvent::SwitchStandard { standard, biblatex } => {
                self.switch_standard(*standard, *biblatex, window, cx);
            }
            ReferencesEvent::FindCitations => {
                self.tab = SidebarTab::Research;
                self.sidebar_open = true;
                let panel = self.research(window, cx);
                panel.update(cx, |p, cx| {
                    p.set_tab(crate::research::Tab::Search, cx);
                    p.open_session(None, cx);
                    p.find_citations(window, cx);
                });
                cx.notify();
            }
            ReferencesEvent::ShowAssistant => self.show_reference_helper(false, window, cx),
            ReferencesEvent::Close => {
                self.refs.open = false;
                if let Some(editor) = self.editor() {
                    window.focus(&editor.focus_handle(cx), cx);
                }
                cx.notify();
            }
        }
    }

    /// The project's Zotero collection brought up to the `.bib` (adding only): on opening, on coming back to the
    /// window, and after a `.bib` is saved (Z5). Without a Zotero key it does nothing.
    pub fn zotero_follow(&mut self, cx: &mut Context<Self>) {
        self.bib_written(Vec::new(), cx);
    }

    /// The project's Zotero collection follows the entries just written.
    pub(super) fn bib_written(&mut self, added: Vec<String>, cx: &mut Context<Self>) {
        if let Some(panel) = &self.refs.research {
            panel.update(cx, |p, cx| p.zotero_sync(added, cx));
            return;
        }
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let root = self.root.clone();
        let pulling = crate::github::hub(cx).read(cx).pulling(&root);
        cx.spawn(async move |this, cx| {
            let zotero = services::zotero(paths.as_ref());
            let options = SyncOptions {
                added,
                pulling,
                ..SyncOptions::default()
            };
            let out =
                spawn_tokio(async move { zotero.sync_collection(&root, &options).await }).await;
            if let Ok(outcome) = out {
                let _ = this.update(cx, |this, cx| this.zotero_synced(&outcome, cx));
            }
        })
        .detach();
    }

    /// Says when a sync fails, once for each fault: the syncs start by themselves, so nothing else would.
    /// Zotero closed, read-only or not allowed yet is no fault; the Zotero tab tells of those.
    pub(super) fn zotero_synced(&mut self, outcome: &SyncOutcome, cx: &mut Context<Self>) {
        match outcome {
            SyncOutcome::Error(why) if self.refs.zotero_failed.as_ref() != Some(why) => {
                self.refs.zotero_failed = Some(why.clone());
                let notice = UserNotice::new(tr(cx, R::ZoteroSyncFailed), why.clone());
                cx.emit(WorkspaceEvent::Failed(notice));
            }
            SyncOutcome::Synced { .. } => self.refs.zotero_failed = None,
            _ => {}
        }
    }

    /// The main document (else the open one), its text from the editor when it's open.
    fn main_target(&self) -> Option<PathBuf> {
        self.main_file
            .clone()
            .or_else(|| self.open_file.clone().filter(|f| is_document(f)))
    }

    /// An edit to the main document: its setup is read again once typing pauses, while the helper shows.
    pub(super) fn setup_edited(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !self.reference_helper_open() || self.main_target().as_ref() != Some(&self.docs[ix].rel)
        {
            return;
        }
        self.refs.setup_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETUP_PAUSE).await;
            let _ = this.update(cx, Self::read_setup);
        }));
    }

    /// Another main document: what the last change did to the old one goes, and its setup is read.
    pub(super) fn setup_of_new_main(&mut self, cx: &mut Context<Self>) {
        if let Some(helper) = &self.refs.helper {
            helper.update(cx, |h, _| h.change = None);
        }
        self.read_setup(cx);
    }

    /// Reads the main document's bibliography setup for the Reference Helper.
    pub(super) fn read_setup(&mut self, cx: &mut Context<Self>) {
        let (Some(helper), Some(main)) = (self.refs.helper.clone(), self.main_target()) else {
            return;
        };
        let language = DocLanguage::from_path(&main);
        if let Some(ix) = self.doc_index(&main) {
            let text = self.docs[ix].document.read(cx).buffer().text();
            let outside = setup_files(&self.root, &slashed(&main));
            helper.update(cx, |h, cx| h.set_document(&text, language, &outside, cx));
            return;
        }
        let root = self.root.clone();
        cx.spawn(async move |_, cx| {
            let (text, outside) = cx
                .background_executor()
                .spawn(async move {
                    (
                        std::fs::read_to_string(root.join(&main)).unwrap_or_default(),
                        setup_files(&root, &slashed(&main)),
                    )
                })
                .await;
            let () = helper.update(cx, |h, cx| h.set_document(&text, language, &outside, cx));
        })
        .detach();
    }

    /// Cites `keys` just after the selection in the open document, in the command the main file's packages call
    /// for (`\parencite`, `\citep`, `\cite`), Typst's `@key` or pandoc's `[@key]`.
    pub fn insert_citation(
        &mut self,
        keys: Vec<String>,
        locator: Option<Locator>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rel) = self
            .open_file
            .clone()
            .filter(|f| is_document(f) && self.doc_index(f).is_some())
        else {
            let notice = UserNotice::new(
                tr_fill(cx, R::RefAdded, &[("keys", &keys.join(", "))]),
                tr(cx, R::RefOpenDocToCite),
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        };
        let syntax = CiteSyntax::from_path(&rel);
        let main = self.main_file.clone();
        let main_text = main
            .as_ref()
            .and_then(|m| self.doc_index(m))
            .map(|ix| self.docs[ix].document.read(cx).buffer().text());
        let file = main.map(|m| self.root.join(m));
        cx.spawn_in(window, async move |this, cx| {
            let source = match (main_text, file) {
                (Some(t), _) => t,
                (None, Some(f)) => {
                    cx.background_executor()
                        .spawn(async move { std::fs::read_to_string(f).unwrap_or_default() })
                        .await
                }
                (None, None) => String::new(),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let command = if syntax == CiteSyntax::Latex {
                    citation_command(&source)
                } else {
                    ""
                };
                let citation = format_citation(syntax, command, &keys, locator.as_ref());
                this.put_after_selection(&rel, &citation, syntax == CiteSyntax::Latex, window, cx);
            });
        })
        .detach();
    }

    fn put_after_selection(
        &mut self,
        rel: &Path,
        citation: &str,
        tie: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.doc_index(rel) else {
            return;
        };
        let editor = self.docs[ix].editor.clone();
        let at = editor.read(cx).selections().primary().range().end;
        let before = self.docs[ix]
            .document
            .read(cx)
            .buffer()
            .slice(at.saturating_sub(4)..at)
            .to_string();
        // a citation right after a word is tied to it (`text~\cite{…}`), as 2.8 did
        let text = if tie
            && before
                .chars()
                .last()
                .is_some_and(|c| !c.is_whitespace() && c != '~' && c != '{')
        {
            format!("~{citation}")
        } else {
            citation.to_owned()
        };
        let end = at + text.len();
        editor.update(cx, |e, cx| {
            e.edit(
                Transaction::new(vec![Edit::new(at..at, &text)])
                    .with_selections(SelectionSet::cursor(end)),
                cx,
            );
        });
        window.focus(&editor.focus_handle(cx), cx);
    }

    /// Writes `standard` into the main document's bibliography setup as one undoable edit (the document opened
    /// first when it isn't), and says what changed.
    pub fn switch_standard(
        &mut self,
        standard: CitationStandard,
        biblatex: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(main) = self.main_target() else {
            let notice = UserNotice::new(tr(cx, R::RefNoMainTitle), tr(cx, R::RefNoMainBody));
            show_notice(window, cx, &notice, Tone::Info);
            return;
        };
        if self.doc_index(&main).is_some() {
            self.apply_standard(&main, standard, biblatex, window, cx);
            return;
        }
        self.open(&main, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..100 {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let ready = this
                    .update(cx, |this, _| this.doc_index(&main).is_some())
                    .unwrap_or(true);
                if ready {
                    break;
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.apply_standard(&main, standard, biblatex, window, cx);
            });
        })
        .detach();
    }

    fn apply_standard(
        &mut self,
        main: &Path,
        standard: CitationStandard,
        biblatex: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.doc_index(main) else {
            return;
        };
        let text = self.docs[ix].document.read(cx).buffer().text();
        let language = DocLanguage::from_path(main);
        let bibs: Vec<String> = self
            .items
            .iter()
            .filter(|i| i.kind == FileKind::Bibliography)
            .map(|i| slashed(&i.rel))
            .collect();
        let outside = setup_files(&self.root, &slashed(main));
        match switch_standard(&text, language, standard, biblatex, &bibs, &outside) {
            Ok(done) => {
                if done.text != text {
                    let (range, with) = one_edit(&text, &done.text);
                    let editor = self.docs[ix].editor.clone();
                    editor.update(cx, |e, cx| {
                        e.edit(Transaction::new(vec![Edit::new(range, &with)]), cx);
                    });
                }
                if let Some(helper) = &self.refs.helper {
                    let from = detect_setup(&text, language).standard;
                    helper.update(cx, |h, cx| {
                        h.note_switch(&text, &done.text, from, standard, cx);
                        h.set_setup(detect_setup(&done.text, language), cx);
                    });
                }
                let notice = UserNotice::new(
                    tr_fill(cx, R::RefStandardSet, &[("standard", &standard.label())]),
                    done.summary,
                );
                show_notice(window, cx, &notice, Tone::Success);
            }
            Err(e) => show_notice(window, cx, &e.notice(), Tone::Error),
        }
    }
}
