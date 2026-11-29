### B. Top 10 Technical Landmines in Rust + GPUI

# |
Landmine |
Symptom |
Exact Prevention Strategy |

**1** |
**Re-entrant `Entity` Borrows** |
Runtime panic: `cannot read/update entity while it is already being updated`. |
Never call `other.update(cx, ...)` inside an entity update if `other` emits an event that synchronously calls back into `self`. Use `cx.defer(...)` or emit events after releasing mutable borrows. |

**2** |
**Blocking the UI Thread** |
Stuttering / dropped frames below 120Hz, beachball on macOS. |
Zero filesystem reads, git operations, PDF rendering, or regex over large files on the GPUI foreground thread. Always offload to `cx.background_executor()` or the Tokio bridge. |

**3** |
**`smol` vs `tokio` Reactor Panic** |
Panic: `there is no reactor running, must be called from the context of a Tokio 1.x runtime`. |
Never call `reqwest`, `tokio::process`, or `tokio::time` directly inside `cx.spawn`. Always wrap them in `spectrum_app::runtime::spawn_tokio(...)`. |

**4** |
**Broken CJK / Jyutping IME** |
Chinese/Cantonese input commits garbled text or candidate window appears at screen corner `(0,0)`. |
Implement every method of GPUI's `EntityInputHandler` accurately, especially UTF-16 offset conversion and `bounds_for_range` in window coordinates. Test with macOS Cantonese/Pinyin IME in Phase 2! |

**5** |
**Unbounded PDF / Shaped-Line Caches** |
RAM quietly climbs to 2+ GB when scrolling a long PDF or editing many files. |
Enforce strict byte-size LRU caps (128 MB for PDF tiles, 2,000 entries for `ShapedLine`) and drop GPU textures when tabs close or windows minimize. |

**6** |
**Dropped or Leaked `Subscription`s** |
Events silently stop firing (if subscription isn't stored) or entities never drop (strong `Entity` cycle). |
Store every `Subscription` in `self._subscriptions: Vec<Subscription>`; always capture `WeakEntity<Self>` in async tasks and child-to-parent references. |

**7** |
**PDFium Bundling & Signing** |
App crashes on launch with `dyld: Library not loaded: libpdfium.dylib` on another Mac or Windows PC. |
Pin prebuilt PDFium binaries with SHA-256 checksums, set `@executable_path/../Frameworks/libpdfium.dylib` rpath via `install_name_tool`, and sign `libpdfium.dylib` before notarizing the `.app`. |

**8** |
**macOS vs Windows Parity Drift** |
Works on macOS, fails to build or looks broken on Windows (console flashes, broken paths, DX12 quirks). |
Run GitHub Actions Windows build (`x86_64-pc-windows-msvc`) from **Phase 0** onward. Always use `PathBuf` (never `/` string concat) and `CREATE_NO_WINDOW` on every Windows child process. |

**9** |
**Unsafe FFI Boundaries** |
Segfaults or undefined behavior in Hunspell C++ or PDFium bindings. |
Keep `unsafe_code = "deny"` workspace-wide. Isolate all FFI into two tiny audited modules (`spectrum-checkers/src/hunspell_ffi.rs` and `spectrum-pdf/src/engine.rs`) behind safe Rust APIs. |

**10** |
**Scope Creep on Web-Native Widgets** |
Stalling for months trying to clone KaTeX DOM, Mermaid JS, or 9 overlapping web diagram modes in Rust. |
Strictly enforce the Section 3 Simplification Matrix: Math in chat = cached Typst/SVG; Settings = flat native form; Diagram Composer = **5 focused, visual direct-manipulation GPUI studios** (retiring 2.8.1's 4 redundant silos) with generated code in a secondary tab. Ship the core writing loop first! |

Opus 5.5 Session Playbook & Verification Commands

Run this exact 4-step loop for every single Opus 5.5 coding session:

- **Start of session:** Have Opus 5.5 read `CODING_STANDARD.md`, `ARCHITECTURE_LEDGER.md`, the relevant Phase section of this plan, and the specific 2.8.0 reference file(s) listed in Section 2B.

- **Implement one crate / vertical slice:** If a GPUI or GPUI Kit API fails to compile, inspect the actual local crate source in Cargo's cache rather than guessing.

- **Run the mandatory gate before committing:**
`cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo tree -d -p gpui`
(`cargo tree -d -p gpui` must report **zero duplicate `gpui` versions**!).

- **End of session:** Update `ARCHITECTURE_LEDGER.md` with any new public traits, globals, or events, check off the milestone in this HTML plan, and commit cleanly before starting the next session.

**First prompt for Opus 5.5:** Create the v3.0.0 workspace, `CODING_STANDARD.md`, `ARCHITECTURE_LEDGER.md`, perform the Phase 0 Dependency Upgrade Audit, and complete **Phase 0 only** — proving a pinned GPUI + GPUI Kit window launches in <100ms with all 12 Spectrum area swatches in Light & Dark mode.
