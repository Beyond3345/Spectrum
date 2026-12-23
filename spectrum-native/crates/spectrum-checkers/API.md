# spectrum-checkers API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-checkers


- `Lint { range, message, suggestions: Vec<Fix>, fixable, source: LintSource, rule }`; `range` is a byte
  range in the source. `Fix::{Replace, Remove, InsertAfter}`. `LintSource::{Grammar, Spelling}`.
- `DocKind::{Latex, Typst, Markdown, Plain}` (`from_path`), `Dialect::{EnAu (default), EnUs, EnGb, EnCa, EnIn}`.
- `mask(source, kind) -> String` (same byte length, newlines kept; of a LaTeX preamble only the title is prose),
  `prose_words(masked) -> Vec<Range>` (none with a digit in it),
  `joined_words(masked, joiners)` (a dictionary's WORDCHARS join letters too). The checkers and `LanguageRuns.prose` read a
  LaTeX word with accent commands in it (`Schr\"odinger`) as one `x`, as they do a formula; `mask` keeps its pieces.
- `SpellChecker::new(aff, dic)`: `check`, `suggest`, `add`, `add_dic`, `encoding`. Send, not Sync. The only
  `unsafe` (`hunspell_ffi.rs`); `build.rs` compiles `../native/hunspell/core`.
- `EnglishSpeller::open(dictionaries_dir, dialect)`: 2.8's dialect chains and self-tests; `check(source, kind)`
  (suggestions empty: ask `suggest(word)`), `is_correct`, `add_word`. Send, not Sync. `DownloadedSpeller`: a downloaded
  language's, by the same rules, `is_correct` and `suggest`. `left_alone(word)`: acronyms, camelCase names, digits.
- `GrammarChecker::new(Some(dictionaries_dir))`: Send + Sync, allocates nothing until the first
  `check(source, kind, &GrammarOptions, own_words, &AtomicBool) -> GrammarReport { lints, parts, done, failure }`.
  Paragraph lint cache: a re-check after an edit re-lints one paragraph.
- `LanguageTool::new(server).check(..).await -> GrammarReport` (async reqwest; no server management).
- Perf: `cargo test --release -p spectrum-checkers --test perf -- --ignored --nocapture`.

## Languages (session 5d; `catalogue.rs`, `detect.rs`, `install.rs`, `languagetool/server.rs`)

- `Lint.kind` (Harper/LanguageTool category for the panel). `GrammarOptions.runs` / `LanguageToolOptions.runs`: check only these byte
  ranges (one language's paragraphs).
- `catalogue::Catalogue::bundled()` (`assets/languages.json`, 2.8's 90 languages with pinned URL + SHA-256 + bytes): `entry(tag)`,
  `listed(&settings.languages)` (known tags, max `MAX_LANGUAGES`, en-AU when empty); `dictionary_state(data_dir, entry) ->
  DictionaryState`, `downloads_dir`, `is_installed`, `aff_encoding`, `language_name(tag)`, `names_list(&[tag])` ("German and Korean").
- `detect`: `Detector::new()`, `verdict(..)`, `runs(text, kind, &languages, &mut Vote) -> LanguageRuns { runs_of(lang), languages() }`:
  2.8's order (markup: babel, polyglossia, Typst `text(lang:)`, Markdown `lang`, Pandoc spans; then script; then a dictionary vote
  through the caller's `Vote` returning `VoteAnswer { words, accepted, missing }`). `resolve`, `listed_for`, `fallback_of`, `script_of`;
  OpenCC: `stray_simplified`, `traditional_of`, `chinese_forms`.
- `install`: `install_dictionary(..).await` (SHA-256, encoding, self-test, atomic, cancellable), `open_dictionary(data_dir, tag,
  bundled_dir) -> DownloadedSpeller`, `prune_dictionaries(data_dir, keep)` (leaves this run's own installs under way alone); `LanguageToolPins::bundled()` (`assets/languagetool.json`: LanguageTool 6.8 + Temurin per
  platform), `install_languagetool(..).await` (clears what stopped downloads left first) with `Progress`, `remove_languagetool`, `installed_java`, `languagetool_folder`.
- `LocalServer::new()` (Arc): `ensure(java, folder).await -> url` (a free localhost port), `touch`, `stop`, `is_running`, `stopped`;
  stops itself after `IDLE` (10 min) unused; `end_for_quit()` ends it at once, without waiting, and starts no other. A crash or a
  forced quit of Spectrum ends it too (a shell in its process group; a job on Windows). The LanguageTool client never uses a proxy. `languagetool_on(data_dir)` /
  `set_languagetool_on` (`DATA_DIR/languagetool.json`).
