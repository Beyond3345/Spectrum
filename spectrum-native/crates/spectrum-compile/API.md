# spectrum-compile API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-compile (depends on spectrum-core; tokio `process`)


- Engines: `EngineManifest::bundled()` (`assets/engines.json`, 3.0.0 pins, `.asset()` for `TARGET`),
  `sha256_file`, `verify_sha256`. `system_search_path()` (login shell + texbin/Homebrew, or MiKTeX/TeX Live;
  up to 4 s, call once off the UI thread), `with_tex_folder`, `find_executable(name, path)`, `version_of`.
  `Engines::new(&AppPaths, bundled_dir(), search_path, &manifest)`: `.tectonic()`, `.typst(pin)` (never the
  PATH's), `.pandoc()`, `.tectonic_biber()`, `.tinymist()`, `.installed_typst()` (oldest first), `.find(name)`, `.with_search_path(..)`.
- Downloads (2.8's layout under `DATA_DIR/engines`: `typst/<v>/typst`, `pandoc/pandoc`, `biber/biber` + `cache`,
  `tinymist/<v>/tinymist`; staging in `engines/tmp`): `Downloader::new(engines, manifest)` (a client per download from
  `spectrum_core::net::http_client()`). `.install(&EngineDownload::{Typst(v), Pandoc, Biber, Tinymist}, Option<UnboundedSender<
  DownloadEvent { received, total }>>, &CancelToken).await -> Result<PathBuf, DownloadError>` (SHA-256 while streaming, system
  tar, Mac universal → arm64 slice, 0755, rename into place; Typst/Biber/Tinymist already there are reused; one at a time per
  engine), `.remove(&engine)`, `.list().await -> EngineList { typst, pandoc, biber, tinymist }`. Callers stop a running Typst
  watch / Tinymist before install or remove. `DownloadError` Display is 2.8's copy, `.notice()`.
- System check: `SystemChecker::new().check(&engines, &manifest, again).await -> SystemReport { tools: Vec<Check> (8, 2.8's
  order), tex_real, tex_name, tectonic_biber, python }`; `Check { name, status: CheckStatus {Ok, Missing, Broken}, path,
  version, detail, hint }`. Successful probes are cached per file size/mtime; `again` reruns. `parse_version`, `tex_name`,
  `python_program(search_path)` (the Python DDGS runs: `SPECTRUM_PYTHON`, conda, PATH).
- Compile: `Toolchain::new(engines, data_dir)` (+ `typst_fonts`, `csl`, `crossref_filter`, Mac `sandbox`);
  `CompileRequest::new(root, main_rel, out_dir)` (`engine: LatexEngine`, `markdown_engine`, `bib_tool`,
  `trust: Trust {Normal, Trusted, Untrusted}`, `halt_on_error`, `draft`, `typst_version`, `typst_inputs`).
  `Runner::compile(&toolchain, &request, Some(tx)).await -> CompileOutcome` cancels the running one (kills
  its process group) first; `Runner::cancel()`; `Runner::close()` (project closed, app quitting: cancels, and none starts after;
  `idle().await` waits for it); or `compile(.., &CancelToken)`.
  `Runner::begin() -> CancelToken` then `compile_begun(token, ..)`: the same in two steps, so `cancel()` also ends what the
  caller prepares in between (`token.cancelled().await`, `CompileOutcome::stopped(engine, log)`). Events: `CompileEvent::Engine`,
  `Output(line)`. Outcome: `status` (Succeeded/Failed/Stopped/TimedOut), `engine`, `diagnostics` (project
  paths), `pdf` (build folder), `pdf_copy` (beside the source), `synctex` (hand to `SynctexStore::keep`),
  `log` (500 kB, its middle left out), `error`, `biber_missing`. `out_dir` is emptied per compile; `<out_dir>-tmp`, `<out_dir>-md`.
- Compile extras (session 3d), as request fields: `cache_dir` (`<cache>/<project id>`; `None` = a scratch build:
  nothing kept, no PDF beside the source), `fresh` (Recompile from scratch), `only_file` (Only the open chapter:
  `\includeonly`, one pass; outcome `only`), `page_colour` (`#rrggbb`; LaTeX by `page_colour_lines(tex, hex)` in
  a copy, Typst and Markdown too), `precompile` (pdfLaTeX preamble format in `build-files/<doc>/pdflatex.format`,
  made behind a good compile; `stop_preamble_formats()`), `source_copy: Option<SourceCopy { root, main }>` (TeX
  runs the copy, its folders first; log mapped by `copy_log_paths(log, from, to)`, outcome `synctex_copy` for
  `SynctexStore::keep`), `tex_dirs` / `font_dirs` (xjyutping, CJK fonts), `latexmk_engine`. Kept build files per
  document per engine (`build-files/<doc>/<engine>`, `.complete` last; one pass when nothing changed; a kept file
  TeX chokes on → once more from scratch), Biber skipped when nothing it reads changed (`<base>.bibrun`), latexmk
  in a kept folder of its own, each document's last good `.aux` in `aux-files/<doc>`, `\externaldocument`s
  compiled first when stale (outcome `linked`), `% !TEX recipe` / `% !TEX options` (untrusted: TeX's programs
  and safe options only, none where not confined). `external_documents(tex)`, `kept_aux_labels(cache, doc)`.
  `traditional_chinese(text)`: Traditional characters and no Simplified-only ones or kana.
  A Tectonic compile of a biblatex document downloads Spectrum's Biber first (needs `Toolchain.manifest`),
  streaming `CompileEvent::Status`. `CompileOutcome::refused(engine, why)`.
- Typst: compiles go through a kept `typst watch` per project when `cache_dir` is set (`stop_typst_watch(root)`
  before removing a Typst or closing a project); `export_typst(&toolchain, &request, TypstExport::{PdfA, PdfUa,
  Png, Svg, Html}, out_dir, &cancel) -> ExportOutcome { file, diagnostics, log, error }` (PNG/SVG zipped when
  several pages). Markdown: CJK fonts (Noto Serif SC/TC unless front matter names one), errors and warnings traced
  to `.md` lines, missing glyphs.
- Previews: `preview_document(tex, piece)`, `maths_document(preamble_tex, maths, display, Some((text, page)))`
  (`Rgb`, `MATHS_PREAMBLE`), `compile_preview(&toolchain, root, main_rel, document, engine, out_dir, &cancel)`
  (a confined scratch build from a copy), `preview_dir(cache, kind)`, `PREVIEW_MAX`.
- Status: `compile_status(engine, &output_lines)` (2.8's `compileStatus.ts`: "Running pdfLaTeX, pass 2: reading
  article.cls", Tectonic's download counts).
- Warm-up: `warm_up_tectonic(&toolchain, templates, marker, online) -> WarmUpState::{Idle, Preparing, Ready}`,
  `warm_up_state()`, `tectonic_online()`; gives way to a user's Tectonic compile.
- Trust and sandbox: `is_trusted(&paths, id, root)`, `set_trusted(..)` (`DATA_DIR/trusted-projects.json`,
  2.8's format). Mac: `CompileSandbox::new(data_dir, home)` (`confinement()`, sandbox-exec profile, thinned
  Biber and real python3 in `DATA_DIR/compile-cache`; `set_tectonic_gate(TectonicGate(..))`: behind a proxy a
  confined Tectonic reaches only that gate's port, with `gate_env`; `TECTONIC_HOSTS`); `blocked_notes(log, pass_log, confined, failed)`.

- `parse_tex_log(log, root) -> Vec<Diagnostic>`: pdfLaTeX/XeLaTeX/LuaLaTeX/Latexmk/Tectonic logs,
  errors first. `last_pass(log) -> Vec<String>` (unwrapped lines of the last TeX pass, for Preflight).
  `joined_lines(log)`: the log's lines with TeX's breaks at 79 columns taken out, counted as its engine does.
  `project_file(file, main_file, files) -> String` (a log location as a project file).
- `parse_typst_diagnostics(log, project_root, cwd) -> Vec<Diagnostic>`: `--diagnostic-format short`
  and the default human format.
- `Diagnostic { path, line, column, severity: Severity, message, kind: DiagnosticKind, context }`;
  `DiagnosticKind`: General, BadBox, UndefinedReference, UndefinedCitation, MissingFile, Bibliography,
  Typst, App.
- `Synctex::read(path, ansi_code_page)`, `Synctex::parse(text)`, `.forward(&tags, line) -> Vec<SyncBox>`,
  `.inverse(page, x, y) -> Option<SyncHit>`, `.inputs()`, `.input(tag)`. Points from the page's top left.
- `SynctexStore::new(root, <cache>/synctex, ansi_code_page)`: `.keep(doc, built, cwd, copy)`,
  `.edit(doc, page, x, y) -> EditHit { file, line, column }`, `.view(doc, file, line) -> Vec<SyncBox>`;
  errors `SynctexError` (NotCompiled, NoSource, NotInPdf, OutsideProject, Io, Meta), Display is user copy.
- `OldEncoding::read(bytes, known) -> Option<(text, Option<OldEncoding>)>` (UTF-8, else the encoding named or likeliest that
  gives the same bytes back), `OldEncoding::write(encoding, text) -> (bytes, now_utf_8)`, `.name()`. `decode_named(bytes, label) -> Option<text>`: a web page's bytes in the charset it names.
- `decode_synctex(bytes, label)`, `windows_code_page_label(code_page)`.
