//! The Outline of the whole document (session 2f, 2.8.1's `documentOutline` and
//! `typstDocumentOutline`): the open LaTeX or Typst file with the files it pulls in spliced in
//! where they are pulled in, read off the UI thread, and its floats numbered. A Typst chapter's
//! Outline is its whole document's, from the main file, when the main file pulls it in (2.8).

use super::WorkspaceView;
use gpui_kit::{AppContext, Context};
use spectrum_editor::{
    Buffer, Language, OutlineItem, OutlineKind, Syntax, document_outline, includes, number_floats,
    resolve_include,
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
        let main = self.main_file.clone().unwrap_or_else(|| rel.clone());
        let from_main = language == Language::Typst
            && main != rel
            && Language::from_path(&main) == Some(Language::Typst);
        let numbers = self
            .typst_numbers
            .as_ref()
            .filter(|(doc, _)| {
                language == Language::Typst && doc == if from_main { &main } else { &rel }
            })
            .map(|(_, n)| n.clone());
        if !from_main && includes(language, &text).is_empty() {
            number_floats(&mut self.outline, language);
            if let Some(numbers) = &numbers {
                number_headings(&mut self.outline, numbers);
            }
            return;
        }
        let own = self.outline.clone();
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
            let read = |path: &Path| {
                open.get(path)
                    .cloned()
                    .or_else(|| std::fs::read_to_string(root.join(path)).ok())
            };
            let outline_of = |path: &Path| {
                let text = read(path)?;
                let buffer = Buffer::from_text(&text);
                let mut syntax = Syntax::new(Language::from_path(path)?, &buffer);
                syntax.parse(&buffer);
                Some((syntax.outline(&buffer), resolve(path, &text)))
            };
            // the whole document when its main file pulls the open chapter in
            let whole = from_main
                .then(|| {
                    let (main_items, main_includes) = outline_of(&main)?;
                    let mut reached = false;
                    let mut items = document_outline(&main, main_items, main_includes, |path| {
                        reached |= path == rel;
                        outline_of(path)
                    });
                    for item in &mut items {
                        item.file.get_or_insert_with(|| main.clone());
                    }
                    reached.then_some(items)
                })
                .flatten();
            let whole_or_own = whole.is_some() || !from_main;
            let mut items = whole
                .unwrap_or_else(|| document_outline(&rel, own, resolve(&rel, &text), outline_of));
            // the open file's own items point at nothing (the editor showing it)
            for item in &mut items {
                if item.file.as_deref() == Some(rel.as_path()) {
                    item.file = None;
                }
            }
            number_floats(&mut items, language);
            // the numbers are the root's document's: only when the whole document was outlined
            if let Some(numbers) = numbers.filter(|_| whole_or_own) {
                number_headings(&mut items, &numbers);
            }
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

    /// After a Typst compile: the document's heading numbers, read off the UI thread by `typst
    /// eval` of the compiled document, then the Outline numbered with them.
    pub(super) fn read_typst_numbers(&mut self, doc: PathBuf, cx: &mut Context<Self>) {
        if Language::from_path(&doc) != Some(Language::Typst) {
            return;
        }
        let tools = super::toolchain(cx);
        let root = self.root.clone();
        let version = Some(self.options.typst_version.clone()).filter(|v| !v.is_empty());
        // ponytail: one eval a compile (2.8 waited 2 s between them); throttle if big documents lag
        self.typst_numbers_task = cx.spawn(async move |this, cx| {
            let Some(tools) = tools.await else { return };
            let read = doc.clone();
            let numbers = cx
                .background_spawn(async move {
                    let typst = tools
                        .engines
                        .typst(version.as_deref())
                        .or_else(|| tools.engines.typst(None));
                    crate::insights::typst_compiled(
                        typst.as_deref(),
                        &root,
                        &read,
                        &[],
                        &tools.typst_fonts,
                        &tools.typst_packages,
                    )
                    .headings
                    .into_iter()
                    .map(|(_, place)| place.number)
                    .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.typst_numbers = (!numbers.is_empty()).then_some((doc, numbers));
                this.whole_outline(cx);
                cx.notify();
            });
        });
    }
}

/// The compiled document's heading numbers before the Outline's headings, in order, when there
/// are as many of each (else the Outline is from other text than the compile's, and left alone).
fn number_headings(items: &mut [OutlineItem], numbers: &[String]) {
    let headings = || items.iter().filter(|i| i.kind == OutlineKind::Heading);
    if headings().count() != numbers.len() {
        return;
    }
    let mut numbers = numbers.iter();
    for item in items.iter_mut().filter(|i| i.kind == OutlineKind::Heading) {
        if let Some(number) = numbers.next().filter(|n| !n.is_empty()) {
            item.title = format!("{number} {}", item.title);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_take_the_compiles_numbers_only_when_they_match() {
        let buffer = Buffer::from_text(
            "= A
== B
#figure(image(\"a.png\"), caption: [x])
= C
",
        );
        let mut syntax = Syntax::new(Language::Typst, &buffer);
        syntax.parse(&buffer);
        let mut items = syntax.outline(&buffer);
        number_headings(&mut items, &["1".into(), "1.1".into(), String::new()]);
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["1 A", "1.1 B", "Figure: x", "C"]);
        let mut items = syntax.outline(&buffer);
        number_headings(&mut items, &["1".into()]);
        assert_eq!(items[0].title, "A");
    }
}
