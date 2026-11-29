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
  version, detail, hint }`. Successful probes are cached per file size/mtime; `again` reruns. `parse_version`, `tex_name`.
- Compile: `Toolchain::new(engines, data_dir)` (+ `typst_fonts`, `csl`, `crossref_filter`, Mac `sandbox`);
  `CompileRequest::new(root, main_rel, out_dir)` (`engine: LatexEngine`, `markdown_engine`, `bib_tool`,
  `trust: Trust {Normal, Trusted, Untrusted}`, `halt_on_error`, `draft`, `typst_version`, `typst_inputs`).
  `Runner::compile(&toolchain, &request, Some(tx)).await -> CompileOutcome` cancels the running one (kills
  its process group) first; `Runner::cancel()`; or `compile(.., &CancelToken)`. Events: `CompileEvent::Engine`,
  `Output(line)`. Outcome: `status` (Succeeded/Failed/Stopped/TimedOut), `engine`, `diagnostics` (project
  paths), `pdf` (build folder), `pdf_copy` (beside the source), `synctex` (hand to `SynctexStore::keep`),
  `log` (200 kB), `error`, `biber_missing`. `out_dir` is emptied per compile; `<out_dir>-tmp`, `<out_dir>-md`.
- Trust and sandbox: `is_trusted(&paths, id, root)`, `set_trusted(..)` (`DATA_DIR/trusted-projects.json`,
  2.8's format). Mac: `CompileSandbox::new(data_dir, home)` (`confinement()`, sandbox-exec profile, thinned
  Biber and real python3 in `DATA_DIR/compile-cache`); `blocked_notes(log, pass_log, confined, failed)`.

- `parse_tex_log(log, root) -> Vec<Diagnostic>`: pdfLaTeX/XeLaTeX/LuaLaTeX/Latexmk/Tectonic logs,
  errors first. `last_pass(log) -> Vec<String>` (unwrapped lines of the last TeX pass, for Preflight).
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
- `decode_synctex(bytes, label)`, `windows_code_page_label(code_page)`.
