## Cargo Workspace Layout & Pinned Dependency Stack

Splitting the codebase into **17 focused crates** keeps incremental `cargo check` cycles fast (critical when Opus 5.5 iterates),
prevents spaghetti imports, and enforces a hard boundary: **only the UI crates (`spectrum-theme`, `spectrum-ui`, `spectrum-editor`, `spectrum-pdf`, `spectrum-diagram`, `spectrum-app`, and `spectrum-win-setup`) may depend on `gpui`**.
All 10 domain/service/tooling crates are pure Rust so they compile in seconds and run headless tests without a window server.

```
spectrum-native/
├── Cargo.toml                  # Workspace manifest + [workspace.dependencies] + [workspace.lints]
├── rust-toolchain.toml         # Pinned stable Rust channel (e.g., 1.86.0) + rustfmt + clippy
├── rustfmt.toml                # Unified formatting config
├── clippy.toml                 # Complexity & cognitive-load limits
├── justfile                    # Canonical dev, check, test, bench, and bundle commands
├── assets/                     # Icons (SVG), bundled fonts, palette.json, engines.json
├── crates/
│   ├── spectrum-core/          # [Pure] Paths, project model, settings, fs watcher, events, AppError
│   ├── spectrum-compile/       # [Pure] Tectonic/Typst/TeXLive runner, sandbox, log parser, SyncTeX
│   ├── spectrum-lsp/           # [Pure] Async JSON-RPC 2.0 client for TexLab & Tinymist
│   ├── spectrum-checkers/      # [Pure] In-process harper-core + Hunspell C++ FFI + LanguageTool
│   ├── spectrum-ai/            # [Pure] Streaming LLM clients, Rust agent loop, MCP/ACP, keyring
│   ├── spectrum-references/    # [Pure] BibTeX, DOI/arXiv, 18-Source Research Aggregator, Zotero, Review
│   ├── spectrum-git/           # [Pure] Checkpoints, diffs (similar), git2/gix, GitHub Device OAuth
│   ├── spectrum-convert/       # [Pure] LaTeX <-> Typst converter, typst-syntax, Jyutping engine
│   ├── spectrum-theme/         # [GPUI] 12-area Spectrum palette, Light/Dark/System, typography tokens
│   ├── spectrum-ui/            # [GPUI] Thin Spectrum-themed facade over GPUI Kit (gpui-component)
│   ├── spectrum-editor/        # [GPUI] Rope buffer, Tree-sitter, virtualized viewport, IME, Vim/Emacs
│   ├── spectrum-pdf/           # [GPUI] PDFium worker pool, LRU GPU tile cache, SyncTeX, sticky notes
│   ├── spectrum-diagram/       # [GPUI] Consolidated 5-studio visual Diagram Composer (Circuits, Structures, Maths, Plots, Graphs)
│   ├── spectrum-win-sandbox/   # [Win32] Pure-Rust AppContainer / Low-IL + Job Object isolation worker
│   ├── spectrum-win-setup/     # [Win32/GPUI] Modern branded Windows installer, updater, repair & uninstaller
│   ├── spectrum-xtask/         # [Build] Cross-platform dep fetcher, TexLab builder, DMG & Setup packager
│   └── spectrum-app/           # [GPUI] Binary entry, Tokio bridge, windows, menus, workspace assembly
└── scripts/                    # Engine downloader, PDFium fetcher, macOS DMG & Windows Setup helpers
```

### Exact Crate Selection (JS/Web → Rust Native Mapping)

Subsystem |
Current Spectrum (Web/Node) |
Target Rust Crate / Strategy |
Why This Choice |

**UI Framework & Component Kit** |
Tauri 2 + React 18 + CSS |
`gpui` + **GPUI Kit** (e.g. `gpui-component`) wrapped in `spectrum-ui` |
Direct Metal / DX12 GPU rendering at 120Hz, plus battle-tested native buttons, inputs, modals, popovers, resizable panes, dock/tabs, tables, and virtual lists out of the box—saving weeks of primitive boilerplate. |

**Async Runtime** |
Node.js event loop + Fastify |
GPUI foreground executor + shared `tokio` multi-thread runtime |
GPUI uses `smol` internally; bridging to a single shared `tokio` runtime lets us use `reqwest`, `notify`, MCP, and LSP cleanly. |

**Text Buffer** |
CodeMirror 6 (`@codemirror/state`) |
`ropey` + custom UTF-8/UTF-16 line-index & transaction undo tree |
O(log N) edits on huge `.tex` files, minimal memory, native slice iterators. |

**Syntax Highlighting** |
Lezer + `codemirror-lang-typst` |
`tree-sitter` + `tree-sitter-latex`, `tree-sitter-typst`, `tree-sitter-md`, `tree-sitter-bibtex` |
Incremental sub-millisecond AST reparsing; also powers folding and outline fallback. |

**PDF Rendering** |
`pdfjs-dist` + `pdf-lib` |
`pdfium-render` (dynamically linked `libpdfium` / `pdfium.dll`) |
C++ native speed, accurate scientific font/TikZ vector rendering, text extraction & link rects. |

**Spell & Grammar** |
`nodehun` (N-API) + Harper WASM |
`harper-core` (direct Rust crate) + `cc` FFI to existing `native/hunspell/core` |
Zero WASM or N-API overhead; reuses existing audited Hunspell C++ source and dictionaries. |

**Git & Diffs** |
`isomorphic-git` + `diff` |
`git2` (or `gix` for read paths) + `similar` |
Orders of magnitude faster status/commit/checkout than JS `isomorphic-git`. |

**AI & Agents** |
LangGraph + LangChain + MCP/ACP SDK |
`reqwest` (rustls) + `eventsource-stream` + custom Rust state-machine agent + `rmcp` / JSON-RPC |
Transparent, debuggable tool loop with zero JS dependency bloat and full cancellation control. |

**Markdown & SVG** |
`react-markdown` + `katex` + `mermaid` |
`pulldown-cmark` → GPUI elements; `resvg`/`usvg` for SVG & math previews |
Native GPU text rendering for AI chat; math snippets rendered via fast Typst-to-SVG or cached raster. |

**Secrets & Paths** |
`keyStore.js` + Tauri paths |
`keyring` + `directories` + `notify` |
Native OS keychain, standard Application Support / AppData paths, OS file-change events. |

### Dependency & Bundled Component Upgrade Audit (for v3.0.0)

During the v3.0.0 rebuild, **check upstream for newer stable releases of every bundled dependency and native checker**
and upgrade them in lockstep rather than blindly copying 2.8.0 pins. Record every updated version, SHA-256 checksum, and licence
in `engines.json`, `checkers.lock.json`, `Cargo.lock`, and `THIRD_PARTY_NOTICES.md`:

Component |
Current 2.8.0 Pin |
v3.0.0 Upgrade Action for Opus 5.5 |

**Harper (Grammar)** |
`3.0.0` (WASM) |
Check latest `harper-core` on crates.io / Automattic GitHub; switch from WASM to direct Rust crate dependency and verify LaTeX/Typst masking tests pass. |

**Hunspell (Spelling)** |
`1.7.6` (C++ via N-API) |
Check latest stable tag on `hunspell/hunspell`; vendor updated C++ sources in `native/hunspell/core`, update `checkers.lock.json` hashes, and compile directly via `cc`. |

**Dictionaries** |
SCOWL `2026.02.25` / AussieDic `3.1.0` / `wooorm` |
Check upstream SCOWL, AussieDic, and `wooorm/dictionaries` commits; re-run catalogue licence & UTF-8/word verification checks. |

**Typst & `typst-syntax`** |
`0.15.1` |
Check latest stable Typst release; update both the bundled `typst` binary (macOS arm64/x64 + Windows x64 SHA-256s in `engines.json`) and the `typst-syntax` Rust crate in lockstep. |

**Tectonic, TexLab, Tinymist, Pandoc, Biber, LanguageTool** |
Tectonic `0.17.0`, TexLab `5.26.0`, Tinymist `0.15.10`, Pandoc `3.12.1`, Biber `2.17`, LanguageTool `6.8` |
Verified in `DEPENDENCY_AUDIT.md`: upgrade **Pandoc → `3.14`**, **Tinymist → `0.15.12`**, **`harper-core` → `3.2.0`**, **AussieDic → `3.1.1`**; **keep Biber `2.17`** (required by Tectonic's biblatex bundle); keep Tectonic `0.17.0`, Typst `0.15.1`, TexLab `5.26.0`, LanguageTool `6.8`; pin **PDFium `chromium/8125`**, **`gpui-kit = 0.11.0`** + **`gpui-pre = 0.3.14`**, and vendor `tree-sitter-bibtex`. |

**PDFium, GPUI, GPUI Kit & Rust Crates** |
New for v3.0.0 |
Pin latest stable `pdfium-binaries` release (with SHA-256), latest compatible **GPUI Kit + `gpui`** pair, latest `tree-sitter` grammars, and latest Rust crate releases; verify with `cargo audit` / `cargo outdated`. |

**Bundled Fonts, Skills & `xjyutping`** |
2.8.0 snapshots |
Check for upstream updates to `xjyutping`, bundled mono/CJK fonts, and K-Dense skills; update `THIRD_PARTY_NOTICES.md` for every bumped asset. |

Section 02B
