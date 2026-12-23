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
- `to_system_bin(path)`: the one way a file goes to the system Bin (a Mac without Finder); the app's `file_ops` uses it.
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
  verbatim; `Anchor::As(id)` holds a read element's lines as typed, which Graphs writes in place of its own while they
  still say the same, and `raw_lines` doesn't count), `recognises(picture, language)` (a file with no drawing), `grid`, `scene(drawing) -> Scene`,
  `tools(tab) -> Vec<Tool { id, label, key, kind: ToolKind::{Select, Connect, Place} }>`, `palette(drawing, tab) ->
  Vec<PaletteGroup { label, parts: Vec<Part { tool, label, glyph, aliases }> }>`, `gesture(&mut drawing, &Gesture)`,
  `inspector(drawing, selection) -> Option<Inspector { title, fields }>`, `set_field`, `style_fields` / `set_style`
  (the header's Style; shown in the inspector while nothing is selected), `status(drawing) -> Option<String>` (a line at
  the inspector's foot: Structures' "Live solver: …"), `copy` / `paste` / `remove`, `keeps_differences()` (`true`
  when its raw blocks are `kit::handwork`'s difference from the picture the drawing writes: the frame then moves them
  onto the new picture at every canvas change, so a line changed by hand follows the drawing's line and keeps what
  was typed into it), `settle(before, &mut after, &mut raw) -> Vec<(old id, new id)>` (called after every canvas change
  while there are raw blocks, for a studio whose blocks follow its own anchors: Graphs gives a new box a name the kept
  lines don't use and drops their arrows to a box that has gone). Every method is pure; the frame does the rest.
  `Field { id, label, kind: FieldKind::{Text, Value, Number, Choice, Toggle, Lines, Colour, File, Column}, value:
  FieldValue }`: `Lines` is a box of several lines, `Colour(swatches)` a menu with a well (the kit's picker) and a box
  for any colour (`studios::kit::typed_colour` reads it; make one with `annotate::colour_field` / `colours_of`), `File`
  and `Column { file, optional }` the project's data files and their columns, which the frame lists. Names and letters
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
  An undo step is the drawing with the lines kept then, and `redraw()` takes a step first. The text is held with `\n`
  line breaks (a CRLF file reads as the same text, `type_code` too) and `file_text()` writes the file's own back.
  `StudioId::for_mode`: a Typst drawing whose model has `elements` is a Zap circuit's (Circuits), any other is Graphs'.
- Preview: `PreviewCompiler` (`compile(PreviewJob { root, rel, language, typst_version }) -> BoxFuture<PreviewOutcome {
  pdf, errors: Vec<PreviewError { line, message }>, log, failure, stopped }>`, `stop()`): the app's is
  `workspace::composer`'s over `Runner`; tests use a stub.
- `ComposerView::new(ComposerOptions { root, settings_file, studios, compiler, typst_version, typst_document,
  typst_built_in }, file: Option<String>, window, cx)`: the window's root (the gallery for `None`). `open(rel)`,
  `file()`, `title()`, `tab()`, `set_tab(Tab::{Draw, Code})`, `session()`, `preview_state()`, `save(overwrite) ->
  Task<bool>`, `flush() -> Option<(PathBuf, String)>` (also on release and on quit; `Some`: the file that could be neither written nor kept in a copy, and why); the window's close button then asks, and only its "Close without saving" closes it, `use_settings(&AppSettings)`. Emits `ComposerEvent::{Saved(rel),
  Insert { rel, language }, OpenSettings, Showing(Option<rel>)}`. `bind_keys(cx)`, `KEY_CONTEXT`.
- Tests: `cargo test -p spectrum-diagram` (format round-trips on 2.8's compat fixtures and all 92 starters, code ↔
  canvas, the view with a stub compiler); `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-diagram --test snapshot` writes
  `target/snapshots/composer-*.png` (gallery, draw, selected, code, unbuilt, Mermaid; default and 860 × 520; light and dark).
- Studios built (session 9d): `studios::structures::Structures` (2.8's `structures` mode solved live, and the Form
  presets `mohr`, `gate`, `manometer`, `tank`, `floating` on its Mohr's Circle and Fluid Statics sub-tabs) and
  `studios::maths::Maths` (2.8's `vectors` mode, and the Form presets `conic`, `transformation` on Conics & Warp; Venn
  and `tikz-cd` are 9e's). Shared, crate-private: `studios::kit` (numbers as 2.8's JavaScript wrote them, `jsmath`'s
  V8 `hypot` and `atan2`, colours, `label_tex` / `label_text`: every label written into TeX and read back, `typst_colour`: a colour as typed, for Typst, `spaceless`: two lines compared without their spacing, `labels` kept clear of the drawing, `handwork`: typed code kept as a diff from a
  computed picture) and `studios::form` (the Form frame a studio hands a `form` drawing to). 9c may reuse `kit`.
- `Session::file_text()` of a file nothing has changed since it was opened is that file's own text.
- 9d's fixtures, written by 2.8's own code (`tests/fixtures/dump/*.ts`, `node build.mjs <name>` there):
  `structures.json` (619 drawings: TikZ, status, reactions, member forces), `structures-edits.json` (676 edits),
  `vectors.json`, `vectors-edits.json`, `form.json`. Snapshots also write `composer-9d-*.png` (beam, truss, frame,
  Mohr, gate, vectors, conic; both sizes; light and dark).


## Session 9c: drawing on a TikZ grid, Annotate, and the Circuits studio

- **Frame additions every studio may use.** `ToolKind::{Draw, Trace}` (a drag from point to point; click point by
  point, finished with a double-click or Return: both arrive as `Gesture::Draw { tool, points }`, a click alone as
  `Gesture::Place`); `Gesture::Reshape { id, handle, to }` for an `Item.handles` handle; `Shape::Path` / `Seg`,
  `Affine`, `Shape::transformed`. `Studio::tool_kind(tool)` (a palette part that is dragged or traced), `commands` /
  `run` (Turn, Flip: buttons in the inspector, each with its plain key over the canvas; the frame also runs
  `"settle"` when a drag of the selection or of a handle ends, for a studio whose items take hold of what they are
  dropped on), `sheets` / `sheet_drawn` (TeX a canvas wants drawn: `Sheet { key, tex }` → `DrawnSheet { pages, log }`
  of vector shapes, compiled by `PreviewCompiler::draw_sheet`; `sheets_failed(drawing)` is
  the banner's reason and `retry_sheets` its Try again), `data_files(drawing)` / `data_file_read(file, text or
  why not)` (a plot's data files: the frame reads each, and again at every compile), `use_settings(&AppSettings)` (called when the composer
  opens and when Settings change). `Field.fold`: rows with the same fold sit under one heading, open when something
  in them is set, or as `opens_fold(drawing, selection)` says. `hint(drawing, selection, field) -> FieldHint { note,
  placeholder }`: the line under a field and what its empty box says. `items(drawing) -> Vec<(id, name)>`: a menu of
  the drawing's parts at the top of the inspector, with the commands under it, for parts that are hard to click or draw
  nothing yet (Plots). `SETS_FOLD`: Style rows under this fold are a drawing's symbol sets, and the palette ends with
  "Symbol sets…". `Session::run`; `Session::open` writes a drawn file again when an older build's writer wrote it
  differently and marks it changed (2.8's needsSave). `ComposerView::select(ids, cx)`.
- **`draw`** (shared by 9d/9e): `P` (grid steps, y up; `on_canvas`, `from_canvas`), `GRID_CM` (0.25), `GRID_PX`,
  `PT_PER_GRID`, `Outline`, `num` (a number as 2.8's code writes it), `coordinate(p)`.
  - `draw::text`: `plain(tex)`, `script_runs(tex)` (`R_{in}` as runs, siunitx read as it prints), `label_size(runs,
    font)`, `label_shapes(at, tex, px, paint)` (a label with its sub- and superscripts set).
  - `draw::annotate` (2.8's Annotate, in any TikZ picture): `Annotation` (2.8's JSON), `code(a)` and `parse(lines) ->
    (Annotation, lines taken)`, `palette(sets)`, `tool_kind(tool)`, `drawn(tool, points)`, `preset(name, centre)`,
    `item(a)` (its canvas item with handles), `fields(a)` / `set_field` / `title`, `moved` / `turned` / `flipped` /
    `reshape`, `is_behind`, `uses_arrows`, `patterns_used`, `pattern_definition`, `uses_2_5`, `text_keys`.
    `annotate::parse::read::{Cursor, grid, split}` (crate-wide) read a line of TikZ.
  - `draw::symbols`: `SymbolStore` (`sheets(options, wanted)`, `drawn(key, sheet)`, `symbol(options, id) ->
    Arc<Symbol { shapes, outline, pins, length }>`, `failure(options, id)`, `retry()`), `SymbolRequest`, `SymbolKind::{Path, Node, Pic}`:
    parts drawn by the user's own TeX, one page each, kept as vector shapes.
  - `draw::sets` (the symbol sets' TeX: `set(id)`, `pic_definition`, `shape_definitions(keys)`, `fluid_levels`, …),
    `draw::colour` (`tikz_colour`, `from_tikz`, `paint`, `tint`, `is_colour`).
- **`studios::plots`' form** (`form.rs`, 2.8.1's): `series_fields` / `set_series` / `as_kind` (another kind keeps what
  was typed in the fields both have), `axes_fields` / `set_axes`, `group_fields`. In a group the ids are a panel's,
  `p0-s1` and `p0-axis` (`place`, `target`, `panel_mut`), and `canvas::panel_rects` is where each is drawn; the plot
  around the panels is never changed. Commands `add-series`, `add-annotation`.
- **`studios::circuits::Circuits`** (`Circuits::new()`, in `studios::built_in()`): 2.8's `circuitikz` mode. Its model
  is 2.8's JSON (`{ elements, junctions, subcircuits }`; `subcircuits` is left out when there are none, so a drawing
  without blocks is saved exactly as before); the CircuiTikZ writer is byte for byte 2.8.1's on its 1188 dumped cases
  and 23 starters (`tests/fixtures/circuits.json`, from `tools/composer_dump`). Tools `select`, `wire` (Trace),
  `part:<catalogue id>` (a two-terminal part is dragged out, a placed one clicked), `part:subcircuit:<name>`
  (a reusable block, also listed in the palette's `Sub-circuits` group), `annotate:<shape>`, `preset:<name>`.
  Commands `group` (the selection becomes `sub1`, `sub2`, … with a pin where it ended open), `expand`
  (an instance's parts and wires take its place), `turn`, `turn45`, `flipx`, `flipy`. N22 keeps a part's package
  pin numbers in `pinNumbers` with `pinShow: "numbers" | "both"`. Code is read back a line at a time and kept only
  where writing it again gives the same line; the rest are raw blocks after the element they follow.
  - `studios::circuits::subcircuits`: `group(model, ids, shape_of) -> Option<String>` (a `SubCircuit { name, label,
    pins, elements, junctions }` in the block's own frame, plus a `SubCircuitPart` instance), `expand(model, ids,
    shape_of) -> Option<Vec<String>>`, `flattened(model, shape_of) -> Option<CircuitModel>` (blocks taken apart,
    depth first), `next_name(model)`. CircuiTikZ writes a block as `\tikzset{spectrum/subcircuit/<name>/.pic={`
    with `\coordinate (-pin)` for each pin, and an instance as `\pic (S1) at (x,y) {spectrum/subcircuit/<name>};`;
    its pins are `(S1-pin)`. A turned or flipped instance is that line in a scope that defines the block's pic again
    from its turned parts, so labels stay readable.
  - `studios::circuits::typst`: the drawing as Zap (`@preview/zap`) + CeTZ Typst code, and its reader.
    `zap_for(typst_version) -> "0.6.0" | "0.4.0"` (from each release's `typst.toml` compiler; 0.6 needs Typst 0.14,
    0.4 Typst 0.13), `code(model, raw, typst_version) -> Result<DiagramCode, StudioError>` (the whole Typst picture,
    its import line, `i`/`u`/`f` decorations, `siunitx`-style values as Typst maths, blocks flattened), `parse(
    picture, current) -> Result<Parsed, ParseError>`, `looks_like_zap(picture)`. Wires, resistors, capacitors,
    inductors, sources, diodes, transistors, op-amps, gates, ground and supplies, nodes and text map to Zap symbols;
    a part Zap hasn't is a labelled CeTZ box; an annotation is left out, and a Zap drawing's palette has no
    Annotate. Labels are TeX in the drawing and Typst maths in the code (`typst::maths`, both ways). A line the reader doesn't know is kept as a
    raw block (`Anchor::In("")` inside the picture, `"<"` before it, `">"` after) and put back where it was.
    `Circuits::to_code`/`parse`/`output` ("Typst (Zap)")/`draws` follow `DiagramLanguage::Typst`.
- Tests: `cargo test -p spectrum-diagram circuits` (writer, reader, edits, label layout, no overlapping labels,
  blocks grouped/placed/expanded and read back, Zap codegen and round trip, the studio through `Session`); the
  snapshot test adds `composer-circuit*` (its symbols drawn by this Mac's pdflatex).

## Session 9e: the Graphs & Flow backends (fletcher and Mermaid)

- **`studios::graphs::look`** (B-104): Fill, Line colour, Dashes and Thickness, for one box or arrow or many at once
  (`fields(model, selection)`, `set_field`; ids `fill`, `stroke`, `dash`, `width`; items that differ show "Choose…").
  `fill` and `stroke` are `#rrggbb` or an xcolor name or mix (`red!20`), worked out to `rgb(…)` for Typst. Typed in the
  code, dvipsnames' colours (`kit::is_typed_colour`), TikZ's `thick` and its kin, and Typst's `yellow`, `1pt + red` are read too. Width and
  Height are in cm. `draw::annotate::colours_of(swatches, id, label, fallback, value)`: the colour field with its own swatches.

- **`studios::graphs::fletcher`** (DC49, 2.8's `modes/fletcher/code.ts` over the backend's `latex/flowchart.js`):
  the Graphs model written as a Typst fletcher diagram, byte for byte 2.8.1's on its three fletcher starters.
  Two differences since (B-268): a label on the line says `label-side: center`, and an arrow whose sides aren't the
  ones facing each other names them (`<n1.south>`), a curved one bending as deep and to the same side as the canvas's.
  `fletcher_for(typst_version) -> "0.5.8" | "0.5.5"`, `code(model, raw, typst_version) -> Result<DiagramCode,
  StudioError>` (the import line follows the project's Typst version), `parse(picture, current: Option<&Drawing>) ->
  Result<Parsed, ParseError>` (every node and edge is written again, and only a line that comes back exactly is taken;
  the rest are raw blocks at their element, so nothing is quietly rewritten). Every shape 2.8's flowchart mode has:
  the automata (state, accepting, a start arrow), flowchart (cylinder, document, trapezium), model architecture
  (operator, stack, container with its ×N) and 2.5 shapes (terminal, manualInput, offPage, gain, takeoff, swimlane),
  with loops, bent arrows, junction signs, label sides and positions.
- **`studios::graphs::mermaid`** (DC48): all eleven `TEMPLATES` of `modes/mermaid/templates.ts` (flowchart,
  sequence, class, state, gantt, er, pie, xychart, mindmap, timeline, gitgraph), `template(id)`,
  `empty_model()`, `code(model)`, `parse(picture)`; and the render/export helpers of `render.ts` and `pdf.ts`:
  `config(dark)` and `SECURE` (the keys a diagram's own `%%{init}%%` line or front matter may not widen, dropped at
  any depth by `applied(dark, code)`), `svg_size(svg)`, `image_svg(svg)` (the SVG at its own width and height and
  with no container style, before it is rasterised), `RASTER_SCALE` (less for a side over 8,192 px), `png_size(png)` and `png_to_pdf(png, scale)`
  (one PDF page at the picture's CSS size, the PNG's pixels embedded as a Flate-compressed image).
  `draw_png(code) -> Result<Vec<u8>, String>` (11g-1: a Markdown ```mermaid block as the compile keeps it, light,
  by the Mermaid CLI; blocking, 60 s at most; its errors are in the UI's language). The CLI is looked for on `spectrum_compile::system_search_path()`,
  which it also runs with (B-269).
