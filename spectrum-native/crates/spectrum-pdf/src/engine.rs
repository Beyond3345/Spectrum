//! The PDFium actor: one thread owns the library and every open document, and works through a
//! crossbeam queue. PDFium isn't thread-safe and pdfium-render binds it once per process, so
//! [`PdfEngine::start`] starts that thread once and every handle shares it. No `unsafe` is needed:
//! pdfium-render's API is safe.
//!
//! A document is read into memory before PDFium opens it, so the file stays free for the next
//! compile to overwrite (Windows locks open files) and a half-written PDF fails cleanly. Reloading
//! is opening the new file as another document: the caller keeps showing the old one's tiles until
//! the new ones are ready, then closes the old one.

use crate::colour::PageColour;
use crate::facts::PdfFacts;
use crate::nav::{MAX_MATCHES, OutlineEntry, PdfLink};
use crate::text::{PageBox, TextLine, join_lines};
use crossbeam_channel::{Receiver, Sender, TryRecvError, unbounded};
use futures::channel::oneshot;
use pdfium_render::prelude::{
    PdfBitmap, PdfBitmapFormat, PdfDocument, PdfPage, PdfRenderConfig, Pdfium,
};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, thiserror::Error)]
pub enum PdfError {
    #[error("PDFium isn't installed (looked for {0}); run `cargo xtask fetch-pdfium`")]
    NoLibrary(String),
    #[error("Couldn't load PDFium from {path}: {detail}")]
    Library { path: PathBuf, detail: String },
    #[error("Couldn't open {path}: {detail}")]
    Open { path: PathBuf, detail: String },
    #[error("Couldn't draw page {page}: {detail}")]
    Render { page: u32, detail: String },
    #[error("Couldn't read the text of page {page}: {detail}")]
    Text { page: u32, detail: String },
    /// The document was closed, or the PDFium thread stopped.
    #[error("The PDF is no longer open")]
    Closed,
}

impl PdfError {
    /// What the pane says, in the UI's language (`Display` stays English, for the logs).
    pub fn message(&self, locale: spectrum_ui::i18n::Locale) -> String {
        use spectrum_ui::i18n::Message as _;
        use spectrum_ui::i18n::pdf::Key as T;
        match self {
            Self::NoLibrary(path) => T::ErrorNoLibrary.fill(locale, &[("path", path)]),
            Self::Library { path, detail } => {
                T::ErrorLibrary.fill(locale, &[("path", &path.display()), ("detail", detail)])
            }
            Self::Open { path, detail } => {
                T::ErrorOpen.fill(locale, &[("path", &path.display()), ("detail", detail)])
            }
            Self::Render { page, detail } => {
                T::ErrorRender.fill(locale, &[("page", page), ("detail", detail)])
            }
            Self::Text { page, detail } => {
                T::ErrorText.fill(locale, &[("page", page), ("detail", detail)])
            }
            Self::Closed => T::ErrorClosed.text(locale).to_owned(),
        }
    }
}

/// One open document. A reload is a new one, so it doubles as the document's version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocId(u64);

#[cfg(test)]
impl DocId {
    pub(crate) fn test(id: u64) -> Self {
        Self(id)
    }
}

/// A page's size in PDF points (1/72 in), after its rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone)]
pub struct PdfDoc {
    pub id: DocId,
    pub path: PathBuf,
    pub pages: Vec<PageSize>,
}

/// A rectangle in a page's pixels at some scale, from its top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Rendered pixels: BGRA (PDFium's order and GPUI's), `rect.width * rect.height * 4` bytes, opaque.
#[derive(Debug, Clone)]
pub struct Bitmap {
    pub rect: PixelRect,
    pub bgra: Vec<u8>,
}

/// What to draw: regions of one page, so PDFium loads the page once for all of them.
#[derive(Debug, Clone)]
pub struct RenderRequest {
    pub doc: DocId,
    /// 0-based.
    pub page: u32,
    /// Pixels per point.
    pub scale: f32,
    pub colour: PageColour,
    pub rects: Vec<PixelRect>,
}

enum Job {
    Open {
        path: PathBuf,
        engine: PdfEngine,
        reply: oneshot::Sender<Result<PendingOpen, PdfError>>,
    },
    Render(
        RenderRequest,
        oneshot::Sender<Result<Vec<Bitmap>, PdfError>>,
    ),
    Lines(DocId, u32, oneshot::Sender<Result<Vec<TextLine>, PdfError>>),
    Facts(PathBuf, oneshot::Sender<Result<PdfFacts, PdfError>>),
    Outline(DocId, oneshot::Sender<Result<Vec<OutlineEntry>, PdfError>>),
    Links(DocId, u32, oneshot::Sender<Result<Vec<PdfLink>, PdfError>>),
    Search(
        DocId,
        String,
        oneshot::Sender<Result<Vec<Vec<PageBox>>, PdfError>>,
    ),
    Letters(
        DocId,
        u32,
        oneshot::Sender<Result<crate::select::Letters, PdfError>>,
    ),
    Vectors(
        DocId,
        u32,
        oneshot::Sender<Result<crate::vectors::PageVectors, PdfError>>,
    ),
    Frame(
        DocId,
        u32,
        oneshot::Sender<Result<crate::frame::PageFrame, PdfError>>,
    ),
    Close(DocId),
}

/// A handle on the PDFium thread. Cheap to clone; every method returns at once.
#[derive(Clone)]
pub struct PdfEngine {
    jobs: Sender<Job>,
}

// Keeps the actor responsible for the document until the caller receives it. A cancelled
// receiver can drop the reply even after the actor successfully sent it.
struct PendingOpen {
    doc: PdfDoc,
    close: CloseOnDrop,
}

struct CloseOnDrop {
    engine: PdfEngine,
    id: Option<DocId>,
}

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.engine.close(id);
        }
    }
}

impl PendingOpen {
    fn receive(mut self) -> PdfDoc {
        self.close.id = None;
        self.doc
    }
}

static ENGINE: Mutex<Option<Sender<Job>>> = Mutex::new(None);

impl PdfEngine {
    /// The process's engine, starting it with the library [`find_library`] finds.
    pub fn shared() -> Result<Self, PdfError> {
        if let Some(jobs) = ENGINE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Ok(Self { jobs });
        }
        let library = find_library().ok_or_else(|| {
            PdfError::NoLibrary(
                candidates()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        })?;
        Self::start(&library)
    }

    /// Starts the PDFium thread with the library at `library`, or returns the running one.
    pub fn start(library: &Path) -> Result<Self, PdfError> {
        let mut slot = ENGINE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(jobs) = slot.clone() {
            return Ok(Self { jobs });
        }
        let (jobs, queue) = unbounded();
        let (ready, bound) = oneshot::channel();
        let path = library.to_path_buf();
        std::thread::Builder::new()
            .name("pdfium".into())
            .spawn(move || actor(&path, &queue, ready))
            .map_err(|e| PdfError::Library {
                path: library.to_path_buf(),
                detail: e.to_string(),
            })?;
        futures::executor::block_on(bound).map_err(|_| PdfError::Closed)??;
        *slot = Some(jobs.clone());
        Ok(Self { jobs })
    }

    /// Reads and opens the PDF at `path`.
    pub fn open(
        &self,
        path: impl Into<PathBuf>,
    ) -> impl Future<Output = Result<PdfDoc, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Open {
            path: path.into(),
            engine: self.clone(),
            reply,
        });
        async move {
            answer
                .await
                .map_err(|_| PdfError::Closed)?
                .map(PendingOpen::receive)
        }
    }

    /// Draws regions of a page. Dropping the future before the thread reaches the job skips it,
    /// so pages scrolled past cost nothing.
    pub fn render(
        &self,
        request: RenderRequest,
    ) -> impl Future<Output = Result<Vec<Bitmap>, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Render(request, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// How a page (0-based) is turned and cropped, for places SyncTeX gives or is asked about.
    pub fn frame(
        &self,
        doc: DocId,
        page: u32,
    ) -> impl Future<Output = Result<crate::frame::PageFrame, PdfError>> + Send + use<> {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Frame(doc, page, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// A page's text as lines with their boxes (page 0-based), for jumps that match words.
    pub fn lines(
        &self,
        doc: DocId,
        page: u32,
    ) -> impl Future<Output = Result<Vec<TextLine>, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Lines(doc, page, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// What Tools › Review reads from the PDF at `path` (read into memory, opened, read and closed again on the
    /// PDFium thread): properties, fonts and each page's text and measures.
    pub fn facts(
        &self,
        path: impl Into<PathBuf>,
    ) -> impl Future<Output = Result<PdfFacts, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Facts(path.into(), reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// The PDF's bookmarks (empty without any).
    pub fn outline(
        &self,
        doc: DocId,
    ) -> impl Future<Output = Result<Vec<OutlineEntry>, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Outline(doc, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// A page's links (page 0-based).
    pub fn links(
        &self,
        doc: DocId,
        page: u32,
    ) -> impl Future<Output = Result<Vec<PdfLink>, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Links(doc, page, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// Every match of `query` in the PDF, in page order, each as the boxes it covers; at most
    /// [`MAX_MATCHES`]. Dropping the future skips it (a newer search).
    pub fn search(
        &self,
        doc: DocId,
        query: impl Into<String>,
    ) -> impl Future<Output = Result<Vec<Vec<PageBox>>, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Search(doc, query.into(), reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// A page's letters with their boxes (page 0-based), for selecting and copying its text.
    pub fn letters(
        &self,
        doc: DocId,
        page: u32,
    ) -> impl Future<Output = Result<crate::select::Letters, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Letters(doc, page, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// A page's paths and text objects (page 0-based), for drawing the page itself: every point
    /// from the page's top left with y down, each object's matrix applied.
    pub fn vectors(
        &self,
        doc: DocId,
        page: u32,
    ) -> impl Future<Output = Result<crate::vectors::PageVectors, PdfError>> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let _ = self.jobs.send(Job::Vectors(doc, page, reply));
        async move { answer.await.map_err(|_| PdfError::Closed)? }
    }

    /// Frees a document. Renders of it still queued answer [`PdfError::Closed`].
    pub fn close(&self, doc: DocId) {
        let _ = self.jobs.send(Job::Close(doc));
    }
}

/// Where PDFium is looked for, in order: `$SPECTRUM_PDFIUM` (the library file), the app bundle's
/// Frameworks (macOS) or beside the executable, then `cargo xtask fetch-pdfium`'s cache.
pub fn candidates() -> Vec<PathBuf> {
    let name = Pdfium::pdfium_platform_library_name();
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os("SPECTRUM_PDFIUM") {
        paths.push(PathBuf::from(path));
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        if cfg!(target_os = "macos") {
            paths.push(dir.join("../Frameworks").join(&name));
        }
        paths.push(dir.join(&name));
    }
    let triple = if cfg!(windows) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(target_os = "linux") {
        "x86_64-unknown-linux-gnu"
    } else {
        "aarch64-apple-darwin"
    };
    paths.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/pdfium")
            .join(triple)
            .join(&name),
    );
    paths
}

/// The first of [`candidates`] that exists.
pub fn find_library() -> Option<PathBuf> {
    candidates().into_iter().find(|p| p.is_file())
}

fn actor(library: &Path, queue: &Receiver<Job>, ready: oneshot::Sender<Result<(), PdfError>>) {
    let pdfium = match Pdfium::bind_to_library(library) {
        Ok(bindings) => Pdfium::new(bindings),
        Err(e) => {
            let _ = ready.send(Err(PdfError::Library {
                path: library.to_path_buf(),
                detail: e.to_string(),
            }));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut docs: HashMap<DocId, PdfDocument<'_>> = HashMap::new();
    let mut next = 0;
    // a search reads its document a page at a time, while nothing else is asked for
    let mut searches: VecDeque<Search> = VecDeque::new();
    while let Some(job) = next_job(queue, &mut searches, &docs) {
        match job {
            Job::Open {
                path,
                engine,
                reply,
            } => {
                open_queued(&pdfium, &mut docs, &mut next, path, engine, reply);
            }
            Job::Render(request, reply) => {
                if reply.is_canceled() {
                    continue;
                }
                let result = docs
                    .get(&request.doc)
                    .ok_or(PdfError::Closed)
                    .and_then(|doc| render(doc, &request));
                let _ = reply.send(result);
            }
            Job::Lines(id, page, reply) => {
                if reply.is_canceled() {
                    continue;
                }
                let result = docs
                    .get(&id)
                    .ok_or(PdfError::Closed)
                    .and_then(|doc| lines(doc, page));
                let _ = reply.send(result);
            }
            Job::Letters(id, page, reply) => {
                if reply.is_canceled() {
                    continue;
                }
                let result = on_page(&docs, id, page, |_, loaded| {
                    crate::nav::page_letters(loaded, page as usize)
                });
                let _ = reply.send(result);
            }
            Job::Vectors(id, page, reply) => {
                if reply.is_canceled() {
                    continue;
                }
                let result = on_page(&docs, id, page, |_, loaded| {
                    crate::vectors::read(loaded, page)
                });
                let _ = reply.send(result);
            }
            Job::Facts(path, reply) => {
                if !reply.is_canceled() {
                    let _ = reply.send(crate::facts::read(&pdfium, &path));
                }
            }
            Job::Outline(id, reply) => {
                let result = docs
                    .get(&id)
                    .ok_or(PdfError::Closed)
                    .map(crate::nav::outline);
                let _ = reply.send(result);
            }
            Job::Links(id, page, reply) => {
                if reply.is_canceled() {
                    continue;
                }
                let result = on_page(&docs, id, page, |doc, loaded| {
                    crate::nav::links(doc, loaded, page as usize)
                });
                let _ = reply.send(result);
            }
            Job::Search(id, query, reply) => {
                searches.push_back(Search {
                    doc: id,
                    query,
                    page: 0,
                    found: Ok(Vec::new()),
                    reply,
                });
            }
            Job::Frame(id, page, reply) => {
                if reply.is_canceled() {
                    continue;
                }
                let result = on_page(&docs, id, page, |_, loaded| {
                    crate::frame::frame(loaded, page as usize)
                });
                let _ = reply.send(result);
            }
            Job::Close(id) => {
                docs.remove(&id);
            }
        }
    }
}

/// The next job, reading on in the first search while none is waiting; `None` when every handle is gone.
fn next_job(
    queue: &Receiver<Job>,
    searches: &mut VecDeque<Search>,
    docs: &HashMap<DocId, PdfDocument<'_>>,
) -> Option<Job> {
    while let Some(search) = searches.front_mut() {
        match queue.try_recv() {
            Ok(job) => return Some(job),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {
                if search.step(docs)
                    && let Some(done) = searches.pop_front()
                {
                    done.answer();
                }
            }
        }
    }
    queue.recv().ok()
}

/// A search under way: the page it reads next and what it has found.
struct Search {
    doc: DocId,
    query: String,
    page: u32,
    found: Result<Vec<Vec<PageBox>>, PdfError>,
    reply: oneshot::Sender<Result<Vec<Vec<PageBox>>, PdfError>>,
}

impl Search {
    /// Reads one page; true when there is no more to read.
    fn step(&mut self, docs: &HashMap<DocId, PdfDocument<'_>>) -> bool {
        let Some(doc) = docs.get(&self.doc) else {
            self.found = Err(PdfError::Closed);
            return true;
        };
        let Ok(found) = &mut self.found else {
            return true;
        };
        if self.reply.is_canceled()
            || found.len() >= MAX_MATCHES
            || i64::from(self.page) >= i64::from(doc.pages().len())
        {
            return true;
        }
        let index = self.page as usize;
        let page = on_page(docs, self.doc, self.page, |_, page| {
            crate::nav::search_page(page, index, &self.query)
        });
        // one page that can't be read doesn't hide what the others have
        match page {
            Ok(more) => found.extend(more),
            Err(e) => tracing::warn!("Find couldn't read page {}: {e}", self.page + 1),
        }
        self.page += 1;
        false
    }

    fn answer(self) {
        let _ = self.reply.send(self.found.map(|mut found| {
            found.truncate(MAX_MATCHES);
            found
        }));
    }
}

fn open_queued<'a>(
    pdfium: &'a Pdfium,
    docs: &mut HashMap<DocId, PdfDocument<'a>>,
    next: &mut u64,
    path: PathBuf,
    engine: PdfEngine,
    reply: oneshot::Sender<Result<PendingOpen, PdfError>>,
) {
    if reply.is_canceled() {
        return;
    }
    let opened = open(pdfium, &path);
    let _ = reply.send(opened.map(|(doc, pages)| {
        *next += 1;
        let id = DocId(*next);
        docs.insert(id, doc);
        PendingOpen {
            doc: PdfDoc { id, path, pages },
            close: CloseOnDrop {
                engine,
                id: Some(id),
            },
        }
    }));
}

fn open<'a>(pdfium: &'a Pdfium, path: &Path) -> Result<(PdfDocument<'a>, Vec<PageSize>), PdfError> {
    let fail = |detail: String| PdfError::Open {
        path: path.to_path_buf(),
        detail,
    };
    let bytes = std::fs::read(path).map_err(|e| fail(e.to_string()))?;
    let doc = pdfium
        .load_pdf_from_byte_vec(bytes, None)
        .map_err(|e| fail(e.to_string()))?;
    let pages = doc
        .pages()
        .page_sizes()
        .map_err(|e| fail(e.to_string()))?
        .iter()
        .map(|r| PageSize {
            width: r.width().value,
            height: r.height().value,
        })
        .collect::<Vec<_>>();
    if pages.is_empty() {
        return Err(fail("it has no pages".into()));
    }
    Ok((doc, pages))
}

/// What `read` makes of one page of an open document.
fn on_page<T>(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
    read: impl FnOnce(&PdfDocument<'_>, &PdfPage<'_>) -> Result<T, PdfError>,
) -> Result<T, PdfError> {
    let doc = docs.get(&id).ok_or(PdfError::Closed)?;
    let loaded = load_page(doc, page, |detail| PdfError::Text {
        page: page + 1,
        detail,
    })?;
    read(doc, &loaded)
}

fn load_page<'a>(
    doc: &'a PdfDocument<'_>,
    page: u32,
    fail: impl Fn(String) -> PdfError,
) -> Result<PdfPage<'a>, PdfError> {
    let index = i32::try_from(page).map_err(|e| fail(e.to_string()))?;
    doc.pages().get(index).map_err(|e| fail(e.to_string()))
}

fn lines(doc: &PdfDocument<'_>, page: u32) -> Result<Vec<TextLine>, PdfError> {
    let fail = |detail: String| PdfError::Text {
        page: page + 1,
        detail,
    };
    let index = page as usize;
    let page = load_page(doc, page, fail)?;
    let frame = crate::frame::frame(&page, index)?;
    let text = page.text().map_err(|e| fail(e.to_string()))?;
    let runs = text
        .segments()
        .iter()
        .map(|segment| {
            let drawn = frame.rect(index, &segment.bounds());
            TextLine {
                text: segment.text(),
                x: drawn.x,
                y: drawn.y,
                width: drawn.width,
                height: drawn.height,
            }
        })
        .collect();
    Ok(join_lines(runs))
}

/// The page's size in pixels at `scale`, as [`RenderRequest`] rects count it.
pub fn page_pixels(size: PageSize, scale: f32) -> (u32, u32) {
    let px = |pt: f32| ((pt * scale).round() as u32).max(1);
    (px(size.width), px(size.height))
}

fn render(doc: &PdfDocument<'_>, request: &RenderRequest) -> Result<Vec<Bitmap>, PdfError> {
    let fail = |detail: String| PdfError::Render {
        page: request.page + 1,
        detail,
    };
    let index = i32::try_from(request.page).map_err(|e| fail(e.to_string()))?;
    let page = doc.pages().get(index).map_err(|e| fail(e.to_string()))?;
    let (width, height) = page_pixels(
        PageSize {
            width: page.width().value,
            height: page.height().value,
        },
        request.scale,
    );
    let int = |v: u32| i32::try_from(v).map_err(|e| fail(e.to_string()));
    let mut out = Vec::with_capacity(request.rects.len());
    for &rect in &request.rects {
        // paper first: PDFium draws onto what's there (transparent pages show white, as in 2.8)
        let mut bgra = vec![255u8; rect.width as usize * rect.height as usize * 4];
        {
            let mut bitmap = PdfBitmap::from_bytes(
                int(rect.width)?,
                int(rect.height)?,
                PdfBitmapFormat::BGRA,
                &mut bgra,
            )
            .map_err(|e| fail(e.to_string()))?;
            let config = PdfRenderConfig::new()
                .set_fixed_size(int(width)?, int(height)?)
                .set_origin(-int(rect.x)?, -int(rect.y)?)
                .clear_before_rendering(false)
                // pdfium-render asks for RGBA by default; GPUI wants PDFium's own BGRA
                .set_reverse_byte_order(false);
            page.render_into_bitmap_with_config(&mut bitmap, &config)
                .map_err(|e| fail(e.to_string()))?;
        }
        request.colour.apply(&mut bgra);
        out.push(Bitmap { rect, bgra });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;

    #[test]
    fn dropping_a_completed_open_reply_closes_its_document() {
        let Some(library) = find_library() else {
            eprintln!("skipped: set SPECTRUM_PDFIUM to exercise the PDFium actor");
            return;
        };
        let engine = PdfEngine::start(&library).unwrap();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/three-pages.pdf");
        let (reply, answer) = oneshot::channel();
        engine
            .jobs
            .send(Job::Open {
                path,
                engine: engine.clone(),
                reply,
            })
            .unwrap();
        let pending = block_on(answer).unwrap().unwrap();
        let id = pending.doc.id;
        assert!(block_on(engine.lines(id, 0)).is_ok());
        drop(pending);
        assert!(matches!(
            block_on(engine.lines(id, 0)),
            Err(PdfError::Closed)
        ));
    }
}
