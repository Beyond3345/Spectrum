## PHASE 7 References, Zotero, Research Aggregator & Preflight Review
References, Zotero, Research Aggregator & Preflight Review
Crate: spectrum-references

#### Exact Implementation Steps

- **BibTeX & Citation Resolver (`bibtex.rs`, `resolve.rs`):**

- Parse/format `.bib` files (`biblatex` crate or custom lossless parser preserving comments/ordering).

- Convert pasted DOIs (Crossref content negotiation), arXiv IDs (arXiv Atom XML via `quick-xml`), and URLs into clean BibTeX entries and insert `\cite{key}` / `@key` at cursor.

- **Extensible Parallel Research Tab (`research.rs` & `sources/`):**

- **5 Default Pinned Sources (Zero-Key):** OpenAlex, Semantic Scholar, arXiv, Crossref, and PubMed — queried concurrently via `futures::future::join_all`, deduplicated by normalized DOI/arXiv/ISBN/title, and rendered in a virtualized GPUI list with one-click "Add to .bib".

- **8 Extended Built-In Sources (Zero-Key):** **DBLP** (CS/EE conferences & journals), **Europe PMC** (biomedical full text & bioRxiv/medRxiv), **INSPIRE-HEP** (high-energy physics & native BibTeX), **DOAJ** (peer-reviewed open-access journals), **ERIC** (education & social sciences), **HAL** (European open archive & theses), **DataCite / Zenodo** (datasets, software & benchmarks), and **Open Library** (textbooks & monographs via ISBN/edition).

- **5 Optional API-Key Sources (Off Until Configured):** **NASA ADS** (astronomy/physics), **CORE** (open-access repository full text, API v3), **IEEE Xplore** (electrical/computer engineering), **Springer Nature** (STM journals & books), and **Scopus** (institutional Elsevier key). Keys are stored exclusively in macOS Keychain / Windows DPAPI alongside provider keys.

- **Customizable Pinned Sources & Discipline Presets:** Users can choose which sources are **pinned** as quick pills in the Research tab (and reorder them) inside `Settings › Search & Web` (persisted in `settings.json` as `researchPinnedSources`, defaulting to the 5 core sources). The Research panel also includes a compact `+ Sources ▾` popover for one-off toggles and **Discipline Presets** (General, CS & Eng, Physics & Astro, Biomed, Books & Humanities, Datasets & Code).

- **Zotero Integration (`zotero.rs`):**

- Connect to local Zotero Better BibTeX / local API (and optional Zotero Web API) to browse collections and insert citations.

- **Reference Helper, Claims Ledger, Citation Assistant & Web Search (Session `7b`):**

- **Separate Reference Helper (quick `references` model):** Distinct from the Research tab; resolves pasted DOIs, arXiv IDs, URLs, or selected text into a draft card with an **entry/source type selector** (`@article`, `@inproceedings`, `@book`, `@online`, `@misc`, etc.), a **BibLaTeX (Biber) default | BibTeX** format toggle, duplicate check against `refs.bib`, and one-click Add & `\cite`.

- **Citation Standard Switcher & Automatic Preamble Rewriter (`style_switch.rs`):** Selectable bibliography standards right inside the Reference Manager with **APA 7** as default plus **Harvard**, **IEEE**, **Chicago**, **MLA**, **Vancouver**, **Nature**, **ACS**, and **Springer/LNCS**. When a user changes standard (or switches `BibLaTeX (Biber) ↔ BibTeX`), Spectrum automatically scans the main document's preamble, rewrites the bibliography `\usepackage` / options block (or Typst `#bibliography("refs.bib", style: "...")`) to match the new standard, and **strips stale/conflicting code** from the old standard (e.g., removing superseded `natbib`/`cite`/`\bibliographystyle`, stale `\DeclareLanguageMapping{...}{...-apa}`, or old `\addbibresource`/`\printbibliography` vs `\bibliography` pairs) as a single undoable edit with a brief status confirmation.

- **Research & Claims Ledger UI:** Saved research sessions, **Claims Ledger** ("Verify claims" against sources), "Draft related work", "Find citations for selection", "Deep research", and Web Search connections (Model built-in search, SerpApi/Google Scholar, Exa, Tavily, Brave Search, DDGS, Unpaywall).

- Note: Document Parsers (MinerU/Mathpix) and Change Template (template transfer) were explicitly removed by the user on 29 Nov and are not rebuilt.

- **Preflight Review Engine (Session `7c` — `review.rs`):**

- Pure-Rust static analyzers: undefined citations/labels, unused bibliography keys, compile/layout warnings (overfull boxes, missing figures), anonymity check (author names/emails/grants in blind submissions), accessibility checks (alt-text, PDF tagging), plus optional AI review pass.

#### Definition of Done

Pasting a DOI or arXiv ID generates a valid BibTeX entry; switching Citation Standards (APA 7 default → Harvard/IEEE/Chicago/MLA/Vancouver/Nature/ACS/Springer) automatically rewrites the document's bibliography `\usepackage`/preamble (or Typst `#bibliography`) and removes stale code; Research tab returns deduplicated results across all enabled academic sources (5 default + 8 extended zero-key + 5 optional-key), with user-configurable pinned pills in `Settings › Search & Web`.
Preflight Review reports missing references, anonymity leaks, and layout warnings with click-to-jump links.
