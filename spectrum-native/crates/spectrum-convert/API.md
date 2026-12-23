# spectrum-convert API

Pure crate (no GPUI): LaTeX ↔ Typst project conversion, Jyutping (xjyutping), and the figure and
table writers. Depends on spectrum-core, spectrum-compile, spectrum-checkers (masking), typst-syntax.

## Conversion (2.8's `convertService.js`)

- `latex_to_typst(root, doc, staging, &ConvertOptions, on_step) -> Result<Conversion, ConvertError>`
  (async, Tokio). The project at `root` is only read. The new project is written into `staging`,
  with `conversion/notes.md` and `.spectrum/conversion.json` (2.8's record format). The
  conversion needs pandoc ≥ the manifest's `pandoc.minimum.typst` and the built-in Typst.
  Beamer is refused.
- `typst_to_latex(..)`: same shape. The LaTeX made is checked by compiling it with `options.engine`
  (references with Biber).
- `convert_project(&AppPaths, root, doc, Target::{Typst, Latex}, &options, on_step) ->
  ConvertedProject { root, meta, conversion }`: 2.8's route. It makes a new project named
  "<name> (Typst)" or "<name> (LaTeX)", with `main_file` set; the source is untouched. A wrong
  extension or a missing document is `ConvertError::Refused`.
- `ConvertOptions { toolchain: Toolchain, engine: LatexEngine, typst_version, font_dirs, today }` (`font_dirs`: the bundled CJK fonts, for the LaTeX a check compiles; `today`: the user's own date, for the notes).
- Refused with a plain message: a file nested too deeply (about 60 levels), a table or grid of over 1,000 columns or 100,000 cells. pandoc is stopped after a minute on one file.
- `Conversion { main_file, checks: Checks, notes: Vec<Note>, record: Value, regions: Vec<Region> }`.
  `.recheck(dir, &options).await -> Checks` runs the checks again on an edited copy (the AI
  tidying's safety net).
- `Checks { compiles, diagnostics: Vec<CheckMessage>, labels: LabelCheck, references/citations:
  UseCheck, equations: Count, floats: BTreeMap<kind, Count> (FLOAT_KINDS), words: WordCheck,
  undefined_references, ok }`, with `floats_in_order()`. `ok` also needs `words.lost` empty; the words count each Chinese,
  Japanese or Thai character, and no numbers.
- `Note { file, line, text }`: what was approximated.
- `Region { id, kind, file, from, original }`: a part marked `spectrum:region` for tidying.
- AI tidying (`spectrum_convert::tidy`, 2.8's `convertTidy.js`, LT3): `tidy_regions(&TidyRequest { root, main_file, regions,
  to, options, skill: &TidySkill::parse(SKILL.md), model, token_limit: TOKEN_LIMIT, conversion: Some(&conversion) }, &ask,
  on_step) -> Tidy { regions: Vec<TidiedRegion { result: Replaced|Skipped|Kept, answers, fault }>, left, changes:
  Vec<FileChange { file, original, proposed }>, error }` (`.summary()` is 2.8's line). `ask: &Ask` is one model call
  (system, user) -> `Result<String, String>`; the app wires the quick model. Every answer is checked (`read_answer`,
  `check_replacement`) and compiled in a copy; the edits come back in `changes` for review and are never written; the
  TODO comments and the notes are (a file changed since the run read it gets no TODO, and the notes say so). `region_at`, `replace_region`, `user_message`, `worse`, `MAX_REGIONS`, `MAX_ANSWERS`.
- `ConvertError::{Refused, Tool, Io}`: Display is user copy; `.notice() -> UserNotice`, in the UI's language (`notices::convert`).
- Composer flowcharts are compiled to PDFs until session 9b rewrites them.

## Jyutping (`spectrum_convert::jyutping`, 2.8's `latex/jyutping.js` and `jyutpingService.js`)

- Setting and checks: `JyutpingSetting { mode, options, cjk_font }`, `JyutpingOptions`, `Lazy`,
  `JyutpingMode`, `JyutpingEngine`, `options_problem`, `jyutping_problem`, `request_problem`,
  `preamble_request_problem`, `is_cjk_font`, `jyutping_defaults`, `MAX_TEXT`.
- Preamble: `package_options`, `font_line`, `jyutping_preamble(text, &opts, font, engine, remove)`
  (CRLF kept), `has_chinese`, `loads_xjyutping`, `cjk_kind -> Option<CjkKind>`, `auto_additions`.
- Auto mode: `resolve_setting`, `jyutping_document(root, main, setting) -> Option<JyutpingDocument>`,
  `body_inputs`, `jyutping_transform(text, Role, additions)` (every line stays where it was),
  `write_auto_copy(root, main, doc, engine, base, fonts_dir) -> AutoCopy { root, main }`. Hand
  `AutoCopy.root` to `SynctexStore::keep(.., copy)`, and pass the log through `project_paths(log,
  copy_root, project_root)`.
- Package and fonts: `xjyutping_source`, `folder_problem`, `jyutping_search -> JyutpingSearch
  { tex, fonts }`, `XJYUTPING_FILES`, `BUNDLED_FONTS` (six CJK fonts with URLs and sha256),
  `DEFAULT_FONTS`, `bundled_fonts(dir)`.
- Preview: `preview_document`, `preview_problem`, `preview_cache_key`, `MAX_PREVIEW_TEXT`.
- Editor: `jyutping_wrap`, `jyutping_engine_line`, `clean_options`, `stored_setting`,
  `default_cjk_font`, `XJYUTPING_COMMANDS`, `XJYUTPING_ENVIRONMENTS`, `JYUTPING_SAMPLE`.

## Figures and tables (`spectrum_convert::floats`, 2.8's `latex/floats.js`, byte-exact)

- Models (serde camelCase, as 2.8's JSON): `FigureOptions`, `FigureSize`, `SizeMode`, `FigureSet`,
  `FigurePanel`, `FigureLayout`, `FigureLabels`, `FigureAlign`, `TableModel`, `TableEnv`,
  `TableLines`, `TableMerge`, `TablePartRule`, `TableNote`, `TableEdges`, `TableRules`.
- LaTeX: `figure_latex`, `figure_set_latex`, `diagram_latex`, `diagram_image_latex`, `table_latex`,
  `graphics_options`, `placement_of`, `width_arg`, `panel_width`.
- Typst: `figure_typst`, `figure_set_typst`, `figure_typst_include`, `table_typst`, `typst_markup`,
  `typst_text`, `typst_placement`.
- Markdown: `figure_markdown`, `table_markdown`.
- Table helpers: `merge_at`, `fit_merges`, `fit_part_rules`, `number_format`, `header_rows`,
  `table_notes`, `escape_cell`, `table_edges`, `table_rules`.

## Tests

`cargo test -p spectrum-convert`. The integration tests (`tests/convert_*.rs`,
`tests/jyutping_compile.rs`) run real pandoc, Typst and LaTeX, found by `tests/support.rs`
(`SPECTRUM_PANDOC`, `SPECTRUM_BUNDLED_DIR`, the app's data folder, the PATH). Each prints
"skipped: <reason>" when a tool is missing.
