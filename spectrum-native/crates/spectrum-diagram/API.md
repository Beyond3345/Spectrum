# spectrum-diagram API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-diagram (session 9b: the composer's frame; 9c–9e add the studios)

- File format (`format`, 2.8's `fileFormat.ts` verbatim): `DIAGRAM_FOLDER` (`diagrams`), `DiagramLanguage::{Tikz, Typst,
  Mermaid}` (`from_path`, `extension`, `badge`), `Drawing` (the last line's JSON, keys in 2.8's order: `mode()`,
  `model()`, …), `DiagramCode { body, packages, libraries }`, `read_diagram_file(text) -> DiagramText { above, drawing,
  edited }`, `has_drawing(text)`, `hash_of`, `loads_of(text) -> (packages, libraries)`, `tikz_document`, `drawn_text`,
  `with_last_line`, `diagram_file_text(drawing, drawn, edited)`, `for_physics`, `js_json` (JSON as JS writes it). A 2.8
  file that nothing changed is written back byte for byte.
- Units (`units`, N19 and DC14): `si_unit("kΩ")`, `UnitWriter` (typed `10 kΩ` → `\qty{10}{\kilo\ohm}`; siunitx typed in
  passes through), `units_as_text` (for the canvas), `maths_packages(texts)` (siunitx in every figure that uses it).
- Catalogue (`catalogue`, from `assets/diagram/*.json`, dumped from 2.8 by `tools/composer_dump`): `categories()`,
  `starters()` (92), `starter(id)`, `standard()`, `symbol_sets()`, `sections_for(View)`, `search(query, styles_off) ->
  Found { starters, symbols }`, `used_now(recent, id)` (8 kept), `name_ok`, `NAME_HELP`, `free_name`, `path_for`,
  `new_file_text(starter, defaults, studios, context)`. `Starter`: `title`, `blurb`, `language()`, `studio()`,
  `packages()`, `drawing()`, `file_text()` (2.8's own file).
- **What a studio implements** (`studio::Studio`, one per `StudioId::{Circuits, Structures, Maths, Plots, Graphs}`;
  register it in `studios::built_in()`): `id`, `tabs` / `tab_of` (the header's sub-tabs), `output(drawing)` (the chip's
  "CircuiTikZ"), `draws(drawing)`, `empty_model(mode)`, `new_style(mode, defaults)`, `version(drawing)`,
  `to_code(drawing, raw, context) -> DiagramCode`, `parse(picture, language, current) -> Result<Parsed { drawing, raw:
  Vec<RawBlock> }, ParseError>` (lines it doesn't read come back as raw blocks at their `Anchor`, and are written back
  verbatim), `recognises(picture, language)` (a file with no drawing), `grid`, `scene(drawing) -> Scene`,
  `tools(tab) -> Vec<Tool { id, label, key, kind: ToolKind::{Select, Connect, Place} }>`, `palette(drawing, tab) ->
  Vec<PaletteGroup { label, parts: Vec<Part { tool, label, glyph, aliases }> }>`, `gesture(&mut drawing, &Gesture)`,
  `inspector(drawing, selection) -> Option<Inspector { title, fields }>`, `set_field`, `style_fields` / `set_style`
  (the header's Style; shown in the inspector while nothing is selected), `status(drawing) -> Option<String>` (a line at
  the inspector's foot: Structures' "Live solver: …"), `copy` / `paste` / `remove`. Every method is pure; the frame does the rest.
  `Field { id, label, kind: FieldKind::{Text, Value, Number, Choice, Toggle}, value: FieldValue }`: names and letters
  are `Text` fields (editable, their defaults from `ComposerDefaults::from_settings`), typed values are `Value`
  (siunitx by default). `Studios::{new, get, for_drawing, recognise}`, `frame_version(drawing)`, `StudioId::{name,
  slot, for_mode}`, `CodeContext { typst_version }`.
- Canvas (`scene`): `Scene { items: Vec<Item { id, shapes, bounds, ports, .. }> }` of `Shape`s (lines, boxes, ellipses,
  polygons, paths, text) in grid units with `Paint`, `Stroke`, `Dash`; `Gesture::{Place, Move, Connect}`; `GridSpec`,
  `Viewport` (`fit`, `to_grid`, `to_screen`, zoom `MIN_ZOOM`–`MAX_ZOOM`), `grid_spacing`. The frame draws it, hit-tests,
  snaps, pans, zooms, draws the minimap and the dark canvas (S-DC1).
- `Session::open(text, language, &studios, context)`: one diagram, code ↔ canvas. `code()`, `file_text()`, `scene()`,
  `first_tab()`, `opened() -> Opened::{Drawn, Edited, Code, NoStudio}`, `drawable()`, `can_draw()`,
  `edited_by_hand()`, `paused()`, `raw_lines()`, `is_changed()` / `mark_saved()`, `gesture`, `set_field`, `set_style`,
  `copy` / `paste` / `remove`, `type_code(text)` then `reparse()`, `redraw()` (Redraw from the canvas), `commit()`,
  `undo()` / `redo()`. Lines the studio doesn't read are kept verbatim (N21); nothing is written unless something changed.
- Preview: `PreviewCompiler` (`compile(PreviewJob { root, rel, language, typst_version }) -> BoxFuture<PreviewOutcome {
  pdf, errors: Vec<PreviewError { line, message }>, log, failure, stopped }>`, `stop()`): the app's is
  `workspace::composer`'s over `Runner`; tests use a stub.
- `ComposerView::new(ComposerOptions { root, settings_file, studios, compiler, typst_version, typst_document,
  typst_built_in }, file: Option<String>, window, cx)`: the window's root (the gallery for `None`). `open(rel)`,
  `file()`, `title()`, `tab()`, `set_tab(Tab::{Draw, Code})`, `session()`, `preview_state()`, `save(overwrite) ->
  Task<bool>`, `flush()` (also on release and on quit), `use_settings(&AppSettings)`. Emits `ComposerEvent::{Saved(rel),
  Insert { rel, language }, OpenSettings, Showing(Option<rel>)}`. `bind_keys(cx)`, `KEY_CONTEXT`.
- Tests: `cargo test -p spectrum-diagram` (format round-trips on 2.8's compat fixtures and all 92 starters, code ↔
  canvas, the view with a stub compiler); `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-diagram --test snapshot` writes
  `target/snapshots/composer-*.png` (gallery, draw, selected, code, unbuilt, Mermaid; default and 860 × 520; light and dark).
- Studios built (session 9d): `studios::structures::Structures` (2.8's `structures` mode solved live, and the Form
  presets `mohr`, `gate`, `manometer`, `tank`, `floating` on its Mohr's Circle and Fluid Statics sub-tabs) and
  `studios::maths::Maths` (2.8's `vectors` mode, and the Form presets `conic`, `transformation` on Conics & Warp; Venn
  and `tikz-cd` are 9e's). Shared, crate-private: `studios::kit` (numbers as 2.8's JavaScript wrote them, `jsmath`'s
  V8 `hypot` and `atan2`, colours, `labels` kept clear of the drawing, `handwork`: typed code kept as a diff from a
  computed picture) and `studios::form` (the Form frame a studio hands a `form` drawing to). 9c may reuse `kit`.
- `Session::file_text()` of a file nothing has changed since it was opened is that file's own text.
- 9d's fixtures, written by 2.8's own code (`tests/fixtures/dump/*.ts`, `node build.mjs <name>` there):
  `structures.json` (619 drawings: TikZ, status, reactions, member forces), `structures-edits.json` (676 edits),
  `vectors.json`, `vectors-edits.json`, `form.json`. Snapshots also write `composer-9d-*.png` (beam, truss, frame,
  Mohr, gate, vectors, conic; both sizes; light and dark).
