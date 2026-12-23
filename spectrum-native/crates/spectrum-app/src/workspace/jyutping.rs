//! The Jyutping sheet in the workspace (I25/I27): opened from the toolbar's 粵 and Insert › Jyutping…; its preamble
//! edits go to the main document (the open editor when it's open, so Undo takes them back, else the file), its wraps
//! to the open file's selection.

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, Focusable, IntoElement, Subscription, Window,
};
use spectrum_convert::jyutping::{
    JyutpingEngine, JyutpingSetting, WrapKind, jyutping_preamble, jyutping_wrap, loads_xjyutping,
};
use spectrum_core::UserNotice;
use spectrum_editor::insert::change_between;
use spectrum_editor::{Edit, Selection, SelectionSet, Transaction};
use spectrum_i18n::research::Key;
use spectrum_ui::{Tone, show_notice, tr};

use super::WorkspaceView;
use super::compile::latex_engine;
use super::jyutping_compile::{bundled_cjk_fonts, bundled_xjyutping};
use crate::jyutping_sheet::{JyutpingContext, JyutpingEvent, JyutpingSheet, WrapAsk};

pub(super) type Open = Option<(Entity<JyutpingSheet>, Subscription)>;

fn is_tex(rel: &std::path::Path) -> bool {
    rel.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"))
}

impl WorkspaceView {
    fn jyutping_engine(&self) -> JyutpingEngine {
        JyutpingEngine::from_name(latex_engine(self.engine()).name()).unwrap_or_default()
    }

    /// The main document's text: the open editor's, else the file's (blocking read, a small file).
    fn main_text(&self, cx: &Context<Self>) -> Option<(std::path::PathBuf, String)> {
        let main = self.main_file.clone().or_else(|| self.compile_target())?;
        let text = match self.doc_index(&main) {
            Some(ix) => self.docs[ix].document.read(cx).buffer().text(),
            None => std::fs::read_to_string(self.root.join(&main)).ok()?,
        };
        Some((main, text))
    }

    pub fn jyutping_sheet(&self) -> Option<&Entity<JyutpingSheet>> {
        self.jyutping.as_ref().map(|(s, _)| s)
    }

    /// Opens the sheet with the project's setting (read off the UI thread).
    pub fn open_jyutping(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let loaded = self
            .main_text(cx)
            .is_some_and(|(_, text)| loads_xjyutping(&text));
        let open = self.open_file.clone();
        let can_wrap = open.as_deref().is_some_and(is_tex);
        let has_selection = open
            .as_ref()
            .and_then(|rel| self.doc_index(rel))
            .is_some_and(|ix| {
                let s = self.docs[ix].editor.read(cx).selections().primary();
                s.anchor != s.head
            });
        let mut ask = JyutpingContext {
            root: root.clone(),
            cache: self.cache_dir.clone(),
            engine: self.engine(),
            user_folder: Some(std::path::PathBuf::from(&self.settings.xjyutping_folder))
                .filter(|f| !f.as_os_str().is_empty()),
            bundled: bundled_xjyutping(),
            fonts_dir: bundled_cjk_fonts(),
            initial: None,
            loaded,
            can_wrap,
            has_selection,
        };
        cx.spawn_in(window, async move |this, cx| {
            ask.initial = cx
                .background_executor()
                .spawn(async move {
                    let value = spectrum_core::settings::read_project_settings(&root)
                        .ok()?
                        .jyutping?;
                    JyutpingSetting::from_value(&value).ok()
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let sheet = cx.new(|cx| JyutpingSheet::new(ask, window, cx));
                let sub = cx.subscribe_in(&sheet, window, Self::on_jyutping_event);
                this.jyutping = Some((sheet, sub));
                cx.notify();
            });
        })
        .detach();
    }

    fn on_jyutping_event(
        &mut self,
        sheet: &Entity<JyutpingSheet>,
        event: &JyutpingEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            JyutpingEvent::Close => {
                self.jyutping = None;
                cx.notify();
            }
            JyutpingEvent::Preamble { setting, remove } => {
                let loaded = self.jyutping_preamble(setting, *remove, window, cx);
                sheet.update(cx, |s, cx| s.preamble_done(loaded, cx));
            }
            JyutpingEvent::Wrap(ask) => self.jyutping_wrap(*ask, window, cx),
        }
    }

    /// Writes the package's lines into the main document's preamble (or takes them out); whether it loads
    /// xjyutping afterwards, `None` when it couldn't be changed.
    fn jyutping_preamble(
        &mut self,
        setting: &JyutpingSetting,
        remove: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let Some((main, text)) = self.main_text(cx) else {
            let notice = UserNotice::new(tr(cx, Key::JyutpingNoDocument), "");
            show_notice(window, cx, &notice, Tone::Info);
            return None;
        };
        let engine = self.jyutping_engine();
        let after =
            match jyutping_preamble(&text, &setting.options, setting.cjk_font(), engine, remove) {
                Ok(after) => after,
                Err(err) => {
                    let notice = UserNotice::new(
                        tr(cx, Key::JyutpingCouldntChangePreamble),
                        err.to_string(),
                    );
                    show_notice(window, cx, &notice, Tone::Error);
                    return None;
                }
            };
        let loads = loads_xjyutping(&after);
        if after == text {
            return Some(loads);
        }
        if let Some(ix) = self.doc_index(&main) {
            let (range, insert) = change_between(&text, &after);
            self.docs[ix].editor.update(cx, |e, cx| {
                e.edit(Transaction::new(vec![Edit::new(range, &insert)]), cx);
            });
        } else if let Err(err) =
            spectrum_core::write_atomic(&self.root.join(&main), after.as_bytes())
        {
            let notice =
                UserNotice::new(tr(cx, Key::JyutpingCouldntChangePreamble), err.to_string());
            show_notice(window, cx, &notice, Tone::Error);
            return None;
        }
        Some(loads)
    }

    /// Wrap selection in scope / in `\xjyutping*`, or Insert scope at cursor, in the open file.
    fn jyutping_wrap(&mut self, ask: WrapAsk, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.open_file.as_ref().and_then(|rel| self.doc_index(rel)) else {
            return;
        };
        let editor = self.docs[ix].editor.clone();
        let text = self.docs[ix].document.read(cx).buffer().text();
        let s = editor.read(cx).selections().primary();
        let (from, to) = match ask {
            WrapAsk::Insert => (s.head, s.head),
            _ => (s.anchor.min(s.head), s.anchor.max(s.head)),
        };
        let kind = if ask == WrapAsk::Star {
            WrapKind::Star
        } else {
            WrapKind::Scope
        };
        let wrap = jyutping_wrap(&text, from, to, kind);
        editor.update(cx, |e, cx| {
            e.edit(
                Transaction::new(vec![Edit::new(wrap.from..wrap.to, &wrap.insert)]),
                cx,
            );
            e.set_selections(
                SelectionSet::new(vec![Selection::new(wrap.cursor, wrap.cursor)], 0),
                cx,
            );
        });
        editor.focus_handle(cx).focus(window, cx);
    }

    pub(super) fn jyutping_sheet_view(&self) -> Option<AnyElement> {
        self.jyutping_sheet().map(|s| s.clone().into_any_element())
    }
}
