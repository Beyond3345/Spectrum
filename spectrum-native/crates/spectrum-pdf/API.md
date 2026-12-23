# spectrum-pdf API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-pdf (session 4a: engine, cache, colours, panel; 4b adds selection, links, search, SyncTeX pulse, notes)


- PDFium: `cargo xtask fetch-pdfium [--target <triple>]` → `target/pdfium/<triple>/` (pins and SHA-256 in
  `assets/pdfium.json`, chromium/8179). `find_library()` / `candidates()`: `$SPECTRUM_PDFIUM`, `../Frameworks`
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
  `.path()`, `.page_lines(page) -> Option<Future<Result<Vec<TextLine>>>>`,
  `.page_frame(page) -> Future<Option<PageFrame>>` (`to_tex`, `from_tex`: between SyncTeX's sheet and the page as
  it is turned and cropped; also `PdfEngine::frame`; every box this crate gives is already on the page as drawn), `.pulse(Vec<PageBox>, colour, hold, cx)`
  (scrolls to the first box, holds, fades over 0.5 s; no boxes clears it), `.pulsing()`.
  `PdfPanelEvent::{Loaded { pages }, Failed(PdfError), ZoomChanged(Zoom), DoubleClicked { page, x, y }}` (page 0-based,
  points from its top left). Actions (`pdf`): ZoomIn, ZoomOut,
  FitWidth, FitPage; `bind_keys(cx)`: Mod-= / Mod-+ / Mod-- / Mod-0 / Mod-9 in context `PdfPanel`. Draws line
  icons `icons/ui/pdf-*.svg`: the app's asset source must serve `assets/icons` at `icons/` (session 1f).
- Snapshots: `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-pdf --test snapshot` → `target/snapshots/pdf-*.png`.
  Perf: `cargo test --release -p spectrum-pdf --test perf -- --ignored --nocapture` (`SPECTRUM_PDF_PERF=<pdf>`).
- Text (4b): `PdfEngine::lines(doc, page) -> Future<Result<Vec<TextLine { text, x, y, width, height }>>>` (points from
  the page's top left; `PdfError::Text`), `text::{join_lines, line_at(lines, y), find_words(lines, words) -> Range of
  lines}`, `PageBox { page (0-based), x, y, width, height }`. Text selection and notes: not yet (notes are 11c's).
- Navigation (4c, `nav.rs`): `PdfEngine::outline(doc) -> Vec<OutlineEntry { title, level, target: Option<PdfTarget> }>`,
  `.links(doc, page) -> Vec<PdfLink { area: PageBox, target: LinkTarget::{Page(PdfTarget), Web(url), Document} }>`,
  `.search(doc, query) -> Vec<Vec<PageBox>>` (each match's boxes, one per line; case ignored, any white space matches any,
  line breaks too; at most `MAX_MATCHES`). `PdfTarget { page, y: Option<f32> }` (points from the page's top).
  `text::{find_all(letters, query), match_boxes}`. `layout::Layout::with_spread(.., spread)` (two-page rows 1–2, 3–4;
  `bottoms`, `page_at_point`).
- PdfPanel (4c): `open_at(path, Some(page))` (another document: shows at once, at its page), `close()`, `go_to(PdfTarget)`,
  `go_to_page(page)` (held until the reader scrolls, so a settling pane width can't undo it), `spread`/`set_spread`,
  `sidebar() -> (open, SidebarTab::{Contents, Pages})`/`set_sidebar`, `outline()`, `set_source_contents(Vec<(title, level)>)`
  (Contents for a PDF without bookmarks), `open_find(window)`, `find_count()`, `present()` (full-screen
  `PresentationView` window; arrows, Space, Page Up/Down, Home/End, Escape back at the page reached),
  `set_accessory(Accessory)` (`Rc<dyn Fn(pdf_shown, &mut Window, &mut App) -> AnyElement>`: the app's part of the bar;
  never read the panel in it). Bar: sidebar switch, editable page box, zoom pill (from 360 px), fit switch (from 520 px),
  accessory, ··· menu (Find, Two-page view, Presentation mode, Page thumbnails, and zoom/fit when narrow).
  Events added: `PageChanged { page, count }`, `LayoutChanged`, `SourceHeading(ix)`, `DocumentLink`. Actions added:
  `NextPage`/`PreviousPage`/`FirstPage`/`LastPage` (Page Down/Up, Home, End), `Find` (Mod-F), `CloseFind` (Escape in `PdfFind`).
  A web link opens only `http(s):`/`mailto:` addresses.
- Session 11c: `select` (pure): `Letters`, `hit(letters, x, y)`, `word_at`, `line_at`, `text_of`; `PdfEngine::letters(doc, page)`.
  PdfPanel: drag selects text, Option/Alt-double-click a word (a plain double click stays SyncTeX's `DoubleClicked`), triple-click
  a line; `selected_text()`, `copy_selection`, `select_page(Option<page>)`, `clear_selection`; actions `Copy` (Mod-C) and
  `SelectAll` (Mod-A, the page in view). Notes: `set_notes(Vec<NoteMark { id, page (0-based), x, y, text }>)`, `notes()`,
  `show_notes()`; pins on the pages, the sidebar's Notes tab (`SidebarTab::Notes`). Right-click on a page: Copy, Select all on
  this page, Add a note here, Add to-do here, Send page to agent (6e). Events added: `AddNote { page, x, y }`, `AddTodo { page }`,
  `SendToAgent { page, x, y }`, `SendNotesToAgent(notes)` (the Notes list's Send to agent, all or one), `RemoveNotes(ids)`,
  `ClearNotes(ids)` (the app asks first). The pane's message wraps (at most 360 px wide).
- Review (7c): `PdfEngine::facts(path) -> Future<Result<PdfFacts { version, encrypted, title, author, lang, outline, tagged,
  fonts: Option<Vec<FontFacts { name, embedded, type3 }>>, pages: Vec<PageFacts { width, height, chars, small_chars (under
  6 pt), outside, text }> }>>` (read-only, on the PDFium thread; a password-shut PDF answers `encrypted` with no pages). No
  struct-tree alt text: pdfium-render has no safe API for it.
- Vectors (9c): `PdfEngine::vectors(doc, page) -> Future<Result<PageVectors { width, height, marks: Vec<PageMark::{Path(PagePath { steps:
  Vec<PathStep>, fill, stroke: Option<PathStroke> }), Text(PageWord)}> }>>`, points from the top left, y down, matrices applied; `Rgba`.
- `PdfPanel::set_empty(Fn(&mut Window, &mut App) -> AnyElement)` draws what shows with no PDF open. Find reads a page at a time between other jobs. `presentation::open` follows the panel's `Loaded`.
