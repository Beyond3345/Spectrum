# spectrum-pdf API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-pdf (session 4a: engine, cache, colours, panel; 4b adds selection, links, search, SyncTeX pulse, notes)


- PDFium: `cargo xtask fetch-pdfium [--target <triple>]` → `target/pdfium/<triple>/` (pins and SHA-256 in
  `assets/pdfium.json`, chromium/8125). `find_library()` / `candidates()`: `$SPECTRUM_PDFIUM`, `../Frameworks`
  (macOS bundle), beside the exe, then that cache. Tests needing it print "skipped" without it; CI fetches it.
- `PdfEngine::shared()` (or `start(lib)`): one `pdfium` thread per process owns every document (crossbeam queue);
  clone the handle freely. `.open(path) -> Future<Result<PdfDoc { id: DocId, path, pages: Vec<PageSize> }>>` (reads
  the file into memory first: no lock on it), `.render(RenderRequest { doc, page, scale, colour, rects:
  Vec<PixelRect> }) -> Future<Result<Vec<Bitmap { rect, bgra }>>>` (one page load for all rects; dropping the
  future skips it), `.close(doc)`. Futures are runtime-free (oneshot): await in `cx.spawn` or `block_on`.
  A reload is a new `DocId`. `page_pixels(size, scale)`. `PdfError` (Display is user copy). No `unsafe` anywhere.
- `PageColour::{White, Cream, Sepia, Grey, Dark, Black, Dimmed}` (`From<PdfPageLight/PdfPageDark>`), `.paper()`;
  applied on the PDFium thread as 2.8's CSS (multiply / invert + hue-rotate / brightness) via a 9×256 LUT.
- `cache::TileCache<T>` (`DEFAULT_BUDGET` 128 MB): `insert(TileKey { doc, page, scale (‰), colour, tile }, v,
  bytes, Focus) -> evicted` (other doc/scale/colour first, then furthest page, then LRU), `get`, `page_tiles`,
  `retain`, `clear`, `bytes`, `peak`.
- `layout::{Layout, Zoom::{FitWidth, FitPage, Scale}, PAD, GAP, MIN_ZOOM, MAX_ZOOM, TILE (1024 px)}`: `Layout::new(
  sizes, zoom, viewport)`, `.visible`, `.page_at`, `.bucket(scale_factor)`, `.wanted(scroll, viewport, bucket)`
  (tiles in view ± half a view, nearest first); `Zoom::stepped(scale, n)` (×1.1, 2.8's).
- `PdfPanel::new(window, cx)`: `.open(path)` (also reloads, no flash), `.set_page_colour`, `.set_zoom`/`.zoom()`,
  `.page() -> Option<(page, count)>`, `.cache_bytes()`, `.release_textures(cx)` (call when hidden/minimised).
  `PdfPanelEvent::{Loaded { pages }, Failed(PdfError), ZoomChanged(Zoom)}`. Actions (`pdf`): ZoomIn, ZoomOut,
  FitWidth, FitPage; `bind_keys(cx)`: Mod-= / Mod-+ / Mod-- / Mod-0 / Mod-9 in context `PdfPanel`. Draws line
  icons `icons/ui/pdf-*.svg`: the app's asset source must serve `assets/icons` at `icons/` (session 1f).
- Snapshots: `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-pdf --test snapshot` → `target/snapshots/pdf-*.png`.
  Perf: `cargo test --release -p spectrum-pdf --test perf -- --ignored --nocapture` (`SPECTRUM_PDF_PERF=<pdf>`).
