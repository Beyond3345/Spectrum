# spectrum-references API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-references (session 7: logic only; 7b/7c build the UI. Async network on Tokio; file IO blocking)


- `.bib`: `Bibliography::parse(text)` lossless (`to_string()` is byte-for-byte; `Item::{Text, Entry, Strings, Special}`;
  `Entry::{field, set, remove, set_key}` touch one field), `strings()`, `push(entry)`. 2.8's lenient reader `parse_bib_entries`
  → `BibEntry { kind, key, fields, at }`; `parsed_whole`, `line_of`.
- Entries: `Draft { kind, key, fields }`, `format_entry(&Draft, Style { biblatex, legacy_urls })`, `suggest_key`, `draft_problems`,
  `ENTRY_TYPES`, `Edition`/`edition_label`/`apply_edition`. Records: `Record` (CSL), `record_to_draft`, `to_bibtex`, `base_key`,
  `unique_key`, `parse_name`. Dedupe: `bib_identity`, `find_duplicate`, `build_bib_index`, `bib_records` (Review's, `duplicate_of`),
  `pick_bib_target`, `tex_includes_bib`. Input: `detect_input`, `split_lines`, `classify_line`, `parse_ris`, `parse_formatted`.
- Lookups: `Http::new(Endpoints)` (`Endpoints::local(base)` for tests; through the proxy in use, `tests/proxy.rs`; Crossref queue, retries, private-address guard),
  `Resolver { http, search }`: `record_from_doi/arxiv/url/isbn`, `find(&Lookup)`, `book_editions`. Adds (blocking IO inside, one
  lock): `resolve_references(.., model, preview)`, `resolve_items(.., style)`, `add_reference`, `new_entry`, `commit_reference(.., style)`,
  `append_entries`, `bib_context` → `Resolved { results: Vec<ItemResult>, bib_file, bib_included, style, keys }` (`added()` keys for Zotero).
- Agent tools (2.8's `researchTools.js`, the tools server's and later the in-app agent's): `bib_entries(root, file, main) ->
  Vec<BibBrief>` (blocking), `search_bib(entries, query)`, `literature_search(&Resolver, query, limit) -> Vec<LiteraturePaper>`
  (OpenAlex, then Semantic Scholar, then arXiv), `fetch_bibtex(&Resolver, id, author, year) -> FetchedBibtex { bibtex, level:
  MatchLevel, found, note }` (a weak title match is `RefError::NotFound` listing the nearest five).
- `SearchConfig::from_settings(&AppSettings, &KeyStore)` (`.provider`, `.connections`, `.model: LlmConfig` — the main
  model the `llm` connection searches with), `reference_records`, `web_search`. `Model { client, config }` for the
  model calls (split, triage).
- `research`: `sources::{Source (.needs_key), all_sources, source, available(source, &keys), Preset, pinned_sources, DEFAULT_PINNED}`
  (21 adapters; NASA ADS, CORE v3, IEEE Xplore, Springer Nature, Scopus need a key), `search_research(root,
  &ResearchQuery, &ResearchKeys, Services)` → `ResearchSession` (`.spectrum/research/<id>.json`, 2.8's shape), `merge_results`,
  `mark_in_bib`, `get/list/update/delete_session`, `add_results`. `ResearchKeys::from_settings(&AppSettings, &KeyStore)`
  (`source_keys`, `source_key(id)`); `set_source_key(settings_file, &KeyStore, id, key)` (key in the keystore, reference in
  settings' `researchSourceKeys`). Agent tasks: `deep_research`, `related_work`, `verify_claims` → `ResearchTask { title, skill,
  persona, plan, prompt, research }`. A result's files (RS7): `open_note(root, id, rid)` (`research/notes/<stem>.md`, made
  once) and `fetch_pdf(&Http, root, id, rid, unpaywall_email)` (arXiv, Unpaywall, the open copy → `research/papers/`) →
  `KeptFile { path, existing }`; `note_text(&ResearchResult, &ResearchSession)`. Web search's `ddgs` runs Python's `ddgs`;
  the `llm` connection is the model's own search (WS1/WS3, `search/native.rs`), the main model's provider asked for
  `spectrum_ai::web_search`'s request and only the pages it reports kept.
- `suggest_citations(&Resolver, Option<&SearchConfig>, Option<&Model>, passage, max)` → `Suggested { queries, papers: Vec<Suggestion>,
  note }` (Find citations for selection). Claims ledger (`.spectrum/research/claims/<id>.json`, 2.8's): `list_claims`, `delete_claim`,
  `ordered_claims(&rows, worst)`, `ledger_counts`, `ledger_markdown`, `claim_todo`; `ClaimRow`, `Rating`, `ReadIn`.
- Citations: `citation_command(main_source)` (`\parencite` / `\citep` / `\cite`), `format_citation(CiteSyntax, command, keys,
  Option<&Locator { kind: LocatorKind, value }>)`.
- Citation Standard: `CitationStandard` (9; `label`, `biblatex_style`, `bibtex_style` (MLA none), `typst_style`, `numeric`),
  `detect_setup(text, DocLanguage) -> BibSetup { standard, style, biblatex, bib_files }`, `switch_standard(text, DocLanguage, to,
  biblatex, bibs, outside) -> Switched { text, summary }` (rewrites biblatex/natbib/plain BibTeX or Typst `#bibliography`, takes out the
  old standard's code; citation commands stay defined: `natbib=true`, or `\parencite` to `\citep`; `summary` names what is left
  to do by hand; `outside` is `setup_files(root, doc)`, the files the document reads: a setup in one of them is an error that
  names it, and a class that loads natbib gets `\\setcitestyle`), `one_edit(old, new) -> (range, text)` for one undo step.
- `Zotero::new(http, data_dir)` (`zotero.json`, 2.8's file), `.with_keys(Arc<dyn VariableStore>)` (the key in the keystore under
  `zotero`, moved there from 2.8's file on first read; the file keeps `serverId`): `status`, `authorise`, `cancel_prompt`,
  `forget_key`, `search_library`, `import_refs`, `pick_citation`, `sync_collection(root, &SyncOptions) -> SyncOutcome`;
  `item_from_entry`, `clean_entry`.
- `review`: `ReviewInput::read(root, doc, log, failed, Option<PdfFacts>)` (+ `diagnostics`, `anonymous`, `accessibility_tags`),
  `run_review` → `Vec<Finding { group, severity, message, file, line, page, fixable }>` (`.id()`, `.place()`), `review_gaps`,
  `check_references`. `PdfFacts.figures_without_alt` is `Option` (`None`: tags not read, says so). 7c: `verify_entries(root,
  doc) -> BibChoice { entries, read }` (the `.bib` files the document loads, else every one, and what was read), `check_head`,
  `check_counts`, `check_report`, `date_words`; the AI review `AiPlan::read(root, doc)` (`document_files` in reading order,
  `review_parts` at `REVIEW_BUDGET` 160k characters, the `.bib` keys) `.request(part, summary, &findings) -> spectrum_ai::Request`,
  `.read_answer(part, text) -> AiReview { summary, strengths, score, confidence, findings: Vec<AiFinding>, limits, files }`
  (`read_review`: JSON past `<think>` and single backslashes, each point anchored by its quote), `.part_line`, `.parts_limit`,
  `merge_part`; `Results { groups: HashMap<Group, GroupResult { doc, findings, gap, waiting, pages }>, exist: Option<Result<Verified,
  String>>, ai: Option<Result<AiReview, String>> }` with `.counts_line(&hidden)` and `.report(doc, at, &hidden)` (Copy report),
  `exist_id`, `score_line`.
- Errors: `RefError` (Display = user copy, `.notice()`). Tests: `tests/{bib_roundtrip,resolve,research,zotero,review}.rs` on a local
  server (`tests/support`), fixtures in `tests/fixtures`.
