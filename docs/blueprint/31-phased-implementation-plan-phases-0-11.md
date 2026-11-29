## Phased Implementation Plan (Phases 0–11)

Each phase ends with a **runnable, testable milestone**. Never start Phase N+1 until Phase N passes
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace`.
Check off milestones as Opus 5.5 completes them (progress is saved automatically in your browser).

**Build sessions: 33 of 53 merged** (ticked by the build as each session lands; the
phase checkboxes below tick when a phase's Definition of Done is fully met on macOS and Windows)
`0a` Workspace, standard, ledger, dependency audit
`0b` Theme + smoke window
`1a` Paths, settings, project model, watcher
`1b` Keystore (Keychain + DPAPI, `spectrum-key:` refs)
`1c` UI facade, shell, palette, Quick Open
`1d` Projects Home (Blueprint 4), folders, tags, archive, templates + style-guide audit, Typst Universe, import UI, switcher
`1e` First run (Blueprint 11), 2.8 settings migration (localStorage → settings.json), network proxy, auto-sweep of external aux files
`1f` Shell follow-up: line icons throughout, collapsible folders in Files, header palette pill, file-type icons
`2a` Buffer: rope, undo tree, selections, offsets
`2b` Highlight, outline, folds, scope depths
`2c` Editor element, gutter, scope bars
`2d` Input handler + IME, search, smart typing, snippets
`2e` Themes (port all from editorThemes.ts), shortcuts, Vim
`2f` Insert menu, Insert Figure and Insert Table tools (Blueprint 13); 2b follow-ups (cross-file outline, figure numbering, fence highlighting, word to-dos)
`3a` Engines, runner, log parser
`3b` macOS sandbox (thin_biber, real_python), trust
`3c` SyncTeX parser
`3d` Compile extras (decision 65's list, compile menu, live output, Logs tab, export formats, Mermaid in Markdown)
`3e` Engine downloads and system check (Typst versions, Tinymist, pandoc, Biber, Python)
`4a` PDFium actor, tile cache, colour modes
`4b` Selection, links, search, SyncTeX pulse, notes
`4c` PDF extras (two-page, contents/pages sidebar, presentation, page memory, Typst live, Markdown preview)
`5a` LSP client (TexLab, Tinymist)
`5b` Harper + Hunspell FFI + LanguageTool
`5c` Wire LSP + checkers into editor
`5d` Languages and grammar panel (detection, dictionary downloads, LanguageTool server, ignored rules)
`6a` Providers (OpenAI Responses, Anthropic, Gemini, Ollama, rest)
`6b` Assistant view, diff hunks
`6c` Agent loop, isolation, MCP, ACP
`6d` Windows sandbox worker
`6e` Agent workspace UI (transcript, plan, changes tray, hunk review, automations)
`6f` Local agents and adapters (profiles, discovery, install, sign-in)
`6g` Personas, skills and project memory
`7` BibTeX, resolvers, research, Zotero, review
`7b` Research, references and Zotero UI
`7c` Review and preflight (six checks, AI review)
`8` Checkpoints, diffs, GitHub device flow
`8b` GitHub sync merge engine, conflicted copies, GitHub view, settings repository
`9a` LaTeX ↔ Typst, Jyutping
`9b` Diagram composer window (trailer format verbatim)
`9c` Composer studio: Circuits (Blueprint 9A)
`9d` Composer studios: Structures & Mechanics; Maths & Geometry (9B, 9C)
`9e` Composer studios: Plots & Data; Graphs & Flow (9D, 9E)
`10a` Single instance, menus, quit flush, update notice (U1–U7)
`10b` Mac bundle, ad-hoc sign, DMG + `.app.tar.gz` + signed `latest.json` + probe
`10c` Windows installer/updater/uninstaller (`--update --pid --silent`)
`10d` Performance audit + 30-min soak
`10e` Verified self-updater (Blueprint 14): signed manifest, download, macOS bundle swap helper, Windows setup hand-off, Update sheet, pill and Home banner
`11a` Settings window (18 panes: 2.8's 19 minus Document parsers, search, Appearance, Models, About/Licences)
`11c` To-dos and PDF sticky notes
`11d` Document insights panel
`11e` Accessibility and copy pass (screen reader, keyboard, reduce transparency, AU English)
`11f` Plan conformance audit of the screens merged before the audit rule: workspace (BP1), Home (BP4), Assistant (BP5), Tools/Logs (BP7), palette (BP10), first run (BP11), editor popovers; plus a no-clipping sweep at narrowest widths
