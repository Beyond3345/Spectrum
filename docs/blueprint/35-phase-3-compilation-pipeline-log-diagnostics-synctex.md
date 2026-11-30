## PHASE 3 Compilation Pipeline, Log Diagnostics & SyncTeX
Compilation Pipeline, Log Diagnostics & SyncTeX
Crate: spectrum-compile

#### Exact Implementation Steps

- **Engine Discovery & PATH Resolution (`engines.rs`):**

- Port `engines.json` manifest & SHA-256 verification. Locate bundled `tectonic`, `typst`, `biber`, `pandoc` first; also probe login shell `PATH` + `/Library/TeX/texbin`, `/opt/homebrew/bin` (macOS) and MiKTeX/TeX Live registry paths (Windows).

- On Windows, always set `creation_flags(0x0800_0000)` (`CREATE_NO_WINDOW`) on every spawned engine process.

- **Build Runner, Live Output & macOS Seatbelt Sandbox (`runner.rs`, `sandbox.rs`):**

- Support Tectonic, Typst, pdfLaTeX, XeLaTeX, LuaLaTeX, Latexmk, and Markdown-to-PDF (via Typst/Pandoc), plus optional live console output in the PDF pane while compiling (`liveOutput`) and automatic post-compile checkpointing (`checkpointOnCompile`).

- Stream stdout/stderr line-by-line to UI log panel; enforce cancellation when a newer auto-compile triggers (kill entire process group cleanly).

- **Port exact macOS compile confinement (from `compileSandbox.js`):** Untrusted projects run under `/usr/bin/sandbox-exec` with isolated `TEXMFVAR` in `DATA_DIR/compile-cache`. Include two crucial macOS workarounds from 2.8.0:

• `thin_biber()`: detect universal Mach-O Biber (magic `0xcafebabe`), pre-thin this Mac's slice into `compile-cache/bin/<hash>/biber` and prepend to `PATH` so Biber never tries to invoke `lipo`/`xcodebuild` inside the sandbox.

• `real_python()`: resolve Apple's `/usr/bin/python3` shim via `xcrun --find python3` and symlink it into `compile-cache/bin/python/python3` so `latexminted` works confined.

- Port `trustService` ("Trust this project" lifts sandbox) and background Tectonic warmup on first launch.

- **Compile Extras, Engine Downloads & System Check (Sessions `3d`, `3e`):**

- Full Compile menu: Recompile all / from scratch, Fast draft mode, Precompile preamble (`.fmt`), Syntax check before compiling, Logs tab UI, Typst export formats (PNG/SVG/HTML/PDF-A/PDF-UA-1 with `alt-text.typ`), and Mermaid rendering in Markdown compiles.

- On-demand downloads for Typst versions, Tinymist, Pandoc, and Biber with SHA-256 verification, plus the Settings › System Tools health check (TeX, Biber, Python/ddgs).

- **Log Parser & Native SyncTeX (`log_parser.rs`, `synctex.rs`):**

- Port TeX/Typst error & warning regex parsers (file, line, severity, message, overfull hbox) so clicking any log item jumps directly to the editor line and displays inline diagnostics.

- Implement a pure-Rust `.synctex.gz` parser (`flate2`) supporting both forward search (source `(file, line, col)` → PDF `(page, x, y, w, h)`) and inverse search (PDF click → source line). For Typst, use Typst's native source-span jump support.

#### Definition of Done

Clicking the Spectrum Compile split button compiles LaTeX (Tectonic & TeX Live) and Typst projects, streams logs, and highlights errors in the editor.
SyncTeX forward and inverse coordinate lookup passes unit tests against fixture `.synctex.gz` files.
