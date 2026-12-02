# i18n-diagram handoff

Branch worktree-agent-ab26f1ad03e8a1ae8 (from main 6c9abafb).

- Infra: `spectrum-diagram/src/i18n.rs` (`t`, `tf`, `catalogue`; the view records the locale in
  `ComposerView::new` and `render`), i18n submodules `diagram::{annotate, circuits, form, gallery,
  graphs, maths, plots, structures}` (each owns its studio's words), composer snapshots take
  `SPECTRUM_SNAPSHOT_LOCALE=zh-TW`.
- Parts translated by helpers in nested worktrees `.claude/parts/<part>` (branches
  `i18n-diagram-<part>`), merged here: frame, gallery, circuits+annotate, structures+form,
  maths+plots, graphs.
- win-setup: in progress here.
