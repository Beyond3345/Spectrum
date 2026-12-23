//! spectrum-editor: the find bar, completions, hovers, the maths preview, Go to line, the spelling and
//! grammar menus, Vim's and Emacs' mode pill, and the editor's parts the app draws (the preview's
//! notes, a missing language server).
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// The find bar's count while one match is current.
        FindCount,
        /// The find bar's count with no current match.
        FoundCount,
        /// The find bar just after Replace all: how many it replaced.
        ReplacedCount,
        /// The find bar when nothing matches.
        NoResults,
        /// The Go to line field's title.
        GoToLine,
        /// The find bar's find field, empty.
        FindField,
        /// The find bar's replace field, empty, and its Replace pill.
        Replace,
        /// The find bar's pill that replaces every match.
        ReplaceAll,
        /// The find bar's pill that closes it.
        Done,
        /// The find bar's count when the regular expression doesn't read.
        NotAPattern,
        /// The find bar's Aa toggle, on hover.
        MatchCase,
        /// The find bar's whole-word toggle, on hover.
        WholeWord,
        /// The find bar's .* toggle, on hover.
        RegularExpression,
        /// The find bar's up arrow.
        PreviousMatch,
        /// The find bar's down arrow.
        NextMatch,
        /// The Go to line field, empty.
        LineOrColumn,
        /// The Go to line pill.
        Go,
        /// An agent's change in the editor: keep it.
        Accept,
        /// An agent's change in the editor: undo it.
        Reject,
        /// The quick-fix menu with nothing to offer.
        NoSuggestions,
        /// The maths preview while it is drawn.
        Rendering,
        /// Vim's mode pill: Normal mode.
        VimNormal,
        /// Vim's mode pill: Insert mode.
        VimInsert,
        /// Vim's mode pill: Visual mode.
        VimVisual,
        /// Vim's mode pill: Visual line mode.
        VimVisualLine,
        /// Vim's pill after an unknown `:` command.
        VimNotACommand,
        /// Vim's pill after a search pattern that doesn't read.
        VimBadPattern,
        /// Vim's pill after a search that found nothing.
        VimPatternNotFound,
        /// Vim's pill after a `:` command for lines the file hasn't got.
        VimNoSuchLines,
        /// Vim's pill after `:s` with a flag this editor hasn't got (`c`, asking before each one).
        VimBadFlag,
        /// Vim's pill after a `:s` or `:g` with no pattern, before anything was searched for.
        VimNoSearch,
        /// The Emacs pill after C-Space.
        EmacsMarkSet,
        /// A completion's source: the project defines it.
        ThisProject,
        /// A LaTeX command's completion note.
        WorksInMaths,
        /// A LaTeX command's completion note.
        WorksInText,
        /// A LaTeX command's completion note.
        WorksInBoth,
        /// A LaTeX command's completion note: the kernel's.
        FromLatex,
        /// A LaTeX command's completion note: a package's.
        FromPackage,
        /// A LaTeX command's completion note: where it works, then where it comes from.
        CommandNote,
        /// The spelling menu's title.
        NotInDictionary,
        /// A spelling underline's hover.
        NotInDictionaryHover,
        /// The spelling menu: the person's own dictionary.
        AddToUserDictionary,
        /// The spelling menu: the project's dictionary.
        AddToProjectDictionary,
        /// Adding to a dictionary what isn’t a word.
        NotOneWord,
        /// A grammar fix that removes words.
        RemoveText,
        /// A grammar fix that adds words.
        AddText,
        /// The grammar menu: stop flagging this rule.
        IgnoreRule,
        /// A notice: a dictionary word or an ignored rule wasn't saved.
        CouldntSaveThat,
        /// Why a word couldn't go in the person's dictionary.
        AppFolderUnknown,
        /// A notice's title: a feature needs TexLab or Tinymist.
        NeedsServer,
        /// That notice's detail.
        ServerNotRunning,
        /// A language-server feature, named in a notice.
        GoToDefinition,
        /// A language-server feature, named in a notice.
        FormatDocument,
        /// A language-server feature, named in a notice.
        RenameSymbol,
        /// A language-server feature, named in a notice.
        FindReferences,
        /// The maths or figure preview's note when it can't show.
        NoPreview,
        /// The preview's note from a failed compile (its first error).
        NoPreviewSentence,
        /// The reason in that note when the compile gave none.
        DidntCompile,
        /// The figure preview when the main file has no preamble to borrow.
        NoPreamble,
        /// The maths preview for a very long formula.
        TooLongToPreview,
        /// Why a preview failed: the PDF had no page.
        PreviewNoPage,
        /// Why a preview failed: the page was blank.
        PreviewDrewNothing,
        /// Why a preview failed: the page couldn't be drawn.
        PreviewNotDrawn,
        /// The figure preview's title for a selection.
        PreviewOfSelection,
        /// The figure preview's title for a named figure.
        PreviewOf,
        /// The figure preview while it compiles.
        Compiling,
        /// Typst's `let` in the completion list (without Tinymist).
        TypstLet,
        /// Typst's `set` in the completion list (without Tinymist).
        TypstSet,
        /// Typst's `show` in the completion list (without Tinymist).
        TypstShow,
        /// Typst's `import` in the completion list (without Tinymist).
        TypstImport,
        /// Typst's `include` in the completion list (without Tinymist).
        TypstInclude,
        /// Typst's `if` in the completion list (without Tinymist).
        TypstIf,
        /// Typst's `for` in the completion list (without Tinymist).
        TypstFor,
        /// Typst's `while` in the completion list (without Tinymist).
        TypstWhile,
        /// Typst's `context` in the completion list (without Tinymist).
        TypstContext,
        /// Typst's `text` in the completion list (without Tinymist).
        TypstText,
        /// Typst's `emph` in the completion list (without Tinymist).
        TypstEmph,
        /// Typst's `strong` in the completion list (without Tinymist).
        TypstStrong,
        /// Typst's `heading` in the completion list (without Tinymist).
        TypstHeading,
        /// Typst's `par` in the completion list (without Tinymist).
        TypstPar,
        /// Typst's `figure` in the completion list (without Tinymist).
        TypstFigure,
        /// Typst's `image` in the completion list (without Tinymist).
        TypstImage,
        /// Typst's `table` in the completion list (without Tinymist).
        TypstTable,
        /// Typst's `grid` in the completion list (without Tinymist).
        TypstGrid,
        /// Typst's `align` in the completion list (without Tinymist).
        TypstAlign,
        /// Typst's `block` in the completion list (without Tinymist).
        TypstBlock,
        /// Typst's `box` in the completion list (without Tinymist).
        TypstBox,
        /// Typst's `page` in the completion list (without Tinymist).
        TypstPage,
        /// Typst's `pagebreak` in the completion list (without Tinymist).
        TypstPagebreak,
        /// Typst's `colbreak` in the completion list (without Tinymist).
        TypstColbreak,
        /// Typst's `columns` in the completion list (without Tinymist).
        TypstColumns,
        /// Typst's `v` in the completion list (without Tinymist).
        TypstV,
        /// Typst's `h` in the completion list (without Tinymist).
        TypstH,
        /// Typst's `pad` in the completion list (without Tinymist).
        TypstPad,
        /// Typst's `stack` in the completion list (without Tinymist).
        TypstStack,
        /// Typst's `place` in the completion list (without Tinymist).
        TypstPlace,
        /// Typst's `rect` in the completion list (without Tinymist).
        TypstRect,
        /// Typst's `circle` in the completion list (without Tinymist).
        TypstCircle,
        /// Typst's `line` in the completion list (without Tinymist).
        TypstLine,
        /// Typst's `raw` in the completion list (without Tinymist).
        TypstRaw,
        /// Typst's `link` in the completion list (without Tinymist).
        TypstLink,
        /// Typst's `list` in the completion list (without Tinymist).
        TypstList,
        /// Typst's `enum` in the completion list (without Tinymist).
        TypstEnum,
        /// Typst's `terms` in the completion list (without Tinymist).
        TypstTerms,
        /// Typst's `quote` in the completion list (without Tinymist).
        TypstQuote,
        /// Typst's `footnote` in the completion list (without Tinymist).
        TypstFootnote,
        /// Typst's `outline` in the completion list (without Tinymist).
        TypstOutline,
        /// Typst's `bibliography` in the completion list (without Tinymist).
        TypstBibliography,
        /// Typst's `cite` in the completion list (without Tinymist).
        TypstCite,
        /// Typst's `ref` in the completion list (without Tinymist).
        TypstRef,
        /// Typst's `label` in the completion list (without Tinymist).
        TypstLabel,
        /// Typst's `lorem` in the completion list (without Tinymist).
        TypstLorem,
        /// Typst's `linebreak` in the completion list (without Tinymist).
        TypstLinebreak,
        /// Typst's `smallcaps` in the completion list (without Tinymist).
        TypstSmallcaps,
        /// Typst's `sub` in the completion list (without Tinymist).
        TypstSub,
        /// Typst's `super` in the completion list (without Tinymist).
        TypstSuper,
        /// Typst's `underline` in the completion list (without Tinymist).
        TypstUnderline,
        /// Typst's `overline` in the completion list (without Tinymist).
        TypstOverline,
        /// Typst's `strike` in the completion list (without Tinymist).
        TypstStrike,
        /// Typst's `highlight` in the completion list (without Tinymist).
        TypstHighlight,
        /// Typst's `rotate` in the completion list (without Tinymist).
        TypstRotate,
        /// Typst's `scale` in the completion list (without Tinymist).
        TypstScale,
        /// Typst's `move` in the completion list (without Tinymist).
        TypstMove,
        /// Typst's `counter` in the completion list (without Tinymist).
        TypstCounter,
        /// Typst's `state` in the completion list (without Tinymist).
        TypstState,
        /// Typst's `numbering` in the completion list (without Tinymist).
        TypstNumbering,
        /// Typst's `datetime` in the completion list (without Tinymist).
        TypstDatetime,
        /// Typst's `read` in the completion list (without Tinymist).
        TypstRead,
        /// Typst's `csv` in the completion list (without Tinymist).
        TypstCsv,
        /// Typst's `json` in the completion list (without Tinymist).
        TypstJson,
        /// Typst's `yaml` in the completion list (without Tinymist).
        TypstYaml,
        /// Typst's `toml` in the completion list (without Tinymist).
        TypstToml,
        /// Typst's `calc` in the completion list (without Tinymist).
        TypstCalc,
        /// Typst's `math` in the completion list (without Tinymist).
        TypstMath,
        /// The Rename sheet's explanation.
        RenameExplain,
        /// The checkpoint saved before a rename.
        RenameCheckpoint,
        /// The Rename sheet when the server finds nothing there.
        NothingToRename,
        /// The Rename sheet when writing failed.
        NothingRenamed,
        /// Why nothing was renamed: the checkpoint.
        RenameCheckpointFailed,
        /// Why nothing was renamed: a file in it was closed or typed in meanwhile.
        RenameTextChanged,
        /// The notice after a rename.
        Renamed,
        /// That notice's detail: one place.
        RenamedOnePlace,
        /// That notice's detail: several places in one file.
        RenamedPlacesOneFile,
        /// That notice's detail: several places in several files.
        RenamedPlacesFiles,
        /// A notice when Find references fails.
        CouldntFindReferences,
        /// The references list with none.
        NoReferences,
        /// The references list's count: one.
        OneReference,
        /// The references list's count.
        References,
        // The syntax check before a LaTeX compile (its sheet lists these)
        /// A `{` never closed.
        SyntaxBraceNeverClosed,
        /// A `}` that closes nothing.
        SyntaxBraceClosesNothing,
        /// A `\begin` never ended.
        SyntaxNeverEnded,
        /// An `\end` with no `\begin`.
        SyntaxEndHasNoBegin,
        /// An `\end` that doesn't match the open `\begin`.
        SyntaxEndMismatch,
        /// A `\begin` not ended before an outer `\end`.
        SyntaxNotEndedBefore,
        // The Markdown preview
        /// The Markdown preview of an empty file.
        MdNothingYet,
        /// The Markdown preview under a Mermaid diagram that failed: the reason.
        MdMermaidFailed,
        /// The Markdown preview: a picture with no words of its own that can’t be shown.
        MdPicture,
        /// The Markdown preview under a Mermaid diagram while it draws.
        MdMermaidDrawing,
    }
}
