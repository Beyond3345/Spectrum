# Spectrum 3.0.0 rewrite: branch plan

Branch: `rust-gpui-rewrite-v3`. Blueprint: [gpui-rewrite-plan.html](gpui-rewrite-plan.html).
This file is the working plan for the branch: what changes from the blueprint, where the code lives,
and the order of sessions. The blueprint stays the reference for detail (formats, palette, phase steps).

## Ground rules for the branch

- New Rust workspace lives at `spectrum-native/` in this repo. The 2.8 code (`apps/`, `src-tauri/`,
  `native/`) stays in the tree untouched as the read-only reference. Nothing on this branch edits it.
- `main` keeps shipping 2.8.x. Merge `main` into this branch now and then so the reference stays current;
  never the other way until 3.0.0 is ready.
- One crate or one vertical slice per session. Every session ends with the gate below passing and a commit.
- Gate (run from `spectrum-native/`):
  ```bash
  cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
  ```
  plus the duplicate-GPUI check (see correction 1 for the package name).
- `CODING_STANDARD.md` (blueprint Section 6, condensed) and `ARCHITECTURE_LEDGER.md` (under 150 lines)
  sit in `spectrum-native/` and are read at the start of every session.

## Corrections to the blueprint (checked 28 Nov 2026)

1. **GPUI pin.** Depend on `gpui-kit =0.11.0` (23 Nov 2026), which pins `gpui-pre =0.3.14` and re-exports
   it with `gpui-component`. The crates.io `gpui` 0.2.2 and `gpui-ce` are other forks: never add them. GPUI
   crates other than `spectrum-ui`/`spectrum-theme` use `gpui = { package = "gpui-pre", version = "=0.3.14" }`.
   The duplicate check is `cargo tree -d -i gpui-pre`. The kit also ships a Tree-sitter + LSP code editor;
   session 2a evaluates it as the base for `spectrum-editor` before writing one from scratch.
2. **Mac is Apple silicon only.** Drop every macOS x64 asset the blueprint mentions (Typst SHA-256s,
   PDFium, engines). Targets: `aarch64-apple-darwin` and `x86_64-pc-windows-msvc`. Never run an x86_64
   slice under Rosetta in checks.
3. **Toolchain.** Local stable is Rust 1.99.0; pin that in `rust-toolchain.toml`, not the 1.86 example.
4. **Versions found today** (start of the Phase 0 audit, not the final pins): harper-core 3.2.0 (2.8 ships
   3.0.0 WASM), typst-syntax 0.15.1 (same as 2.8), tree-sitter 0.27.2, pdfium-render 0.9.6, ropey 1.6.1.
5. **Sizes.** 2.8 is about 97k lines of frontend and 69k of backend (not 98.5k / 88.2k). Doesn't change scope.
6. **engines.json** lives at `apps/backend/src/data/engines.json`; **checkers.lock.json** at
   `native/checkers.lock.json`. The new workspace keeps its own copies under `spectrum-native/assets/`.
7. **Windows CI.** Leave `.github/workflows/windows.yml` for the 2.8 build. Add
   `.github/workflows/native-v3.yml` (macOS arm64 + Windows x64, runs the gate) that triggers only on this
   branch.
8. **Release process carries over.** Phase 10 builds the DMG, runs `.claude/stages/dmg-probe.mjs` on the
   mounted DMG, waits for a hand test, and asks about the Windows release each time
   (see `docs/WINDOWS_TEST_RELEASE.md`). Bundle ID, copyright and identifiers use `beyond3345`.
9. **UI copy** stays Australian English ("Bin", "colour"), same as 2.8.

## Fixes over 2.8.1 (user, 28 Nov 2026)

### Look

The blueprint (updated by the user on 29 Nov) now holds these rules itself; this is the summary.

- **Writing comes first.** The workspace chrome uses the blueprint's calm pastel palette, never
  vibrant fills. The prism and full-strength hues are for brand moments only (Home header, About,
  installer hairline, theme preview).
- **Compile** is a solid "Calm Slate Mono" button, `#3b6ea5` light / `#4c7fb5` dark, white text,
  no gradient, with a subtle progress indicator while compiling. (The mockup's CSS uses the accent
  blue; the labelled Slate hex wins.)
- **Toolbar** (left to right, light / dark): Insert `#b85d63`/`#e5989b`, Figure `#b37242`/`#e6aa7c`,
  Table `#9c7d36`/`#dec27a`, Diagram `#46855a`/`#8cc99e`, Jyutping `#3b827a`/`#7ecbc2`, Insights
  `#3e7e99`/`#82c4de`, Grammar `#4773b5`/`#8eb6e8`, Tools `#6565ad`/`#a8a6e6`, Assistant
  `#7e5ca8`/`#c2a3e6`, Agent `#9c5885`/`#dfa0c8`; a ~12% tint behind the active one.
- **Sidebar**: three tabs, Files (Dusty Coral), Research (Seafoam Teal), To-dos (Soft Lavender), as
  in 2.8.1. The **Outline** is a collapsible panel docked at the bottom-left, above Settings, showing
  the active file's headings.
- **Tools sub-tabs**: Logs (Apricot), Review (Sage), Versions (Seafoam), GitHub (Periwinkle); errors
  and warnings keep clear semantic red/amber badges.
- **Layout stays 2.8.1's**: sidebar left, editor left/centre, PDF right with Editor / Split / PDF view
  modes, toggleable Tools / Assistant / Agent panels. Buttons, toolbars and menus may be regrouped.
- **Feature parity is binding**: every 2.8.1 feature is rebuilt, tracked in
  `spectrum-native/FEATURE_PARITY.md`.
- **Screens the blueprint doesn't draw** are designed in its system (tokens, radii, calm hues), and
  any dated 2.8 screen is modernised to match. Each such redesign goes in `DECISIONS.md`.
- **App icon**: the user's new 3.0.0 icon set in `spectrum-native/assets/icons/app/` replaces 2.8's
  `src-tauri/icons` everywhere (bundle `.icns`, .exe and installer `.ico`, in-app brand mark, window
  icon); see its README for which file goes where.
- **Windows installer** shows that logo (`app-icon.png` in the header, `icon.ico` as the .exe
  resource via `winresource`), a subtle 6-hue top hairline and a mono progress bar.

### Editor themes (session 2e)

Port all of 2.8's editor themes (`apps/frontend/src/editor/editorThemes.ts`) with their exact
colours. 2.8's Spectrum Light and Spectrum Dark are kept, renamed **Spectrum Light Classic** and
**Spectrum Dark Classic** (ids `spectrum-light-classic` / `spectrum-dark-classic`). 3.0.0's new
**Spectrum Light / Dark** (ids `spectrum-light` / `spectrum-dark`, the defaults) use the plan's
editor design: `bg-code` background, plan syntax colours (commands green, brackets amber,
environment names purple, maths magenta) and the plan's text and gutter tokens. A 2.8 setting of
`spectrum-light`/`spectrum-dark` lands on the new Spectrum; Classic is one pick away in Settings.

### Blueprint update of 29 Nov (second)

The blueprint now carries mockups for every major screen (Blueprints 4–12) and these binding rules:

- **Line icons everywhere**: the 92 SVGs in `spectrum-native/assets/icons/{brands,ui}` (24×24,
  1.8 px stroke, `currentColor`) for engines, file types, folders, Home, sidebar, Settings panes,
  toolbars, setup cards, Composer tools and AI providers/agents. Coloured dots only for user tags and
  status. The kit's Lucide set stays as a fallback for anything the 92 don't cover.
- **Files tree keeps real folders**: `diagrams/`, `figures/` and every subfolder are collapsible
  nodes with chevrons, never flattened paths (replaces 1c's flat list).
- **Command palette pill in the header** of the workspace and Home ("Search commands & files… ⌘⇧P").
- **Projects Home (Blueprint 4, session 1d)**: sidebar with Home, All Projects, a nested folder tree
  with per-folder counts, Archived row, Tags, Sources (GitHub, Templates, Typst Universe); 2.8.1's
  full Customise Folder (7 colours, ~190 symbols, emoji) with line-style folder icons.
- **Template style-guide audit (1d)**: every non-venue template in `templates/` conforms to
  `docs/LATEX_STYLE.md` (14 points) and `docs/TYPST_STYLE.md` (12 points); port
  `apps/backend/test/templates.test.js` to Rust CI tests.
- **First run (Blueprint 11, 1e)**: three equal engine cards (LaTeX, Typst, Markdown), two equal
  optional AI cards (Models & Providers; Local Agents & MCP), first project; never shown to updaters.
- **Auto-sweep of external compiler files (1a follow-up, in 1e)**: on project open or refresh (never
  mid-compile) move stray TeX working files (.aux, .log, .bbl, .synctex.gz, .fls, .fdb_latexmk …)
  into `<project>/.spectrum/tex-build/<rel-path>`, skipping files changed in the last 2 s, locked files,
  symlinks and Git-tracked files; setting `autoTidyAuxFiles`, default on, in Settings › Projects.
- **Research (7, 7b)**: 18 sources (5 default, 8 more zero-key, 5 optional key sources), user-pinned
  source pills (`researchPinnedSources`) and discipline presets; Reference Helper separate from
  Research/Claims, with an entry-type picker and a BibLaTeX (default) / BibTeX toggle.
- **Settings (Blueprint 3, 11a)**: 18 panes in 5 groups — General: Appearance, Shortcuts, System &
  Network; Writing & Editor: Editor, Engines, Spelling & grammar, Snippets, Diagram composer;
  Workspace & Sync: Projects, Checkpoints, GitHub; AI & Agents: Providers, Models, Agents, Personas,
  Skills; Research & Search: Search & Web, Zotero. Appearance adds Accent colour (Calm Slate Mono
  default) and Provider & agent marks (Line | Full).
- **Diagram Composer becomes 5 visual studios** (9b window + 9c–9e): Circuits; Structures &
  Mechanics; Maths & Geometry; Plots & Data; Graphs & Flow. Visual direct manipulation first (left
  palette, centre snap-grid canvas with live compiled preview, right inspector, code in a Code tab),
  siunitx value formatting by default. 2.8.1's separate form, tikzcd, fletcher, Mermaid and plain
  TikZ modes are absorbed (their capabilities live on inside the studios) and every 2.8.1
  `spectrum-diagram v1` file opens in its parent studio.
- **Phase 11** (11a, 11c, 11d, 11e) completes parity; done when every non-removed
  FEATURE_PARITY.md row is built and verified on macOS and Windows.

### Blueprint update of 29 Nov (third)

- **No version in title bars.** The top-left shows the line-squircle Spectrum mark
  (`assets/icons/ui/spectrum-mark.svg`, 19×19: pastel bars in Spectrum style, `currentColor` in
  Simple) and "Spectrum" beside the project breadcrumb. The version (`env!("CARGO_PKG_VERSION")`)
  sits right-aligned in the bottom-left Settings row ("⚙ Settings    3.0.0") of both the workspace
  and Projects Home sidebars. (1f follow-up, done by whichever session next touches the shell.)
- **Compile label in dark is `#f4f7fb`** on `#4c7fb5` (light: white on `#3b6ea5`).
- **Line icons: 106** (78 UI + 28 brand), including the user's 11 replacements for Lucide fallbacks.
- **Composer: two-way Code ↔ Canvas sync** (9b–9e). Typing or pasting code in the Code tab, including
  external CircuiTikZ/TikZ/pgfplots/stanli/tikz-cd/Typst CeTZ/Zap/Lilaq/Fletcher/Mermaid with no
  `spectrum-diagram v1` trailer, is parsed (~250 ms debounce) onto the canvas into a shared SceneGraph
  IR; unrecognised lines are kept verbatim as passthrough blocks ("+ N raw lines preserved"); a syntax
  error keeps the last good scene with a quiet badge. This fixes 2.8.1, which detached the canvas
  for good when the file's hash didn't match. Module layout per the blueprint: `format.rs`,
  `units.rs`, `canvas/`, `studios/{circuits,structures,maths,plots,graphs}/{model,parse,codegen,
  render,inspector}.rs`, `preview.rs`, `window.rs`.
- **Circuits studio (9c)**: a per-component capability audit of `catalogue.json` (`hasPolarity`,
  `canInvert`, `canMirror`) so Flip polarity and Invert are hidden where they mean nothing; IC
  package pin numbers (`pinNumbers`) with Show: Letters | Pin # | Both.
- **Insert Figure and Insert Table (Blueprint 13, session 2f)**: drop/paste/pick images (saved into
  `figures/`, HEIC/WebP/SVG converted for pdfLaTeX), project figure/diagram tile picker, sub-figures,
  grids, crop, alt text (PDF/UA-1 for Typst), caption and label; an editable table grid with clickable
  rules, siunitx `S` alignment, merges and CSV paste; auto-added preamble packages.
- **No handbook for 3.0.0.** `docs/handbook/` stays as it is for 2.8; 3.0.0 doesn't write or update one.

### Blueprint update of 29 Nov (fourth)

- **Citation Standard switcher in the Reference Helper (7b, `style_switch.rs`)**: APA 7 default, plus
  Harvard, IEEE, Chicago, MLA, Vancouver, Nature, ACS and Springer/LNCS. Changing the standard (or
  BibLaTeX ↔ BibTeX) finds the main document's bibliography setup, rewrites the `\usepackage`/options
  block (or Typst `#bibliography("refs.bib", style: "…")`) for the new standard, and removes the old
  standard's leftovers (superseded natbib/cite/`\bibliographystyle`, stale `\DeclareLanguageMapping`,
  mismatched `\addbibresource`/`\printbibliography` vs `\bibliography` pairs) as one undoable edit
  with a short confirmation.

### UI conformance (user, 29 Nov)

Every UI session audits its snapshots against the plan's mockups before reporting
(`spectrum-native/tools/mockup_shots.py` renders them with the plan's own CSS; CODING_STANDARD.md "Plan
audit"), fixing differences in structure, elements, colours, spacing and icons, and logging any
unavoidable deviation. Session 11f audits the screens merged before this rule.

### Removed from 3.0.0 (user, 29 Nov)

Not rebuilt: the 1.10 migration notice; Change template (template transfer, all four routes);
the PDF parsers (MinerU, Mathpix, Mistral OCR, Datalab, LlamaParse, PaddleOCR-VL, Docling, Other)
and their Settings pane; Export to Word. The blueprint's Phase 7 "Document Parsers & Template
Transfer" item is dropped with them. The 1.10.4 mirror records are still read as GitHub sync's
merge base (that's data compatibility, not the notice).

### Update notifier (session 10a; the core can land earlier in `spectrum-core`)

2.8.1's notice didn't work. Causes found:
- `updateService.js` saved each check's *answer* to `update-check.json` for 24 hours. A check made
  shortly before a release kept reporting "no update" until the next day (on 28 Nov the check at
  ~14:10 UTC recorded 2.8.0; 2.8.1 was published at 14:21). A failed (offline) check was also cached
  for a day.
- The button was an `<a target="_blank">` that relied on the WebView handing new windows to the
  system browser; the release page didn't open.
- The notice lived only on the projects page.

3.0.0 behaviour:
- Ask `https://github.com/Beyond3345/Spectrum/releases/latest` with a HEAD request and no redirect
  following (no API rate limit, nothing about the user sent); the `Location` tag names the newest
  release. Same privacy promise as 2.8: no identifiers, setting "Tell me when a newer Spectrum is out"
  (on by default) turns it off entirely.
- Ask at startup and every 6 hours while running. Keep a successful answer for 6 hours; a failed
  ask is retried after 30 minutes and never cached as "no update".
- Compare versions as semver (3.0.0 > 2.8.1; pre-release betas `3.0.0-beta.N` only notify betas).
- Show the notice everywhere: a pill in the title bar plus a card on Home; "Check for updates" in
  the Command Palette and About gives an immediate answer ("You're up to date" / the new version).
- "Open the release page" opens `…/releases/tag/vX.Y.Z` in the default browser through GPUI's
  `cx.open_url` (NSWorkspace on macOS, ShellExecute on Windows). "Not now" hides that version only.
- Tests: version parsing and comparison, the cache rules (stale, failed, clock moved backwards),
  a local HTTP server standing in for GitHub, and a check that the open action calls the platform
  opener with the exact tag URL.

### Blueprint 14: verified self-updater (user, 29 Nov)

The notice above stays, and it now leads to an in-app update instead of only the release page.
- **Where it shows** (Blueprint 14): a calm sage `↑ v3.x.y` pill directly before Compile, only when a
  newer *verified* version exists; a slim banner above the Home grid ("Spectrum 3.1.0 is ready / You
  have 3.0.0 • Verified release (42 MB)", Later / Update). Never a blocking modal. The pill and Update
  open the **Update sheet**: 3.0.0 → 3.1.0, "✓ Ed25519 + SHA-256 Verified", What's new (the release
  notes), a progress bar while downloading and verifying, "All open files are saved before restart •
  Projects and settings untouched", then Skip 3.1.0 / Release page ↗ / Restart to Update.
- **Manifest**: each release carries `latest.json` (version, notes, per-platform URL, size, SHA-256)
  and `latest.json.sig`, an Ed25519 signature checked against a public key compiled into the app
  (`ed25519-dalek`). A missing or bad signature or hash means no in-app update: the notice falls back
  to the release page. Builds stay unsigned/ad-hoc, so this signature is the trust anchor.
- **Download** with `reqwest` into the app's cache folder (so no quarantine attribute on macOS and no
  Zone.Identifier on Windows), resumable, checked before anything runs.
- **macOS**: unpack `Spectrum_<v>_aarch64.app.tar.gz` to a staging folder beside the running bundle;
  flush every dirty buffer; a detached helper waits for the app's pid to exit, swaps the bundle
  atomically (rename the old one aside, move the new one in, roll back on any error), then relaunches
  with `open -n`. Running from the DMG, App Translocation or a read-only folder → open the
  downloaded DMG instead and say why.
- **Windows**: download `Spectrum_<v>_x64-setup.exe`; flush buffers; run it with
  `--update --pid <pid> --silent` and exit so `spectrum.exe` and `pdfium.dll` are free; the setup
  waits for the pid, unpacks to `%LOCALAPPDATA%\Programs\Spectrum` (no UAC), updates the registry
  version and relaunches.
- **Cadence** (decision 238): keep the 6-hour re-ask and 30-minute retry above (the 2.8.1 fix);
  Blueprint 14's 24 h is the "Later" reminder on Home.
- **Release side** (10b/10c): package-mac also writes the `.app.tar.gz`; CI writes and signs
  `latest.json` with `cargo xtask sign-manifest` using the `SPECTRUM_UPDATE_KEY` secret; the public key
  is `spectrum-native/assets/update-key.pub` (set up 29 Nov, decision 240).
- Session **10e** (Fable) builds it; 10a keeps single instance, menus and quit flush.

## Order of work

`spectrum-native/FEATURE_PARITY.md` lists every 2.8.1 feature (about 630) and the session that owns
it. The rows from 1d down to 11e were added from that inventory; 10a–10d run last.

The UI crates form the critical path. The pure crates have no GPUI dependency, so once Phase 0 lands
they can run in parallel sessions, each in its own worktree, because they don't share files.

| # | Session | Crate(s) | Depends on | Done when |
|---|---------|----------|------------|-----------|
| 0a | Workspace, standard, ledger, dependency audit | root, `spectrum-xtask` (stub `fetch-deps`) | — | Gate passes on Mac + Windows CI; pins recorded |
| 0b | Theme + smoke window | `spectrum-theme`, `spectrum-app` | 0a | Window opens < 100 ms, 12 area swatches, Light/Dark and Spectrum/Simple toggle live |
| 1a | Paths, settings, project model, watcher | `spectrum-core` | 0a | Reads a real 2.8 data dir and `.spectrum/settings.json` without loss; tests for unknown fields, atomic save, non-UTF-8 names |
| 1b | Keystore (Keychain + DPAPI, `spectrum-key:` refs) | `spectrum-core` | 1a | Reads existing 2.8 keys on both OSes |
| 1c | UI facade, shell, palette, Quick Open | `spectrum-ui`, `spectrum-app` | 0b, 1a | Opens projects, file tree, create/rename/Bin, Cmd+Shift+P, Cmd+P |
| 2a | Buffer: rope, undo tree, selections, offsets | `spectrum-editor` | 0a | Unit tests incl. UTF-16 conversions |
| 2b | Highlight, outline, folds, scope depths | `spectrum-editor` | 2a | Tree-sitter for LaTeX/Typst/Markdown/BibTeX |
| 2c | Editor element, gutter, scope bars | `spectrum-editor` | 2b, 1c | 20k-line file < 30 ms, < 4 ms frames |
| 2d | Input handler + IME, search, smart typing, snippets | `spectrum-editor` | 2c | Cantonese/Pinyin IME tested by hand on Mac and Windows |
| 2e | Themes (port all from editorThemes.ts), shortcuts, Vim | `spectrum-editor` | 2c | |
| 3a | Engines, runner, log parser | `spectrum-compile` | 1a | Compiles fixtures with Tectonic, TeX Live, Typst headless |
| 3b | macOS sandbox (thin_biber, real_python), trust | `spectrum-compile` | 3a | Untrusted project compiles confined |
| 3c | SyncTeX parser | `spectrum-compile` | 1a | Fixture forward/inverse tests pass |
| 4a | PDFium actor, tile cache, colour modes | `spectrum-pdf` | 0b | 100-page TikZ PDF under 128 MB |
| 4b | Selection, links, search, SyncTeX pulse, notes | `spectrum-pdf`, `spectrum-app` | 4a, 3c, 2c | **First full writing loop: edit → compile → PDF → jump** |
| 5a | LSP client (TexLab, Tinymist) | `spectrum-lsp` | 1a | Headless tests against real servers |
| 5b | Harper + Hunspell FFI + LanguageTool | `spectrum-checkers` | 1a | Masking and CJK tests ported from grammarService.js |
| 5c | Wire LSP + checkers into editor | `spectrum-editor` | 5a, 5b, 2d | |
| 6a | Providers (OpenAI Responses, Anthropic, Gemini, Ollama, rest) | `spectrum-ai` | 1b | Streaming tests with recorded fixtures |
| 6b | Assistant view, diff hunks | `spectrum-ai`, `spectrum-app` | 6a, 2c | |
| 6c | Agent loop, isolation, MCP, ACP | `spectrum-ai` | 6a | Limits and symlink rejection tests from agentSandbox.js |
| 6d | Windows sandbox worker | `spectrum-win-sandbox` | 0a | Junction/symlink escape tests on Windows CI |
| 7 | BibTeX, resolvers, research, Zotero, review | `spectrum-references` | 1a | |
| 8 | Checkpoints, diffs, GitHub device flow | `spectrum-git` | 1b | |
| 9a | LaTeX ↔ Typst, Jyutping | `spectrum-convert` | 1a | Round-trip fixture keeps labels/citations |
| 9b | Diagram composer window (trailer format verbatim) | `spectrum-diagram` | 2c, 3a | Opens 2.8 diagram files, hand-edited bodies open in code mode |
| 1f | Shell follow-up: line icons throughout, collapsible folders in Files, header palette pill, file-type icons | `spectrum-ui`, `spectrum-app` | 1c | Matches Blueprints 1, 10 |
| 1d | Projects Home (Blueprint 4), folders, tags, archive, templates + style-guide audit, Typst Universe, import UI, switcher | `spectrum-app`, `spectrum-core` | 1c | FEATURE_PARITY rows ticked |
| 1e | First run (Blueprint 11), 2.8 settings migration (localStorage → settings.json), network proxy, auto-sweep of external aux files | `spectrum-core`, `spectrum-app` | 1a | 2.8 settings carried over |
| 2f | Insert menu, Insert Figure and Insert Table tools (Blueprint 13); 2b follow-ups (cross-file outline, figure numbering, fence highlighting, word to-dos) | `spectrum-editor`, `spectrum-app` | 2c | |
| 3d | Compile extras (decision 65's list, compile menu, live output, Logs tab, export formats, Mermaid in Markdown) | `spectrum-compile`, `spectrum-app` | 3a, 4b | |
| 3e | Engine downloads and system check (Typst versions, Tinymist, pandoc, Biber, Python) | `spectrum-compile`, `spectrum-xtask` | 3a | |
| 4c | PDF extras (two-page, contents/pages sidebar, presentation, page memory, Typst live, Markdown preview) | `spectrum-pdf` | 4b | |
| 5d | Languages and grammar panel (detection, dictionary downloads, LanguageTool server, ignored rules) | `spectrum-checkers`, `spectrum-app` | 5c | |
| 6e | Agent workspace UI (transcript, plan, changes tray, hunk review, automations) | `spectrum-ai`, `spectrum-app` | 6b, 6c | |
| 6f | Local agents and adapters (profiles, discovery, install, sign-in) | `spectrum-ai` | 6c, 6d | |
| 6g | Personas, skills and project memory | `spectrum-ai`, `spectrum-app` | 6b | |
| 7b | Research, references and Zotero UI | `spectrum-references`, `spectrum-app` | 7 | |
| 7c | Review and preflight (six checks, AI review) | `spectrum-references`, `spectrum-app` | 7, 3a | |
| 8b | GitHub sync merge engine, conflicted copies, GitHub view, settings repository | `spectrum-git`, `spectrum-app` | 8 | |
| 9c | Composer studio: Circuits (Blueprint 9A) | `spectrum-diagram` | 9b | |
| 9d | Composer studios: Structures & Mechanics; Maths & Geometry (9B, 9C) | `spectrum-diagram` | 9b | |
| 9e | Composer studios: Plots & Data; Graphs & Flow (9D, 9E) | `spectrum-diagram` | 9b | |
| 11a | Settings window (18 panes: 2.8's 19 minus Document parsers, search, Appearance, Models, About/Licences) | `spectrum-app`, `spectrum-ui` | 1e | |
| 11c | To-dos and PDF sticky notes | `spectrum-app`, `spectrum-pdf` | 2b, 4b | |
| 11d | Document insights panel | `spectrum-app` | 2b, 3a | |
| 11e | Accessibility and copy pass (screen reader, keyboard, reduce transparency, AU English) | all UI | all UI | |
| 11g-1 | Parity sweep: editor and compile (rows still partial/not started from 2b–2f, 3a–3e, 4b–4c, 5a–5c): verify each against the code, mark built with evidence, build the real gaps | `spectrum-editor`, `spectrum-compile`, `spectrum-pdf`, `spectrum-lsp`, `spectrum-checkers`, `spectrum-app` | those sessions | No row left partial/not started without a user-approved reason |
| 11g-2 | Parity sweep: AI and research (6a–6e, 6g, 7, 7b, 7c) | `spectrum-ai`, `spectrum-references`, `spectrum-app` | those sessions, 6f | as 11g-1 |
| 11g-3 | Parity sweep: shell, Home, core, git, convert (0b, 1a–1f, 8, 9a, 11a, 11c) | `spectrum-core`, `spectrum-ui`, `spectrum-git`, `spectrum-convert`, `spectrum-app` | those sessions, 8b | as 11g-1 |
| 11f | Plan conformance audit of the screens merged before the audit rule: workspace (BP1), Home (BP4), Assistant (BP5), Tools/Logs (BP7), palette (BP10), first run (BP11), editor popovers; plus a no-clipping sweep at narrowest widths | `spectrum-app`, `spectrum-ui`, `spectrum-editor` | 7b, 11a, 2f | Every listed screen matches its mockup or has a logged deviation |
| 10a | Single instance, menus, quit flush, update notice (U1–U7) | `spectrum-app` | all UI | |
| 10e | Verified self-updater (Blueprint 14): signed manifest, download, macOS bundle swap helper, Windows setup hand-off, Update sheet, pill and Home banner | `spectrum-core`, `spectrum-app` | 10a | 3.0.0-beta → newer beta updates itself on macOS; tampered manifest refused |
| 10b | Mac bundle, ad-hoc sign, DMG + `.app.tar.gz` + signed `latest.json` + probe | `spectrum-xtask` | 10a, 10e | Hand test passes |
| 10c | Windows installer/updater/uninstaller (`--update --pid --silent`) | `spectrum-win-setup` | 10a, 10e, 6d | 2.8.x → 3.0.0 update keeps projects and keys.dpapi |
| 10d | Performance audit + 30-min soak | — | 10b, 10c | Blueprint targets met |

Parallel once 0a lands: 1a/1b, 2a/2b, 3a/3c, 5a, 5b, 6a, 6d, 7, 8, 9a. Hold back anything that needs
`spectrum-app` or `spectrum-editor` until 1c and 2c are in.

## First session

Run 0a only: create `spectrum-native/` with the workspace manifest, lints from blueprint Section 6.5,
`rust-toolchain.toml` (1.99.0), `CODING_STANDARD.md`, `ARCHITECTURE_LEDGER.md`, the `native-v3.yml`
workflow, and an audit table (current vs latest for every engine, checker, dictionary and crate) in
`spectrum-native/DEPENDENCY_AUDIT.md`. All 17 crates are created as empty members so the graph is fixed from day one.

## Decisions (28 Nov 2026)

- **All 17 crates**, created as members in session 0a so the dependency graph is fixed from the start.
- **3.0.0 is a full release** with feature parity with 2.8. No cut-down first version.
- **Beta DMGs** (`3.0.0-beta.N`) may be built along the way into `OpenPrism/builds/` as checkpoints,
  but nobody hand-tests them. The one hand test happens when the whole rebuild is finished, before
  anything merges to `main` or ships.
