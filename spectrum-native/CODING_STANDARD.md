# Spectrum 3.0.0 coding standard

Read this and `ARCHITECTURE_LEDGER.md` at the start of every session. Full rationale: blueprint section 46
(`../docs/blueprint/46-unified-code-standard-the-spectrum-rust-gpui-bible.md`). Plan and session order: `../docs/REWRITE_V3_PLAN.md`.

## Reading budget (keep each session's start small)

- **Blueprint**: read `docs/blueprint/README.md` (the index) and only the sections your brief names.
  Never read `docs/gpui-rewrite-plan.html` whole; for a mockup's exact colours or layout, grep the HTML
  for that blueprint's own markup only. After the user edits the HTML, the coordinator runs
  `python3 spectrum-native/tools/split_blueprint.py`.
- **APIs**: read `crates/<crate>/API.md` only for crates you use or change, and keep your own crate's
  `API.md` current. The ledger stays under 150 lines.
- **Feature parity**: don't read `FEATURE_PARITY.md` whole; `grep -n '| <your session>' FEATURE_PARITY.md`
  (and any row IDs your brief names), then edit those rows.
- **Decisions**: read the standing rules at the top of `DECISIONS.md` and only the numbered entries
  your brief cites.
- **2.8 code**: open the files your brief names; search before reading whole directories.

## Handoff note (so a reset never means replaying a long session)

After every commit, and before any long build or test run, overwrite
`.claude/v3/handoff/<session>.md` **inside your own worktree** (git-ignored; worktree isolation
blocks writes elsewhere; the coordinator reads it at
`spectrum/.claude/worktrees/agent-<id>/.claude/v3/handoff/<session>.md`) with under 40 lines: branch and worktree path,
last commit, what's done, what's next in order, files in flight, decisions so far, open questions.
Commit work in progress often (a WIP commit is fine). If the session stops, a fresh session continues
from this note and the branch instead of replaying the old one.

## Plan audit (every UI session, before reporting)

The blueprints are samples of the design, not complete specs: they may leave features out. Their
**design** is the target to emulate closely; their **contents** are not a limit.

1. Render the plan's mockups for your screens: `python3 spectrum-native/tools/mockup_shots.py <ids>`
   (e.g. `6 6B`) writes `target/mockups/blueprint-<id>-{light,dark}.png` with the plan's own CSS.
2. Put each of your snapshots beside the matching mockup (light and dark) and audit the design: the
   structure, hierarchy and order of what the mockup shows; its controls and how they look; colours
   (tokens, pastel hues, tints, badges), radii, spacing, type sizes and weights; line icons. What the
   mockup shows should be there and look like the mockup.
3. Fix every difference in design. Additions are fine where they're logical, such as a 2.8.1 feature
   the blueprint didn't account for, but each must be designed in the blueprints' own language so the
   screen still reads as one with them. Where the mockup can't be followed exactly (e.g. it's drawn
   wider than the panel it lives in), keep its structure and colours and adapt only the layout.
4. List additions and adaptations in your report under **Plan deviations** (what, why, file) so they
   go into DECISIONS.md. Screens the plan doesn't draw follow the nearest blueprint's design.

## Before you report

Merge the latest `rust-gpui-rewrite-v3` into your branch, resolve any conflicts keeping both sides'
behaviour, and run the gate again, so the coordinator's merge is clean. Then run
`cargo xtask check-windows` (clippy for Windows on this Mac via cargo-xwin) and fix everything it
reports: code behind `cfg(windows)` is never compiled by the Mac gate, and CI is too late to find it.

## Decisions

Where the plan is wrong, out of date or ambiguous, decide and add an entry to `DECISIONS.md`
(what, why, where). Don't stop to ask.

## Feature parity

Before starting, read your session's rows in `FEATURE_PARITY.md`; when done, mark the rows your
work makes true (built / partial). A 2.8.1 feature you can't finish stays unticked with its owner;
never delete a row. Report any 2.8 feature you find that isn't listed.

## Windows checklist

Anything Windows-only that CI can't prove (UI, IME, real installs, signed-in services, 2.8 data),
list in your report under "Windows hand tests"; it goes into `WINDOWS_TEST_CHECKLIST.md`.

## Gate

`cargo xtask check` (fmt, clippy with `-D warnings`, tests) must pass before every commit. Also
`cargo tree -i gpui` must show one version, and `Cargo.lock` must have no `gpui-pre` or `gpui-fast`.

## Crates

- Pure crates (`core`, `compile`, `lsp`, `checkers`, `ai`, `references`, `git`, `convert`,
  `win-sandbox`, `xtask`) never depend on GPUI. They must build and test headless.
- Only `spectrum-ui` (and `spectrum-theme`'s kit adapter) import `gpui-component`. Everything else takes
  widgets from `spectrum-ui`.
- No dependency cycles. Add a crate dependency to `[workspace.dependencies]` first, then
  `name.workspace = true` in the crate.
- The 2.8 code (`../apps`, `../src-tauri`, `../native`) is read-only reference. Port its edge cases;
  never edit it.

## Modules

- `foo.rs` + `foo/bar.rs`; no `mod.rs`.
- Private by default, `pub(crate)` inside a crate, `pub` only for the API re-exported from `lib.rs`.
- Aim for under 500 lines a file, 800 at most. Split big views into `view.rs`, `state.rs`, `actions.rs`.

## Names

Views end in `View` or `Panel`; models are plain nouns (`ProjectStore`); events end in `Event`;
actions are verb-noun (`CompileProject`); `Foo::new` constructs, `Foo::load` is the async factory.

## GPUI

- Follow the blueprint's `CompilePanel` skeleton: `FocusHandle`, `_subscriptions: Vec<Subscription>`,
  `EventEmitter`, `Focusable`, `Render` with `track_focus`, `key_context`, `on_action`.
- Never block the foreground thread: file IO, git, PDF, big regexes go to the background executor or
  `spectrum_app::runtime::spawn_tokio`. Never call reqwest, `tokio::process` or `tokio::time` inside
  `cx.spawn` directly.
- Async tasks hold `WeakEntity`, never `Entity`. Store every `Subscription`.
- No `other.update` inside an update when `other` can call back into `self`; use `cx.defer`.
- When a GPUI or kit API doesn't compile, read its source in `~/.cargo/registry/src` or
  `~/.cargo/git/checkouts`. Don't guess signatures.

## Errors, logs, tests

- Library crates: `thiserror` enums. `anyhow` only in `spectrum-app`, `spectrum-xtask` and tests.
- No `unwrap`/`expect` outside tests (lint-enforced). User-facing errors become
  `UserNotice { title, detail, action }`.
- `tracing` only, no `println!`. Logs rotate in the OS log folder (`com.beyond3345.spectrum`).
- Every pure crate has unit tests. Every bug fix starts with a failing regression test.
- No stubs that fake success (`// TODO: wire later`, empty results to pass a test).

## Look and copy

- UI layout, colours, radii and tokens come from the plan (`../docs/blueprint/`, generated from the HTML: its
  `:root` and `[data-theme="dark"]` variables, Section 3 and the Section 3B mockups), not from 2.8's CSS.
  Redesigns are part of the plan. 2.8 is the reference for behaviour and content only, never the
  visual goal: where the plan doesn't draw a screen, design it in the plan's system (its tokens,
  radii, area colours, pill buttons, flat labelled rows, prism accents) so it matches the rest of
  3.0.0. Any 2.8 screen that looks dated or out of step gets modernised the same way. Log each such
  redesign in `DECISIONS.md`.
- **Writing comes first.** In the workspace use the blueprint's calm pastel palette (its toolbar,
  sidebar-tab, Tools-tab and Calm Slate Compile colours; see the plan's "Look"), never vibrant fills
  or the prism. The prism and full hues are for brand moments only.
- **2.8.1 is the feature target.** No 2.8.1 feature may be left out (see `FEATURE_PARITY.md`). The
  sectional layout stays: Files / Research / To-dos tabs with the Outline docked bottom-left, editor on the left, PDF on the
  right, tools/logs panel, Assistant/Agent panel. Buttons, toolbars and features may be moved and
  regrouped.
- No hex colours outside `spectrum-theme`. Read colours from `cx.global::<SpectrumTheme>()`.
- 4 px spacing scale; 16/12/10 px radii (panel/card/control, plan Section 3). Never colour alone: pair it with an
  icon, label or state.
- **Nothing clipped or overlapping.** Every panel must fit at its narrowest allowed width (the
  sidebar's minimum and its default 268 px, a narrow Split pane) with no cut-off labels, buttons or
  tabs: shorten, wrap, move into a menu, or scroll with fade edges. UI sessions add snapshot cases
  at those widths and look for clipping before reporting.
- Australian English in the UI ("Bin", "colour").

## Platforms

- Targets: `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`. No macOS x64.
- A function split by platform keeps one signature; where one side can't fail, put
  `#[allow(clippy::unnecessary_wraps)]` on that side with the reason (Windows CI rejects it otherwise).
- `PathBuf` always, never string-joined paths. Every Windows child process gets `CREATE_NO_WINDOW`
  (`0x0800_0000`).
- `unsafe` only in FFI modules (`hunspell_ffi.rs`, PDFium engine, macOS and Win32 calls), each with
  `#[allow(unsafe_code)]` on that module and a safe API around it.
- Identifiers and copyright use `beyond3345` / `Beyond3345`.
