# i18n-diagram handoff

Branch worktree-agent-ab26f1ad03e8a1ae8 (from main 6c9abafb; main 2685c499 merged in).

- Infra: `spectrum-diagram/src/i18n.rs` (`t`, `tf`, `catalogue`; the view records the locale in
  `ComposerView::new` and `render`), empty i18n submodules `diagram::{annotate, circuits, form,
  gallery, graphs, maths, plots, structures}` (each a `Placeholder` key), composer snapshots take
  `SPECTRUM_SNAPSHOT_LOCALE=zh-TW`. `diagram::Key` has 3 keys (CompiledPreview, PreviewEmpty, Grid).
- COMPOSER NOT TRANSLATED: the helpers' branches `i18n-diagram-{frame,gallery,circuits,graphs}`
  point at the old tip d37f46bf (no commits of their own); structures+form and maths+plots have no
  branch; `.claude/parts` is empty and no dangling commit holds their work. Their work is lost;
  the composer (190 files, ~670 distinct UI strings) still needs translating per studio.
- History fix: commit 64619904 had 7,210 `spectrum-native/target` files (4.9 GB) tracked; the
  branch was rewritten with filter-branch (now dcdb3e3f, 57ffb09b). The old helper branches still
  carry those blobs: delete them before any gc/push.
- win-setup: done. `setup` area has 40 keys; `ui.rs` resolves `UiLanguage::Auto` from
  `system_languages()` once (`locale()`/`tr()`), `error_text` maps `win_os::Error`/`payload::Error`
  (the log keeps English `Display`), font face is the `Font` key (Microsoft JhengHei UI for zh-TW),
  subtitle/status get `SS_ENDELLIPSIS`. Checked with scoped `cargo xwin clippy` (Windows target).
