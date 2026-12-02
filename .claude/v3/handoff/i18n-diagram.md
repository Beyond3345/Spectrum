# i18n-diagram handoff

Branch worktree-agent-ab26f1ad03e8a1ae8 (from main 6c9abafb).

- Infra: `spectrum-diagram/src/i18n.rs` (`t`, `tf`, `catalogue`; the view records the locale in
  `ComposerView::new` and `render`), i18n submodules `diagram::{annotate, circuits, form, gallery,
  graphs, maths, plots, structures}` (each owns its studio's words), composer snapshots take
  `SPECTRUM_SNAPSHOT_LOCALE=zh-TW`.
- Composer parts (frame, gallery, circuits+annotate, structures+form, maths+plots, graphs): done, merged.
- win-setup: done. `setup` area has 40 keys; `ui.rs` resolves `UiLanguage::Auto` from
  `system_languages()` once (`locale()`/`tr()`), `error_text` maps `win_os::Error`/`payload::Error`
  (the log keeps English `Display`), font face is the `Font` key (Microsoft JhengHei UI for zh-TW),
  subtitle/status get `SS_ENDELLIPSIS`. Checked with scoped `cargo xwin clippy` (Windows target).
- Left: zh-TW composer snapshots by eye, merge main, scoped checks, report.
