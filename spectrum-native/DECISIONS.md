# Decisions log

Calls made where the plan (`../docs/gpui-rewrite-plan.html`) was wrong, out of date or ambiguous.
The user reviews this when 3.0.0 is finished. Newest last. Each entry: what, why, where.

## Standing rules from the user (28 Nov 2026)

- All 17 crates. 3.0.0 is a full release with 2.8 parity. Beta DMGs may be built but aren't tested
  until the whole rebuild is done.
- UI layout and colours come from the plan, not 2.8's code; redesigns are part of the plan. 2.8 is
  the reference for behaviour, formats and edge cases.
- Where the plan is wrong or ambiguous, decide, log it here, report at the end.
- The plan's design system is the target for every screen. Screens the plan doesn't draw are
  designed in its system, and any 2.8 screen that is dated or inconsistent is modernised, rather
  than copied from 2.8's CSS. (This replaces "fall back to 2.8 where the plan is silent" for looks.)
- Writing comes first: the blueprint (updated 29 Nov) now gives a calm pastel palette and a Calm
  Slate Mono Compile button; the earlier prism Compile button and vivid pills are gone.
- 2.8.1 is the feature target: nothing left out; the sectional layout (files/outline sidebar,
  editor left, PDF right, tools, Assistant) stays; controls may move.
- Removed from 3.0.0: the 1.10 migration notice, Change template (template transfer), the PDF
  parsers and their Settings pane, and Export to Word.
- 3.0.0 uses the user's new icon set (`assets/icons/app/`) for every icon, replacing 2.8's.
- Blueprint second update (29 Nov): line icons everywhere (dots only for tags/status), collapsible
  folders in Files, palette pill in headers, aux-file sweep, 18 research sources, Reference Helper
  type/format pickers, template style audit, and the Composer as 5 visual studios.
- Blueprints are design samples, not complete specs: every UI session emulates their design closely
  (audited against `tools/mockup_shots.py` renders), may add logical features the blueprint missed if
  designed in the blueprints' own language, and logs each addition or adaptation; session 11f audits
  screens merged before this rule (user, 29 Nov).
- No handbook for 3.0.0 (user, 29 Nov). Version moves out of title bars into the Settings row.
- Keep 2.8's Spectrum editor theme as **Spectrum Classic** (Light and Dark) beside 3.0.0's new
  Spectrum editor theme.
- Fix 2.8.1's update notifier, which didn't work and didn't open the GitHub release page.

## Platform and toolchain

1. **Mac builds are Apple silicon only.** The plan lists macOS x64 assets; Spectrum has been
   aarch64-only since after 2.1.0. Dropped every macOS x64 target and asset.
2. **Rust 1.99.0**, the installed stable, instead of the plan's 1.86 example.
3. **`cargo xtask check` instead of `just check`.** `just` isn't installed and would be one more tool
   to require; the plan already has a `spectrum-xtask` crate, so the gate lives there.
4. **Edition 2024, resolver 3** (current for Rust 1.99; the plan says resolver 2).
5. **Licence MIT** in the workspace manifest, matching the repo's LICENSE.

## Dependencies (see DEPENDENCY_AUDIT.md)

6. **`gpui-kit =0.11.0`**, not `gpui-component` plus a separately chosen `gpui`. gpui-kit is the
   kit's own umbrella crate: it pins `gpui-pre =0.3.14` and re-exports it, so two GPUI versions can't
   happen. The crates.io `gpui` (0.2.2) and `gpui-ce` are different forks and are never added.
7. **tree-sitter stays at 0.26.13**, not the newest 0.27.2: gpui-kit requires ^0.26.13 and only one
   tree-sitter can link. tree-sitter-bibtex from crates.io needs 0.22, so it gets vendored.
8. **ropey `=2.0.0-beta.1`** (byte-indexed), because gpui-kit pins it. The plan assumed ropey 1.x.
9. **PDFium chromium/8125**, not the newest 8179: pdfium-render 0.9.6 has bindings up to 8125.
10. **Versions aligned to what the kit already uses** so nothing builds twice: notify 8.2.2 +
    notify-debouncer-mini 0.7.0, similar 2.7.0, base64 0.22.1, zstd 0.13.6.

## Theme and look

11. **Surface, text and accent tokens are the plan's own `:root` / dark variables**, which differ
    from 2.8's tokens.css (e.g. dark panel `#1d1d21` not `#212121`, text `#0d0d10` not `#0d0d0d`,
    accent `#0073df` / `#7ab4fe` instead of the macOS accent colour). A test fails if the code drifts
    from the plan.
12. **Control radius 10 px** (the plan's Section 3 text says 16/12/10). The plan's HTML page itself
    uses 9 px; the written spec wins over the page's own styling.
13. **Scope bar colours use the labelled hex values** (d0 `#d23855` / `#ff7b86` …). The small swatches
    beside them in the plan, and the mockup's bars, use slightly different colours (`#e5484d`,
    `#e8890c` …); the labels are the spec.
14. **Comment syntax colour from 2.8** (`#8c959f` / `#8b949e`): the plan gives colours for commands
    (green), brackets (amber), environment names (purple) and maths (magenta) but none for comments.
15. **Diff colours are the plan's green-soft and red-soft tokens** (12% / 11%), not 2.8's 14% / 13%.
16. **Simple colour style** neutralises area icons and toolbar buttons to `text-secondary` but keeps
    scope bars and error/warning colours, as the plan says.
17. **UI font `.AppleSystemUIFont` / Segoe UI, mono SF Mono / Consolas**, from the plan's `--font-ui`
    and `--font-mono` stacks. Named explicitly because otherwise the kit enumerates every installed
    font at startup (about 120 ms). Windows uses Consolas rather than the stack's Cascadia Mono, which
    Windows 10 doesn't ship. The editor's own bundled fonts come in Phase 2.
18. **Body text 14 px** (the plan's `body { font: 14px … }`); the kit defaults to 16.
19. **Cold start target not met yet**: the window opens in about 150–210 ms on an M-series Mac
    (GPUI platform start ~85–125 ms, Metal window ~70 ms; Spectrum's own setup ~1 ms). The plan wants
    <100 ms. Left for the Phase 10 performance audit, which measures the signed .app bundle.
20. **Window background is Blurred** (macOS vibrancy), with the plan's opaque canvas painted on top
    for now. Glass clarity becomes a setting when Settings is built.
21. **Snapshot tests** (`SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-app --test snapshot`) render
    views offscreen with the real Metal renderer to PNGs, because the shell can't screen-capture.
    Every UI session checks its work this way. Not part of the gate (needs a Mac GPU).

## spectrum-core (sessions 1a, 1b)

22. **zip without default features** (deflate only). The defaults pull in zstd-sys, a C build that
    needs the Windows SDK headers; Overleaf and arXiv archives use deflate.
23. **Imports reject unsafe archives outright**: a `..` or absolute entry fails the whole zip or tar
    import (2.8 silently dropped or skipped it); symlinks are skipped and logged. (`import.rs`)
24. **The file tree hides node_modules, target, `_minted-*` and 2.8's gitignored TeX build files.**
    2.8's tree showed them. (`tree.rs`)
25. **App settings live in `DATA_DIR/settings.json`.** 2.8 kept them in the WebView's localStorage,
    which the native app can't read directly; migrating them is a later session's job (`paths.rs`).
    Snippets, personas, project folders and composer diagrams stay as raw JSON until their owner
    crates parse them (`settings.rs`).
26. **A field of the wrong type falls back to its default on its own**, keeping the rest of the file,
    rather than failing the whole settings file. (`json.rs`)
27. **Sync folders (iCloud, OneDrive and any other sync app's folder, as 2.8's `placeOf` checks) are
    detected once at startup**, not every minute. (`paths/sync.rs`)

## spectrum-compile (session 3c, log parser)

28. **Forward search ignores the column**, as 2.8 does. (`synctex/forward.rs`)
29. **Typst diagnostics are also read in the CLI's default human format**; errors with no location
    are dropped, as 2.8 did. (`log_parser/typst.rs`)
30. **A SyncTeX file outside the project gives no jump** (`None` / `OutsideProject`); 2.8 returned an
    absolute path on another drive. 2.8's symlink check isn't needed with that rule. (`synctex/store.rs`)
31. **Constant regexes are built through one helper that may `expect`**, allowed with a reason, since
    a bad constant pattern is a programming error caught by every test run. (`lib.rs`)
32. **New `DiagnosticKind`** (overfull box, undefined reference, missing file …), derived from the
    message, so the UI can group and filter. (`log_parser/tex.rs`)
33. **Legacy SyncTeX cache locations from 1.4.0 and 1.7.0 aren't read**; a recompile rebuilds them.
34. **Test fixture logs are committed** via a `.gitignore` exception (the repo ignores `*.log`).

## spectrum-checkers (session 5b)

35. **Harper lints each paragraph separately and caches by its text**, so an edit re-lints one
    paragraph. A whole-paper Harper pass takes ~80 ms warm; with the cache a 5,000-word paper
    re-checks in ~5 ms after an edit (plan target <15 ms). A never-seen paper takes ~0.5 s and the
    very first check ~0.8 s (dictionary load), both off the UI thread. (`harper.rs`)
36. **Byte offsets everywhere**, not 2.8's UTF-16 offsets; LanguageTool's UTF-16 offsets are converted.
    The editor converts once at its boundary. (`masking.rs`, `languagetool.rs`)
37. **Combining accents aren't blanked as "other script"** (2.8 blanked them), so accented Latin words
    are checked properly; emoji and CJK still are. (`harper.rs`)
38. **Spelling lints carry no suggestions**; `suggest()` runs when the user opens the fix menu, as in
    2.8. (`spelling.rs`)
39. **A LanguageTool failure keeps what was already checked** and reports the failure alongside,
    rather than discarding the whole result. (`harper.rs`, `languagetool.rs`)
40. **Not yet ported**: language detection, downloaded dictionaries, starting a local LanguageTool
    server, ignored-rules files. They come with the editor wiring session (5c) and Settings.

## spectrum-lsp (session 5a)

41. **The server handle keeps each open document's text** so a restarted server gets everything
    re-opened. (`server.rs`)
42. **Restart backoff**: first retry after 500 ms, doubling, at most 3 retries; the count resets after
    60 s of healthy uptime. Requests made mid-restart fail with `NotRunning` instead of waiting;
    document changes are kept and sent on re-open. (`server.rs`)
43. **TexLab completion is turned on**; 2.8 didn't use it, and the plan asks for completion.
    (`settings.rs`)
44. **TexLab refuses a project root containing `[ ] ^ |`**, as 2.8 did (TexLab mis-handles them).

## Update notifier

45. **Root cause of 2.8.1's broken update notice** (see the plan's "Fixes over 2.8.1"): a 24-hour
    on-disk cache of the *answer* hid a release published after the day's check (2.8.1 came out
    11 minutes after the user's check on 28 Nov), failures were cached for a day too, and the link
    relied on the WebView passing `target="_blank"` to the browser. 3.0.0 re-asks every 6 hours,
    retries failures after 30 minutes, shows the notice in the title bar and on Home, adds "Check for
    updates", and opens the release page with the OS's own URL opener.

46. **Saved editor-theme ids `spectrum-light` / `spectrum-dark` mean the new 3.0.0 Spectrum theme**;
    2.8's own colours live on as `spectrum-light-classic` / `spectrum-dark-classic`. So an upgraded
    user sees the new design by default and can pick Classic in Settings, rather than being pinned to
    the old look. **Confirmed by the user, 28 Nov.**

## spectrum-ai providers (session 6a)

47. **The Fast and References roles both read 2.8's single "quick model" settings** (`references*`),
    because 2.8 had one quick model for both. (`roles.rs`)
48. **Effort keeps the providers' 7 levels** (Spectrum's 6 colours plus Minimal, drawn in the Low
    colour). (`presets.rs`)
49. **Reasoning from `<think>` blocks and `reasoning_content` streams as reasoning**; 2.8 dropped it.
    (`provider/chat.rs`)
50. **Tool calls are released when the answer ends**; an answer cut off mid-call is an error rather
    than a half-built call. (`provider.rs`)
51. **Each message keeps the provider's raw reply** to send back next turn, as 2.8's
    `_anthropic`/`_responses` did. (`types.rs`)
52. **OpenAI Responses requests no reasoning summary** (unchanged from 2.8), so OpenAI's reasoning
    shows only if OpenAI sends it. (`provider/responses.rs`)
53. **A failed request is retried only before anything has streamed**; a stream that breaks midway
    reports the error. Not ported yet: `testConnection`, native web search, `Retry-After` dates.

## spectrum-editor core (session 2a)

54. **Spectrum has its own editor element and document core** rather than building on the kit's
    code editor (evidence in `crates/spectrum-editor/DESIGN.md`). The kit's editor is fast (20k-line
    .tex opens in 32–42 ms, ~2 ms per keystroke frame), but it has no view zones for inline diff
    hunks, no modal input or block cursor for Vim, private transactions, only a primary selection,
    literal-only find, no snippets and a single-colour gutter; getting those means forking ~41,700
    lines. The kit still supplies the rope type and the chrome widgets. Our core: open 0.8–0.9 ms,
    keystroke with undo ~1 µs.
55. **All editor offsets are UTF-8 bytes**; UTF-16 only at the LSP and IME boundaries.
56. **CRLF and CR are stored as LF and the file's ending is restored on save**, so no cursor can sit
    inside a CRLF and a CRLF file stays CRLF. (`buffer.rs`)
57. **Linear undo, not an undo tree** (the plan says "undo tree"): groups break after 400 ms, on a
    cursor move, or at the first space after a word. Redo branches are rarely used and a tree
    complicates every other feature. (`history.rs`)
58. **Selections belong to views**, so two panes can show one document with their own cursors.
    (`document.rs`)
59. **Overlapping edits in one transaction are dropped and logged**, not applied in an undefined
    order. (`document.rs`)
60. **Tree-sitter's first parse of a big file (~120 ms) runs off the UI thread** on a rope snapshot;
    later edits reparse incrementally. (for 2b)

## spectrum-compile runner and macOS confinement (sessions 3a, 3b)

61. **Engines manifest keyed by target** (`assets/engines.json`), now including TexLab and Tinymist;
    LanguageTool's download stays with spectrum-checkers.
62. **Cancelling on Windows uses `taskkill /T /F`**, as 2.8 did, rather than a Job Object (the
    sandbox worker uses Job Objects for confined compiles). (`process.rs`)
63. **The caller owns the build folder**, emptied before each compile; the PDF is copied beside the
    source as in 2.8. (`runner.rs`)
64. **Windows "Trust this project" is matched by the folder's creation time.** (`trust.rs`)
65. **Deferred, not dropped** (tracked in FEATURE_PARITY.md): keeping build files between runs, the
    Biber skip, preamble formats, recipes, `\externaldocument`, `\includeonly`, page colour,
    xjyutping, Typst watch mode, Biber download, Tectonic warm-up, mapping Markdown errors back to
    `.md` lines, SVG export, CJK fonts, and 2.8's proxy gate for a confined Tectonic.

## spectrum-ui and the workspace shell (session 1c)

66. **`SidebarTab` colours live in spectrum-theme**, keeping hex values out of the UI crates.
67. **The mockup is scaled ×1.2 to real sizes** (28 px toolbar buttons, 13 px file rows); the
    mockup's 11–12 px text would be too small to work in.
68. **Full tab labels** ("Research", "To-dos") instead of the mockup's "Res." and "To-do".
69. **File dots**: TeX/Typst/Markdown rose, .bib teal, files under `diagrams/` green, others tertiary.
70. **No resting divider between panes**; a handle pill appears on hover.
71. **Home and Projects buttons in the title bar**; room left before Compile for the update pill.
72. **Home design** (the plan has none): one panel with a prism header bar, Flow-blue New button,
    rose folder tiles, `~`-shortened paths; archived projects hidden.
73. **New project uses 2.8's Simple document template**; new file/folder/rename use an inline name
    field instead of a dialog.
74. **One palette for commands and files** (Cmd+Shift+P commands, Cmd+P files), with a dimmed
    backdrop; commands are filtered by the current screen.
75. **Toolbar buttons and Compile report "isn't in this build yet"** until their sessions wire them,
    rather than looking like they work.
76. **Superseded by the user's calm-workspace rule**: the shell's prism Compile button and bright
    toolbar pills are toned down in the follow-up UI session.

## Blueprint update of 29 Nov

77. **Compile uses the labelled Calm Slate `#3b6ea5` / `#4c7fb5`**, not the accent blue the updated
    mockup's CSS paints it with (written spec over the page's own styling, as in decision 12).
78. **Sidebar goes back to 2.8.1's three tabs** (Files, Research, To-dos) with the Outline docked
    bottom-left above Settings, replacing session 1c's four-tab strip (decision 68's "Outline" tab).
79. **Toolbar, sidebar-tab and Tools-tab colours are the blueprint's pastel values exactly**, checked
    by a test against the plan HTML; session 1c's vivid `ToolbarSlot` values are replaced.

## Calm workspace pass

80. **Toolbar buttons have no fill at rest**, a 7% tint on hover and 12% when on, with the blueprint's
    pastel icon colours. Contrast: icons ≥3.08:1 light, ≥5.29:1 dark.
81. **Light-theme tab labels are darkened 25% toward the text colour**: the blueprint's light pastels
    give only 3.1–4.5:1 as text, below the 4.5:1 it asks for. The icon colours stay exact.
82. **Dark-theme Compile keeps the blueprint's `#4c7fb5`, now with the blueprint's `#f4f7fb` label at
    3.90:1** (was white at 4.19:1), the one label under 4.5:1, because the blueprint names both. If it reads too faint, a slightly darker
    `#4373a8` reaches 4.6:1.
83. **Compiling state**: the button reads "Compiling" with a turning ring; no colour change.
84. **The Outline and Settings docks are honest placeholders** until 2b (outline) and 11a (Settings).

## Windows sandbox worker (session 6d)

85. **No loopback exemption** for AppContainer: it needs admin rights and opens every local port.
    The network gate is proxy variables only in the restricted tier (`network_enforced: false`), and
    AppContainer refuses a gate. (`validate.rs`)
86. **Read-only "runtime" grants (TeX trees) persist** under the capability `spectrumSandboxRuntime`,
    so a TeX tree is stamped once, not per run. (`grant.rs`, `run.rs`)
87. **The restricted tier is Chromium's `USER_LIMITED` token plus low integrity**; it can still read
    anything all users can read. (`win/token.rs`)
88. **Only `.exe` programs run; npm `.cmd` shims become `node.exe` + the script.** (`validate.rs`)
89. **Desktop (UI) limits are dropped with a warning when Spectrum is already inside a job.** (`run.rs`)
90. **`CREATE_NO_WINDOW` instead of 2.8's hidden new console.** A hard-killed worker can leave stale
    ACL entries and its AppContainer profile; the next run cleans what it finds. (`win/process.rs`)

## spectrum-editor syntax (session 2b)

91. **The BibTeX grammar is vendored inside spectrum-editor** (`vendor/`, MIT licence, built by
    `build.rs` + cc) rather than as its own crate. Added to THIRD_PARTY_NOTICES.
92. **A background first parse that finishes after more typing replays those edits** instead of being
    thrown away. (`syntax.rs`)
93. **Scope bars include the `\begin` and `\end` lines** (2.8 drew only the lines between), and depths
    come from the text so they don't jump while the tree reparses. (`scope.rs`)
94. **Outline levels**: `\part` 0 to `\subparagraph` 6; Markdown gets all six levels plus setext headings
    (2.8 had `#`–`####`); LaTeX floats come from the tree, not TexLab. (`outline.rs`)
95. **Outline and folds use a pruned tree walk** (4–13 ms on 20k lines) instead of queries (~50 ms).
96. **Incremental reparse is 0.7 ms**, over the plan's 0.3 ms, still well inside a frame.
97. **`\iff` / `\ifthenelse` aren't folded; a Typst `// TODO` ends at its line.**

## Blueprint second update

98. **Superseded**: 1c's flat file list (decision 4 of 1c, entry 69's file dots) → collapsible folders
    with file-type line icons (session 1f).
99. **The kit's Lucide icons stay as a fallback** for anything the 92 line icons don't cover, so no
    button ever lacks an icon; each use of the fallback is listed in 1f's report.

## spectrum-git (session 8)

100. **Checkpoints stay in 2.8's own `.spectrum/history` format** (manifests, gzipped objects,
     `index.json`), not git: 2.8 never kept checkpoints in git, so existing checkpoints list and
     restore unchanged, and the store works inside sync-app folders. Tested on a hand-made 2.8 project
     with 1.7.0- and 2.8-era checkpoints and a sync-app conflict copy. (`history.rs`)
101. **`.spectrum/settings.json` is committed to GitHub, as in 2.8**: it carries the repo link and
     holds only key *references*, never keys. Checkpoints never include `.spectrum`. (`repo.rs`)
102. **The GitHub token moves into the keystore** (Keychain / DPAPI) under `github`; `github.json`
     keeps only the account. A token 2.8 left in `github.json` is moved on first run. (`github/auth.rs`)
103. **libgit2's own HTTPS is off** (on macOS it needs OpenSSL); a reqwest/rustls transport sends the
     token as a header, never writing it to `.git/config`. Push over real HTTPS is not yet tested
     (fetch is); covered by the hand tests. (`transport.rs`)
104. **A research session changed on both sides keeps this computer's copy.** Templates in the
     settings repo, the 1.10.4 mirror merge base, `computer.json` and pull scheduling are left to
     session 8b.

## spectrum-pdf viewer core (session 4a)

105. **PDFium hashes live in `assets/pdfium.json`**, apart from spectrum-compile's `engines.json`;
     `cargo xtask fetch-pdfium` downloads the pinned build and checks its SHA-256. CI fetches it.
106. **Bitmaps are BGRA**, PDFium's and GPUI's own order, so no per-pixel swizzle. (`engine.rs`)
107. **A PDF is read into memory before opening**, so Windows never sees it locked while the next
     compile writes it. (`engine.rs`)
108. **Reload opens the new file as a new document and swaps once its visible tiles are ready**: no
     white flash, scroll and zoom kept. (`view.rs`)
109. **1024 px tiles, prefetching half a view above and below** (the plan said ±1 page), which bounds
     memory at any zoom; peak measured 127.6 MB of the 128 MB cap. (`layout.rs`)
110. **Keyboard zoom anchors at the middle of the view** (2.8 kept a scroll ratio); wide pages start
     centred. (`view.rs`)
111. **The toolbar has −/+ and a Fit width / Fit page switch** in place of 2.8's fixed list of sizes;
     tooltips come when spectrum-ui wraps the kit's. (`toolbar.rs`)
112. **Measured**: a real 100-page TikZ PDF opens in 3.7 ms and renders a page in 7.4 ms (12.2 ms in
     Dark); the slowest scroll step is 22 ms.

## Shell follow-up: icons, folders, palette pill (session 1f)

113. **Icons are served at `icons/ui/<name>.svg` and `icons/brands/<name>.svg`** (embedded with
     rust-embed, read from disk in debug); `SpectrumIcon` has one variant per file, checked against
     the folder. Lucide stays at `icons/<name>.svg` as the fallback.
114. **Lucide fallbacks in use (since replaced by the user's 11 new line icons)** (none of the 92 fit): disclosure chevrons, Compile's menu chevron and
     progress ring, the palette prompt chevron, new file, new folder, refresh, Move to Bin, generic
     file, Home's grid/list toggles. Worth adding to the icon set later.
115. **Files before folders, sorted by name**, as the mockup shows (2.8 put folders first).
     (`workspace/files.rs`)
116. **Folders start closed; opening a file opens the folders above it**, and a closed folder shows its
     item count. (`workspace.rs`)
117. **Home's pill reads "Search commands…"** since Home's palette has no files. (`home.rs`)
118. **Image files use the apricot Figure tint; only the top-level `diagrams/` folder is green.**
119. **The selected palette row uses the Grammar pastel at 12%**, as in Blueprint 10. (`palette.rs`)

## spectrum-references (session 7)

120. **Lossless `.bib` handling**: an unchanged file is written back byte for byte, and an edit changes
     only its field; 2.8's lenient reader is kept for messy files. (`bib.rs`)
121. **Research has a `Source` trait with 16 adapters** run together: 2.8's eight plus DBLP, Europe PMC,
     INSPIRE-HEP, DOAJ, ERIC, HAL, DataCite/Zenodo and Open Library. The five key sources (NASA ADS,
     CORE, IEEE Xplore, Springer Nature, Scopus) are deferred to 7b. Result ids use SHA-1 so 2.8's
     saved research sessions still match. (`research/`)
122. **The Zotero key is to move into the keystore** (Keychain / DPAPI) like the GitHub token
     (decision 102). This session kept 2.8's `DATA_DIR/zotero.json` (mode 0600) and reads it;
     session 7b moves the key into the keystore on first use and leaves only the account in the file.
123. **No Zotero Web API**, since 2.8 has none; local Zotero only. (`zotero.rs`)
124. **`latex_to_text` is a hand port** rather than 2.8's transpiled pylatexenc; HTML entities cover
     Latin-1 and the common named ones. (`text.rs`)
125. **fancy-regex is added** for 2.8's lookaround patterns. (`Cargo.toml`)
126. **The `.bib` style (BibLaTeX or BibTeX) is detected from the file as 2.8 does**, and the Reference
     Helper card can override it. (`add.rs`)
127. **Deferred to 7b/7c**: notes and PDF download (RS7), citation assistant (RS9), claims ledger
     (RS10), model search and DDGS (WS1), AI review (RV9), and every UI.

## First run, settings migration, proxy, aux sweep (session 1e)

128. **2.8's settings are read from the WebView's own storage, read-only**: on macOS
     `~/Library/WebKit/com.beyond3345.spectrum/WebsiteData/Default/<salt>/<origin>/LocalStorage/
     localstorage.sqlite3` (SQLite WAL, table `ItemTable`, UTF-16LE values, origin
     `http://127.0.0.1:38787`), found on this Mac with all 100 fields; on Windows WebView2's
     `EBWebView\Default\Local Storage\leveldb`, tested only with generated fixtures. The database
     and its `-wal` are copied to a temp folder and the copy is read. (`legacy.rs`)
129. **Migration writes `settings.json` only if it doesn't exist yet**, keeping unknown fields; other
     `spectrum-*` keys go to `legacy-storage.json`; `setup.json` records that it ran. If 2.8's
     storage exists but can't be read, no setup page is shown and the read is retried next start.
130. **No PAC proxy files**: 2.8 never read them. The typed proxy stays in 2.8's `network.json`
     (0600); otherwise reqwest's system-proxy support follows macOS/Windows settings. Every crate
     should build its client with `spectrum_core::net::http_client()` (ai, references and convert
     still to switch). (`net.rs`)
131. **The aux sweep moves a file only when a `.tex` with the same name sits beside it**, reads Git
     tracking straight from `.git/index`, and moves nothing if the index can't be read. (`aux_sweep.rs`)
132. **API keys 2.8 kept outside the keychain are migrated as they are.** (`setup.rs`)
133. **The setup page's Settings buttons show "not in this build yet" until 11a**; Templates… opens
     Home's New project. (`first_run.rs`)

## Engine downloads and system check (session 3e)

134. **Downloaded engines use 2.8's folder layout** (`typst/<version>`, `pandoc/`, `biber/`,
     `tinymist/<version>`), so 2.8's existing downloads are found and reused. Pandoc is always
     fetched again so 3.0.0 moves to 3.14 from 2.8's 3.12.1. (`engines/downloads.rs`)
135. **Archives are unpacked with the system `tar`**, as 2.8 did (it's the one tool here that reads
     Typst's `.tar.xz`); symlinks inside an archive are never followed; files are checked against
     SHA-256 before they're moved into place.
136. **No quarantine handling, as in 2.8** (direct downloads aren't quarantined); universal Mac builds
     are cut down to the arm64 slice.
137. **Each download builds a fresh client from `spectrum_core::net::http_client()`**, so a proxy change
     applies at once.
138. **Any tool whose `--version` fails is reported Broken** (2.8 did this only for Biber and
     Tectonic). (`system_check.rs`)
139. **Deferred**: downloading Biber when a compile needs it (and its PDF notice), the Settings UI (11a),
     and following another caller's download progress.

## Editor element (session 2c)

140. **Spectrum Light's syntax hues are deepened to reach 4.5:1** on the code background; the plan's
     green measured 3.2:1. Dark keeps the plan's values. (`spectrum-theme/src/editor.rs`)
141. **2b's 28 highlight roles fold onto 2.8's six syntax colours** (command, bracket, comment, maths,
     environment, string) plus text, so themes stay calm and 2.8's themes port directly. (`style.rs`)
142. **The shaped-line cache is also keyed by line content**: keyed only by (line, version) as the plan
     says, every keystroke re-shaped the whole screen. Capped at 2,000 entries. (`layout.rs`)
143. **Reparsing is capped at 3 ms on the UI thread and finished in the background**; an unclosed `$`
     or `{` (which re-parses the rest of the file) costs 4.2 ms instead of 52 ms, just over the 4 ms
     target. (`syntax.rs`, `model.rs`)
144. **Folding hides whole lines; fold chevrons appear on hover**; ghost text is laid out inside the
     shaped line; scope bars snap to device pixels so they stay crisp. (`view.rs`, `display.rs`)
145. **Measured (20k lines, release)**: open 14 ms, keystroke 1.4 ms, scroll 0.26 ms (medians).
146. **Moved to 4b**: open an image/binary as a preview, and the other rows that need the editor inside
     the workspace (L10, F24, E20, E22, E23, E32). Deferred: inline diff-hunk rows (6b), drag-scroll
     timer (2d), computing folds off the UI thread.

## Agent engine (session 6c)

147. **The workspace reader checks the opened file handle in-process** (no symlink, hardlink, socket,
     oversize file) instead of a separate sandboxed reader process. (`workspace/reader.rs`)
148. **spectrum-references depends on spectrum-ai** and reference tools reach the agent through
     `ToolHost`, so the agent crate doesn't depend on every tool crate. (`agent.rs`)
149. **Direct mode's before-ai checkpoint skips node_modules, target and TeX build files**, as 3.0.0
     checkpoints do. The agent can still edit them; they just aren't backed up. (`workspace.rs`)
     **Confirmed by the user, 29 Nov.**
150. **The confinement watchdog is a second process in the group**, not 2.8's inherited fd 3.
     (`sandbox/unix.rs`)
151. **MCP server pins hash differently from 2.8**, so each MCP server needs one re-Check after
     upgrading; servers reached by URL aren't isolated (they're remote). (`mcp.rs`)
152. **A token budget per agent run is new and off by default.** `spectrum_git::merge_text` is public
     for the 3-way merge on apply.
153. **Verified live on this Mac**: a confined process can't read `.git`, `.env`, keys, outside files
     or links, or reach local ports; the process tree dies with the run; the host gate allows/denies
     by host and port 443 with an SNI check. All 2.8 escape and tamper cases are ported and pass.
     Deferred: 6e (run store, ToolHost wiring for web search and PDF pictures, outside-tools switch,
     draft previews), 6f (profiles, keep-alive, `.cmd` shims, sign-in wording), 6g (skills copy,
     instruction-file rule, memory).

## First writing loop (session 4b)

154. **The Tools panel sits under both the editor and the PDF**, as 2.8's did. (`workspace/view.rs`)
155. **The SyncTeX pulse follows the sync-highlight setting through theme tokens**, so its default is
     amber (2.8's), not the calm accent. (`jump.rs`)
156. **No tab limit and no Cmd+W to close a tab**, since 2.8 reserves Cmd+W. (`documents.rs`)
157. **Autosave after 1.5 s idle; CRLF files stay CRLF; deleted files are marked, not closed.**
158. **`spectrum <folder>` opens that project**, and `$SPECTRUM_ENGINES` / `$SPECTRUM_DICTIONARIES`
     override where engines and dictionaries are found (for tests and packaging). (`main.rs`)
159. **SyncTeX doesn't pass the Windows ANSI code page yet** (non-ASCII paths on Windows; hand test).
160. **Typst and Markdown jumps match words**, as 2.8 did; Tinymist's exact jump is 4c. Completion and
     hover popovers are not built yet (5c).

## IME, find, smart typing (session 2d)

161. **A backslash in the find box is always literal** outside regex mode; 2.8 read `\t` in `\textbf`
     as a tab. (`search.rs`)
162. **Typing `$` over a selection wraps it in `$…$`** (row C8). (`typing.rs`)
163. **Markdown lists continue on Enter whatever the setting**, as CodeMirror did. (`view/typing.rs`)
164. **Snippet field `${0}` is visited last, and reaching it ends the snippet.** (`snippets.rs`)
165. **The find bar closes with a "Done" pill** (there's no X line icon) and sits outside the editor's
     key context. (`find_bar.rs`)
166. **Maths and figure previews are requested through editor events and rendered by the app**, not
     inside the editor; the renderer itself (and the document's own macros) is 3d.

## LaTeX ↔ Typst converter and Jyutping (session 9a)

167. **tex2typst is ported inside spectrum-convert** because the existing Rust port is GPL; 2,887
     maths cases match 2.8's JS exactly.
168. **`floats` is a public module** so the Insert Figure/Table session (2f) reuses it.
169. **A stored Jyutping setting that fails its checks counts as "none".** (`jyutping/service.rs`)
170. **pandoc's output is normalised to LF; the conversion record keeps 2.8's key order.**
171. **A picture whose LaTeX has errors is marked "not compiled"**; 2.8 kept the PDF TeX produced past
     the errors. The notes say "unknown" where 2.8 printed "null". (`service/compile.rs`, `notes.rs`)
172. **Verified against 2.8 itself**: on the same inputs, output, `notes.md` and `conversion.json` are
     byte-identical to 2.8's apart from version, timestamp and the two differences above.

## Projects Home, folders, templates (session 1d)

173. **Folder symbols use 2.8's Fluent icon set (MIT) on both platforms** (`assets/icons/symbols`).
174. **Folder and tag colours are the toolbar pastels** (full hue in Simple style); "No colour" is the
     Grammar blue. (`home/sidebar.rs`)
175. **Home's view preferences live in `projects-view.json`**, seeded once from 2.8's migrated
     `legacy-storage.json`. (`folders/prefs.rs`)
176. **Sheets (Customise Folder, gallery) are drawn by spectrum-ui's own sheet**, not the kit's.
177. **2.8 bug fixed**: Typst and Markdown main files were dropped from a project's metadata on save.
178. **Typst Universe packages are unpacked by Spectrum itself; template copies skip leftovers and
     links; templates aren't shared across computers.**
179. **Template audit**: simple-document gets the full standard preamble; maths- and electronics-notes
     reorder packages, use an upright d and move siunitx; coding-report's caption gains its full stop;
     report-thesis uses `\unit` on an axis label; slides renames a heading; non-venue LaTeX templates
     align their xurl comments; the three Typst report/notes templates gain alt text; markdown-article
     is set to en-AU, A4, 11 pt, 25 mm. The CV keeps its heading group. `tests/templates.rs` compiles
     all 20 LaTeX and Typst templates offline.
180. **Deferred**: multi-select drag; Save as new template from the working-copy bar; moving pre-2.1
     layouts (P38); open-folder cloud and nested checks; Settings controls (11a); GitHub view (8b).

## Beta packaging (`cargo xtask package-mac`)

181. **Entitlements are `disable-library-validation` only**; 2.8's two JIT entitlements were for Node,
     which 3.0.0 doesn't ship. (`package_mac/plan.rs`)
182. **The version comes from `$SPECTRUM_VERSION` at build time** (`spectrum_app::VERSION`), so a beta
     shows "3.0.0-beta.1" in `--version` and Settings; CFBundleVersion equals the short version.
183. **Bundled fonts are checked against 2.8's `fonts.json` hashes; each DMG gets its own `.sha256`**.
184. **No Developer ID identity is in this Mac's keychain, so betas are signed ad hoc** with the
     hardened runtime (as 2.8 was) and not notarised. 10b adds real signing and notarisation.
185. **Engines in the beta are 2.8's own builds** where they report the manifest's versions.
186. **beta.1 (29 Nov)**: `builds/Spectrum_3.0.0-beta.1_aarch64.dmg`, 172.7 MB, SHA-256
     `18e35741c12689a80b3850f5f755c5ad3dbc8e0e1e1789e4835f7e18b78a9346`. Checked on the mounted DMG:
     /Applications link, `codesign --verify --deep --strict`, arm64-only binaries, no build-folder
     paths in `otool -L`, `--version`, and a launch that found PDFium, engines, dictionaries and
     templates inside the bundle and opened its window. Not hand-tested (per the user, betas wait).

## Sync-safe names (urgent fix, user, 29 Nov)

187. **The sweep's folder is `.spectrum/tex-build`, not `.spectrum/aux`**: `AUX` is a Windows device
     name, so Windows can't create it and OneDrive refuses to sync it even from a Mac. The next sweep
     moves an existing `.spectrum/aux` into `tex-build` (keeping any newer copy already there) and
     removes it, clearing the sync error. (`aux_sweep.rs`)
188. **One name check for the whole app**: `spectrum_core::names::sync_safe` rejects Windows device
     names (CON, PRN, AUX, NUL, COM0–9, LPT0–9, any case, with or without an extension), OneDrive and
     SharePoint names (`.lock`, `desktop.ini`, `~$…`, `_vti_`), `< > : " / \ | ? *` and control
     characters, and leading/trailing spaces or trailing dots. The four separate copies of the
     device check (project, template, import, the app's file actions) now call it.
189. **A test scans every crate's source** for `.spectrum/…` literals and `APP_DIR` joins and runs each
     segment through `sync_safe`, so a reserved internal name fails the gate. The one deliberate
     exception, the legacy `aux` folder the migration reads, is a named constant the scan skips.

## Editor themes, fonts, shortcuts, Vim (session 2e)

190. **All 28 of 2.8's editor themes plus the new Spectrum pair (30)**, each checked against
     `editorThemes.ts` by a test; light/dark picks and the 12 per-role overrides follow 2.8's
     `themeFor` / `chosenColours`; scope bars still follow the chosen theme.
191. **The four mono fonts are unpacked from WOFF to TTF** because DirectWrite won't load WOFF; OFL
     texts in `assets/fonts/`, THIRD_PARTY_NOTICES updated. Font size is clamped to 8–32. (`prefs.rs`)
192. **2d's line commands (E12, E14–E18) were built here** because the shortcut table binds them.
     (`view/lines.rs`)
193. **Shortcut rows bind by action name**; the six whose actions don't exist yet (e.g. Go to line,
     E11) bind once those actions land. (`keymap.rs`)
194. **Vim uses the regex crate's pattern syntax; `:q` / `:wq` close the tab.** Deferred: marks,
     macros, visual block, and `.` replaying text typed through an input method. (`vim/ex.rs`)

## Home grid, folder menu, switcher (user's UX polish)

195. **The title bar's Home button keeps honouring the "Home opens on" setting** (default Home root);
     the switcher's "Go to Home" always goes to the root. (`workspace/view.rs`)
196. **"↑ Up to <parent>" is one parent submenu**, not the whole ancestor chain; its folders open as
     submenus, and "Browse all folders (Home)" covers the root. (`switcher.rs`)

## Assistant (session 6b)

197. **AI edits come back as SEARCH/REPLACE text blocks**, read even mid-stream and placed as
     line-by-line hunks, rather than through a tool loop (the agent workspace, 6c/6e, has tools).
     (`assistant.rs`)
198. **Chat may propose edits** (2.8's chat was read-only); nothing changes until Accept, which is one
     undo step; pending hunks move with the user's own edits.
199. **The "Fix with AI" offer after a failed compile is a card in the panel**, since toasts can't hold
     buttons. (`workspace/assistant.rs`)
200. **Display maths in answers goes LaTeX → Typst → SVG through the bundled Typst** and is cached; a
     formula that can't be converted shows its source. Formulas take their size from the SVG before
     the image loads, so the panel stays scrolled to the bottom while streaming. (`maths.rs`)
201. **⌥/ (autocomplete) and ⌘L (Assistant) come from 2e's shortcut table** via the
     `editor::SuggestCompletion` / `spectrum::ToggleAssistant` actions, so Settings can change them.
202. **A "Before AI changes" checkpoint is saved before an answer's first Accept** (before every
     Accept with checkpointEveryApply); compileAfterApply and offerFixAfterApply follow.
203. **Deferred**: presets (A3), chat history (A7/A15), personas (A8, 6g), the model menu (A9), web
     search (WS4), whole-project translate and side-by-side review (6e), the Logs-row Fix button (3d),
     syntax colour in the new-text hunk rows.

## Compile extras (session 3d)

204. **Maths and figure previews compile with TeX and draw with PDFium** (not KaTeX): no JavaScript
     engine, and the document's own macros work. The preview card uses the PDF pane's paper colour.
     (`workspace/preview.rs`)
205. **Page colour moved into the compile menu**; while it's on, the PDF pane stops tinting pages.
     (`compile_settings.rs`)
206. **Syntax check looks at open files only**, jumps to the first error, then asks. (`compile_settings.rs`)
207. **Scratch builds (previews, checks) write no PDF beside the source.** Kept `.aux` files live in the
     app cache (`<cache>/<project id>/aux-files/`), outside the project.
208. **xjyutping and the CJK fonts are found via an environment variable, the bundle's `Resources`, or
     the repo**; 10b's packaging must bundle them.
209. **Deferred**: Mermaid in Markdown (9e), 2.8's proxy gate for confined Tectonic (the sandbox
     already allows port 443 directly), hover messages and `\ref` completion (5c), the Settings UI (11a).

## Language-server and checker UI (session 5c)

210. **Spectrum's own completions are merged with the language server's in every language**
     (commands, environments, `\end`, labels, citations, files, packages, siunitx units, Typst and
     Markdown items); 2.8 used Tinymist alone for Typst. Fuzzy-ranked with a docs pane. (`completion.rs`)
211. **User snippets appear in the list only on Ctrl-Space**, so typing prose stays quiet.
212. **Popover keys come first in the keystroke interceptor**, ahead of Vim and the shortcut table.
     (`view/modal.rs`)
213. **Popovers are redesigned in the plan's tokens with line icons**. (`view/{completion,language}.rs`)
214. **TexLab's document symbols replace the tree-sitter Outline only when they have at least as many
     headings.** (`workspace/language.rs`)
215. **A project's own words are filtered in the app** rather than added to the speller, because the
     speller is shared across projects. Ignored rules now reach the checks; `.txt` files are checked.
216. **Rename across files puts back already-written closed files if any write fails.** (`rename.rs`)
217. **A compile diagnostic the language server also reports is shown once.**
218. **Deferred**: find references (LS5), a syntax check before compiling (LS7), the rest of LS12,
     Outline across `\input`, a "Before rename" checkpoint, `completionItem/resolve`.

## Insert menu, Insert Figure, Insert Table (session 2f)

219. **The two tools share one overlay panel**: two columns from 900 px wide, stacked below that, so
     nothing clips at the 860×520 minimum window. (`spectrum-app/src/insert.rs`)
220. **The LaTeX Insert menu adds Footnote, Comment and Link** (parity row I1); Algorithm, Code listing
     and Link add their packages before `\begin{document}`, once. (`spectrum-editor/src/insert.rs`)
221. **HEIC images are converted with macOS's `sips`; on Windows they're refused with a message**
     (no built-in converter). WebP, SVG, GIF, BMP and TIFF convert on both; rotated JPEGs are set
     upright. (`insert/images.rs`)
222. **Sub-figure environments aren't separate Outline items.** (`syntax/outline.rs`)
223. **Plan deviations**: reordering images is click out and back in, not drag; table cells are
     single-line fields that scroll instead of wrapping; additions beyond the mockups (designed in
     Blueprint 13's style): grid column chips, a "letter the images" tick, a caption per image,
     −Row/−Col, Merge down, Unmerge, a None preset, and the table float/placement box.
224. **Deferred**: keyboard buttons for table rules (I16) and the "changed from preset" note; Draw a
     diagram… and Jyutping… in the Insert menu say "not in this build" until 9b; the to-do store (11c).

## Research, references, Zotero and the citation switcher (session 7b)

225. **Source key references live in settings (`researchSourceKeys`), the keys in the keystore**
     (Keychain / DPAPI). The five key sources (NASA ADS, CORE v3, IEEE Xplore, Springer Nature,
     Scopus) stay off until a key is set. (`spectrum-references/src/research/keys.rs`)
226. **The citation switcher's BibTeX mode is always natbib; MLA has no BibTeX style**, so switching
     a BibTeX project to MLA says so and offers biblatex. One table holds all nine standards.
     (`style_switch.rs`)
227. **The Zotero key moves into the keystore as `zotero` on first read**; `zotero.json` keeps only
     `serverId`. A 2.8 key migrates without the user re-entering it.
228. **Plan deviations**: the question box, filters, sessions and workflows were added in the plan's
     style; the Research tab wraps at 200 px; "of 18" counts sources without Web, Zotero and .bib;
     "Pin in Settings" opens + Sources until the Settings window (11a) lands; Blueprint 6B stacks
     below ~480 px, its fields sit behind "Edit fields", and the standard ▾ shows what each writes.
229. **Deferred**: Draft related work, Verify claims and Deep research (tasks built, they need the
     agent, 6e), `record_claim`, note and PDF download, Zotero `\cite` completion (editor), Zotero
     sync on save/open/focus, claim → to-do (11c), the card edition menu.

## Settings window (session 11a)

230. **Settings opens as a full-window overlay over the current screen, not a separate OS window**,
     so the workspace and its state stay where they are underneath. It opens from the sidebar rows,
     the palette and Cmd/Ctrl+, and closes with Escape. (`spectrum-app/src/shell.rs`)
231. **2.8's accent value `system` maps to Calm Slate.** (`spectrum-theme/src/accent.rs`)
232. **Provider marks are a line icon on a pastel tile; 3.0.0 ships no brand logos.**
     (`settings/providers_view.rs`)
233. **Window vibrancy tints the canvas alpha** (Mica on Windows, vibrancy on macOS); Clarity is its
     own row. (`settings/apply.rs`)
234. **The theme is read in `main.rs` before the first window opens**, and the palette's appearance
     commands now save to settings.
235. **Plan deviations**: segmented controls in place of the mockup's text tags; Clarity as its own
     row; available providers as rows, not cards; the help text for marks doesn't show asset paths.
236. **Deferred**: agent cards (6f), skills (6g), LanguageTool and dictionary downloads (5d), file
     associations (10a), computer name and Sync now (8b); Test connection, Ollama refresh, model
     search, price currencies, the project-override marker.

## Windows paths for agents (CI fix, 29 Nov)

237. **An agent's working folder is canonical without Windows' `\\?\` prefix**
     (`spectrum_core::paths::real_path`). Under the prefix `/` isn't a separator, so an ACP agent that
     joined paths with `/` had every file write refused, and its file links came out mixed
     (`file:///w/copy\sec/intro.tex`). CI's Windows tests found it; `check-windows` lints only, so
     Windows test runs still come from CI.

## Blueprint 14: verified self-updater (user, 29 Nov)

238. **The check still runs at startup and every 6 hours, retrying failures after 30 minutes.**
     Blueprint 14 says "24 h check", but a day-long cache is what hid 2.8.1's release (entry 45). Its
     24 h becomes the Home banner's "Later" reminder.
239. **The version comes from the `releases/latest` redirect as before; only then is that release's
     `latest.json` and `.sig` fetched.** No GitHub API calls and nothing about the user is sent. A
     release without a valid signed manifest still gets the notice, with only the release page.
240. **The release key pair was set up on 29 Nov at the user's request.** Its Ed25519 seed is in the
     maintainer's Keychain ("Spectrum update signing key") and in the `SPECTRUM_UPDATE_KEY` GitHub
     Actions secret, nowhere else. The public key is `spectrum-native/assets/update-key.pub`, and the
     app compiles it in. `cargo xtask sign-manifest latest.json` signs (and refuses a seed that doesn't
     match the committed public key); `cargo xtask update-key public` prints the public key. To change
     keys, ship the new public key in an update signed with the old one.
241. **The macOS swap replaces the bundle the app is running from, wherever it is**, not a hard-coded
     `/Applications/Spectrum.app`; if that folder can't be written, it opens the downloaded DMG.
242. **The self-updater is its own session, 10e (Fable)**: signature checks and swapping a running
     app are where a mistake costs users their install. 10a keeps the notice (U1–U7).

## Document insights (session 11d)

243. **Insights opens in the PDF pane's place**, from the toolbar's Insights button or the palette
     (`ToggleInsights`), so the editor keeps its width. (`spectrum-app/src/workspace/insights.rs`)
244. **Unused and duplicate labels, missing citations and references to no label come from the
     syntax tree, not TexLab**, so they work without TexLab and cover closed files.
     (`insights/scan.rs`)
245. **Figures and Tables list captioned floats only** (as LaTeX numbers them), from the outline.
     Read time is 230 words a minute; section bars count with the spell checker's prose mask.
     Counting runs off the UI thread: texcount with a 20 s limit (stdin when the path isn't ASCII,
     for Windows), Tinymist's word count for Typst (`LspEvent::TypstWords`), prose words for Markdown.
246. **Plan deviations**: added in Blueprint 8's style: the tab row (scrolls under a fade), a second
     tile row, Words detail, submission metadata with Copy, the footer; the to-do tag reads "N open"
     with the to-do icon so the header fits at 240 px; tiles go 2×2 in a narrow pane.
247. **Deferred**: a Pages tile (2.8 showed the PDF's page count); a time limit on `typst eval`.

## Plan conformance audit and no-clipping sweep (session 11f)

248. **Title bars shrink in a fixed order at narrow widths**: file name, project name, then the
     palette pill (300 → 120 px). Compile and the window controls never clip.
     (`spectrum_ui::title_bar_row`)
249. **Popover selected rows use the palette's calm blue, not the user's accent**, so completion,
     hover and the fix menu read the same in every accent. The fix menu opens above the word when it
     can't fit below. The Assistant panel is capped at 62% of the column height.
250. **The Assistant header shows effort ("Default / Fast / Med…") and the chat's running cost.**
251. **Plan deviations, per screen** (everything else now matches its mockup):
     - Workspace (BP1): the toolbar has no fill at rest (decision 80); the Home, sidebar and view
       buttons, tab strip and Files header stay; added a Main tag; the Settings version is mono.
     - Home (BP4): the user's header and grid are kept (decision "Home grid…"); rose active row.
     - Assistant (BP5): tabs are Assistant / References Helper, in the panel's own header; edits stay
       inline in the editor as hunks rather than cards in the thread.
     - Tools/Logs (BP7): Review, Versions and GitHub bodies belong to 7c and 8b; the compile summary
       and filter pills were added.
     - Palette (BP10): a 580 px dialog; section words sit beside shortcuts.
     - First run (BP11): line icons for Providers and Agents; no version in the title bar.
     - Editor popovers: bold matches, calm-blue selection, sage/coral Accept/Reject.
252. **Deferred**: the PDF pane's audit (its empty/error message doesn't wrap, `spectrum-pdf/src/view.rs`)
     waits for 4c to merge; the Local Agents tab and tool-call rows wait for 6e/6c.

## PDF extras (session 4c)

253. **Typst Live shows Tinymist's `exportPdf` of the unsaved text in the PDF pane** (written to
     `<cache>/live`), not a web view: 3.0.0 has no WebView, and the PDF pane already draws, finds and
     syncs. When Live can't show, it says why and offers "Back to the PDF".
     (`spectrum-app/src/workspace/pdf_extras.rs`, `checks.rs`)
254. **Find in the PDF scans letters itself** so a match can cross a line break.
     (`spectrum-pdf/src/text.rs`)
255. **Per-project view memory lives in `<cache>/view.json`**: each document's page, the sidebar, view,
     Outline, zoom, PDF sidebar and tab, and two-page. Download goes to Downloads with Finder-style
     names ("Thesis v1.2 2.pdf"). The PDF follows the open file, `% !TEX root` included.
256. **`PdfPanel` has an accessory slot** for the app's own bar items (Live, preview, Insights).
     (`spectrum-pdf/src/view.rs`)
257. **Plan deviations**: Blueprint 1's text-only "Page / % / Fit" line is a calm control bar with the
     sidebar switch, page box and ··· added; zoom (under 360 px) and fit (under 520 px) move into ···;
     Live and the Markdown preview get a wrapping bar.
258. **Deferred / partial**: the split width isn't kept (L13); a link into another document opens the
     first `\externaldocument`'s PDF, because PDFium doesn't name the target file (PDF6); Mermaid
     shows `.spectrum/mermaid/<sha1>.png` when present, else its code, until the 9e renderer, and
     inline maths in the Markdown preview is styled text (PDF22). Live was checked against Tinymist
     0.15.10 by hand-run script, not an automated test.

## Personas, skills and project memory (session 6g)

259. **Personas, skills, memory and instruction-file approvals keep 2.8's files and folders**, so
     upgraders keep theirs; approvals are keyed by the file's content, so an edit asks again (an edit
     saved in Spectrum's own editor counts as approval). The 19 bundled skills are seeded with their
     licences. (`spectrum-ai/src/{personas,skills,memory,instructions}.rs`)
260. **Copying skills into an agent's private home runs in-process with link checks**; skill ids also
     pass `sync_safe`, so a skill named `con` is refused. New skill stamps re-copy each skill once
     after an upgrade. (`skills/share.rs`, `skills.rs`)
261. **Sharing with other agents uses junctions (`mklink /J`) on Windows** and symlinks on macOS, only
     into folders that already exist (`~/.agents/skills`, `~/.claude/skills`); turning it off removes
     them. (`skills/share.rs`)
262. **The Assistant gets `/` skills too** (2.8 had them in the agent only): every Assistant request
     carries the chosen persona and the approved notes.
263. **Plan deviations**: skill cards follow Blueprint 12's provider cards, with a switch in the status
     chip's place; a chip row (persona, AGENTS.md, skill) sits above the message box, which
     Blueprint 5 doesn't show; the `/` menu floats over the thread, four rows high, then scrolls;
     Project instructions (memory, Allow / Leave out) is a new sheet in the plan's style.
264. **Deferred**: the import-refine skill offer (IM11) and the Agent panel's own chips wait for 6e;
     6e/6f still have to call `Instructions::withheld` and `sync_agent_skills`; sending the persona to
     local agents (AG45) is 6f's; a persona per saved chat (A8) waits for saved chats (A7).

## Review and preflight (session 7c)

265. **The checks live in spectrum-references' existing `review` module**, not a new preflight module;
     PDF facts come from a new read-only `PdfEngine::facts` in spectrum-pdf.
266. **PDF checks compile first only when the PDF is stale; with nothing compiled the row says
     "Compile first"**, never reading an old log. "Source changed" tracks edits made in Spectrum only.
267. **Fix with AI opens the file at the line, then sends the issue to the Assistant**; Send to agent
     also goes to the Assistant until the agent workspace (6e) lands. (`workspace/review.rs`)
268. **Plan deviations**: Blueprint 7 shows three combined rows; Review has seven (five check groups,
     Verify citations, AI review) in its row style, with its sage, ochre and rose status colours; the
     Tools panel stays 210 px and scrolls.
269. **Deferred / partial**: alt text inside a tagged PDF isn't read (pdfium-render has no safe API for
     it), so images are checked in the source (`alt=`) and the panel says so (RV6); Send to agent
     (RV12) waits for 6e.

## Languages and the grammar panel (session 5d)

270. **Dictionaries and LanguageTool download through 3e's machinery** (pinned SHA-256, self-test,
     Cancel); the catalogue has 90 languages. LanguageTool runs on this computer only, starts for a
     check and stops after 10 idle minutes; its client never uses a proxy. (`spectrum-checkers`)
271. **"Ignore rule" works for Harper and LanguageTool alike**: Harper's rules go in the project's
     ignored rules, LanguageTool's in 2.8's `languageToolIgnored` key. If LanguageTool can't check
     English, Harper does and the panel says so. (`workspace/grammar.rs`, `grammar.rs`)
272. **A project's own language list lives in `.spectrum/settings.json`** (2.8's place), so it travels
     with the project.
273. **Plan deviations**: no blueprint draws the grammar panel; it follows Blueprint 8's Insights
     layout (title row, issue cards, notes, a footer with Style suggestions and Serial comma). The
     Languages rows follow Blueprint 3's flat rows and segmented controls.

## To-dos, PDF notes and PDF text selection (session 11c)

274. **To-dos and notes keep 2.8's on-disk formats exactly** (`.spectrum/todos/<id>.json`,
     `.spectrum/notes/<id>.json`, `todoGroups` in project settings, unknown fields kept, whole numbers
     without `.0`), in a store in spectrum-core that Insights now reads. Group colour distance is
     counted in steps round the colour wheel. (`spectrum-core/src/todos.rs`, `todos/hues.rs`)
275. **In the PDF, a plain double-click stays the SyncTeX jump, so selecting a word is
     Option/Alt-double-click**; drag selects, triple-click selects a line, ⌘C/Ctrl+C and right-click
     Copy, Select all on a page (PDF25). (`spectrum-pdf/src/view/marks.rs`)
276. **Each to-do row's actions sit in one ··· menu** so a row fits the 200 px sidebar.
     (`todos/row.rs`)
277. **Plan deviations**: Blueprint 8 draws only the Insights card; the To-dos tab follows its language
     (coloured dots, mono place tags, calm pastels); a clamped note ends in an ellipsis.
278. **Deferred**: Send to agent on a to-do (TD14) and saving open steps as to-dos (AG26) are 6e's; the
     research and chats parts of DK7.

## Diagram Composer window and studio frame (session 9b)

279. **Each diagram opens in a Composer window of its own**, found again by its file (a second open
     focuses it), from Insert › Draw a diagram…, the toolbar's Diagram, the palette and the file
     tree's Edit diagram (files ending with a drawing, and `.mmd`). 2.8 diagram files round-trip byte
     for byte; hand-edited ones open in Code; nothing is saved unless it changed. (`view/saving.rs`)
280. **Studios plug in through the `Studio` trait**, with Text fields for figure names and letters
     (editable, defaults from the course notes) and siunitx Value fields; a studio not built yet opens
     its diagrams as code, keeping the last line. (`spectrum-diagram/API.md`, `session.rs`)
281. **The preview compiles with the project's engine, trust and Typst as they were when the window
     opened**; latexmk becomes auto there. (`workspace/composer.rs`)
282. **Plan deviations**: the header adds Undo/Redo and a More menu, and Compile/Save fold into it below
     1060 px; the preview opens unfolded; the gallery, banners and Code tab are designed in the plan's
     language; the canvas stays white in dark theme unless Dark canvas is on. 2.8's composer had no
     rename (DC10), so 3.0.0 has none either.
283. **Deferred**: Mermaid preview, export and insert wait for 9e's renderer; `forPhysics` on insert is
     ported but not wired; Fix with AI in the preview.

## OS integration and the update notice (session 10a)

284. **The update check follows the plan's "Update notifier" rules** (`spectrum-core::update`): a HEAD
     request to releases/latest without following the redirect, an answer kept 6 h, a failure
     retried after 30 min and never read as "no update", semver with betas told only of betas.
285. **The pill opens a small menu** (Open the release page / Not now); Not now hides that version;
     the Home banner's Later hides it for 24 h. Until 10e the banner says "Release page ↗" rather than
     "Update" and leaves out "Verified release (42 MB)", which needs 10e's signed manifest.
     (`spectrum-app/src/update.rs`)
286. **Single instance**: a socket in the data folder on macOS; on Windows a named pipe whose first
     instance is the lock. Files from Finder, Explorer or the command line open in their project.
     Window state is kept per display.
287. **Quit and window close write every dirty editor, Composer windows included**, and say "Changes
     weren't saved" if one fails; leaving a project writes changed files first and stays if a write
     fails. (`shell/os.rs`)
288. **P37 (stale window guard) isn't needed without a local server; the splash (OS9) is replaced by
     the window opening in theme colours.** On Windows, Settings › Opening files shows each kind's
     state with 2.8's steps, and Spectrum registers under Open with in HKCU. (`default_apps.rs`)
289. **Deferred**: the Update sheet, verified download and "Update" button (10e); no headless test of
     the quit flush.

## Agent workspace (session 6e)

290. **The agent panel opens in the PDF pane's place** from the Agent button, whose dot shows running,
     waiting or changes to review; threads live in 2.8's chat files, so old Edit chats carry on.
     (`spectrum-app/src/agent.rs`, `workspace/agent.rs`)
291. **The Spectrum agent works on drafts, not an isolated copy**, so `Instructions::withheld` and
     `sync_agent_skills` apply to local agents (6f) only.
292. **Applying a review saves one "Before AI changes" checkpoint per sitting**, changes open files in
     the editor, sends deletions to the Bin, and closes its changes only after the write succeeds.
     Overlaps offer Keep mine / Use the agent's / Take both / Edit; line endings are their own row.
293. **Costs show in US dollars only; Review's Fix with AI still goes to the Assistant.** spectrum-pdf
     gains a "Send page to agent" page-menu item (`PdfPanelEvent::SendToAgent`).
294. **Plan deviations**: the header puts status and controls on a second row when narrow; the chip
     rows above the message box aren't in Blueprint 5; the Local agents tab is a frame until 6f.
295. **Deferred** (to the parity sweep, 11g): PDF before/after on copies (AG24), pasting pictures
     (AG10), the model list with keys 1–9 (AG3), Send to agent from the PDF Notes list (AG29), the
     steer queue surviving a reload (AG15), the import-refine offer (IM11).

## Windows sandbox fixes (CI, 30 Nov)

296. **An AppContainer program always gets a `LOCALAPPDATA` (and `TEMP`) in the container's per-run
     folder**; without it process creation failed with error 203. (`spectrum-win-sandbox`)
297. **Capability SIDs (`S-1-15-…`) go in the restricting list under the null authority**, same numbers
     and same grants, because Windows refuses them there as they are (error 87).
298. **The restricted token's default access list includes the user, as Chromium's does**, so a
     program can open what it creates itself (under an administrator it crashed with 0xC0000142).
     It covers only objects the program creates.
299. **After a run, write grants have their low integrity labels removed in both tiers**; writing
     "medium" labels instead broke the next AppContainer run (error 1314).
300. **Open: Node's `spawn` with pipes fails (EPERM) in the restricted tier**, which Node-based local
     agents use. Putting the user in the restricting list mends it but would open all the user's
     files to reading, so it was not done. Follow-up: make the program's own pipes accessible through
     the token's default access list (a per-run restricting SID), keeping files closed.

## GitHub sync (session 8b)

301. **Research sessions merge by search through a hook** (`ProjectSync.research_merge`, which the app
     fills with spectrum-references' `merge_results`): spectrum-git can't depend on references
     without a dependency cycle through spectrum-ai.
302. **Case-only renames are found by listing folders at commit**: libgit2 honours `core.ignorecase`,
     which 2.8's isomorphic-git didn't. A conflicted copy with GitHub's exact bytes already beside
     the file isn't made again, so an interrupted pull never doubles them.
303. **Settings follow by key, compared as this build stores them** (17 and 17.0 are the same);
     `editorKeymap` now follows, which 2.8's secret check had dropped. To-dos and PDF notes reload
     after a pull. A 1.10.4 mirror record is Link's base and is put aside on Get from GitHub.
304. **One sync task per project** (pull on open, back up after typing rests and on leaving, commit on
     quit and push next start, retry after 2 minutes); the computer name lives in
     `DATA_DIR/computer.json`. (`spectrum-app/src/github.rs`, `spectrum-git/src/computer.rs`)
305. **Deferred**: the user's own templates in the settings repository (entry 178; template code is
     1d's).

## Node-based local agents on Windows (user's decision, 30 Nov)

306. **On Windows, external Node-based local CLIs (Claude Code, Codex, Gemini CLI …) run without the
     sandbox, with a clear notice saying why; Spectrum's own agent and the compilers stay fully
     sandboxed.** Confirmed cause: `CreateNamedPipe` with no security attributes builds its own
     access list (ntdll `RtlDefaultNpAcl`: SYSTEM, Administrators and the token owner full) and never
     reads the token's default DACL, and libuv opens the client end for writing, so only a
     full-control entry serves; every such identity is on all of a profile's files. No token-only fix
     exists without opening the user's files, so the token is not weakened. A patched
     `CreateNamedPipe` inside Node (a shipped native addon) or a dedicated local account were the
     alternatives; the user chose this option. The hardened escape tests now model a real profile
     folder (user, SYSTEM, Administrators), so any token that could read it fails.
     (`spectrum-win-sandbox/API.md`, `src/win/token.rs`, `tests/escape.rs`)

## Local agents and adapters (session 6f)

307. **On Windows, Node-based agents (npm shims and adapters Spectrum installed) run as
     `WindowsTier::Unconfined`**: a direct child with no console window, ended with `taskkill /T`,
     and a notice on the card, in the Local agents tab and at first start (decision 306). Native
     agents stay in the AppContainer; the sandbox token is unchanged; macOS confines all of them.
     Codex, Claude, Pi and ZCode are offered on Windows again. (`sandbox.rs`, `sandbox/windows.rs`,
     `agents/launch.rs`)
308. **Adapters install with the bundled npm (`npm ci --ignore-scripts`) from the pinned lockfiles**
     and are checked against them; "Update needed" names both versions. Node is the bundled one when
     present, else the system's. (`agents/adapter.rs`)
309. **Agent keys live in the key store as `agent:<id>`**; 2.8's plain keys move there the first time
     agents are listed. Personas go in the agent's system prompt, or the first message when it takes
     none; 6g's `withheld` and `sync_agent_skills` run before each session.
310. **Plan deviations**: the sandbox status is a Settings row, not a header pill; the card subtitle
     reads "ACP adapter / Native ACP · support" with 2.8's status line beneath.
311. **Deferred** (to the 11g-2 sweep): local sessions history (AG31), hunk-by-hunk review of a local
     agent's changes (Apply all only for now), form questions with fields (Decline/Cancel only), the
     5-minute keep-alive between turns (AG34).

## Verified self-updater (session 10e)

312. **`latest.json` is checked with Ed25519 `verify_strict` against the compiled-in key before its
     JSON is read**, and is fetched only once `check()` knows a newer version exists. It refuses
     downgrades, a beta offered to a stable install, non-HTTPS URLs and hosts other than GitHub.
     (`spectrum-core/src/update*`)
313. **Downloads resume**: Cancel keeps the `.part` file so a retry continues; it's deleted only on a
     SHA-256 mismatch or when it grows past the manifest's size.
314. **On macOS the helper is Spectrum's own executable run with `--apply-update`**: after open files
     are flushed and the app quits, it swaps the bundle with rollback. Archive entries outside
     `Spectrum.app`, and any path through a symlink, are refused. A copy that can't update itself
     (from the DMG, translocated, or in a read-only folder) offers the Release page instead. On
     Windows it hands over to setup with `--update --pid N --silent`.
315. **The Update sheet replaces "Not now" with "Skip <version>"**, and its progress fill is Calm
     Slate. (`spectrum-app/src/update*`)
316. **Deferred**: the plan's right-hand column of mechanism notes on the sheet; U12 (Windows
     self-update) stays partial until 10c's installer is merged and tested.

## Mac packaging (session 10b, built by Codex, merged 30 Nov)

317. **`cargo xtask package-mac` emits the DMG, the updater tarball (`Spectrum_<v>_aarch64.app.tar.gz`,
     `Spectrum.app` at its root), SHA-256 sidecars and an unsigned `latest.mac.json`; a seventh probe
     checks the archive's tree, executable, version, associations, icon and notices.**
     `cargo xtask make-manifest` builds Blueprint 14's `latest.json`; the tag workflow packages both
     platforms, signs the combined manifest with `SPECTRUM_UPDATE_KEY`, writes checksums and ships the
     pinned TexLab source.
318. **Deferred**: a custom Finder window layout for the DMG (Finder defaults for now; a layout needs
     Finder automation or a separate .DS_Store tool).

## Windows installer (session 10c, built by Codex, merged 30 Nov)

319. **`spectrum-win-setup` verifies the payload before decoding it, stages before changing the
     install, and backs up replaced files and 2.8's leftovers so any failure rolls back**; the install
     inventory keeps uninstall to Spectrum's own files. (`payload.rs`, `win_os/files.rs`, `migrate.rs`)
320. **File types: Spectrum becomes the default only for extensions nobody has claimed, and is offered
     under Open with for all listed ones**; other apps' defaults are kept. (`win_os/registry.rs`)
321. **The setup stub is lean Win32 with a static CRT**; `embed-resource` compiles its icon and
     manifest under cargo-xwin. `cargo xtask package-windows` assembles the release, including the x64
     Visual C++ runtime (set `SPECTRUM_VCRUNTIME140` on macOS). (`ui.rs`, `build.rs`, `package_win.rs`)
322. **The installer UI was previewed and approved by the user.** Native Windows runs (lifecycle and
     rollback, DPI, Explorer/Registry, 2.8 migration, locked-process timeout, update) are hand tests.

## Windows CI fixes (30 Nov evening)

323. **"Trust this project" knows a folder by its identity on the disk on Windows too**: volume serial
     and file index (`spectrum_core::paths::disk_identity`, via `GetFileInformationByHandle`), as
     Node's `fs.stat` gave 2.8, with the creation time. Before, Windows used the creation time alone,
     and NTFS "tunnelling" gives a same-named folder made within 15 seconds the old one's creation
     time, so a folder swapped into a trusted project's place could inherit its trust. The macOS
     format (`dev:ino:birthtimeNs`) is unchanged. (`spectrum-compile/src/trust.rs`)
324. **Uninstall removes Spectrum's shortcuts before its files**: telling Spectrum's shortcut from
     another app's compares resolved paths, and a deleted target can't be resolved, so the Start Menu
     and desktop shortcuts were left behind. (`spectrum-win-setup/src/win_os.rs`)

## Parity sweep 11g-3: shell, Home, core, git, convert

325. **Built in the sweep**: the Checkpoints panel and compare sheet (V2, V3, V7, V8), compile
     checkpoints and the pre-2.1 compile migration (V5, V6, CE36, CE52), CP3, sidebar text search on
     `project::search` (F17, F18), the Convert sheet (P29, LT1, LT4), the Jyutping sheet (I25, I27,
     I28, I30, L9) and Home multi-select (P11). The toolbar's last "isn't in this build yet" path is
     gone. 28 rows were already built and marked from evidence.
326. **Home multi-select is 2.8's own set** (⌘/Ctrl-click toggles, ⇧-click selects a run, Escape
     clears, ⌘A selects all; Move to folder… and dragging carry the selection), not a bulk
     archive/delete 2.8 never had. No Space or arrow-key selection: Home's tiles can't take keyboard
     focus in 3.0. (`home/select.rs`)
327. **Sheets are limited by the window's height as well as 640 px**, so at 860 × 520 a tall sheet
     (Jyutping) scrolls its body instead of pushing Done off the window. (`spectrum-ui/src/sheet.rs`)
328. **Search results show each match as one highlighted line**; the compare sheet uses unified rows.
     V4's "before changing template" checkpoint isn't built, because Change template was removed
     from 3.0.0 by the user.
329. **Left partial** (none was in this round's list): the split width per project (L5), Save as
     template… in the editor's project menu (P30), drag-reorder in the file tree (F7), dropping
     files from Finder/Explorer onto the tree (F8), Jyutping completion and right-click wrap in the
     editor (I32), and the proxy in ai/references/convert plus PAC files (FR3).

## Parity sweep 11g-1: editor and compile

330. **Built in the sweep: 37 rows** (78 more verified already built), finishing with the Markdown
     preview's inline maths and Mermaid (PDF22), C21 and CE46; DC8 and CE50 verified.
331. **Mermaid in Markdown uses 9e's Mermaid CLI renderer** (`spectrum_diagram::studios::graphs::mermaid::draw_png`):
     before a Markdown compile, blocks with no saved picture are drawn into
     `.spectrum/mermaid/<sha1>.png`; a block that can't be drawn gets a warning at its line. The live
     preview draws the same pictures or says why it can't. In dark mode the preview shows the saved
     light picture (2.8 drew a dark one). (`workspace/compile.rs`, `md_preview.rs`)
332. **The editor's right-click Jyutping wrap is `jyutping_wrap_selection`** (one undo step, 2.8's
     cursor), beside the Jyutping sheet's wrap from 11g-3.
333. **Left partial**: PDF7, Tinymist's exact jumps, needs a WebSocket client crate (not in
     Cargo.lock; the user's call) and `window/showDocument` in spectrum-lsp; PDF6 waits on
     pdfium-render naming a link's target file. CE46's Word half went with Export to Word (removed by
     the user, 29 Nov).

## Parity sweep 11g-2: AI and research

334. **Built in the sweep: 22 rows** (8 more verified already built): pasting pictures into the agent
     (AG10), the model list with keys 1–9 (AG3), S0d, Send to agent from PDF notes (AG29), MCP Check
     (AG47), the steer queue surviving a reload (AG15), research tasks handed to the agent (RS9), PDF
     before/after on copies (AG24), A3, the keep-alive between turns (AG34), local sessions history
     (AG31), R8, RS7, Z5, provider Test connection (S-PV2, S-PV3), A9, A15, A2, A5, D5, AG33. The
     research panel's old "agent isn't in this build" notice is gone.
335. **One MCP Check**: main's `settings/mcp_check.rs` now calls `McpServers::check` (another tool had
     built a second probe). `Request.model` lets each chat keep its own model;
     `spectrum_compile::python_program` is public so DDGS web search can find Python; Zotero sync
     returns early without `zotero.json`, so window focus never reads the keystore.
336. **Plan deviations**: Translate › Whole project, Logs › Fix with AI and Continue in agent hand the
     work to the Spectrum agent (2.8 ran them in the Assistant).
337. **Left partial, with reasons**: chat search in History (A7: the kit's menu has no search box);
     the bibliography and literature tools for local agents (AG38: needs a tools host linking
     spectrum-references, a crate-graph change); the model's own web search (WS1, per entry 53; DDGS
     is built); `record_claim` (RS10: needs a Rust claims writer); 3-way merge on apply and the
     recovery-journal UI (AG32); settings pieces S-AG4 and AG48–50; IM11 (no import feature in
     3.0.0); RV6 (pdfium has no structure tree); AG53 (by decision 306). Not reached: WS2, WS3, Z4,
     Z7, A4, A8, AG5, AG11, AG39.

## Final parity: Files tree and templates (fin-a)

338. **F7: drag a Files row onto a folder to move it in, or onto a file to place it before that
     file**; the order is saved in `project.json`'s `fileOrder` in 2.8's format, and renames keep a
     file's place. Every move saves open files, then goes through `file_ops::rename`, so references
     are rewritten after the checkpoint (F15). Ordered names come first, then 3.0's files-first
     default. Drop hints: an accent ring round a folder, a 2 px accent line above a file, as in the
     To-dos tab. (`workspace/tree_drag.rs`, `workspace/files.rs`)
339. **F8: files dropped from Finder/Explorer are copied in and never overwrite**: a clash becomes
     `name-2` (2.8 asked whether to replace). Nested names that Windows or sync apps can't hold are
     refused. (`file_ops.rs`)
340. **P30: one Save as template sheet (name, section, description) for Home, the editor's project
     menu and T4**, replacing T4's name-only prompt as in 2.8; it refreshes the template store before
     listing sections. (`save_template.rs`)
341. **Known, as in 2.8**: moving the main file doesn't update `mainFile`.

## Final parity: completion, syntax check, Zotero (fin-c)

342. **Z4: three letters inside a `\cite`-style command's braces search the Zotero library 250 ms
     after the last letter (20 items), when Settings › Zotero's completion switch is on (S-ZO1).**
     Keys the project's `.bib` already has are left out; Zotero items rank under the project's own
     keys and carry the Zotero mark on each row (2.8 used a "Zotero" heading). Picking one adds its
     entry to the `.bib` and uses the `.bib`'s key if it differs. (`workspace/library.rs`,
     `view/completion.rs`)
343. **I32: 2.8's completion table already lists the xjyutping commands and `jyutpingscope`; they
     show once the document loads the package**, as in 2.8 (test added).
344. **Z7: the GitHub hub counts pulls, syncs and links waiting or running, and both Zotero sync
     paths pass it**, so the other computer shows "Waiting for Zotero to sync"; a merged pull runs the
     Zotero sync again.
345. **LS7: the syntax check before compiling reads the document and the `.tex` files it pulls in,
     off the UI thread, with open files as typed.** It pairs braces and `\begin`/`\end` (at the same
     brace depth, nothing after `\end{document}`) and uses the syntax tree only to skip comments,
     `\iffalse … \fi` and code environments, since tree-sitter can't say where a brace is missing.
     This replaces entry 206 (open files only, from TexLab); TexLab's `lsp_errors` aren't used for it
     any more. A 460 px sheet lists the mistakes: a row goes to its line, Cancel goes to the first,
     Compile anyway compiles; its list scrolls at 860 × 520. (`spectrum-editor/src/syntax/problems.rs`,
     `workspace/syntax_check.rs`)

## Final parity: proxy everywhere and AI tidying (fin-b)

346. **FR3: spectrum-ai (model calls, models.dev prices, MCP servers by URL) and spectrum-references
     (every source, Zotero, DOI/Crossref, downloads) go through the proxy.** spectrum-convert has no
     client of its own (pandoc downloads go through spectrum-compile, already proxied; tidying through
     spectrum-ai). PAC files aren't read, as in 2.8. `net::SharedClient` rebuilds a kept client when
     the proxy changes, so a client made before proxy discovery finished, or kept while the proxy
     changed in Settings, never connects directly. (`spectrum-core/src/net.rs`; `tests/proxy.rs` in
     both crates)
347. **LT3: AI tidying of a converted project (2.8's checks 1–8 and run limits), off by default and
     marked Experimental, shown only when the quick model is set up.** Its edits stay out of the new
     project until accepted in "Review the AI's edits…" (Accept/Reject per change, Accept all/Reject
     all, on `agent::hunks`); 2.8 wrote them in and let Reject restore them. The first accept saves a
     "Before AI tidying" checkpoint; TODO comments and notes are written at once. Closing the sheet
     while tidying drops the edits and says so. (`spectrum-convert/src/tidy*.rs`, `spectrum-app/src/convert.rs`)

## Final parity: History search, Use from another agent, Settings › MCP (fin-d)

348. **A7: History is a popover with a search field** (the kit's menu has none): the References mark,
     per-chat × Delete with a confirm, New chat when empty. New `spectrum_ui::popover_button`.
349. **AG39: "Use from another agent" offers this project's tools to Claude Code (or any MCP client)
     through a small hand-written HTTP/1.1 server** (no new crates): it listens on 127.0.0.1 only, checks
     the Host header (DNS rebinding), refuses any browser request (`Origin`/`Sec-Fetch-Site`), caps the
     request head and body, and needs a 32-byte bearer secret (`spectrum_core::secret()`, compared in
     constant time) that is new each time it's switched on and ends when Spectrum quits. The card sits
     inline in the Local agents tab. (`spectrum-ai/src/mcp/outside.rs`, `agent/outside.rs`)
350. **AG48–AG50, S-AG4: Settings › MCP cards on 6c's engine**: status chips, variables shown as dots
     (Keychain/DPAPI), ports, hosts and Any host, the npx/uvx registry offer, and a stopped Check with
     Allow / Allow and check again / Details, behind a per-card Set up/Done button. Settings and the
     agent's turns share one MCP engine, so hosts refused during a turn show in Settings. On Windows
     the hosts, ports and download offer are hidden. The Assistant header's tabs now truncate at narrow
     widths (History, New chat and close had clipped). (`settings/mcp.rs`, `mcp_setup.rs`)
351. **Known in tests**: in a fresh test binary, looking for local agents reads the Keychain and can wait
     on a Keychain dialog; snapshots avoid it.

## Accessibility and copy (fin-e, 11e)

352. **AX1: the UI copy was already Australian English; the agent review now says "Recycle Bin" on
     Windows** (from `file_ops::BIN`). A lint (`spectrum-xtask/src/ui_lint.rs`,
     `copy_is_australian_english`) stops US spellings coming back.
353. **AX2: every icon-only control has a button role, a screen-reader name and a tooltip**: new
     `spectrum_ui::IconLabel` (`.icon_label`, `.aria_button`); `IconButton` names itself from its
     tooltip; `Segmented::icon_item` requires a name; glyph-only menu triggers use `icon_menu_button`.
     About 25 files fixed; the lint `icon_only_controls_are_named` stops unnamed ones coming back.
354. **AX3: full keyboard operation.** The Assistant's changes sit inline in the editor, so 2.8's
     J/K/A/R/E/Esc keys live on a focusable "N changes to review" bar above the message box (Tab or a
     click; E accepts and selects the new text to edit); J/K also step between hunks in the editor.
     The agent review: Esc closes an edit, ⌘/Ctrl+↩ applies it, focus returns to the review; local
     agents get J/K/A/R. The palette closes on Tab, as in 2.8. Home: arrows, Home/End, ↩ and Space
     over the tiles, the cursor shown as the accent border. (`assistant/review.rs`, `home/keys.rs`)
355. **Plan deviation**: the review bar is an addition in the calm style (subtle fill, accent ring when
     focused, key tags).

## Remaining parity rows and stale ticks (fin-f)

356. **Verified already built and ticked**: DC6, DC28, N19, N21, S-DC2, DK7, S-GH1; N18 is now asserted
     for every 2.8 file and starter.
357. **DC24: each Symbol sets row says what the set adds and its state**: In use, Checking your
     preamble…, Clashes with … (2.8's reason) or Ready, from the preamble's packages and libraries.
358. **AG5: costs come from the provider, else the user's own price in its currency, else models.dev
     in US dollars, summed separately per currency and never added across.** WS2: a switch per search
     connection, and the default is always tried first, even when it isn't in the list. A8: the
     Assistant keeps each chat's persona and restores it when the chat reopens.
359. **AG11/RS10: the in-app agent gets `literature_search`, `read_source` (the open copy or abstract,
     read with PDFium) and `record_claim`** (the claim's line, keys and quote are checked word for word).
     (`spectrum-references/src/source.rs`)
360. **G17: templates follow the user through `spectrum-settings`** (`Templates::sync_shared`),
     replacing entry 178's "templates aren't shared".
361. **AG38: `spectrum-tools` is its own crate** (spectrum-references depends on spectrum-ai, so the
     tools host can't live in either) and adds the four bibliography tools; it ships in the Mac package.
362. **A4: Review side by side sends an answer's edits into the agent's review, with the PDF before and
     after. AG32: binary files are applied or rejected whole, and unfinished applies get a recovery row**
     (shown even when no agent is set up). The Assistant review header's label now wraps.
363. **Left partial**: N13's reusable sub-circuits and Typst CeTZ/Zap output are plan additions beyond
     2.8.1, and Zap isn't in the offline Typst cache to preview or test; WS1's model-own web search is
     WS3's feature (kept out by the user).

## Performance audit on a real Mac (10d)

364. **Start-up work the first frame doesn't need moves off the main thread or after the first frame**:
     the window-server connection, the GPU list and Home's fonts warm on spare threads from `main`, as do
     the ~500 system libraries AppKit itself loads at launch (mostly Writing Tools); window restoration is
     skipped; the menu bar, the syntax-highlight warm-up and PDFium start after the first frame.
     Median cold start (10 runs, release build, quiet Mac) 177.5 → ~127 ms; idle RSS 112.5 → ~103 MB.
     Phases from `main` (ms): platform created 65 → 54, ready 95 → 72, kit and fonts 108 → 75, window
     created 164 → 116, first draw ~10. (`spectrum-app/src/warm.rs`, `main.rs`)
365. **The plan's targets (< 120 ms, < 90 MB) are below this Mac's platform floor and aren't met**: a plain
     Swift AppKit window (no Metal, no text) shows in 136–160 ms and idles at 79 MB on macOS 27.2;
     Spectrum starts faster than that. Spectrum's own footprint is ~43–51 MB (flat at 43 MB over a
     30-minute idle soak); the rest of RSS is system frameworks and the Metal layer's two full-size
     IOSurface drawables (~32 MB). Creating the macOS title bar costs ~20 ms of main-thread time.
366. **Upstream gpui-pre changes that would help** (not made: gpui isn't forked): delay
     `TISCopyCurrentKeyboardLayoutInputSource` in `MacPlatform::new` (~13 ms) until the first key or
     frame, and let the Metal layer release or cap its drawables when idle.
367. **Known**: the ignored `cache_soak` PDF test steps up once (+9–20 MB) then stays flat in 3 of 4 runs
     on this Mac; its code is unchanged from the earlier pass that reported it flat. Typing p99 1.84 ms
     (target < 4 ms).

## Import offer (fin-h, IM11)

368. **After a .zip import, an arXiv import or Convert's "Open new project", the project opens with a
     one-time banner, "Imported. Tidy it with the agent?" (Not now / Tidy with the agent)**: taking it
     opens the agent on a new thread with the skill attached and the message in the box, not sent. No
     banner after a failed import or an ordinary open; opening a file from Finder (IM3) isn't an import.
     The banner follows the workspace's sync-copy banner in the Agent button's calm colours.
     (`workspace/import_offer.rs`)
369. **The offer uses a new skill, `spectrum-import-refine`**, not `spectrum-convert-tidy`: that one makes
     the model answer one region at a time with `<<<REPLACE rN>>>` blocks or `SKIP`, which an agent can't
     use. Shipped in `skills/spectrum-import-refine/` and the manifest (20 bundled skills).
370. **Fixed**: picking a skill read the project while the workspace was still updating and panicked
     (Research's `take_task` could hit the same); it now reads the project inside its task.
     (`assistant/told.rs`)
371. **Seen, not fixed**: at 860 px with a long message in the box, the agent's start cards are cut off
     at the foot of their scrolling area (6e's screen).

## Local agents on Windows (fin-i, AG53)

372. **One policy in one place: `spectrum_ai::agents::policy(Platform) -> Policy`** decides Direct mode,
     the tools server, which agents are available and which run unconfined; launch, the session,
     Settings › Agents and `runs_unconfined` all use it (`agents/profiles.rs`; `Places::platform()` lets
     tests pick the platform).
373. **On Windows there's no Direct mode and no `spectrum` tools server for local agents.** A saved Direct
     choice starts the session Isolated with a quiet note instead of failing; the Local agents tab shows
     "Isolated" alone with the reason as its tooltip, and Settings › Agents' Sandbox row says Direct and
     Spectrum's tools are Mac-only (`words::WINDOWS_LIMITS`, `words::DIRECT_FELL_BACK`).
374. **Unlike 2.8.1, Codex, Claude Agent, Pi and ZCode stay available on Windows**, unconfined with the
     "normal access" notice (decisions 306–307, confirmed by the user on 1 Dec). Native agents stay in
     the AppContainer; OpenCode 2 is listed as unavailable on Windows.

## Maths preview (fin-g), web search and circuits (DeepSeek)

375. **The maths preview hugs the maths and stays inside its card**: each PDFium bitmap is cropped to
     its content with an even 7 px pad (so `align*`/`equation` no longer carry a `\textwidth` of blank
     margin), the popover clips its content and scales wide equations down, and with under 120 px
     below the maths it opens above the line. Trimming is in the shared `draw`, so figure previews and
     the Jyutping sample are trimmed too. (`workspace/preview.rs`, `spectrum-editor/src/view/preview.rs`)
376. **The maths preview is off by default in 3.0.0** (user, 1 Dec): `AppSettings::default().math_preview`
     and `TypingSettings::default()` are false; a settings file that set `mathPreview` keeps its value;
     the Settings › Editor switch is unchanged. The user guide and handbook still describe 2.8 (on).
377. **WS1/WS3: the model's own web search is built** on the OpenAI Responses and Claude Messages APIs
     (DeepSeek, f8dbc7ec), superseding entry 53's deferral.
378. **N13: reusable sub-circuits and Typst Zap output in the Circuits studio** (DeepSeek, d066651c).
379. **Known**: in one snapshot run the first maths render in dark mode came back in light colours; later
     renders were right (`render_maths`/`maths_document`).

## UI languages (i18n-core)

380. **Strings live in spectrum-i18n, one module per area** (`ui`, `shell`, `settings`, `editor`, `pdf`, `agents`, `research`,
     `diagram`, `setup`, `notices`), each with its own `Key` and `en_au.rs` / `zh_tw.rs`, declared through the crate's `area!`
     macro, which also generates the area's tests. Why: parallel translation sessions never touch a shared file, and a new
     area is tested without being listed. en-AU's table is an exhaustive match (the compiler finds a missing string); zh-TW's
     may end in `_ => return None` and fall back.
381. **Auto takes the first of the system's languages Spectrum has** (en-* → en-AU; zh-Hant, zh-TW/HK/MO, yue → zh-TW;
     zh-Hans and plain zh skipped), else en-AU. A system listing English before Chinese stays English.
382. **zh-TW UI font is Microsoft JhengHei UI on Windows** (the brief said Microsoft JhengHei): it is the same family's UI
     face, with the tighter line spacing made for controls. PingFang TC on macOS.
383. **The Language row is first in Settings › Appearance**, labelled 介面語言 in zh-TW (Language in en-AU) so it isn't mixed
     up with Spelling & grammar's languages; its choices are each language's own name. A zh-TW search finds rows by their
     Chinese or English words.
384. **zh-TW style**: one space between Chinese and Latin letters, digits or a placeholder (macOS zh-TW's habit), full-width
     punctuation, 「」 quotes, ⋯ (U+22EF) on menu items that ask for more, 你 not 您. The tests check the mechanical parts.
385. **The menu bar's Window menu is marked by place** (`menus::show`): GPUI marks it only when it is named "Window".
386. **The kit's own words follow the locale** (`gpui_kit::component::set_locale`, which has zh-TW): its input menus and
     dialog buttons.
387. **Phase 1 leaves English in place elsewhere**: the shell, the other Settings panes' rows, the editor, PDF, agents,
     research, diagram, setup and notices have skeleton areas with a few real entries; their sessions move the rest.
     The palette's "Settings: …" rows keep en-AU pane names until the shell area is done.
388. **One word per idea across areas**: 存放庫 for repository (research and notices used it; Settings' 儲存庫 changed) and
     沙箱 for sandbox (Taiwan Windows says Windows 沙箱; the notices' 沙盒 changed). About 55 sessions' terms joined
     GLOSSARY.md.
389. **Library crates get their words without gpui**: each library's errors keep an English `Display` for the logs and add
     `words()`/`notice()` taking a `Locale`; the app shows those. spectrum-ai depends on spectrum-i18n for this.
     `spectrum_app::locale::current()` serves file operations that run with no `App`.
390. **Text a model or a file reads stays English**: tool results and errors that go back to agents, web-search errors,
     Translate's target-language names, "Pasted picture", checkpoint labels, the outline data Insights parses, to-dos'
     starter groups (saved and matched by name), generated LaTeX/TikZ/Typst, and the logs. Only what the person reads moves.
391. **Five Traditional Chinese starters** (zh-tw-document, zh-tw-report-thesis, zh-tw-slides in XeLaTeX + xeCJK with a
     PingFang TC → Microsoft JhengHei → Noto CJK TC fallback; typst-zh-tw-document and typst-zh-tw-report) are listed
     first under zh-TW and keep en-AU manifest text, translated through the shell's template lookup. The Typst ones list
     only the bundled Noto Serif TC (Typst warns once per missing family), and the Typst report cites Knuth because
     Typst's zh-TW CSL renders "2nd edition" as "2nd 本".
392. **The Windows installer resolves Auto itself** (`UiLanguage::Auto.resolve(system_languages)`), draws zh-TW in
     Microsoft JhengHei UI and ellipsises its subtitle and status lines (`SS_ENDELLIPSIS`); its log stays English.
393. **The Diagram Composer translates by lookup**: `i18n::words::<K>(en)` maps a studio's en-AU label to its zh-TW one
     and `catalogue` falls back from gallery to circuits keys, so the starters, palettes and presets keep their en-AU
     data. Tests fail when a shown label has no key. Generated code, symbols, units and TikZ arrow names stay as written.
394. **Gallery cards clamp descriptions to two lines with an ellipsis** (was a hard cut), and long zh-TW labels use
     `min_w` + `whitespace_nowrap` rather than fixed widths.

## 3.1.0: official GPUI, then feedback and motion

395. **gpui-kit 1.0.0 on the official GPUI 0.3.0, as one bump** with the crates that waited for it (DEPENDENCY_AUDIT.md, "The
     3.1.0 bump"). Needs Rust 1.100. Opening a window is async now: the composer's window closes itself if the project
     was left before it opened.
396. **clippy's `map_unwrap_or` is allowed**: 1.100 widened it to code that reads better as it is.
397. **When the system drops file changes, every open file is read again** (notify 9's rescan), as if each had changed.
398. **The snapshot tests close the system key store** (`keystore::close_system_store`): Settings › Agents read the
     developer's real keys, and macOS asked for the keychain password.
399. **Motion is feedback, not decoration.** Nothing animates on typing, switching tabs, the palette or the file tree.
     GPUI ends every animation at once under Reduce Motion, which is read at launch and whenever the window comes forward,
     and none blocks input.
400. **The spinner turns wherever it is drawn** (`icon()` does it), at 30 frames a second to spare the battery. A still one
     read as stuck.
401. **Pressing a button darkens it at once**, with no bounce (GPUI can't scale an element, and these are used all day).
402. **The Compile button ticks for 1.4 s after a compile someone asked for.** Auto-compile stays quiet: it would tick every
     few seconds.
403. **Copy buttons tick in place** (`CopyButton`), the label unchanged, so there is no new string and nothing moves.
404. **Small targets grow in the space around them, not on screen**: a tab's × takes clicks across the tab's end, and
     Research's 18 px buttons (`IconButton::compact`) across 24 px.
405. **Sheets come in over 160 ms** (backdrop, then panel, up 8 px) and leave at once.
406. **AussieDic stays at 3.1.0.** Nearly everything 3.1.1 adds is a misspelling, which Spectrum would then accept; its few real
     names went into `spectrum-extra-au.dic`.
407. **OpenCC's tables are 1.1.9 merged with 1.4.2**: every character of both, every Traditional form of both, and 1.1.9's
     answer where 1.4.2 only adds "or itself" to a Traditional character, which would stop it telling the scripts apart.
     雇 (雇主) is no longer taken for a stray Simplified character. `chinese_forms.txt` is derived from the merged tables.
408. **The Windows installer can be built on a Mac**, shaders included. GPUI 0.3's release builds want `fxc.exe`, which only
     runs on Windows, so its 16 compiled shaders are kept in `assets/windows-shaders/<renderer version>`, and
     `package-windows` stops when there are none for the locked version. `compile.sh` there makes a new set (Docker, Wine,
     Microsoft's own `fxc.exe`). The three Visual C++ DLLs come from the previous release's installer, through
     `SPECTRUM_VCRUNTIME140`. The result still has to be started on a real Windows computer.
409. **Kept Typst stops when any program using it exits normally**, through a C `atexit` hook in
     `runner/typst/on_exit.rs`. The watchers sit in a static list that is never dropped, so tests, which end
     without the app's quit, left `typst watch` running for hours. The hook only tries the locks. On Windows each
     watcher, and each program of a compile with what it starts, is in a kill-on-close job of its own instead
     (`spectrum_core::EndingJob`), which also covers a crash or a forced quit.
410. **A deleted file's unsaved text is put back when a quit can't be stopped** (the Dock's Quit, logging out, a
     restart), the one exception to 157: nobody can be asked then. (the user, 24 Dec 2026)
411. **"Works on a copy" in place of "Isolated"** for the Windows agents that run with the user's normal access
     (374); sandboxed ones keep the label of 373. (the user, 24 Dec 2026)
412. **A tag's GitHub release is a draft**, published by hand once its packages are tried. (the user, 24 Dec 2026)
413. **The Taiwan LaTeX starters print in the bundled fonts first** (Noto Serif TC; Noto Sans TC in the slides), in
     place of 391's order. Hong Kong's keep Chiron Hei HK. (the user, 24 Dec 2026)
