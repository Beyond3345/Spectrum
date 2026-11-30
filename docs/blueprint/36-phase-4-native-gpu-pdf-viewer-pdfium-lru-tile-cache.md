## PHASE 4 Native GPU PDF Viewer (PDFium + LRU Tile Cache)
Native GPU PDF Viewer (PDFium + LRU Tile Cache)
Crate: spectrum-pdf

#### Exact Implementation Steps

- **PDFium Worker Thread (`engine.rs`):**

- Bind PDFium via `pdfium-render`. Because PDFium is not thread-safe across calls on the same document, dedicate a single actor thread (`std::thread` + crossbeam channel) owning the `PdfDocument`.

- Support atomic reload after recompile without losing current scroll position or zoom level (keep displaying the previous cached frame until the new page tile finishes rendering — zero white flash!).

- **GPU Tile Cache & Colour Modes (`cache.rs`, `view.rs`):**

- Render visible pages (plus 1 page above/below) at `zoom * window_scale_factor` into RGBA buffers, upload to GPUI `RenderImage`, and store in a bounded LRU cache (e.g. max 128 MB pixel budget — evict furthest pages automatically).

- Apply fast SIMD/LUT pixel transform on the worker thread for **Dark Mode** (smart luminance inversion preserving hue), **Sepia**, and **Paper** page colours.

- Support trackpad pinch-to-zoom, Cmd+/Cmd-, Fit-Width, Fit-Page, and continuous vertical scrolling.

- **PDF Extras, Presentation Mode, Typst Live & Markdown Preview (Session `4c`):**

- Two-page spread view, collapsible **PDF Sidebar** (Document Outline/Contents + Page Thumbnails), full-screen **PDF Presentation Mode** (`PdfPresentation`), per-document page memory, per-project layout memory (sidebar/view/split/zoom), and Download menu.

- **Typst Live preview** (incremental preview via Tinymist/Typst) and **Live Markdown Preview** (`MarkdownPreview` with Mermaid diagrams & math).

- **Interactive Overlays (`overlays.rs`, `notes.rs`):**

- Extract PDF text character bounding boxes (`PdfPageText`) for drag-to-select & copy, plus in-PDF text search (`Cmd+F`) with highlighted rects.

- Extract PDF internal/external link annotations (`PdfPageLinks`) so citations and ToC links jump smoothly or open URLs.

- Double-click triggers SyncTeX inverse jump to `spectrum-editor`; forward jump draws a fading Spectrum-coloured pulse rectangle on the target PDF region.

- Store sticky notes in the existing project notes JSON format; render pin badges on the PDF page and edit notes in a clean collapsible side drawer.

- Support export to PNG, SVG, HTML, and PDF/A (for Typst via CLI flags, for PDF pages via PDFium bitmap/image export).

#### Definition of Done

A 100-page scientific PDF with heavy TikZ figures scrolls smoothly at 60–120fps while keeping total PDF cache memory under 128 MB.
Double-click SyncTeX jump, text selection/copy, internal links, dark-mode page colours, and zero-flash reload on recompile all work.
