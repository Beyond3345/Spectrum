//! The customisable shortcuts: 2.8's table (`apps/frontend/src/app/shortcuts.ts`) as data, in 2.8's
//! notation (`Shift-Mod-k`: Mod is ⌘ on a Mac, Ctrl elsewhere), with the person's changes from
//! Settings (`shortcuts`: only the changed ones, `''` = removed) bound as GPUI keys.
//!
//! Each row names the GPUI action it runs and the key contexts it answers in, so one table binds
//! the editor's, the PDF's and the app's keys without this crate depending on them. A row whose
//! action isn't registered yet (its feature comes in a later session) is skipped until it is.

mod notation;

use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use gpui::{App, KeyBinding, KeyBindingContextPredicate};
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::{Locale, Message as _};

pub use notation::{canonical, format_shortcut, from_keystroke, shortcut_problem, to_keystrokes};

/// Where a shortcut is listed in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutGroup {
    Editing,
    Selection,
    Folding,
    Pdf,
    App,
    Diagram,
}

impl ShortcutGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::Editing => "Editing",
            Self::Selection => "Selection",
            Self::Folding => "Folding",
            Self::Pdf => "PDF",
            Self::App => "App",
            Self::Diagram => "Diagram",
        }
    }
}

/// One customisable shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// The id Settings stores the person's key under (2.8's).
    pub id: &'static str,
    pub label: &'static str,
    pub group: ShortcutGroup,
    /// The default key on a Mac and elsewhere, in 2.8's notation.
    pub mac: &'static str,
    pub other: &'static str,
    /// The GPUI action it runs, by name; `None` for keys a canvas reads itself (the composer's).
    pub action: Option<&'static str>,
    /// The key contexts it answers in; `""` is everywhere.
    pub contexts: &'static [&'static str],
}

impl Shortcut {
    pub fn default_key(&self, mac: bool) -> &'static str {
        if mac { self.mac } else { self.other }
    }
}

const EDITOR: &[&str] = &[crate::KEY_CONTEXT];
const WORKSPACE: &[&str] = &["Workspace"];
const PDF: &[&str] = &["PdfPanel"];
const ANYWHERE: &[&str] = &[""];

macro_rules! shortcuts {
    ($($id:literal $label:literal $group:ident [$mac:literal, $other:literal] $action:expr, $contexts:expr;)*) => {
        &[$(Shortcut {
            id: $id,
            label: $label,
            group: ShortcutGroup::$group,
            mac: $mac,
            other: $other,
            action: $action,
            contexts: $contexts,
        },)*]
    };
}

/// 2.8's table, in its order. Where 2.8 chose by platform the two keys differ: ⌥⇧P previews a
/// figure on Windows, where Ctrl-Alt is `AltGr`, and Ctrl-Shift-[ ] fold there.
pub const SHORTCUTS: &[Shortcut] = shortcuts! {
    "indent" "Indent lines" Editing ["Mod-]", "Mod-]"] Some("editor::IndentLines"), EDITOR;
    "unindent" "Unindent lines" Editing ["Mod-[", "Mod-["] Some("editor::OutdentLines"), EDITOR;
    "comment" "Comment or uncomment lines" Editing ["Mod-/", "Mod-/"] Some("editor::ToggleComment"), EDITOR;
    "moveUp" "Move lines up" Editing ["Alt-ArrowUp", "Alt-ArrowUp"] Some("editor::MoveLinesUp"), EDITOR;
    "moveDown" "Move lines down" Editing ["Alt-ArrowDown", "Alt-ArrowDown"] Some("editor::MoveLinesDown"), EDITOR;
    "copyUp" "Duplicate lines above" Editing ["Shift-Alt-ArrowUp", "Shift-Alt-ArrowUp"] Some("editor::DuplicateLinesUp"), EDITOR;
    "copyDown" "Duplicate lines below" Editing ["Shift-Alt-ArrowDown", "Shift-Alt-ArrowDown"] Some("editor::DuplicateLinesDown"), EDITOR;
    "deleteLine" "Delete lines" Editing ["Shift-Mod-k", "Shift-Mod-k"] Some("editor::DeleteLines"), EDITOR;
    "bold" "Bold (\\textbf)" Editing ["Mod-b", "Mod-b"] Some("editor::Bold"), EDITOR;
    "italic" "Italic (\\textit)" Editing ["Mod-i", "Mod-i"] Some("editor::Italic"), EDITOR;
    "emph" "Emphasis (\\emph)" Editing ["Shift-Mod-e", "Shift-Mod-e"] Some("editor::Emphasis"), EDITOR;
    "previewFigure" "Preview this figure" Editing ["Mod-Alt-p", "Shift-Alt-p"] Some("editor::PreviewFigure"), EDITOR;
    "nextMatch" "Add next match to selection" Selection ["Mod-d", "Mod-d"] Some("editor::SelectNextMatch"), EDITOR;
    "allMatches" "Select all matches" Selection ["Shift-Mod-l", "Shift-Mod-l"] Some("editor::SelectAllMatches"), EDITOR;
    "cursorAbove" "Add cursor above" Selection ["Mod-Alt-ArrowUp", "Mod-Alt-ArrowUp"] Some("editor::AddCursorAbove"), EDITOR;
    "cursorBelow" "Add cursor below" Selection ["Mod-Alt-ArrowDown", "Mod-Alt-ArrowDown"] Some("editor::AddCursorBelow"), EDITOR;
    "matchingBracket" "Go to matching bracket" Selection ["Shift-Mod-\\", "Shift-Mod-\\"] Some("editor::GoToMatchingBracket"), EDITOR;
    "gotoLine" "Go to line" Selection ["Ctrl-g", "Ctrl-g"] Some("editor::GoToLine"), EDITOR;
    "fold" "Fold" Folding ["Mod-Alt-[", "Shift-Mod-["] Some("editor::Fold"), EDITOR;
    "unfold" "Unfold" Folding ["Mod-Alt-]", "Shift-Mod-]"] Some("editor::Unfold"), EDITOR;
    "foldAll" "Fold all" Folding ["Ctrl-Alt-[", "Ctrl-Alt-["] Some("editor::FoldAll"), EDITOR;
    "unfoldAll" "Unfold all" Folding ["Ctrl-Alt-]", "Ctrl-Alt-]"] Some("editor::UnfoldAll"), EDITOR;
    "zoomIn" "Zoom in" Pdf ["Mod-=", "Mod-="] Some("pdf::ZoomIn"), PDF;
    "zoomOut" "Zoom out" Pdf ["Mod--", "Mod--"] Some("pdf::ZoomOut"), PDF;
    "zoomWidth" "Fit width" Pdf ["Mod-0", "Mod-0"] Some("pdf::FitWidth"), PDF;
    "zoomPage" "Fit page" Pdf ["Mod-9", "Mod-9"] Some("pdf::FitPage"), PDF;
    "save" "Save" App ["Mod-s", "Mod-s"] Some("spectrum::SaveFile"), WORKSPACE;
    "saveVersion" "Save checkpoint" App ["Shift-Mod-s", "Shift-Mod-s"] Some("spectrum::SaveCheckpoint"), WORKSPACE;
    "compile" "Compile" App ["Mod-Enter", "Mod-Enter"] Some("spectrum::CompileProject"), WORKSPACE;
    "compileOpen" "Compile open document" App ["Shift-Mod-Enter", "Shift-Mod-Enter"] Some("spectrum::CompileOpenDocument"), WORKSPACE;
    "assistant" "Show or hide the assistant" App ["Mod-l", "Mod-l"] Some("spectrum::ToggleAssistant"), WORKSPACE;
    "grammar" "Check grammar" App ["Shift-Mod-;", "Shift-Mod-;"] Some("spectrum::CheckGrammar"), WORKSPACE;
    "suggest" "AI autocomplete" App ["Alt-/", "Alt-/"] Some("editor::SuggestCompletion"), EDITOR;
    "sidebar" "Show or hide the sidebar" App ["Mod-\\", "Mod-\\"] Some("spectrum::ToggleSidebar"), &["Workspace", "Home"];
    "viewEditor" "Show the editor only" App ["Mod-1", "Mod-1"] Some("spectrum::ShowEditorOnly"), WORKSPACE;
    "viewSplit" "Show the editor and PDF" App ["Mod-2", "Mod-2"] Some("spectrum::ShowEditorAndPdf"), WORKSPACE;
    "viewPdf" "Show the PDF only" App ["Mod-3", "Mod-3"] Some("spectrum::ShowPdfOnly"), WORKSPACE;
    "commandPalette" "Find a command" App ["Shift-Mod-p", "Shift-Mod-p"] Some("spectrum::ShowCommandPalette"), ANYWHERE;
    "quickOpen" "Go to a file or heading" App ["Mod-p", "Mod-p"] Some("spectrum::QuickOpen"), ANYWHERE;
    "diagramWire" "Draw a wire, or connect in a flowchart" Diagram ["w", "w"] None, &[];
    "diagramMember" "Structures: draw a member" Diagram ["m", "m"] None, &[];
    "diagramTruss" "Structures: draw a truss bar" Diagram ["t", "t"] None, &[];
    "diagramPoint" "Vector diagrams: add a point" Diagram ["p", "p"] None, &[];
    "diagramVector" "Vector diagrams: draw a vector" Diagram ["v", "v"] None, &[];
};

/// The shortcut with this id.
pub fn shortcut(id: &str) -> Option<&'static Shortcut> {
    SHORTCUTS.iter().find(|s| s.id == id)
}

/// 2.8's `shortcutKey`: the person's key for a shortcut, else its default; `""` when removed.
pub fn shortcut_key(overrides: &BTreeMap<String, String>, id: &str, mac: bool) -> String {
    overrides.get(id).cloned().unwrap_or_else(|| {
        shortcut(id)
            .map(|s| s.default_key(mac))
            .unwrap_or_default()
            .to_owned()
    })
}

/// Shortcuts that can't be changed, `(label, key)`: listed in Settings so new ones don't clash.
pub fn fixed_shortcuts(mac: bool) -> [(&'static str, &'static str); 13] {
    [
        ("Find and replace", "Mod-f"),
        ("Find next", if mac { "Mod-g" } else { "F3" }),
        (
            "Find previous",
            if mac { "Shift-Mod-g" } else { "Shift-F3" },
        ),
        ("Undo", "Mod-z"),
        ("Redo", if mac { "Shift-Mod-z" } else { "Mod-y" }),
        ("Settings", "Mod-,"),
        // Tab indents in the source, so Escape first lets the next Tab move on
        ("Move focus out of the editor", "Escape Tab"),
        ("Go to definition", "F12"),
        ("Find references", "Shift-F12"),
        ("Rename label, citation key or command", "F2"),
        ("Format Typst document", "Shift-Alt-f"),
        ("Next tab", "Ctrl-Tab"),
        ("Previous tab", "Ctrl-Shift-Tab"),
    ]
}

/// A shortcut's words (`keymap::SHORTCUTS`' labels), by its id.
pub fn shortcut_words(id: &str) -> Option<S> {
    Some(match id {
        "indent" => S::ScIndent,
        "unindent" => S::ScUnindent,
        "comment" => S::ScComment,
        "moveUp" => S::ScMoveUp,
        "moveDown" => S::ScMoveDown,
        "copyUp" => S::ScCopyUp,
        "copyDown" => S::ScCopyDown,
        "deleteLine" => S::ScDeleteLine,
        "bold" => S::ScBold,
        "italic" => S::ScItalic,
        "emph" => S::ScEmph,
        "previewFigure" => S::ScPreviewFigure,
        "nextMatch" => S::ScNextMatch,
        "allMatches" => S::ScAllMatches,
        "cursorAbove" => S::ScCursorAbove,
        "cursorBelow" => S::ScCursorBelow,
        "matchingBracket" => S::ScMatchingBracket,
        "gotoLine" => S::ScGotoLine,
        "fold" => S::ScFold,
        "unfold" => S::ScUnfold,
        "foldAll" => S::ScFoldAll,
        "unfoldAll" => S::ScUnfoldAll,
        "zoomIn" => S::ScZoomIn,
        "zoomOut" => S::ScZoomOut,
        "zoomWidth" => S::ScZoomWidth,
        "zoomPage" => S::ScZoomPage,
        "save" => S::ScSave,
        "saveVersion" => S::ScSaveVersion,
        "compile" => S::ScCompile,
        "compileOpen" => S::ScCompileOpen,
        "assistant" => S::ScAssistant,
        "grammar" => S::ScGrammar,
        "suggest" => S::ScSuggest,
        "sidebar" => S::ScSidebar,
        "viewEditor" => S::ScViewEditor,
        "viewSplit" => S::ScViewSplit,
        "viewPdf" => S::ScViewPdf,
        "commandPalette" => S::ScCommandPalette,
        "quickOpen" => S::ScQuickOpen,
        "diagramWire" => S::ScDiagramWire,
        "diagramMember" => S::ScDiagramMember,
        "diagramTruss" => S::ScDiagramTruss,
        "diagramPoint" => S::ScDiagramPoint,
        "diagramVector" => S::ScDiagramVector,
        _ => return None,
    })
}

/// `keymap::fixed_shortcuts`' labels, in its order.
pub const FIXED_WORDS: [S; 13] = [
    S::FixFind,
    S::FixFindNext,
    S::FixFindPrevious,
    S::FixUndo,
    S::FixRedo,
    S::Title,
    S::FixFocusOut,
    S::FixDefinition,
    S::FixReferences,
    S::FixRename,
    S::FixFormatTypst,
    S::FixNextTab,
    S::FixPreviousTab,
];

/// A shortcut's label in the UI's language (its own words where it has none here).
pub fn shortcut_label(s: &Shortcut, locale: Locale) -> &'static str {
    shortcut_words(s.id).map_or(s.label, |k| k.text(locale))
}

/// The GPUI bindings for the table with the person's changes, for actions that are registered.
pub fn shortcut_bindings(overrides: &BTreeMap<String, String>, cx: &App) -> Vec<KeyBinding> {
    let mac = cfg!(target_os = "macos");
    let mut bindings = Vec::new();
    for s in SHORTCUTS {
        let Some(name) = s.action else { continue };
        let key = shortcut_key(overrides, s.id, mac);
        let mut keys = vec![key.clone()];
        // Zoom in also answers to ⌘+ while it keeps its default, as in 2.8
        if s.id == "zoomIn" && canonical(&key, mac) == "Mod-=" {
            keys.extend(["Mod-+".into(), "Shift-Mod-=".into()]);
        }
        for keys in keys.iter().filter_map(|k| to_keystrokes(k, mac)) {
            // a key the person chose for the app beats the editor's own (⌃K…), which answer nearer the cursor
            let app_wide = overrides.contains_key(s.id)
                && s.contexts.iter().any(|c| ["", "Workspace"].contains(c));
            for context in s.contexts.iter().chain(app_wide.then_some(&EDITOR[0])) {
                let predicate = (!context.is_empty())
                    .then(|| KeyBindingContextPredicate::parse(context).ok().map(Rc::new))
                    .flatten();
                let Ok(action) = cx.build_action(name, None) else {
                    tracing::debug!(name, "no such action yet; its shortcut waits for it");
                    break;
                };
                match KeyBinding::load(&keys, action, predicate, false, None, cx) {
                    Ok(binding) => bindings.push(binding),
                    Err(err) => tracing::warn!(%err, id = s.id, "can't bind this shortcut"),
                }
            }
        }
    }
    bindings
}

/// Binds the table with the person's changes, replacing whatever was bound to its actions before
/// (the defaults, or an earlier set of changes). Call after the other key bindings.
pub fn bind_shortcuts(overrides: &BTreeMap<String, String>, cx: &mut App) {
    let names: HashSet<&str> = SHORTCUTS.iter().filter_map(|s| s.action).collect();
    let kept: Vec<KeyBinding> = cx
        .key_bindings()
        .borrow()
        .bindings()
        .filter(|b| !names.contains(b.action().name()))
        .cloned()
        .collect();
    let table = shortcut_bindings(overrides, cx);
    cx.clear_key_bindings();
    cx.bind_keys(kept);
    cx.bind_keys(table);
}

#[cfg(test)]
mod tests;
