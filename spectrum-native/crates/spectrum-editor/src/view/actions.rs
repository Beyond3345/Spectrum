//! The editor's actions and their fixed keys. The customisable ones (2.8's shortcut table) are
//! bound from [`crate::keymap`]; Vim and Emacs translate keys into the same commands.

use gpui::{App, Context, Div, KeyBinding, actions, prelude::*};

#[cfg(target_os = "macos")]
use super::find_bar::{FindNext, FindPrevious};
use super::{EditorView, KEY_CONTEXT, Motion};

actions!(
    editor,
    [
        MoveLeft,
        MoveRight,
        MoveUp,
        MoveDown,
        MoveWordLeft,
        MoveWordRight,
        MoveToLineStart,
        MoveToLineEnd,
        MovePageUp,
        MovePageDown,
        MoveToStart,
        MoveToEnd,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectToLineStart,
        SelectToLineEnd,
        SelectPageUp,
        SelectPageDown,
        SelectToStart,
        SelectToEnd,
        SelectAll,
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        /// ⌘⌫: to the start of the row.
        DeleteToRowStart,
        /// ⌘⌦: to the end of the row.
        DeleteToRowEnd,
        /// ⌃K: to the end of the line, or its line break. The clipboard is left alone.
        DeleteToLineEnd,
        /// ⌃O: a line break after the cursor.
        SplitLine,
        /// ⌃T: swaps the characters either side of the cursor.
        Transpose,
        SelectLine,
        Newline,
        Tab,
        Outdent,
        Undo,
        Redo,
        Copy,
        Cut,
        Paste,
        Fold,
        Unfold,
        FoldAll,
        UnfoldAll,
        /// Back to one cursor.
        Cancel,
        /// Opens the find and replace bar.
        Find,
        /// Compiles the picture, table or display maths at the cursor alone.
        PreviewFigure,
        IndentLines,
        OutdentLines,
        ToggleComment,
        MoveLinesUp,
        MoveLinesDown,
        DuplicateLinesUp,
        DuplicateLinesDown,
        DeleteLines,
        /// Wraps the selections in `\textbf{}`.
        Bold,
        /// Wraps the selections in `\textit{}`.
        Italic,
        /// Wraps the selections in `\emph{}`.
        Emphasis,
        SelectNextMatch,
        SelectAllMatches,
        AddCursorAbove,
        AddCursorBelow,
        GoToMatchingBracket,
        /// Opens the completion list at the cursor, with the user's snippets.
        ShowCompletions,
        /// Goes to where the label, citation, command or file at the cursor is defined.
        GoToDefinition,
        /// Lists where the label, citation key or command at the cursor is used.
        FindReferences,
        /// Renames the label, citation key or command at the cursor across the project.
        RenameSymbol,
        /// Shows the quick fixes for the underline at the cursor.
        ShowFixes,
        /// Formats a Typst document (typstyle, through Tinymist).
        FormatDocument,
        /// Asks for a line (`42`, `42:7`, `+5`, `50%`) and goes there.
        GoToLine,
    ]
);

/// Binds the editor's fixed keys and the shortcut table's defaults, and compiles the highlight
/// queries in the background. Call once at startup, after the theme and the app's own keys.
pub fn init(cx: &mut App) {
    let mut bindings = Vec::new();
    macro_rules! bind {
        ($($keys:literal => $action:ident,)*) => {
            $(bindings.push(KeyBinding::new($keys, $action, Some(KEY_CONTEXT)));)*
        };
    }
    bind! {
        "left" => MoveLeft, "right" => MoveRight, "up" => MoveUp, "down" => MoveDown,
        "shift-left" => SelectLeft, "shift-right" => SelectRight,
        "shift-up" => SelectUp, "shift-down" => SelectDown,
        "home" => MoveToLineStart, "end" => MoveToLineEnd,
        "shift-home" => SelectToLineStart, "shift-end" => SelectToLineEnd,
        "pageup" => MovePageUp, "pagedown" => MovePageDown,
        "shift-pageup" => SelectPageUp, "shift-pagedown" => SelectPageDown,
        "backspace" => Backspace, "shift-backspace" => Backspace, "delete" => Delete,
        "enter" => Newline, "tab" => Tab, "shift-tab" => Outdent, "escape" => Cancel,
        "ctrl-space" => ShowCompletions, "f12" => GoToDefinition, "f2" => RenameSymbol,
        "shift-f12" => FindReferences,
        "shift-alt-f" => FormatDocument,
    }
    super::find_bar::bind_keys(&mut bindings);
    #[cfg(target_os = "macos")]
    bind! {
        "alt-left" => MoveWordLeft, "alt-right" => MoveWordRight,
        "alt-shift-left" => SelectWordLeft, "alt-shift-right" => SelectWordRight,
        "cmd-left" => MoveToLineStart, "cmd-right" => MoveToLineEnd,
        "cmd-shift-left" => SelectToLineStart, "cmd-shift-right" => SelectToLineEnd,
        "ctrl-a" => MoveToLineStart, "ctrl-e" => MoveToLineEnd,
        "cmd-up" => MoveToStart, "cmd-down" => MoveToEnd,
        "cmd-shift-up" => SelectToStart, "cmd-shift-down" => SelectToEnd,
        "alt-backspace" => DeleteWordLeft, "alt-delete" => DeleteWordRight,
        "cmd-a" => SelectAll, "cmd-z" => Undo, "cmd-shift-z" => Redo,
        "cmd-c" => Copy, "cmd-x" => Cut, "cmd-v" => Paste,
        "cmd-f" => Find, "cmd-." => ShowFixes, "alt-escape" => ShowCompletions,
    }
    // the other Mac keys CodeMirror gave 2.8 (its emacsStyleKeymap and standardKeymap). Not ⌥I and ⌥`, its
    // second and third keys for completions: on a Mac they type the accents of î and è
    #[cfg(target_os = "macos")]
    {
        macro_rules! standard {
            ($($keys:literal => $action:ident,)*) => {
                $(bindings.push(KeyBinding::new($keys, $action, Some("Editor && standard")));)*
            };
        }
        standard! {
            "ctrl-f" => MoveRight, "ctrl-b" => MoveLeft, "ctrl-n" => MoveDown, "ctrl-p" => MoveUp,
            "ctrl-shift-f" => SelectRight, "ctrl-shift-b" => SelectLeft,
            "ctrl-shift-n" => SelectDown, "ctrl-shift-p" => SelectUp,
            "ctrl-shift-a" => SelectToLineStart, "ctrl-shift-e" => SelectToLineEnd,
            "ctrl-v" => MovePageDown, "ctrl-up" => MovePageUp, "ctrl-down" => MovePageDown,
            "ctrl-shift-up" => SelectPageUp, "ctrl-shift-down" => SelectPageDown,
            "cmd-home" => MoveToStart, "cmd-end" => MoveToEnd,
            "cmd-shift-home" => SelectToStart, "cmd-shift-end" => SelectToEnd,
            "ctrl-d" => Delete, "ctrl-h" => Backspace, "ctrl-alt-h" => DeleteWordLeft,
            "cmd-backspace" => DeleteToRowStart, "cmd-delete" => DeleteToRowEnd,
            "ctrl-k" => DeleteToLineEnd, "ctrl-o" => SplitLine, "ctrl-t" => Transpose,
            "ctrl-l" => SelectLine,
            "f3" => FindNext, "shift-f3" => FindPrevious,
        }
    }
    #[cfg(not(target_os = "macos"))]
    bind! {
        "ctrl-left" => MoveWordLeft, "ctrl-right" => MoveWordRight,
        "ctrl-shift-left" => SelectWordLeft, "ctrl-shift-right" => SelectWordRight,
        "ctrl-home" => MoveToStart, "ctrl-end" => MoveToEnd,
        "ctrl-shift-home" => SelectToStart, "ctrl-shift-end" => SelectToEnd,
        "ctrl-backspace" => DeleteWordLeft, "ctrl-delete" => DeleteWordRight,
        "ctrl-a" => SelectAll, "ctrl-z" => Undo, "ctrl-y" => Redo, "ctrl-shift-z" => Redo,
        "ctrl-c" => Copy, "ctrl-x" => Cut, "ctrl-v" => Paste,
        "ctrl-insert" => Copy, "shift-delete" => Cut, "shift-insert" => Paste,
        "ctrl-f" => Find, "ctrl-." => ShowFixes,
    }
    cx.bind_keys(bindings);
    crate::keymap::bind_shortcuts(&std::collections::BTreeMap::new(), cx);
}

/// Puts the editor's action handlers on its root element.
pub(super) fn bind(mut root: Div, cx: &mut Context<EditorView>) -> Div {
    macro_rules! moves {
        ($($move:ident $select:ident => $motion:ident,)*) => {
            $(
                root = root
                    .on_action(cx.listener(|this, _: &$move, window, cx| {
                        this.move_cursors(Motion::$motion, false, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &$select, window, cx| {
                        this.move_cursors(Motion::$motion, true, window, cx);
                    }));
            )*
        };
    }
    moves! {
        MoveLeft SelectLeft => Left,
        MoveRight SelectRight => Right,
        MoveUp SelectUp => Up,
        MoveDown SelectDown => Down,
        MoveWordLeft SelectWordLeft => WordLeft,
        MoveWordRight SelectWordRight => WordRight,
        MoveToLineStart SelectToLineStart => LineStart,
        MoveToLineEnd SelectToLineEnd => LineEnd,
        MovePageUp SelectPageUp => PageUp,
        MovePageDown SelectPageDown => PageDown,
        MoveToStart SelectToStart => DocumentStart,
        MoveToEnd SelectToEnd => DocumentEnd,
    }
    macro_rules! edits {
        ($($action:ident => |$this:ident, $cx:ident| $body:expr,)*) => {
            $(
                root = root.on_action(cx.listener(|$this, _: &$action, _, $cx| $body));
            )*
        };
    }
    edits! {
        SelectAll => |this, cx| this.select_all(cx),
        Backspace => |this, cx| this.delete(false, false, cx),
        Delete => |this, cx| this.delete(true, false, cx),
        DeleteWordLeft => |this, cx| this.delete(false, true, cx),
        DeleteWordRight => |this, cx| this.delete(true, true, cx),
        DeleteToLineEnd => |this, cx| this.delete_to_line_end(cx),
        SplitLine => |this, cx| this.split_line(cx),
        Transpose => |this, cx| this.transpose(cx),
        SelectLine => |this, cx| this.select_line(cx),
        Newline => |this, cx| this.newline(cx),
        Tab => |this, cx| this.tab(cx),
        Outdent => |this, cx| {
            if !this.snippet_tab(false, cx) {
                this.indent_lines(false, cx);
            }
        },
        Undo => |this, cx| this.undo(cx),
        Redo => |this, cx| this.redo(cx),
        Copy => |this, cx| this.copy(false, cx),
        Cut => |this, cx| this.copy(true, cx),
        Paste => |this, cx| this.paste(cx),
        FoldAll => |this, cx| this.fold_all(cx),
        UnfoldAll => |this, cx| this.unfold_all(cx),
        Fold => |this, cx| this.fold_at_cursor(true, cx),
        Unfold => |this, cx| this.fold_at_cursor(false, cx),
        Cancel => |this, cx| this.collapse_selections(cx),
        IndentLines => |this, cx| this.indent_lines(true, cx),
        OutdentLines => |this, cx| this.indent_lines(false, cx),
        ToggleComment => |this, cx| this.toggle_comment(cx),
        MoveLinesUp => |this, cx| this.move_lines(true, cx),
        MoveLinesDown => |this, cx| this.move_lines(false, cx),
        DuplicateLinesUp => |this, cx| this.duplicate_lines(true, cx),
        DuplicateLinesDown => |this, cx| this.duplicate_lines(false, cx),
        DeleteLines => |this, cx| this.delete_lines(cx),
        Bold => |this, cx| this.wrap_in("textbf", cx),
        Italic => |this, cx| this.wrap_in("textit", cx),
        Emphasis => |this, cx| this.wrap_in("emph", cx),
        SelectNextMatch => |this, cx| this.select_next_match(cx),
        SelectAllMatches => |this, cx| this.select_all_matches(cx),
        GoToMatchingBracket => |this, cx| this.go_to_matching_bracket(cx),
    }
    root.on_action(cx.listener(|this, _: &Find, window, cx| this.deploy_find(window, cx)))
        .on_action(cx.listener(|this, _: &DeleteToRowStart, window, cx| {
            this.delete_to_row_edge(false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteToRowEnd, window, cx| {
            this.delete_to_row_edge(true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &GoToLine, window, cx| {
            this.ask_for_line(window, cx);
        }))
        .on_action(cx.listener(|this, _: &AddCursorAbove, window, cx| {
            this.add_cursors(false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &AddCursorBelow, window, cx| {
            this.add_cursors(true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &ShowCompletions, _, cx| {
            this.show_completions(true, cx);
        }))
        .on_action(cx.listener(|this, _: &GoToDefinition, _, cx| {
            this.ask_at_cursor(|offset| super::LanguageEvent::Definition { offset }, cx);
        }))
        .on_action(cx.listener(|this, _: &FindReferences, _, cx| {
            this.ask_at_cursor(|offset| super::LanguageEvent::References { offset }, cx);
        }))
        .on_action(cx.listener(|this, _: &RenameSymbol, _, cx| {
            this.ask_at_cursor(|offset| super::LanguageEvent::Rename { offset }, cx);
        }))
        .on_action(cx.listener(|this, _: &ShowFixes, _, cx| {
            this.ask_at_cursor(|offset| super::LanguageEvent::Fixes { offset }, cx);
        }))
        .on_action(cx.listener(|this, _: &FormatDocument, _, cx| {
            this.close_popovers(cx);
            cx.emit(super::LanguageEvent::Format);
        }))
        .on_action(cx.listener(|this, _: &PreviewFigure, _, cx| {
            this.preview_figure(cx);
        }))
        .on_action(cx.listener(|this, _: &super::find_bar::FindNext, _, cx| {
            this.find_next(true, cx);
        }))
        .on_action(
            cx.listener(|this, _: &super::find_bar::FindPrevious, _, cx| {
                this.find_next(false, cx);
            }),
        )
}

impl EditorView {
    /// Closes the innermost open fold around the primary cursor, or opens the closed one there.
    fn fold_at_cursor(&mut self, close: bool, cx: &mut Context<Self>) {
        let document = self.document.read(cx);
        let line = document
            .buffer()
            .offset_to_point(self.selections.primary().head)
            .line;
        let start = document
            .folds()
            .iter()
            .filter(|f| f.start_line <= line && line <= f.end_line)
            .filter(|f| self.is_folded(f.start_line) != close)
            .map(|f| f.start_line)
            .max();
        if let Some(start) = start {
            self.toggle_fold(start, cx);
            self.autoscroll = true;
        }
    }

    fn collapse_selections(&mut self, cx: &mut Context<Self>) {
        // Escape hides ghost text and the maths preview first, as in 2.8
        if self.dismiss_ghost(cx) || self.dismiss_maths(cx) {
            return;
        }
        self.snippet = None;
        let mut selections = self.selections.clone();
        selections.collapse_to_primary();
        self.set_selections(selections, cx);
    }
}
