# fin-g handoff

Branch: worktree-agent-a201d4e6150317456 (from e061af82).

Done:
- `spectrum-app/src/workspace/preview.rs`: `trim` crops every PDFium preview bitmap (maths, figure, Jyutping sample) to
  what differs from its top-left pixel, with an even 14 px (7 logical) pad; unit test
  `a_preview_is_trimmed_to_its_content_with_an_even_pad` (uniform margins, all background, one pixel, faint AA).
- `spectrum-editor/src/view/preview.rs`: popover `overflow_hidden`, max width min(space, 584), image `max_w_full`,
  `max_h(280)`, `ObjectFit::ScaleDown`.
- Maths preview off by default (`AppSettings::default`, `TypingSettings::default`); a file's `mathPreview` kept.
  Tests turn it on: editor `marks.rs`, app `writing_loop.rs`, snapshot.rs (`maths_preview_on`).
- Snapshots: `SPECTRUM_SNAPSHOT_ONLY=fin-g` → `maths-align-{default,narrow}-{light,dark}.png`.
- FEATURE_PARITY C18, S-ED3 updated.

Left: check snapshots by eye; merge main; `cargo xtask check`, `check-windows`.
