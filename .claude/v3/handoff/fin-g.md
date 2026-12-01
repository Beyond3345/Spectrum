# fin-g handoff

Branch: worktree-agent-a201d4e6150317456 (from e061af82). Done; the coordinator merges main and runs the full gate.

Done:
- `spectrum-app/src/workspace/preview.rs`: `trim` crops every PDFium preview bitmap (maths, figure, Jyutping sample) to
  what differs from its top-left pixel, with an even 14 px (7 logical) pad; unit test
  `a_preview_is_trimmed_to_its_content_with_an_even_pad` (uniform margins, all background, one pixel, faint AA).
- `spectrum-editor/src/view/preview.rs`: popover `overflow_hidden`, max width min(space, 584), max height the room
  left; image `max_w_full`, `max_h` ≤ 280, `ObjectFit::ScaleDown`. Under 120 px below the maths: it sits above the
  cursor's line instead (the narrow window had it cut off by the editor's bottom).
- Maths preview off by default (`AppSettings::default`, `TypingSettings::default`); a file's `mathPreview` kept
  (`the_maths_preview_is_off_unless_a_file_turned_it_on`). Tests turn it on: editor `marks.rs`, app `writing_loop.rs`,
  snapshot.rs (`maths_preview_on`).
- Snapshots: `SPECTRUM_SNAPSHOT_ONLY=fin-g` (needs `SPECTRUM_PDFIUM` in a worktree) →
  `maths-align-{default,narrow}-{light,dark}.png`, checked by eye.
- FEATURE_PARITY C18, S-ED3 updated.

Open (not fin-g's): in the snapshot run the first maths render of a run came back in light colours in dark mode;
later ones were right. Colour comes from `render_maths`/`maths_document`, untouched here. Worth a look.
