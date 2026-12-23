//! Renders views offscreen with the real GPU renderer and writes PNGs, so a session can look at
//! what it built without a screen recording permission. It opens real (offscreen) windows, so the
//! gate's plain `cargo test` skips it; run it on a Mac with:
//!
//!     SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-app --test snapshot
//!
//! PNGs go to `target/snapshots/` (or `$SPECTRUM_SNAPSHOT_DIR`). GPUI's visual test context is
//! macOS-only, so elsewhere this binary only says it skipped.
//!
//! `SPECTRUM_SNAPSHOT_LOCALE=zh-TW` renders every picture in Traditional Chinese, whatever the
//! settings say, with `-zh-tw` at the end of each file's name: check a screen for clipping in both.

// a test binary with its own main (see Cargo.toml), so clippy's test exemption doesn't reach it
#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
mod mac {
    /// Session 6g's screens.
    mod told {
        include!("snapshot/told.rs");
    }
    /// Session 11f's plan audit at the narrowest widths.
    mod audit {
        include!("snapshot/audit.rs");
    }
    /// Session 5d's grammar panel and languages pane.
    mod grammar {
        include!("snapshot/grammar.rs");
    }
    /// Session 11c's To-dos tab.
    mod todos {
        include!("snapshot/todos.rs");
    }
    /// Session 6e's agent workspace.
    mod agent {
        include!("snapshot/agent.rs");
    }

    /// Session 7c's Tools › Review.
    mod review {
        include!("snapshot/review.rs");
    }

    /// Session 6f's Settings › Agents and Local agents tab.
    mod local_agents {
        include!("snapshot/local_agents.rs");
    }

    /// Session 8b's GitHub screens.
    mod github {
        include!("snapshot/github.rs");
    }

    /// Session 11g-3's Tools › Versions.
    mod checkpoints {
        include!("snapshot/checkpoints.rs");
    }

    /// Session 11g-3's Files text search and Convert sheet.
    mod parity3 {
        include!("snapshot/parity3.rs");
    }

    /// Session fin-a's Files drag and drop and Save as template (F7, F8, P30).
    mod audit_libs_a {
        include!("snapshot/audit_libs_a.rs");
    }
    mod fin_a {
        include!("snapshot/fin_a.rs");
    }
    /// Session fin-c's Zotero completion and syntax check sheet.
    mod fin_c {
        include!("snapshot/fin_c.rs");
    }

    /// Session 10a's update pill and Home banner.
    mod update {
        include!("snapshot/update.rs");
    }

    /// The Assistant's Review side by side (A4).
    mod assistant_review {
        include!("snapshot/assistant_review.rs");
    }
    /// Session fin-d's History search, Use from another agent and MCP servers' Set up.
    mod fin_d {
        include!("snapshot/fin_d.rs");
    }

    /// Session fin-e's review bar, Home's keyboard cursor and solid surfaces.
    mod fin_e {
        include!("snapshot/fin_e.rs");
    }

    /// Session fin-h's offer to tidy an import with the agent (IM11).
    mod fin_h {
        include!("snapshot/fin_h.rs");
    }
    /// Session fin-g's maths preview of an align* block, trimmed to the maths.
    mod fin_g {
        include!("snapshot/fin_g.rs");
    }
    /// Session i18n-core's primitives gallery and Settings' Language row.
    mod i18n {
        include!("snapshot/i18n.rs");
    }

    use gpui_kit::{
        AppContext, Entity, Focusable, VisualTestAppContext, WindowHandle, base::Root, px, size,
    };
    use spectrum_app::shell::ShellView;
    use spectrum_app::theme_preview::ThemePreviewView;
    use spectrum_core::AppPaths;
    use spectrum_editor::{
        DiffHunk, EditorView, GhostText, HunkKind, KeyMode, Language, LineMarker, MarkerKind,
        Selection, SelectionSet, SharedDocument, Squiggle, SquiggleKind,
    };
    use spectrum_theme::{ColourStyle, EditorPrefs, SpectrumTheme, ThemeMode};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    fn out_dir() -> PathBuf {
        let dir = std::env::var_os("SPECTRUM_SNAPSHOT_DIR").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshots"),
            PathBuf::from,
        );
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Lets background file IO finish and the views redraw.
    fn settle(cx: &mut VisualTestAppContext) {
        for _ in 0..20 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(15));
        }
        cx.run_until_parked();
    }

    /// `SPECTRUM_SNAPSHOT_LOCALE`'s locale (`zh-TW`), when the pictures are to be in it.
    fn snapshot_locale() -> Option<spectrum_i18n::Locale> {
        std::env::var("SPECTRUM_SNAPSHOT_LOCALE")
            .ok()
            .and_then(|tag| spectrum_i18n::Locale::from_tag(&tag))
    }

    fn save(cx: &mut VisualTestAppContext, window: WindowHandle<Root>, name: &str) {
        settle(cx);
        let image = cx.capture_screenshot(window.into()).unwrap();
        let suffix = snapshot_locale().map_or("", spectrum_i18n::Locale::file_suffix);
        let path = out_dir().join(format!("{name}{suffix}.png"));
        image.save(&path).unwrap();
        eprintln!("wrote {}", path.display());
    }

    /// The mockup's project: main.tex, refs.bib, diagrams/circuit.tex, figures/plot.pdf.
    fn mockup_project(dir: &Path) -> PathBuf {
        let root = dir.join("thesis-2026");
        for (rel, text) in [
            (
                "main.tex",
                "\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n",
            ),
            ("refs.bib", "@book{knuth, title={The TeXbook}}\n"),
            (
                "diagrams/circuit.tex",
                "\\begin{circuitikz}\\end{circuitikz}\n",
            ),
            ("figures/plot.pdf", "%PDF-1.4\n"),
        ] {
            let file = root.join(rel);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        root
    }

    fn app_paths(dir: &Path) -> AppPaths {
        AppPaths::new(dir.join("data"), dir.join("logs"), dir.join("Spectrum"))
    }

    fn open_shell(
        cx: &mut VisualTestAppContext,
        paths: AppPaths,
    ) -> (WindowHandle<Root>, Entity<ShellView>) {
        open_shell_sized(cx, paths, 1280., 800.)
    }

    /// The window at `width` × `height` (860 × 520 is the smallest the app allows).
    fn open_shell_sized(
        cx: &mut VisualTestAppContext,
        paths: AppPaths,
        width: f32,
        height: f32,
    ) -> (WindowHandle<Root>, Entity<ShellView>) {
        let mut shell = None;
        let window = cx
            .open_offscreen_window(size(px(width), px(height)), |window, cx| {
                let view = cx.new(|cx| ShellView::new(paths, window, cx));
                shell = Some(view.clone());
                cx.new(|cx| Root::new(view, window, cx))
            })
            .unwrap();
        (window, shell.unwrap())
    }

    fn set_theme(cx: &mut VisualTestAppContext, mode: ThemeMode, style: ColourStyle) {
        cx.update(|cx| {
            spectrum_app::init(mode, style, cx);
            // an offscreen window draws no second frame, so a sheet's entrance would stay at its first
            cx.set_reduce_motion(true);
            if let Some(locale) = snapshot_locale() {
                spectrum_ui::set_locale(locale, cx);
            }
        });
    }

    /// Blueprint 1's code area: a nested enumerate and align* from line 27, with a paragraph
    /// long enough to wrap above it.
    const LATEX: &str = r"\documentclass[11pt]{article}
\usepackage{amsmath, amssymb}
\usepackage{graphicx}
\usepackage[style=authoryear]{biblatex}
\addbibresource{refs.bib}
\newcommand{\R}{\mathbb{R}}

\title{Domains and Co-domains}
\author{A. Student}

\begin{document}
\maketitle

\section{Functions}\label{sec:functions}
% the worked example from week 3
A function $f \colon X \to Y$ sends every element of its \emph{domain} $X$ to exactly one element of its co-domain $Y$; see \textcite{knuth84} and Section~\ref{sec:functions} for the notation used below.

\subsection{A worked example}
Let $f(x) = x^2$. The questions below follow the course notes.

\begin{figure}[ht]
  \centering
  \includegraphics[width=0.6\textwidth]{figures/plot.pdf}
  \caption{The graph of $f$.}\label{fig:plot}
\end{figure}

\begin{enumerate}
  \item Find the domain of f.
  \begin{align*}
    \text{Domain} &= \mathbb{R} \\
    \text{Co-domain} &= [0, \infty)
  \end{align*}
\end{enumerate}

\printbibliography
\end{document}
";

    const TYPST: &str = r#"#import "@preview/cetz:0.4.2": canvas, draw
#set page(paper: "a4", margin: 2.5cm)
#set text(font: "New Computer Modern", size: 11pt)

= Domains and co-domains <intro>
A function $f: X -> Y$ sends every element of its _domain_ to exactly one element of its *co-domain*; see @knuth84 and @intro. // TODO cite the notes

#let square(x) = {
  if x < 0 {
    panic("negative")
  } else {
    calc.pow(x, 2)
  }
}

== A worked example
+ Find the domain of $f(x) = x^2$.
  $ "Domain" &= RR \
    "Co-domain" &= [0, oo) $
+ Sketch the graph.

#figure(
  canvas({
    draw.line((0, 0), (2, 4), stroke: 0.6pt)
  }),
  caption: [The graph of $f$.],
) <plot>

#bibliography("refs.bib")
"#;

    const MARKDOWN: &str = r"---
title: Domains and co-domains
author: A. Student
---

# Functions

A function $f \colon X \to Y$ sends every element of its *domain* to exactly one element of its **co-domain**. See the [course notes](https://example.org/notes) and `refs.bib`.

## A worked example

1. Find the domain of $f(x) = x^2$.
2. Sketch the graph.
   - [x] axes
   - [ ] the curve

> The co-domain is not the range.

```python
def f(x):
    return x ** 2
```

| Set       | Value         |
|-----------|---------------|
| Domain    | all reals     |
| Co-domain | $[0, \infty)$ |

~~Old remark~~ <!-- TODO tidy -->
";

    thread_local! {
        /// The editor windows' width: 820, or the editor pane's narrowest (280) for the sweep.
        static EDITOR_WIDTH: std::cell::Cell<f32> = const { std::cell::Cell::new(820.) };
    }

    /// The editor alone in a window, focused, with the cursor at the first `needle`.
    fn open_editor(
        cx: &mut VisualTestAppContext,
        text: &str,
        language: Language,
        needle: &str,
    ) -> (WindowHandle<Root>, Entity<EditorView>) {
        let mut editor = None;
        let window = cx
            .open_offscreen_window(size(px(EDITOR_WIDTH.get()), px(860.)), |window, cx| {
                let document = cx.new(|cx| SharedDocument::new(text, Some(language), cx));
                let view = cx.new(|cx| EditorView::new(document, window, cx));
                view.update(cx, |v, cx| {
                    window.focus(&v.focus_handle(cx), cx);
                    let at = text.find(needle).unwrap();
                    v.set_selections(SelectionSet::cursor(at), cx);
                });
                editor = Some(view.clone());
                cx.new(|cx| Root::new(view, window, cx))
            })
            .unwrap();
        (window, editor.unwrap())
    }

    /// 2.8's themes through the picker (Classic in both modes, Dracula, Solarized), each with one
    /// of the bundled fonts, and Vim's Normal and Visual modes with the mode pill.
    fn editor_theme_snapshots(cx: &mut VisualTestAppContext) {
        for (name, mode, theme, font) in [
            (
                "classic-light",
                ThemeMode::Light,
                "spectrum-light-classic",
                "system",
            ),
            (
                "classic-dark",
                ThemeMode::Dark,
                "spectrum-dark-classic",
                "system",
            ),
            ("dracula", ThemeMode::Dark, "dracula", "fira-code"),
            (
                "solarized-light",
                ThemeMode::Light,
                "solarized-light",
                "jetbrains-mono",
            ),
            (
                "gruvbox-dark",
                ThemeMode::Dark,
                "gruvbox-dark",
                "ibm-plex-mono",
            ),
            (
                "github-light",
                ThemeMode::Light,
                "github-light",
                "source-code-pro",
            ),
        ] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let mut prefs = EditorPrefs {
                light: theme.into(),
                dark: theme.into(),
                ..EditorPrefs::default()
            };
            prefs.font.id = font.into();
            cx.update(|cx| SpectrumTheme::set_editor_prefs(prefs, cx));
            let (window, _) = open_editor(cx, LATEX, Language::Latex, "= \\mathbb{R}");
            save(cx, window, &format!("editor-theme-{name}"));
        }
        set_theme(cx, ThemeMode::Light, ColourStyle::Spectrum);
        cx.update(|cx| {
            SpectrumTheme::set_editor_prefs(EditorPrefs::default(), cx);
            cx.set_global(KeyMode::Vim);
        });
        let (window, _) = open_editor(cx, LATEX, Language::Latex, "{Functions}");
        cx.simulate_keystrokes(window.into(), "2 d");
        save(cx, window, "editor-vim-normal");
        cx.simulate_keystrokes(window.into(), "escape v e e");
        save(cx, window, "editor-vim-visual");
        cx.update(|cx| cx.set_global(KeyMode::Standard));
    }

    /// The editor in each language, then every layer it can paint over one file.
    fn editor_snapshots(cx: &mut VisualTestAppContext, suffix: &str) {
        for (name, text, language, needle) in [
            ("latex", LATEX, Language::Latex, "= \\mathbb{R}"),
            ("typst", TYPST, Language::Typst, "calc.pow"),
            ("markdown", MARKDOWN, Language::Markdown, "Sketch"),
        ] {
            let (window, _) = open_editor(cx, text, language, needle);
            save(cx, window, &format!("editor-{name}-{suffix}"));
        }

        let (window, editor) = open_editor(cx, LATEX, Language::Latex, "{Functions}");
        let at = |needle: &str| LATEX.find(needle).unwrap();
        let range = |needle: &str| at(needle)..at(needle) + needle.len();
        let line = |needle: &str| LATEX[..at(needle)].matches('\n').count();
        cx.update(|cx| {
            editor.update(cx, |v, cx| {
                v.set_selections(
                    SelectionSet::new(
                        vec![
                            Selection::cursor(at("{Functions}")),
                            Selection::new(at("every element"), at("exactly one")),
                        ],
                        0,
                    ),
                    cx,
                );
                v.set_search_matches(
                    vec![range("domain} $X$"), range("domain $Y$"), range("domain of f")],
                    Some(1),
                    cx,
                );
                v.set_squiggles(
                    vec![
                        Squiggle {
                            range: range("knuth84"),
                            kind: SquiggleKind::Error,
                        },
                        Squiggle {
                            range: range("notation"),
                            kind: SquiggleKind::Spelling,
                        },
                        Squiggle {
                            range: range("The questions below"),
                            kind: SquiggleKind::Grammar,
                        },
                        Squiggle {
                            range: range("[ht]"),
                            kind: SquiggleKind::Warning,
                        },
                    ],
                    cx,
                );
                v.set_diff_hunks(
                    vec![
                        DiffHunk {
                            lines: line("\\title")..line("\\title") + 1,
                            kind: HunkKind::Removed,
                        },
                        DiffHunk {
                            lines: line("\\author")..line("\\author") + 1,
                            kind: HunkKind::Added,
                        },
                    ],
                    cx,
                );
                v.set_line_markers(
                    vec![
                        LineMarker {
                            line: line("A function"),
                            kind: MarkerKind::Error,
                        },
                        LineMarker {
                            line: line("\\begin{figure}"),
                            kind: MarkerKind::Warning,
                        },
                        LineMarker {
                            line: line("% the worked"),
                            kind: MarkerKind::Todo,
                        },
                    ],
                    cx,
                );
                v.set_ghost_text(
                    Some(GhostText {
                        offset: at("Let $f(x) = x^2$.") + "Let $f(x) = x^2$.".len(),
                        text: " It is defined for every real $x$,\nso its domain is all of $\\mathbb{R}$.".into(),
                    }),
                    cx,
                );
                v.toggle_fold(line("\\begin{figure}"), cx);
            });
        });
        save(cx, window, &format!("editor-layers-{suffix}"));
    }

    #[allow(clippy::too_many_lines, reason = "every snapshot group, in order")]
    pub fn main() {
        if std::env::var_os("SPECTRUM_SNAPSHOT").is_none() {
            eprintln!("snapshot: skipped (set SPECTRUM_SNAPSHOT=1 to render)");
            return;
        }
        spectrum_core::keystore::close_system_store();
        // every window in the asked-for language, whatever its settings say
        if let Some(locale) = snapshot_locale() {
            spectrum_app::locale::pin(locale);
        }
        let platform = gpui_kit::platform::current_platform(false);
        let mut cx = VisualTestAppContext::with_asset_source(
            platform,
            std::sync::Arc::new(spectrum_ui::Assets),
        );
        // `SPECTRUM_SNAPSHOT=settings` renders Settings alone, `=told` session 6g's screens, `=grammar` 5d's
        let alone: Option<fn(&mut VisualTestAppContext, &Path)> =
            match std::env::var("SPECTRUM_SNAPSHOT").as_deref() {
                Ok("settings") => Some(settings_window),
                Ok("i18n") => Some(i18n::screens),
                Ok("told") => Some(told::told),
                Ok("grammar") => Some(grammar::grammar),
                _ => None,
            };
        if let Some(alone) = alone {
            let temp = tempfile::tempdir().unwrap();
            alone(&mut cx, temp.path());
            return;
        }

        for (name, mode, style) in [
            ("theme-light", ThemeMode::Light, ColourStyle::Spectrum),
            ("theme-dark", ThemeMode::Dark, ColourStyle::Spectrum),
            ("theme-dark-simple", ThemeMode::Dark, ColourStyle::Simple),
        ] {
            set_theme(&mut cx, mode, style);
            let window = cx
                .open_offscreen_window(size(px(1180.), px(760.)), |window, cx| {
                    let view = cx.new(|cx| ThemePreviewView::new(window, cx));
                    cx.new(|cx| Root::new(view, window, cx))
                })
                .unwrap();
            save(&mut cx, window, name);
        }

        let temp = tempfile::tempdir().unwrap();
        let paths = app_paths(temp.path());
        // SPECTRUM_SNAPSHOT_ONLY=pdf: the PDF pane's extras (4c); =insights: Document insights (11d); =todos (11c);
        // =agent: the agent workspace (6e); =agents: Settings › Agents (6f); =references: Research and References
        let only: Option<fn(&mut VisualTestAppContext, &AppPaths, &Path)> =
            match std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() {
                Ok("pdf") => Some(pdf_extras),
                Ok("insights") => Some(insights),
                Ok("todos") => Some(todos::screens),
                Ok("update") => Some(update::screens),
                Ok("agent") => Some(agent::screens),
                Ok("agents") => Some(local_agents::screens),
                // and Research at the sidebar's widths (200 and 268 px)
                Ok("references") => Some(|cx, paths, dir| {
                    references(cx, paths, dir);
                    widths(cx, dir);
                }),
                Ok("checkpoints") => Some(checkpoints::screens),
                Ok("audit-libs-a") => Some(audit_libs_a::screens),
                Ok("parity3") => Some(parity3::screens),
                Ok("fin-a") => Some(fin_a::screens),
                Ok("fin-c") => Some(fin_c::screens),
                Ok("assistant-review") => Some(assistant_review::screens),
                Ok("fin-e") => Some(fin_e::screens),
                Ok("fin-h") => Some(fin_h::screens),
                Ok("fin-g") => Some(fin_g::screens),
                _ => None,
            };
        if let Some(only) = only {
            cx.update(spectrum_editor::init);
            spectrum_app::runtime::init().unwrap();
            only(&mut cx, &paths, temp.path());
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=review: just Tools › Review (session 7c)
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("review") {
            cx.update(spectrum_editor::init);
            review::screens(&mut cx, &paths, temp.path());
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=github: Tools › GitHub, the sync banner and Home's GitHub view (8b)
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("github") {
            cx.update(spectrum_editor::init);
            github::screens(&mut cx, &paths, temp.path());
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=pdf-extras: just the Markdown preview and Typst Live pictures
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("pdf-extras") {
            cx.update(spectrum_editor::init);
            spectrum_app::runtime::init().unwrap();
            pdf_extras(&mut cx, &paths, temp.path());
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=insert: just the Insert figure and table pictures
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("insert") {
            cx.update(spectrum_editor::init);
            spectrum_app::runtime::init().unwrap();
            insert_tools(&mut cx, &paths, temp.path());
            return;
        }
        for name in [
            "thesis-2026",
            "Algebra notes",
            "Circuits lab report",
            "Typst slides",
        ] {
            spectrum_app::home::new_project(&paths, name).unwrap();
        }
        let project = mockup_project(temp.path());

        cx.update(spectrum_editor::init);
        // SPECTRUM_SNAPSHOT_ONLY=editor: the editor's pill, find bar, previews, completions and fixes,
        // light and dark, at the default and the narrowest editor pane (session i18n-editor)
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("editor") {
            editor_theme_snapshots(&mut cx);
            for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
                set_theme(&mut cx, mode, ColourStyle::Spectrum);
                for (width, name) in [
                    (820., suffix.to_owned()),
                    (280., format!("narrow-{suffix}")),
                ] {
                    EDITOR_WIDTH.set(width);
                    editor_input_snapshots(&mut cx, &name);
                    language_snapshots(&mut cx, &name);
                }
                EDITOR_WIDTH.set(820.);
            }
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=audit: the plan audit's screens (session 11f), default and narrowest
        // SPECTRUM_SNAPSHOT_ONLY=narrow: the narrow sweep alone
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("narrow") {
            audit::narrow(&mut cx, &paths, temp.path());
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=home: Projects Home, its sheets and its multi-select (P11)
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("home") {
            spectrum_app::runtime::init().unwrap();
            projects_home(&mut cx, temp.path());
            return;
        }
        // SPECTRUM_SNAPSHOT_ONLY=find: session fin-d's screens
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("find") {
            spectrum_app::runtime::init().unwrap();
            fin_d::screens(&mut cx, &paths, temp.path());
            return;
        }
        if std::env::var("SPECTRUM_SNAPSHOT_ONLY").as_deref() == Ok("audit") {
            spectrum_app::runtime::init().unwrap();
            audit::screens(&mut cx, &paths, temp.path(), &project);
            todos::screens(&mut cx, &paths, temp.path());
            agent::screens(&mut cx, &paths, temp.path());
            first_run(&mut cx, temp.path());
            projects_home(&mut cx, temp.path());
            assistant(&mut cx, &paths, temp.path());
            writing_loop(&mut cx, &paths, temp.path());
            return;
        }
        editor_theme_snapshots(&mut cx);
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(&mut cx, mode, ColourStyle::Spectrum);
            editor_snapshots(&mut cx, suffix);
            editor_input_snapshots(&mut cx, suffix);
            language_snapshots(&mut cx, suffix);
            let (window, _) = open_shell(&mut cx, paths.clone());
            save(&mut cx, window, &format!("home-{suffix}"));

            let (window, shell) = open_shell(&mut cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            save(&mut cx, window, &format!("workspace-{suffix}"));

            // Compile while a build runs: the progress ring and "Compiling"
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update(|cx| workspace.update(cx, |w, cx| w.set_compiling(true, cx)));
            save(&mut cx, window, &format!("workspace-compiling-{suffix}"));
            cx.update(|cx| workspace.update(cx, |w, cx| w.set_compiling(false, cx)));

            // the real key binding opens the palette
            cx.simulate_keystrokes(window.into(), "cmd-shift-p");
            settle(&mut cx);
            assert!(
                cx.read(|cx| shell.read(cx).palette().is_some()),
                "Cmd+Shift+P opens the Command Palette"
            );
            save(&mut cx, window, &format!("palette-{suffix}"));
            cx.simulate_keystrokes(window.into(), "escape");
            settle(&mut cx);
            assert!(
                cx.read(|cx| shell.read(cx).palette().is_none()),
                "Escape closes it"
            );

            // Quick Open finds a file by a few letters
            cx.simulate_keystrokes(window.into(), "cmd-p");
            settle(&mut cx);
            cx.simulate_input(window.into(), "circ");
            settle(&mut cx);
            let listed = cx.read(|cx| {
                let palette = shell.read(cx).palette().unwrap();
                palette.read(cx).listed().len()
            });
            assert_eq!(listed, 1, "Quick Open narrows to diagrams/circuit.tex");
            save(&mut cx, window, &format!("quick-open-{suffix}"));
        }

        files_tree(&mut cx, &paths, temp.path());
        first_run(&mut cx, temp.path());
        writing_loop(&mut cx, &paths, temp.path());
        projects_home(&mut cx, temp.path());
        assistant(&mut cx, &paths, temp.path());
        references(&mut cx, &paths, temp.path());
        widths(&mut cx, temp.path());
        settings_window(&mut cx, temp.path());
        insert_tools(&mut cx, &paths, temp.path());
        told::told(&mut cx, temp.path());
        audit::narrow(&mut cx, &paths, temp.path());
        insights(&mut cx, &paths, temp.path());
        todos::screens(&mut cx, &paths, temp.path());
        agent::screens(&mut cx, &paths, temp.path());
        local_agents::screens(&mut cx, &paths, temp.path());
        review::screens(&mut cx, &paths, temp.path());
        github::screens(&mut cx, &paths, temp.path());
        checkpoints::screens(&mut cx, &paths, temp.path());
        parity3::screens(&mut cx, &paths, temp.path());
        fin_a::screens(&mut cx, &paths, temp.path());
        fin_c::screens(&mut cx, &paths, temp.path());
        update::screens(&mut cx, &paths, temp.path());
        fin_d::screens(&mut cx, &paths, temp.path());
        assistant_review::screens(&mut cx, &paths, temp.path());
        fin_e::screens(&mut cx, &paths, temp.path());
        fin_h::screens(&mut cx, &paths, temp.path());
        fin_g::screens(&mut cx, &paths, temp.path());
        pdf_extras(&mut cx, &paths, temp.path());
        grammar::grammar(&mut cx, temp.path());
    }

    const PREVIEW_MD: &str = "---\ntitle: Field notes\nauthor: Ann Lee\nnumbersections: true\n---\n\n# Introduction {#sec:intro}\n\nThe energy is $E = mc^2$, as @eq:energy says, and @fig:plot shows it [@einstein1905].\n\n$$ E = mc^2 $$ {#eq:energy}\n\n![A plot of the energy](plot.png){#fig:plot}\n\n| Mass | Energy |\n|------|--------|\n| 1    | 9e16   |\n\nTable: Mass and energy {#tbl:me}\n\n## Method\n\nSee @tbl:me and @sec:intro.\n\n```mermaid\ngraph TD; A-->B\n```\n";

    /// Session 4c: the Markdown preview in the PDF's place, Typst Live saying why it can't show,
    /// at the default window and at its smallest (860 px), light and dark.
    fn pdf_extras(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        let typst = spectrum_compile::find_executable(
            "typst",
            &std::ffi::OsString::from(std::env::var("PATH").unwrap_or_default()),
        );
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let notes = dir.join(format!("md-{suffix}")).join("notes");
            std::fs::create_dir_all(&notes).unwrap();
            std::fs::write(notes.join("main.md"), PREVIEW_MD).unwrap();
            let mut plot = image::RgbaImage::new(160, 90);
            for (x, y, p) in plot.enumerate_pixels_mut() {
                let on = y > 85 - (x * x) / 300;
                *p = image::Rgba(if on {
                    [70, 110, 200, 255]
                } else {
                    [236, 240, 248, 255]
                });
            }
            plot.save(notes.join("plot.png")).unwrap();
            let slides = dir.join(format!("typ-{suffix}")).join("slides");
            std::fs::create_dir_all(&slides).unwrap();
            std::fs::write(slides.join("main.typ"), "= Slides\nHello.\n").unwrap();
            // a Mermaid block at the top: drawn by the Mermaid CLI, or why it can't be
            let flow = dir.join(format!("flow-{suffix}")).join("flow");
            std::fs::create_dir_all(&flow).unwrap();
            std::fs::write(
                flow.join("main.md"),
                "# Flow\n\n```mermaid\ngraph TD; A-->B\n```\n",
            )
            .unwrap();
            for (width, name) in [(1280., "default"), (860., "narrow")] {
                for (root, kind) in [(&notes, "md"), (&slides, "live"), (&flow, "mermaid")] {
                    let mut shell = None;
                    let window = cx
                        .open_offscreen_window(size(px(width), px(760.)), |window, cx| {
                            let view = cx.new(|cx| ShellView::new(paths.clone(), window, cx));
                            shell = Some(view.clone());
                            cx.new(|cx| Root::new(view, window, cx))
                        })
                        .unwrap();
                    let shell = shell.unwrap();
                    cx.update_window(window.into(), |_, window, cx| {
                        shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
                    })
                    .unwrap();
                    settle(cx);
                    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
                    cx.update_window(window.into(), |_, window, cx| {
                        workspace.update(cx, |w, cx| {
                            if kind == "live" {
                                w.toggle_live(window, cx);
                            } else {
                                w.toggle_preview(window, cx);
                            }
                        });
                    })
                    .unwrap();
                    if kind == "md"
                        && let Some(typst) = typst.clone()
                    {
                        cx.update(|cx| {
                            workspace.update(cx, |w, cx| w.set_preview_typst(typst, cx));
                        });
                    }
                    for _ in 0..20 {
                        settle(cx);
                    }
                    if kind == "live" {
                        assert!(cx.read(|cx| workspace.read(cx).live_shown().is_some()));
                    } else {
                        assert!(cx.read(|cx| workspace.read(cx).preview_shown()));
                    }
                    save(cx, window, &format!("pdf-extras-{kind}-{name}-{suffix}"));
                }
            }
        }
    }

    /// Blueprint 8's Document insights: a thesis with an `\input` chapter, a kept `.aux` for the numbers and
    /// pages; the panel alone at the PDF pane's narrowest (240 px) and default (430 px) widths, Overview and the
    /// Headings and Labels lists, then in the workspace in the PDF's place.
    #[allow(clippy::too_many_lines, reason = "the sample document and every case")]
    fn insights(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        use spectrum_app::insights::{InsightsPanel, Request, Tab};
        let main = r"\documentclass{article}
\usepackage{amsmath}
\title{Subthreshold Biasing of CMOS Amplifiers}
\author{A. Student \and B. Supervisor}
\date{November 2026}
\begin{document}
\maketitle
\begin{abstract}
We bias a CD4007UB pair below threshold and measure its gain, as Section~\ref{sec:exp} shows.
\end{abstract}
\section{Introduction}\label{sec:intro}
Low-power analogue design keeps transistors in weak inversion \cite{jaeger, chen}. The gain of a common-source stage then follows the drain current closely, which this report measures over three decades.
\input{chapters/background}
\section{Experiments}\label{sec:exp}
We swept the gate voltage and logged the drain current \cite{jaeger}. Each sweep took twenty minutes and was repeated three times so the spread could be estimated.
\begin{equation}\label{eq:gain}
A_v = -g_m r_o
\end{equation}
\begin{figure}[ht]
  \centering
  \caption{Measured transfer curve of the CD4007UB.}\label{fig:curve}
\end{figure}
\begin{table}[ht]
  \caption{Bias points.}\label{tab:bias}
\end{table}
% TODO add the CD4007UB schematic figure
\label{old}
\end{document}
";
        let background = r"\section{Background}\label{sec:bg}
The EKV model describes weak inversion with one exponential, and Figure~\ref{fig:curve} shows how closely the measured devices follow it across the whole sweep. Equation~\eqref{eq:gain} sets the gain.
\subsection{Weak inversion}
Below threshold the drain current depends exponentially on the gate voltage \cite{missing}.
\todo{Cite the EKV paper}
";
        let aux = r"\relax
\newlabel{sec:intro}{{1}{1}}
\newlabel{sec:bg}{{2}{1}}
\newlabel{sec:exp}{{3}{2}}
\newlabel{eq:gain}{{1}{2}}
\newlabel{fig:curve}{{1}{2}}
\newlabel{tab:bias}{{1}{3}}
\@writefile{toc}{\contentsline {section}{\numberline {1}Introduction}{1}{}}
\@writefile{toc}{\contentsline {section}{\numberline {2}Background}{1}{}}
\@writefile{toc}{\contentsline {subsection}{\numberline {2.1}Weak inversion}{2}{}}
\@writefile{toc}{\contentsline {section}{\numberline {3}Experiments}{2}{}}
";
        let root = dir.join("insights").join("amplifier");
        let cache = dir.join("insights").join("cache");
        for (path, text) in [
            (root.join("main.tex"), main),
            (root.join("chapters/background.tex"), background),
            (
                root.join("refs.bib"),
                "@book{jaeger, title={Microelectronic Circuit Design}}\n@article{chen, title={Bias}}\n",
            ),
            (cache.join("aux-files/main.tex/main.aux"), aux),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let files: std::collections::HashSet<PathBuf> =
            ["main.tex", "chapters/background.tex", "refs.bib"]
                .into_iter()
                .map(PathBuf::from)
                .collect();
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            for width in [240.0_f32, 430.] {
                let mut panel = None;
                let window = cx
                    .open_offscreen_window(size(px(width), px(900.)), |window, cx| {
                        let view = cx.new(|cx| InsightsPanel::new(root.clone(), cache.clone(), cx));
                        panel = Some(view.clone());
                        let pad = cx.new(|_| Pad(view.into()));
                        cx.new(|cx| Root::new(pad, window, cx))
                    })
                    .unwrap();
                let panel = panel.unwrap();
                cx.update(|cx| {
                    panel.update(cx, |p, cx| {
                        p.refresh(
                            Request {
                                doc: PathBuf::from("main.tex"),
                                files: files.clone(),
                                open: std::collections::HashMap::new(),
                                dirty: false,
                                tools: None,
                                typst_version: None,
                            },
                            cx,
                        );
                    });
                });
                settle(cx);
                let report = cx.read(|cx| panel.read(cx).report().cloned()).unwrap();
                assert_eq!(report.insights.headings.len(), 4);
                assert_eq!(report.compiled.labels["fig:curve"].page, "2");
                save(cx, window, &format!("insights-overview-{width}-{suffix}"));
                for tab in [Tab::Headings, Tab::Labels] {
                    cx.update(|cx| panel.update(cx, |p, cx| p.set_tab(tab, cx)));
                    settle(cx);
                    save(
                        cx,
                        window,
                        &format!("insights-{}-{width}-{suffix}", tab.name().to_lowercase()),
                    );
                }
            }
            // in the workspace, in the PDF's place
            let (window, shell) = open_shell(cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    w.set_insights_open(true, window, cx);
                });
            })
            .unwrap();
            settle(cx);
            std::thread::sleep(Duration::from_millis(600));
            save(cx, window, &format!("insights-workspace-{suffix}"));
        }
    }

    /// Blueprint 13A and 13B: Insert figure with two project figures as sub-figures, Insert table
    /// with numbers in siunitx columns; at the default window and at its smallest (860 × 520).
    fn insert_tools(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        use spectrum_app::insert::FloatsTab;
        let root = dir.join("insert").join("amplifier");
        let png = |rgb: [u8; 3], w: u32, h: u32| {
            let mut out = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(w, h, image::Rgb(rgb))
                .write_to(&mut out, image::ImageFormat::Png)
                .unwrap();
            out.into_inner()
        };
        for (rel, bytes) in [
            (
                "main.tex",
                b"\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\\section{Results}\n\n\\end{document}\n".to_vec(),
            ),
            ("diagrams/cmos-stage.tex", b"\\documentclass{standalone}\n\\usepackage{circuitikz}\n\\begin{document}\n\\begin{circuitikz}\\end{circuitikz}\n\\end{document}\n".to_vec()),
            ("diagrams/cmos-stage.pdf", b"%PDF-1.4\n".to_vec()),
            ("figures/bode-plot.pdf", b"%PDF-1.4\n".to_vec()),
            ("figures/waveform.png", png([70, 130, 180], 160, 90)),
            ("figures/die-shot.png", png([180, 120, 70], 120, 120)),
        ] {
            let file = root.join(rel);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        for (suffix, mode, width, height) in [
            ("light", ThemeMode::Light, 1280., 800.),
            ("dark", ThemeMode::Dark, 1280., 800.),
            ("narrow-light", ThemeMode::Light, 860., 520.),
        ] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let mut shell = None;
            let paths = paths.clone();
            let window = cx
                .open_offscreen_window(size(px(width), px(height)), |window, cx| {
                    let view = cx.new(|cx| ShellView::new(paths, window, cx));
                    shell = Some(view.clone());
                    cx.new(|cx| Root::new(view, window, cx))
                })
                .unwrap();
            let shell = shell.unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(std::path::Path::new("main.tex"), window, cx);
                });
            })
            .unwrap();
            settle(cx);
            find_references(cx, window, &workspace, suffix);
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.open_floats(FloatsTab::Figure, window, cx));
                let panel = workspace.read(cx).floats().unwrap().clone();
                panel.update(cx, |p, cx| {
                    p.pick_project_file("diagrams/cmos-stage.tex", true, window, cx);
                    p.pick_project_file("figures/bode-plot.pdf", true, window, cx);
                    p.set_figure_text(
                        "Common-source amplifier schematic and measured Bode response.",
                        "fig:cmos-bode",
                        "Two-panel figure: an NMOS common-source stage and its Bode plot.",
                        &["Schematic", "Bode"],
                        window,
                        cx,
                    );
                });
            })
            .unwrap();
            settle(cx);
            let source = cx.read(|cx| {
                let panel = workspace.read(cx).floats().unwrap().clone();
                panel.read(cx).source(cx)
            });
            assert!(source.contains("\\begin{subfigure}[t]"), "{source}");
            assert!(source.contains("{diagrams/cmos-stage.pdf}"), "{source}");
            save(cx, window, &format!("insert-figure-{suffix}"));

            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.open_floats(FloatsTab::Table, window, cx));
                let panel = workspace.read(cx).floats().unwrap().clone();
                panel.update(cx, |p, cx| {
                    p.set_table(
                        "Stage\tGain (\\unit{\\decibel})\tPower (\\unit{\\milli\\watt})\tNotes\nCommon-Source\t24.6\t1.42\tHigh output swing\nCascode\t38.2\t1.85\tReduced Miller effect\nSource Follower\t-0.4\t0.90\tLow output impedance",
                        &["l", "S", "S", "X"],
                        "Measured performance across single-transistor amplifier topologies.",
                        window,
                        cx,
                    );
                });
            })
            .unwrap();
            settle(cx);
            let source = cx.read(|cx| {
                let panel = workspace.read(cx).floats().unwrap().clone();
                panel.read(cx).source(cx)
            });
            assert!(
                source.contains("\\begin{tabularx}{\\linewidth}"),
                "{source}"
            );
            assert!(source.contains("S[table-format=-2.1]"), "{source}");
            save(cx, window, &format!("insert-table-{suffix}"));
        }
    }

    /// ⇧F12's list under the editor (session 5c, LS5), with a line too long for it.
    fn find_references(
        cx: &mut VisualTestAppContext,
        window: WindowHandle<Root>,
        workspace: &Entity<Workspace>,
        suffix: &str,
    ) {
        cx.update(|cx| {
            workspace.update(cx, |w, cx| {
                let usage = |rel: &str, line, text: &str| spectrum_app::workspace::Usage {
                    rel: rel.into(),
                    line,
                    column: 0,
                    text: text.into(),
                };
                w.show_usages(
                    vec![
                        usage("main.tex", 3, "\\section{Results}\\label{sec:results}"),
                        usage("chapters/discussion-of-the-measured-results.tex", 41, "As \\ref{sec:results} shows, the cascode stage keeps its gain across the whole band while the common-source stage loses a third of it."),
                        usage("appendix.tex", 7, "See \\ref{sec:results}."),
                    ],
                    cx,
                );
            });
        });
        settle(cx);
        save(cx, window, &format!("find-references-{suffix}"));
        cx.update(|cx| workspace.update(cx, Workspace::close_usages));
    }

    /// Settings (Blueprints 3 and 12): Appearance, Providers, Shortcuts, Engines, a search, and the
    /// Editor pane at the window's smallest size.
    fn settings_window(cx: &mut VisualTestAppContext, dir: &Path) {
        use spectrum_app::settings::catalogue::Pane;
        let paths = app_paths(&dir.join("settings"));
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        // a main model with a key, and a second provider kept with its own
        std::fs::write(
            paths.settings_file(),
            r#"{ "llmProvider": "openai", "llmApiKey": "spectrum-key:0123456789abcdef0123456789abcdef",
                "providerSaved": { "anthropic": { "key": "spectrum-key:fedcba9876543210fedcba9876543210",
                "endpoint": "https://api.anthropic.com/v1/messages", "model": "" } },
                "shortcuts": { "comment": "Mod-b" } }"#,
        )
        .unwrap();
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let (window, shell) = open_shell(cx, paths.clone());
            cx.simulate_keystrokes(window.into(), "cmd-,");
            settle(cx);
            let view = cx.read(|cx| shell.read(cx).settings()).unwrap();
            save(cx, window, &format!("settings-appearance-{suffix}"));
            // every pane, each in the language the pictures are in
            for pane in Pane::ALL.into_iter().skip(1) {
                let name = format!("{pane:?}").to_lowercase();
                cx.update_window(window.into(), |_, window, cx| {
                    view.update(cx, |v, cx| v.show(pane, window, cx));
                })
                .unwrap();
                save(cx, window, &format!("settings-{name}-{suffix}"));
            }
            // Test connection's answer under an open connection (S-PV2)
            cx.update_window(window.into(), |_, window, cx| {
                view.update(cx, |v, cx| {
                    v.show(Pane::Providers, window, cx);
                    v.show_connection_test(
                        "main",
                        spectrum_ai::ConnectionTest {
                            ok: true,
                            message: "Connected to api.openai.com. It accepted the key, and OpenAI offers 87 models.".into(),
                            models: Vec::new(),
                        },
                        cx,
                    );
                });
            })
            .unwrap();
            save(cx, window, &format!("settings-providers-test-{suffix}"));
            cx.update_window(window.into(), |_, window, cx| {
                view.update(cx, |v, cx| v.search_for("spell", window, cx));
            })
            .unwrap();
            save(cx, window, &format!("settings-search-{suffix}"));

            // the window's smallest size: nothing clipped in the rail or the rows
            let mut narrow = None;
            let small = cx
                .open_offscreen_window(size(px(860.), px(520.)), |window, cx| {
                    let shell = cx.new(|cx| ShellView::new(paths.clone(), window, cx));
                    narrow = Some(shell.clone());
                    cx.new(|cx| Root::new(shell, window, cx))
                })
                .unwrap();
            let narrow = narrow.unwrap();
            for pane in Pane::ALL {
                let name = format!("{pane:?}").to_lowercase();
                cx.update_window(small.into(), |_, window, cx| {
                    narrow.update(cx, |s, cx| s.show_settings(Some(pane), window, cx));
                })
                .unwrap();
                save(cx, small, &format!("settings-narrow-{name}-{suffix}"));
            }
        }
    }

    /// An answer as it streams (Markdown, a formula drawn by Typst, a change on its way), then its
    /// changes as hunks in the editor.
    fn assistant(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        use futures::StreamExt as _;
        use spectrum_ai::StreamEvent;
        use spectrum_ai::assistant::{Ask, QuickAction};
        let answer = "I tightened the opening and fixed a **typo**:\n\n- *sends* rather than *maps*, to match the course notes;\n- the reference keeps `\\textcite`.\n\nThe definition reads\n\n\\[ f(x) = \\sum_{i=1}^{n} \\frac{x_i^2}{2} \\]\n\n<<<<<<< SEARCH\nA function $f \\colon X \\to Y$ sends every element of its \\emph{domain} $X$ to exactly one element of its co-domain $Y$; see \\textcite{knuth84} and Section~\\ref{sec:functions} for the notation used below.\n=======\nA function $f \\colon X \\to Y$ sends each element of its \\emph{domain} $X$ to exactly one element of its co-domain $Y$ (see \\textcite{knuth84}).\n>>>>>>> REPLACE\n<<<<<<< SEARCH\nLet $f(x) = x^2$. The questions below follow the course notes.\n=======\nLet $f(x) = x^2$. The questions below follow the course notes from week 3.\n>>>>>>> REPLACE\n";
        let cut = answer.find("=======").unwrap();
        let typst = spectrum_compile::find_executable(
            "typst",
            &std::ffi::OsString::from(std::env::var("PATH").unwrap_or_default()),
        );
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let root = dir.join(format!("assistant-{suffix}")).join("thesis-2026");
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("main.tex"), LATEX).unwrap();
            let (window, shell) = open_shell(cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            let sender = std::rc::Rc::new(std::cell::RefCell::new(None));
            let keep = sender.clone();
            cx.update(|cx| {
                workspace.update(cx, |w, _| {
                    w.set_assistant_source(std::rc::Rc::new(move |_, _| {
                        let (tx, rx) = futures::channel::mpsc::unbounded();
                        *keep.borrow_mut() = Some(tx);
                        rx.boxed()
                    }));
                });
            });
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.set_assistant_open(true, window, cx));
            })
            .unwrap();
            let panel = cx.read(|cx| workspace.read(cx).assistant()).unwrap();
            cx.update(|cx| panel.update(cx, |p, _| p.set_typst(typst.clone())));
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.send(
                        Ask::Quick {
                            action: QuickAction::Polish,
                            note: String::new(),
                        },
                        cx,
                    );
                });
            });
            settle(cx);
            let say = |text: &str| {
                let tx = sender.borrow();
                tx.as_ref()
                    .unwrap()
                    .unbounded_send(StreamEvent::TextDelta(text.into()))
                    .unwrap();
            };
            say(&answer[..cut]);
            // Typst draws the formula in the background
            for _ in 0..10 {
                settle(cx);
            }
            save(cx, window, &format!("assistant-streaming-{suffix}"));
            say(&answer[cut..]);
            sender.borrow_mut().take();
            settle(cx);
            save(cx, window, &format!("assistant-hunks-{suffix}"));
        }
    }

    /// Blueprint 1's document, small enough to compile in a second with any TeX.
    const LOOP_TEX: &str = r"\documentclass[11pt]{article}
\usepackage{amsmath, amssymb}
\usepackage[a5paper, margin=18mm]{geometry}

\begin{document}

\section{Analysis Problems}\label{sec:analysis}
A function sends every element of its domain to exactly one element of its co-domain. The questions below follow the course notes.

\subsection{Regions of operation}
\begin{enumerate}
  \item Find the domain of $f$.
  \begin{align*}
    \text{Domain} &= \mathbb{R} \\
    \text{Co-domain} &= [0, \infty)
  \end{align*}
  \item Sketch the graph of $f$ on the interval from zero to four.
\end{enumerate}

\section{Experiments}
The measurements agree with the model to within two per cent.

\end{document}
";

    type Workspace = spectrum_app::workspace::WorkspaceView;

    /// Waits for the compile the workspace is running, redrawing meanwhile.
    fn compiled(cx: &mut VisualTestAppContext, workspace: &Entity<Workspace>) {
        for _ in 0..600 {
            settle(cx);
            if !cx.read(|cx| workspace.read(cx).is_compiling()) {
                break;
            }
        }
        settle(cx);
    }

    /// The writing loop with this computer's TeX: the editor beside a PDF it really compiled, the
    /// pulse of a forward jump, the three view modes, and an error in the editor and the Logs list.
    fn writing_loop(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        use spectrum_app::workspace::ViewMode;
        spectrum_app::runtime::init().unwrap();
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let root = dir.join(format!("loop-{suffix}")).join("thesis-2026");
            std::fs::create_dir_all(root.join("figures")).unwrap();
            std::fs::write(root.join("main.tex"), LOOP_TEX).unwrap();
            std::fs::write(root.join("refs.bib"), "@book{knuth, title={The TeXbook}}\n").unwrap();
            set_theme(cx, mode, ColourStyle::Spectrum);
            let (window, shell) = open_shell(cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            maths_preview_on(cx);
            let update = |cx: &mut VisualTestAppContext,
                          f: &dyn Fn(
                &mut Workspace,
                &mut gpui_kit::Window,
                &mut gpui_kit::Context<Workspace>,
            )| {
                cx.update_window(window.into(), |_, window, cx| {
                    workspace.update(cx, |w, cx| f(w, window, cx));
                })
                .unwrap();
            };
            let cursor_at = |cx: &mut VisualTestAppContext, needle: &'static str| {
                update(cx, &|w, _, cx| {
                    let editor = w.editor().unwrap();
                    editor.update(cx, |e, cx| {
                        let at = e.document().read(cx).buffer().text().find(needle).unwrap();
                        e.set_selections(SelectionSet::cursor(at), cx);
                    });
                });
            };

            // the real key binding compiles, from the editor
            cx.simulate_keystrokes(window.into(), "cmd-enter");
            assert!(
                cx.read(|cx| {
                    let w = workspace.read(cx);
                    w.is_compiling() || w.last_compile().is_some()
                }),
                "Cmd+Enter compiles"
            );
            compiled(cx, &workspace);
            if cx.read(|cx| workspace.read(cx).pdf().read(cx).page().is_none()) {
                eprintln!("snapshot: no TeX (or PDFium) on this computer, so no loop-* pictures");
                return;
            }
            cursor_at(cx, "\\text{Domain}");
            save(cx, window, &format!("loop-split-{suffix}"));

            // the forward jump's pulse, at full strength
            cursor_at(cx, "Sketch the graph");
            update(cx, &|w, window, cx| w.show_in_pdf(window, cx));
            save(cx, window, &format!("loop-pulse-{suffix}"));

            // 2.8's view keys
            cx.simulate_keystrokes(window.into(), "cmd-1");
            assert_eq!(
                cx.read(|cx| workspace.read(cx).view_mode()),
                ViewMode::Editor
            );
            save(cx, window, &format!("loop-editor-{suffix}"));
            cx.simulate_keystrokes(window.into(), "cmd-3");
            assert_eq!(cx.read(|cx| workspace.read(cx).view_mode()), ViewMode::Pdf);
            save(cx, window, &format!("loop-pdf-{suffix}"));
            cx.simulate_keystrokes(window.into(), "cmd-2");
            assert_eq!(
                cx.read(|cx| workspace.read(cx).view_mode()),
                ViewMode::Split
            );

            // an undefined command: the underline, the gutter dot and the Logs row
            cursor_at(cx, "Find the domain");
            update(cx, &|w, window, cx| {
                w.editor()
                    .unwrap()
                    .update(cx, |e, cx| e.type_text("\\nosuchcommand ", cx));
                w.set_tools_open(true, cx);
                w.compile(false, window, cx);
            });
            compiled(cx, &workspace);
            assert_ne!(cx.read(|cx| workspace.read(cx).diagnostics().len()), 0);
            save(cx, window, &format!("loop-error-{suffix}"));

            // session 3d: the compile menu, the Logs tab's full log, the maths preview and a figure
            update(cx, &|w, _, cx| w.toggle_compile_menu(cx));
            for _ in 0..100 {
                settle(cx);
                if cx.read(|cx| workspace.read(cx).menu_info().trusted.is_some()) {
                    break;
                }
            }
            save(cx, window, &format!("compile-menu-{suffix}"));
            update(cx, &|w, _, cx| w.toggle_compile_menu(cx));
            update(cx, &|w, _, cx| w.set_raw_log(true, cx));
            save(cx, window, &format!("logs-raw-{suffix}"));
            update(cx, &|w, _, cx| w.set_raw_log(false, cx));
            cursor_at(cx, "\\text{Domain}");
            update(cx, &|w, _, cx| {
                w.editor()
                    .unwrap()
                    .update(cx, spectrum_editor::EditorView::preview_figure);
            });
            for _ in 0..400 {
                settle(cx);
                let done = cx.read(|cx| {
                    let w = workspace.read(cx);
                    w.figure_drawn() && w.maths_pictures() > 0
                });
                if done {
                    break;
                }
            }
            save(cx, window, &format!("preview-figure-{suffix}"));
            update(cx, &|w, _, cx| w.close_figure_preview(cx));
        }
    }

    /// Settings › Editor's Show the maths at the cursor, which is off until turned on.
    fn maths_preview_on(cx: &mut VisualTestAppContext) {
        cx.update(|cx| {
            cx.set_global(spectrum_editor::TypingSettings {
                maths_preview: true,
                ..spectrum_editor::TypingSettings::get(cx)
            });
        });
    }

    /// Session 2d: an input-method composition, the find bar, a snippet being filled in and the
    /// maths preview (rendered here by latex and dvisvgm when they are installed).
    fn editor_input_snapshots(cx: &mut VisualTestAppContext, suffix: &str) {
        use gpui_kit::{Bounds, ElementInputHandler, InputHandler};

        // Jyutping being composed in the middle of a sentence
        let (window, editor) = open_editor(cx, LATEX, Language::Latex, " to exactly one");
        cx.update_window(window.into(), |_, window, cx| {
            let mut handler = ElementInputHandler::new(Bounds::default(), editor.clone());
            handler.replace_and_mark_text_in_range(None, " nei5 hou2", Some(10..10), window, cx);
            handler.replace_and_mark_text_in_range(None, " 你好 hou2", Some(1..3), window, cx);
        })
        .unwrap();
        save(cx, window, &format!("editor-ime-{suffix}"));

        // the find bar over "domain", the second match current
        let (window, editor) = open_editor(cx, LATEX, Language::Latex, "{domain}");
        let at = LATEX.find("{domain}").unwrap() + 1;
        cx.update_window(window.into(), |_, window, cx| {
            editor.update(cx, |v, cx| {
                v.set_selections(Selection::new(at, at + 6).into(), cx);
                v.deploy_find(window, cx);
            });
        })
        .unwrap();
        settle(cx);
        cx.update(|cx| editor.update(cx, |v, cx| v.find_next(true, cx)));
        save(cx, window, &format!("editor-find-{suffix}"));

        // a snippet expanded by its trigger and Tab: the first field selected, the others tinted
        let text = LATEX.replace("\\begin{enumerate}", "thm\n\\begin{enumerate}");
        let (window, _) = open_editor(cx, &text, Language::Latex, "\n\\begin{enumerate}");
        cx.simulate_keystrokes(window.into(), "tab");
        save(cx, window, &format!("editor-snippet-{suffix}"));

        // the maths at the cursor, under it (turned on in Settings › Editor)
        maths_preview_on(cx);
        let (window, editor) = open_editor(cx, LATEX, Language::Latex, "x^2$. The");
        // the preview waits for the cursor to rest (250 ms, on the test's clock)
        cx.advance_clock(Duration::from_millis(300));
        settle(cx);
        let tex = cx
            .read(|cx| editor.read(cx).maths_preview().map(|s| s.tex.clone()))
            .unwrap();
        let colour =
            cx.read(|cx| gpui_kit::Rgba::from(cx.global::<spectrum_theme::SpectrumTheme>().text));
        let dir = tempfile::tempdir().unwrap();
        match render_maths(dir.path(), &tex, colour) {
            Some(svg) => {
                cx.update(|cx| editor.update(cx, |v, cx| v.set_maths_image(&tex, svg, cx)));
            }
            None => cx.update(|cx| {
                editor.update(cx, |v, cx| {
                    v.set_maths_note(&tex, "No preview: latex isn’t installed here.", cx);
                });
            }),
        }
        save(cx, window, &format!("editor-maths-{suffix}"));
    }

    /// Session 5c: the completion list with its documentation pane, a hover over a reference
    /// and the quick-fix menu on a misspelt word.
    fn language_snapshots(cx: &mut VisualTestAppContext, suffix: &str) {
        use spectrum_editor::{
            FixAction, FixItem, FixKind, FixMenu, HoverInfo, HoverKind, HoverSection,
        };
        // "\sec" typed in the text: the list, the first item's docs beside it
        let text = LATEX.replace("Let $f(x)", "Now \\sub Let $f(x)");
        let (window, editor) = open_editor(cx, &text, Language::Latex, " Let $f(x)");
        cx.simulate_input(window.into(), "s");
        settle(cx);
        assert!(
            cx.read(|cx| editor.read(cx).is_completing()),
            "typing a command opens the list"
        );
        save(cx, window, &format!("editor-completion-{suffix}"));

        // the pointer resting on \ref{sec:functions}: the server's hover and a compile warning
        let (window, editor) = open_editor(cx, LATEX, Language::Latex, "\\maketitle");
        let at = LATEX.find("\\ref{sec:functions}").unwrap() + 6;
        let caret = cx.read(|cx| editor.read(cx).caret_bounds(at, cx)).unwrap();
        cx.simulate_mouse_move(
            window.into(),
            caret.center(),
            None,
            gpui_kit::Modifiers::none(),
        );
        cx.advance_clock(spectrum_editor::HOVER_DELAY * 2);
        settle(cx);
        let info = HoverInfo {
            range: at - 5..at + 14,
            sections: vec![
                HoverSection {
                    kind: HoverKind::Warning,
                    text: "Reference `sec:functions' on page 1 undefined.".into(),
                },
                HoverSection {
                    kind: HoverKind::Text,
                    text: "Section (Functions)".into(),
                },
                HoverSection {
                    kind: HoverKind::Code,
                    text: "\\section{Functions}\\label{sec:functions}".into(),
                },
            ],
        };
        cx.update(|cx| editor.update(cx, |v, cx| v.show_hover(info, cx)));
        save(cx, window, &format!("editor-hover-{suffix}"));

        // a misspelt word's fixes
        let text = LATEX.replace("course notes", "corse notes");
        let (window, editor) = open_editor(cx, &text, Language::Latex, "corse");
        let at = text.find("corse").unwrap();
        cx.update(|cx| {
            editor.update(cx, |v, cx| {
                v.set_squiggles(
                    vec![Squiggle {
                        range: at..at + 5,
                        kind: SquiggleKind::Spelling,
                    }],
                    cx,
                );
                let fix = |label: &str| FixItem {
                    label: label.into(),
                    kind: FixKind::Suggestion,
                    action: FixAction::Replace(label.into()),
                };
                v.show_fixes(
                    FixMenu {
                        range: at..at + 5,
                        title: "“corse” isn’t in the dictionary".into(),
                        items: vec![
                            fix("course"),
                            fix("corset"),
                            fix("curse"),
                            FixItem {
                                label: "Add to your dictionary".into(),
                                kind: FixKind::Dictionary,
                                action: FixAction::Command("word:user:corse".into()),
                            },
                            FixItem {
                                label: "Add to this project’s dictionary".into(),
                                kind: FixKind::Dictionary,
                                action: FixAction::Command("word:project:corse".into()),
                            },
                        ],
                    },
                    cx,
                );
            });
        });
        save(cx, window, &format!("editor-fixes-{suffix}"));
    }

    /// The maths as an SVG by latex and dvisvgm, in the theme's text colour; `None` without them.
    fn render_maths(dir: &Path, tex: &str, colour: gpui_kit::Rgba) -> Option<PathBuf> {
        use std::process::Command;
        let source = format!(
            "\\documentclass[preview,border=1pt]{{standalone}}\\usepackage{{amsmath,amssymb,xcolor}}\\begin{{document}}\\color[rgb]{{{:.3},{:.3},{:.3}}}${tex}$\\end{{document}}",
            colour.r, colour.g, colour.b
        );
        std::fs::write(dir.join("maths.tex"), source).ok()?;
        let latex = Command::new("latex")
            .args(["-interaction=nonstopmode", "maths.tex"])
            .current_dir(dir)
            .output()
            .ok()?;
        let svg = Command::new("dvisvgm")
            .args([
                "--no-fonts",
                "--exact-bbox",
                "--zoom=1.6",
                "-o",
                "maths.svg",
                "maths.dvi",
            ])
            .current_dir(dir)
            .output()
            .ok()?;
        (latex.status.success() && svg.status.success()).then(|| dir.join("maths.svg"))
    }

    /// Blueprint 11's setup page on a fresh computer: three engine cards, two AI cards, a first project.
    fn first_run(cx: &mut VisualTestAppContext, dir: &Path) {
        use spectrum_app::first_run::EngineStatus;
        let paths = app_paths(&dir.join("fresh"));
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let (window, shell) = open_shell(cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.show_first_run(window, cx));
            })
            .unwrap();
            settle(cx);
            let page = cx.read(|cx| shell.read(cx).first_run()).unwrap();
            // the cards as on a Mac with MacTeX and no model yet, whatever this one has
            cx.update(|cx| {
                page.update(cx, |p, cx| {
                    p.set_status(
                        EngineStatus {
                            tex: Some("TeX Live 2026".into()),
                            tectonic: true,
                            typst: Some("0.15.1".into()),
                            pandoc: true,
                            model: false,
                        },
                        cx,
                    );
                });
            });
            save(cx, window, &format!("first-run-{suffix}"));
            let (small, shell) = open_shell_sized(cx, paths.clone(), 860., 520.);
            cx.update_window(small.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.show_first_run(window, cx));
            })
            .unwrap();
            save(cx, small, &format!("first-run-narrow-{suffix}"));
        }
    }

    /// Blueprint 1's Files tree: `diagrams/` open, `figures/` (three files) closed, line icons.
    fn files_tree(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        let project = mockup_project(&dir.join("tree"));
        for name in ["a.png", "b.png"] {
            std::fs::write(project.join("figures").join(name), "").unwrap();
        }
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let (window, shell) = open_shell(cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update(|cx| {
                workspace.update(cx, |w, cx| {
                    w.set_expanded(Path::new("diagrams"), true, cx);
                    w.set_expanded(Path::new("figures"), false, cx);
                });
            });
            let rows = cx.read(|cx| workspace.read(cx).visible_rows(cx));
            assert_eq!(
                rows.len(),
                5,
                "main, refs, diagrams, circuit, figures: {rows:?}"
            );
            save(cx, window, &format!("files-tree-{suffix}"));
        }
    }

    /// A page as a thumbnail: white, a title bar and lines of text, as 2.8 keeps one.
    fn thumbnail(paths: &AppPaths, id: &str, title_width: u32) {
        let (w, h) = (360u32, 500u32);
        let mut page = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
        let mut bar = |y: u32, len: u32, height: u32, shade: u8| {
            for yy in y..y + height {
                for x in 36..36 + len {
                    page.put_pixel(x, yy, image::Rgba([shade, shade, shade, 255]));
                }
            }
        };
        bar(40, title_width, 12, 40);
        for i in 0..14 {
            bar(78 + i * 18, 288 - (i * 37 % 90), 5, 175);
        }
        let file = paths.project_cache_dir(id).join("thumbnail.png");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        page.save(file).unwrap();
    }

    /// Blueprint 4's Home: nested folders with colours and a symbol, tags, archived projects and
    /// thumbnails; then Customise Folder and the template gallery over it.
    fn projects_home(cx: &mut VisualTestAppContext, dir: &Path) {
        use spectrum_core::folders::{FolderColour, FolderMark, update_folders};
        use spectrum_core::project;
        let paths = app_paths(&dir.join("home"));
        let make = |name: &str| {
            let root = spectrum_app::home::new_project(&paths, name).unwrap();
            let meta = project::read_meta(&root).unwrap().unwrap();
            (root, meta.id)
        };
        let reg = paths.registry_file();
        let (_, biasing) = make("Ass3 — Biasing");
        let (dsp_root, dsp) = make("DSP Summary");
        std::fs::write(
            dsp_root.join("main.typ"),
            "= Signal Processing Notes
",
        )
        .unwrap();
        project::update_meta(&reg, &dsp_root, |m| m.main_file = Some("main.typ".into())).unwrap();
        let (thesis_root, thesis) = make("Thesis draft");
        project::set_tags(&reg, &thesis_root, &["Thesis".into()]).unwrap();
        let (ieee_root, ieee) = make("IEEE paper");
        project::set_tags(&reg, &ieee_root, &["IEEE 2026".into(), "Thesis".into()]).unwrap();
        let mut placed = Vec::new();
        for name in [
            "Lab 1",
            "Lab 2",
            "Week 3 notes",
            "Week 4 notes",
            "Past paper 2024",
        ] {
            placed.push(make(name).1);
        }
        for name in ["Old essay", "2024 report"] {
            let (root, _) = make(name);
            project::set_archived(&reg, &root, true).unwrap();
        }
        thumbnail(&paths, &biasing, 150);
        thumbnail(&paths, &dsp, 210);
        thumbnail(&paths, &thesis, 120);
        thumbnail(&paths, &ieee, 180);
        let mut ankie = String::new();
        update_folders(&paths.settings_file(), |t| {
            let steam = t.add("STEAM", None).unwrap();
            let y2 = t.add("Y2T1", None).unwrap();
            ankie = t.add("Ankie", Some(&y2)).unwrap();
            let assignments = t.add("Assignments", Some(&y2)).unwrap();
            let notes = t.add("Notes", Some(&y2)).unwrap();
            let papers = t.add("Practice Papers", Some(&y2)).unwrap();
            let mosfet = t.add("MOSFET Labs", None).unwrap();
            t.set_colour(&ankie, Some(FolderColour::Orange));
            t.set_colour(&assignments, Some(FolderColour::Green));
            t.set_colour(&notes, Some(FolderColour::Purple));
            t.set_mark(&notes, FolderMark::Symbol("book".into()));
            t.set_colour(&papers, Some(FolderColour::Red));
            t.set_colour(&mosfet, Some(FolderColour::Green));
            t.set_mark(&mosfet, FolderMark::Symbol("bolt".into()));
            for (id, folder) in placed
                .iter()
                .zip([&mosfet, &mosfet, &notes, &notes, &papers])
            {
                t.place_project(id, Some(folder));
            }
            t.place_project(&biasing, Some(&steam));
            t.place_project(&biasing, None);
            let _ = assignments;
        })
        .unwrap();
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let (window, shell) = open_shell(cx, paths.clone());
            settle(cx);
            save(cx, window, &format!("projects-home-{suffix}"));

            let home = cx.read(|cx| shell.read(cx).home()).unwrap();
            // P11: three chosen with ⌘-click
            let select = |cx: &mut VisualTestAppContext| {
                let cmd = gpui_kit::Modifiers::command();
                for id in [&dsp, &thesis, &ieee] {
                    let key = spectrum_core::folders::Item::Project(id.clone());
                    cx.update(|cx| home.update(cx, |h, cx| h.select_click(&key, cmd, cx)));
                }
            };
            select(cx);
            save(cx, window, &format!("home-selected-{suffix}"));
            cx.update_window(window.into(), |_, window, cx| {
                home.update(cx, |h, cx| h.show_customise(&ankie, window, cx));
            })
            .unwrap();
            save(cx, window, &format!("customise-folder-{suffix}"));

            cx.update_window(window.into(), |_, window, cx| {
                home.update(cx, |h, cx| h.show_gallery(window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("template-gallery-{suffix}"));
            let (small, small_shell) = open_shell_sized(cx, paths.clone(), 860., 520.);
            save(cx, small, &format!("projects-home-narrow-{suffix}"));
            let home = cx.read(|cx| small_shell.read(cx).home()).unwrap();
            for id in [&dsp, &thesis, &ieee] {
                let key = spectrum_core::folders::Item::Project(id.clone());
                let cmd = gpui_kit::Modifiers::command();
                cx.update(|cx| home.update(cx, |h, cx| h.select_click(&key, cmd, cx)));
            }
            save(cx, small, &format!("home-selected-narrow-{suffix}"));
            // the gallery at the narrowest window: its chips and cards in either language
            cx.update_window(small.into(), |_, window, cx| {
                home.update(cx, |h, cx| h.show_gallery(window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, small, &format!("template-gallery-narrow-{suffix}"));
        }
    }
    /// Research with a saved session (no network: the session is on disk), its Claims Ledger, the Reference
    /// Helper with a draft card, and its Citation Standard list (session 7b).
    fn references(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
        use spectrum_references::{Draft, ItemResult, Resolved, Status, Style};
        let session = r#"{"id":"s1","question":"subthreshold CMOS biasing","sources":["openalex","arxiv","ieee"],"createdAt":"2026-11-28T09:00:00.000Z","updatedAt":"2026-11-29T08:30:00.000Z","runs":[{"at":"2026-11-29T08:30:00.000Z","queries":["subthreshold CMOS biasing"],"perSource":{"openalex":{"count":8},"arxiv":{"count":3},"ieee":{"count":0,"error":"IEEE Xplore needs your API key."}}}],"results":[{"id":"r1","title":"Microelectronic Circuit Design (5th ed.)","authors":["R. C. Jaeger","T. N. Blalock"],"year":"2023","venue":"McGraw-Hill","doi":"10.1036/mcd5","sources":["openalex","crossref"],"citations":412,"decision":"keep","inBib":"knuth"},{"id":"r2","title":"A 0.5 V subthreshold bias generator for ultra-low-power CMOS","authors":["L. Chen","R. Patel","K. Wong"],"year":"2024","venue":"IEEE Journal of Solid-State Circuits","doi":"10.1109/JSSC.2024.3389102","sources":["openalex","ieee"],"openAccess":"https://example.org/a.pdf","why":"Gives the bias circuit the chapter describes.","suggest":"keep","theme":"Bias circuits"},{"id":"r3","title":"Leakage in deep-submicron gates","authors":["M. Ito"],"year":"2025","venue":"arXiv","arxiv":"2501.01234","sources":["arxiv"],"preprint":true}]}"#;
        let claim_a = r#"{"id":"c1","text":"PMOS was the first MOS logic family in production.","file":"main.tex","line":7,"keys":["knuth"],"rating":"supported","quote":"PMOS was the first MOS technology used for logic circuits","read":{"kind":"full text","page":3,"where":"research/papers/jaeger.pdf"},"createdAt":"2026-11-29T08:40:00.000Z"}"#;
        let claim_b = r#"{"id":"c2","text":"CMOS halves static dissipation.","file":"main.tex","line":8,"keys":[],"rating":"needs-source","createdAt":"2026-11-29T08:41:00.000Z"}"#;
        let main = "\\documentclass{article}\n\\usepackage[backend=biber,style=apa]{biblatex}\n\\DeclareLanguageMapping{english}{english-apa}\n\\addbibresource{refs.bib}\n\\begin{document}\n\\section{Logic families}\nPMOS was the first MOS logic family in production \\parencite{knuth}.\nCMOS halves static dissipation.\n\\printbibliography\n\\end{document}\n";
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let root = dir.join(format!("refs-{suffix}")).join("thesis-2026");
            for (rel, text) in [
                ("main.tex", main),
                (
                    "refs.bib",
                    "@book{knuth, title={The TeXbook}, author={Knuth, Donald E.}, year={1984}}\n",
                ),
                (".spectrum/research/s1.json", session),
                (".spectrum/research/claims/c1.json", claim_a),
                (".spectrum/research/claims/c2.json", claim_b),
            ] {
                let file = root.join(rel);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            }
            let (window, shell) = open_shell(cx, paths.clone());
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.open(Path::new("main.tex"), window, cx));
            })
            .unwrap();
            settle(cx);
            let panel = cx
                .update_window(window.into(), |_, window, cx| {
                    workspace.update(cx, |w, cx| w.show_research(window, cx))
                })
                .unwrap();
            settle(cx);
            cx.update(|cx| panel.update(cx, |p, cx| p.open_session(Some("s1".into()), cx)));
            settle(cx);
            save(cx, window, &format!("research-{suffix}"));
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.set_tab(spectrum_app::research::Tab::Claims, cx);
                });
            });
            settle(cx);
            save(cx, window, &format!("research-claims-{suffix}"));

            let draft = Draft {
                kind: "article".into(),
                key: "chen2024cmos".into(),
                fields: [
                    ("author", "Chen, L. and Patel, R."),
                    ("title", "Low-Power Subthreshold CMOS Biasing"),
                    ("journal", "IEEE Journal of Solid-State Circuits"),
                    ("year", "2024"),
                    ("doi", "10.1109/JSSC.2024.3389102"),
                ]
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            };
            let resolved = Resolved {
                results: vec![ItemResult {
                    input: "10.1109/JSSC.2024.3389102".into(),
                    status: Status::Draft,
                    key: String::new(),
                    bibtex: String::new(),
                    bib_file: "refs.bib".into(),
                    title: "Low-Power Subthreshold CMOS Biasing".into(),
                    authors: Vec::new(),
                    year: "2024".into(),
                    doi: "10.1109/JSSC.2024.3389102".into(),
                    message: String::new(),
                    candidates: Vec::new(),
                    draft: Some(draft),
                    source: "doi.org".into(),
                    verified: true,
                    work: String::new(),
                }],
                bib_file: "refs.bib".into(),
                bib_included: true,
                style: Style {
                    biblatex: true,
                    legacy_urls: false,
                },
                keys: vec!["knuth".into()],
            };
            let helper = cx
                .update_window(window.into(), |_, window, cx| {
                    workspace.update(cx, |w, cx| {
                        w.show_reference_helper(true, window, cx);
                        w.reference_helper(window, cx)
                    })
                })
                .unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                helper.update(cx, |h, cx| h.show_resolved(resolved, window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("reference-helper-{suffix}"));
            cx.update(|cx| helper.update(cx, |h, cx| h.set_standard_open(true, cx)));
            settle(cx);
            save(cx, window, &format!("standard-menu-{suffix}"));
        }
    }
    /// A view on the sidebar's or the editor column's background with the sidebar's 8 px padding.
    struct Pad(gpui_kit::AnyView);

    impl gpui_kit::Render for Pad {
        fn render(
            &mut self,
            _: &mut gpui_kit::Window,
            cx: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            use gpui_kit::{ParentElement as _, Styled as _};
            let theme = cx.global::<SpectrumTheme>();
            gpui_kit::div()
                .size_full()
                .p(px(8.))
                .bg(theme.bg_panel)
                .text_color(theme.text)
                .child(self.0.clone())
        }
    }

    /// Research at the sidebar's narrowest (200 px) and default (268 px) widths, and the Reference Helper at
    /// the editor column's narrowest (280 px) and a wide one, so nothing is clipped (session 7b).
    fn widths(cx: &mut VisualTestAppContext, dir: &Path) {
        use spectrum_app::references::ReferenceHelper;
        use spectrum_app::research::{ResearchPanel, Tab};
        for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let root = dir.join(format!("refs-{suffix}")).join("thesis-2026");
            for width in [200.0_f32, 268.] {
                let mut panel = None;
                let window = cx
                    .open_offscreen_window(size(px(width), px(1000.)), |window, cx| {
                        let view = cx.new(|cx| {
                            ResearchPanel::new(
                                root.clone(),
                                None,
                                std::rc::Rc::new(|_| None),
                                window,
                                cx,
                            )
                        });
                        panel = Some(view.clone());
                        let pad = cx.new(|_| Pad(view.into()));
                        cx.new(|cx| Root::new(pad, window, cx))
                    })
                    .unwrap();
                let panel = panel.unwrap();
                settle(cx);
                save(cx, window, &format!("research-home-{width}-{suffix}"));
                cx.update(|cx| panel.update(cx, |p, cx| p.open_session(Some("s1".into()), cx)));
                settle(cx);
                save(cx, window, &format!("research-session-{width}-{suffix}"));
                cx.update(|cx| {
                    panel.update(cx, |p, cx| {
                        p.open_session(None, cx);
                        p.set_sources_open(true, cx);
                    });
                });
                settle(cx);
                save(cx, window, &format!("research-sources-{width}-{suffix}"));
                cx.update(|cx| panel.update(cx, |p, cx| p.set_tab(Tab::Claims, cx)));
                settle(cx);
                save(cx, window, &format!("research-claims-{width}-{suffix}"));
                cx.update(|cx| panel.update(cx, |p, cx| p.set_tab(Tab::Zotero, cx)));
                settle(cx);
                save(cx, window, &format!("research-zotero-{width}-{suffix}"));
            }
            let main = std::fs::read_to_string(root.join("main.tex")).unwrap();
            for width in [280.0_f32, 900.] {
                let mut helper = None;
                let window = cx
                    .open_offscreen_window(size(px(width), px(1500.)), |window, cx| {
                        let view =
                            cx.new(|cx| ReferenceHelper::new(root.clone(), None, window, cx));
                        helper = Some(view.clone());
                        let pad = cx.new(|_| Pad(view.into()));
                        cx.new(|cx| Root::new(pad, window, cx))
                    })
                    .unwrap();
                let helper = helper.unwrap();
                cx.update_window(window.into(), |_, window, cx| {
                    helper.update(cx, |h, cx| {
                        h.set_document(&main, spectrum_references::DocLanguage::Latex, &[], cx);
                        h.show_resolved(sample_draft(), window, cx);
                    });
                })
                .unwrap();
                settle(cx);
                save(cx, window, &format!("reference-helper-{width}-{suffix}"));
                cx.update(|cx| helper.update(cx, |h, cx| h.scroll_to_end(cx)));
                settle(cx);
                save(cx, window, &format!("reference-card-{width}-{suffix}"));
                cx.update(|cx| {
                    helper.update(cx, |h, cx| {
                        h.scroll_to_top(cx);
                    });
                });
                cx.update(|cx| helper.update(cx, |h, cx| h.set_standard_open(true, cx)));
                settle(cx);
                save(cx, window, &format!("standard-menu-{width}-{suffix}"));
            }
        }
    }

    fn sample_draft() -> spectrum_references::Resolved {
        use spectrum_references::{Draft, ItemResult, Resolved, Status, Style};
        let draft = Draft {
            kind: "article".into(),
            key: "chen2024cmos".into(),
            fields: [
                ("author", "Chen, L. and Patel, R."),
                ("title", "Low-Power Subthreshold CMOS Biasing"),
                ("journal", "IEEE JSSC"),
                ("year", "2024"),
                ("doi", "10.1109/JSSC.2024.3389102"),
            ]
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        };
        Resolved {
            results: vec![ItemResult {
                input: "10.1109/JSSC.2024.3389102".into(),
                status: Status::Draft,
                key: String::new(),
                bibtex: String::new(),
                bib_file: "refs.bib".into(),
                title: "Low-Power Subthreshold CMOS Biasing".into(),
                authors: Vec::new(),
                year: "2024".into(),
                doi: "10.1109/JSSC.2024.3389102".into(),
                message: String::new(),
                candidates: Vec::new(),
                draft: Some(draft),
                source: "doi.org".into(),
                verified: true,
                work: String::new(),
            }],
            bib_file: "refs.bib".into(),
            bib_included: true,
            style: Style {
                biblatex: true,
                legacy_urls: false,
            },
            keys: vec!["knuth".into()],
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("snapshot: skipped (GPUI's visual test context is macOS-only)");
}
