//! The Outline of the whole document (session 2f, 2.8.1's `documentOutline` and
//! `typstDocumentOutline`): the open LaTeX or Typst file with the files it pulls in spliced in
//! where they are pulled in, read off the UI thread, and its floats numbered.

use super::WorkspaceView;
use gpui_kit::{AppContext, Context};
use spectrum_editor::{
    Buffer, Language, Syntax, document_outline, includes, number_floats, resolve_include,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

impl WorkspaceView {
    /// After the open file's own outline is read: the included files' outlines spliced in and the
    /// floats numbered.
    pub(super) fn whole_outline(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.active() else {
            return;
        };
        let rel = doc.rel.clone();
        let Some(language) =
            Language::from_path(&rel).filter(|l| matches!(l, Language::Latex | Language::Typst))
        else {
            return;
        };
        let state = doc.document.read(cx);
        let text = state.buffer().text();
        let version = state.document().version();
        if includes(language, &text).is_empty() {
            number_floats(&mut self.outline, language);
            return;
        }
        let own = self.outline.clone();
        let main = self.main_file.clone().unwrap_or_else(|| rel.clone());
        let files: HashSet<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let open: HashMap<PathBuf, String> = self
            .docs
            .iter()
            .map(|d| (d.rel.clone(), d.document.read(cx).buffer().text()))
            .collect();
        let root = self.root.clone();
        let target = rel.clone();
        let merged = cx.background_spawn(async move {
            let resolve = |from: &Path, text: &str| -> Vec<(usize, PathBuf)> {
                includes(language, text)
                    .into_iter()
                    .filter_map(|i| {
                        resolve_include(language, from, &main, &i.name, &files)
                            .map(|p| (i.offset, p))
                    })
                    .collect()
            };
            let root_includes = resolve(&rel, &text);
            let mut items = document_outline(&rel, own, root_includes, |path| {
                let text = open
                    .get(path)
                    .cloned()
                    .or_else(|| std::fs::read_to_string(root.join(path)).ok())?;
                let buffer = Buffer::from_text(&text);
                let mut syntax = Syntax::new(Language::from_path(path)?, &buffer);
                syntax.parse(&buffer);
                Some((syntax.outline(&buffer), resolve(path, &text)))
            });
            number_floats(&mut items, language);
            items
        });
        self.outline_includes = cx.spawn(async move |this, cx| {
            let items = merged.await;
            let _ = this.update(cx, |this, cx| {
                let current = this.active().is_some_and(|d| {
                    d.rel == target && d.document.read(cx).document().version() == version
                });
                if current {
                    this.outline = items;
                    cx.notify();
                }
            });
        });
    }
}
