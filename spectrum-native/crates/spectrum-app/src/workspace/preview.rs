//! The maths preview and Preview this figure, answering the editor's `PreviewEvent` (2.8's `mathPreview.ts`
//! and `figurePreview.ts`). Both compile the piece alone with the document's preamble (spectrum-compile's
//! `compile_preview`, a confined scratch build on Tokio), then draw the PDF's page with PDFium off the UI thread.
//! Maths renderings are cached by what went into them; a newer request stops the one running. The figure shows
//! in a panel under the editor and is compiled again a second after the file changes.

use super::WorkspaceView;
use super::compile::toolchain;
use crate::runtime::spawn_tokio;
use base64::Engine as _;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, Image, ImageFormat, ImageSource, IntoElement,
    ObjectFit, ParentElement, Styled, StyledImage, Task, Window, div, img, prelude::*, px,
};
use spectrum_compile::{
    CancelToken, LatexEngine, MATHS_PREAMBLE, Rgb, Severity, compile_preview, maths_document,
    preview_dir, preview_document,
};
use spectrum_editor::{EditorView, FigurePiece, PreviewEvent};
use spectrum_pdf::{PageColour, PdfEngine, PixelRect, RenderRequest, page_pixels};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::i18n::{Locale, Message as _};
use spectrum_ui::tr;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Logical pixels per PDF point: maths at about the editor's text size.
const MATHS_SCALE: f32 = 1.45;
/// A figure at about the PDF pane's size.
const FIGURE_SCALE: f32 = 1.25;
/// How long after an edit the figure compiles again.
const FIGURE_PAUSE: Duration = Duration::from_secs(1);
/// Maths renderings kept.
const CACHE: usize = 200;

/// What the preamble of `main` is made of besides its own bytes: the files it `\input`s, and the project's own
/// packages and classes, each with when it changed and its size.
fn preamble_stamps(
    root: &Path,
    main: &Path,
    files: &HashSet<PathBuf>,
) -> BTreeSet<(PathBuf, Option<SystemTime>, u64)> {
    // ponytail: every package of the project counts, not only those the preamble loads
    let mut used: BTreeSet<PathBuf> = files
        .iter()
        .filter(|f| {
            f.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sty") || e.eq_ignore_ascii_case("cls"))
        })
        .cloned()
        .collect();
    spectrum_editor::insert::preamble_inputs(main, files, false, |file| {
        used.insert(file.to_path_buf());
        std::fs::read_to_string(root.join(file)).ok()
    });
    used.remove(main);
    used.into_iter()
        .map(|file| {
            let meta = std::fs::metadata(root.join(&file)).ok();
            let changed = meta.as_ref().and_then(|m| m.modified().ok());
            (file, changed, meta.map_or(0, |m| m.len()))
        })
        .collect()
}

/// What a preview came to.
#[derive(Clone)]
pub(super) enum Rendered {
    Image(Arc<Image>),
    Note(String),
}

/// The figure panel's state.
pub(super) struct FigurePreview {
    pub rel: PathBuf,
    pub name: String,
    pub shown: Option<Rendered>,
    pub busy: bool,
}

#[derive(Default)]
pub(super) struct Previews {
    maths: HashMap<u64, Rendered>,
    maths_task: Option<Task<()>>,
    maths_cancel: Option<CancelToken>,
    pub figure: Option<FigurePreview>,
    figure_task: Option<Task<()>>,
    figure_cancel: Option<CancelToken>,
    figure_wait: Option<Task<()>>,
}

/// Bitmap pixels of background kept round the content when [`trim`] crops a preview (7 logical pixels).
const TRIM_PAD: u32 = 14;

/// `image` cropped to what differs from its top-left pixel (the page colour), with an even [`TRIM_PAD`] of that
/// colour round it: a display environment is `\textwidth` wide in the preview package, mostly blank. An image of
/// nothing but background comes back as it was.
fn trim(image: image::RgbaImage) -> image::RgbaImage {
    let background = *image.get_pixel(0, 0);
    let differs =
        |p: &image::Rgba<u8>| p.0.iter().zip(background.0).any(|(a, b)| a.abs_diff(b) > 8);
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in image.enumerate_pixels() {
        if differs(p) {
            let b = bounds.get_or_insert((x, y, x, y));
            *b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
    }
    let Some((x0, y0, x1, y1)) = bounds else {
        return image;
    };
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut out = image::RgbaImage::from_pixel(w + 2 * TRIM_PAD, h + 2 * TRIM_PAD, background);
    let content = image::imageops::crop_imm(&image, x0, y0, w, h);
    image::imageops::replace(
        &mut out,
        &*content,
        i64::from(TRIM_PAD),
        i64::from(TRIM_PAD),
    );
    out
}

/// An image GPUI draws crisp on a 2× display: the bitmap (`width`×`height` pixels, twice the logical size) as a
/// PNG inside an SVG of the logical size.
fn crisp(width: u32, height: u32, rgba: Vec<u8>) -> Option<Arc<Image>> {
    let buffer = image::RgbaImage::from_raw(width, height, rgba)?;
    let mut png = std::io::Cursor::new(Vec::new());
    buffer.write_to(&mut png, image::ImageFormat::Png).ok()?;
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let (w, h) = (f64::from(width) / 2., f64::from(height) / 2.);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><image width="{w}" height="{h}" href="data:image/png;base64,{data}"/></svg>"#
    );
    Some(Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        svg.into_bytes(),
    )))
}

/// The first page of `pdf` on white paper, drawn at `scale` logical pixels per point (the Jyutping sample).
pub(crate) async fn draw_pdf_page(pdf: &Path, scale: f32) -> Result<Arc<Image>, String> {
    // ponytail: its errors stay en-AU until the Jyutping sample passes the UI's locale
    draw(pdf, scale, PageColour::White, Locale::EnAu).await
}

/// The first page of `pdf`, drawn at `scale` logical pixels per point (twice that in pixels).
async fn draw(
    pdf: &Path,
    scale: f32,
    colour: PageColour,
    locale: Locale,
) -> Result<Arc<Image>, String> {
    let engine = PdfEngine::shared().map_err(|e| e.to_string())?;
    let doc = engine.open(pdf).await.map_err(|e| e.to_string())?;
    let size = *doc.pages.first().ok_or(T::PreviewNoPage.text(locale))?;
    let (width, height) = page_pixels(size, scale * 2.);
    let drawn = engine
        .render(RenderRequest {
            doc: doc.id,
            page: 0,
            scale: scale * 2.,
            colour,
            rects: vec![PixelRect {
                x: 0,
                y: 0,
                width,
                height,
            }],
        })
        .await;
    engine.close(doc.id);
    let bitmap = drawn
        .map_err(|e| e.to_string())?
        .into_iter()
        .next()
        .ok_or(T::PreviewDrewNothing.text(locale))?;
    let mut rgba = bitmap.bgra;
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    image::RgbaImage::from_raw(bitmap.rect.width, bitmap.rect.height, rgba)
        .map(trim)
        .and_then(|t| crisp(t.width(), t.height(), t.into_raw()))
        .ok_or_else(|| T::PreviewNotDrawn.text(locale).to_owned())
}

/// "No preview: …" from a failed preview compile: its first error, short.
fn note_of(outcome: &spectrum_compile::CompileOutcome, locale: Locale) -> String {
    let why = outcome
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
        .or_else(|| outcome.error.clone())
        .unwrap_or_else(|| T::DidntCompile.text(locale).to_owned());
    let mut why: String = why.chars().take(140).collect();
    if why.ends_with(['.', '。']) {
        why.pop();
    }
    T::NoPreviewSentence.fill(locale, &[("why", &why)])
}

fn rgb(colour: gpui_kit::Hsla) -> Rgb {
    let c = gpui_kit::Rgba::from(colour);
    [c.r, c.g, c.b]
}

impl WorkspaceView {
    /// The document whose preamble a preview of `rel` uses: the compile target when it's LaTeX, else `rel`.
    fn preview_main(&self, rel: &Path) -> PathBuf {
        let latex = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("tex"));
        self.compile_target()
            .filter(|t| latex(t))
            .unwrap_or_else(|| rel.to_path_buf())
    }

    fn preview_engine(&self) -> LatexEngine {
        super::compile::latex_engine(self.options.engine)
    }

    pub(super) fn on_preview_event(
        &mut self,
        editor: &Entity<EditorView>,
        event: &PreviewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rel) = self
            .docs
            .iter()
            .find(|d| d.editor == *editor)
            .map(|d| d.rel.clone())
        else {
            return;
        };
        match event {
            PreviewEvent::Maths(span) => {
                self.render_maths(editor, &rel, span.tex.clone(), span.display, window, cx);
            }
            PreviewEvent::MathsHidden => {
                if let Some(cancel) = self.previews.maths_cancel.take() {
                    cancel.cancel();
                }
                self.previews.maths_task = None;
            }
            PreviewEvent::Figure(piece) => self.render_figure(&rel, piece, window, cx),
        }
    }

    fn render_maths(
        &mut self,
        editor: &Entity<EditorView>,
        rel: &Path,
        tex: String,
        display: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = cx.global::<SpectrumTheme>();
        let colours = (rgb(theme.text), rgb(theme.bg_panel));
        let markdown = !rel
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tex"));
        let main = if markdown {
            rel.to_path_buf()
        } else {
            self.preview_main(rel)
        };
        // the preamble as saved: a key of its bytes, the files it is made of, the maths, its kind and the colours
        let preamble: Option<(PathBuf, HashSet<PathBuf>)> = (!markdown).then(|| {
            let files = self.items.iter().filter(|i| !i.is_dir());
            (main.clone(), files.map(|i| i.rel.clone()).collect())
        });
        let engine = if markdown {
            LatexEngine::Auto
        } else {
            self.preview_engine()
        };
        let (root, cache) = (self.root.clone(), self.cache_dir.clone());
        if let Some(cancel) = self.previews.maths_cancel.take() {
            cancel.cancel();
        }
        let cancel = CancelToken::new();
        self.previews.maths_cancel = Some(cancel.clone());
        let tools = toolchain(cx);
        let locale = spectrum_ui::locale(cx);
        let editor = editor.downgrade();
        self.previews.maths_task = Some(cx.spawn_in(window, async move |this, cx| {
            let project = root.clone();
            let (read, stamps) = cx
                .background_executor()
                .spawn(async move {
                    let Some((main, files)) = preamble else {
                        return (None, BTreeSet::new());
                    };
                    (
                        std::fs::read_to_string(project.join(&main)).ok(),
                        preamble_stamps(&project, &main, &files),
                    )
                })
                .await;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (&read, &stamps, &tex, display, engine.name()).hash(&mut hasher);
            colours.0.map(f32::to_bits).hash(&mut hasher);
            colours.1.map(f32::to_bits).hash(&mut hasher);
            let key = hasher.finish();
            let cached = this
                .update(cx, |this, _| this.previews.maths.get(&key).cloned())
                .ok()
                .flatten();
            let shown = if let Some(shown) = cached {
                shown
            } else {
                let Some(document) = maths_document(
                    read.as_deref().or(Some(MATHS_PREAMBLE)),
                    &tex,
                    display,
                    Some(colours),
                ) else {
                    return;
                };
                let Some(tools) = tools.await else { return };
                let out = preview_dir(&cache, "maths");
                let compiled = spawn_tokio(async move {
                    // Markdown's maths has no document of its own: a scratch one stands in
                    let (root, main_rel) = if markdown {
                        let scratch = preview_dir(&cache, "markdown");
                        let made = std::fs::create_dir_all(&scratch)
                            .and_then(|()| std::fs::write(scratch.join("maths.tex"), &document));
                        if let Err(err) = made {
                            return Err(err.to_string());
                        }
                        (scratch, PathBuf::from("maths.tex"))
                    } else {
                        (root, main)
                    };
                    let outcome =
                        compile_preview(&tools, &root, &main_rel, &document, engine, &out, &cancel)
                            .await;
                    match &outcome.pdf {
                        Some(pdf) => draw(pdf, MATHS_SCALE, PageColour::White, locale)
                            .await
                            .map(Rendered::Image),
                        None if cancel.is_cancelled() => Err(String::new()),
                        None => Ok(Rendered::Note(note_of(&outcome, locale))),
                    }
                })
                .await;
                match compiled {
                    Ok(Ok(shown)) => shown,
                    Ok(Err(why)) if why.is_empty() => return,
                    Ok(Err(why)) => Rendered::Note(T::NoPreview.fill(locale, &[("why", &why)])),
                    Err(err) => Rendered::Note(T::NoPreview.fill(locale, &[("why", &err)])),
                }
            };
            let _ = this.update(cx, |this, cx| {
                // a note isn't kept: what stopped it (an engine not ready, a file missing) may be over
                if matches!(shown, Rendered::Image(_)) {
                    if this.previews.maths.len() >= CACHE {
                        this.previews.maths.clear();
                    }
                    this.previews.maths.insert(key, shown.clone());
                }
                if let Some(editor) = editor.upgrade() {
                    editor.update(cx, |editor, cx| match shown {
                        Rendered::Image(image) => {
                            editor.set_maths_image(&tex, ImageSource::Image(image), cx);
                        }
                        Rendered::Note(note) => editor.set_maths_note(&tex, note, cx),
                    });
                }
            });
        }));
    }

    /// Compiles the figure piece and shows it in the panel under the editor.
    pub(super) fn render_figure(
        &mut self,
        rel: &Path,
        piece: &FigurePiece,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if piece.piece.len() > spectrum_compile::PREVIEW_MAX {
            self.previews.figure = Some(FigurePreview {
                rel: rel.to_path_buf(),
                name: piece.name.clone(),
                shown: Some(Rendered::Note(tr(cx, T::TooLongToPreview).to_owned())),
                busy: false,
            });
            cx.notify();
            return;
        }
        let shown = self
            .previews
            .figure
            .as_ref()
            .filter(|f| f.rel == rel)
            .and_then(|f| f.shown.clone());
        self.previews.figure = Some(FigurePreview {
            rel: rel.to_path_buf(),
            name: piece.name.clone(),
            shown,
            busy: true,
        });
        cx.notify();
        // the figure on the PDF pane's paper (the maths draws its own colours)
        let paper = self.paper(cx);
        let main = self.preview_main(rel);
        let main_file = self.root.join(&main);
        let engine = self.preview_engine();
        let (root, cache) = (self.root.clone(), self.cache_dir.clone());
        let text = piece.piece.clone();
        if let Some(cancel) = self.previews.figure_cancel.take() {
            cancel.cancel();
        }
        let cancel = CancelToken::new();
        self.previews.figure_cancel = Some(cancel.clone());
        let tools = toolchain(cx);
        let locale = spectrum_ui::locale(cx);
        let saved = self.save_all(window, cx);
        self.previews.figure_task = Some(cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let tex = cx
                .background_executor()
                .spawn(async move { std::fs::read_to_string(main_file).ok() })
                .await;
            let shown = match tex.as_deref().and_then(|tex| preview_document(tex, &text)) {
                None => Rendered::Note(
                    T::NoPreamble.fill(locale, &[("file", &super::compile::slashed(&main))]),
                ),
                Some(document) => {
                    let Some(tools) = tools.await else { return };
                    let out = preview_dir(&cache, "figure");
                    let compiled = spawn_tokio(async move {
                        let outcome =
                            compile_preview(&tools, &root, &main, &document, engine, &out, &cancel)
                                .await;
                        match &outcome.pdf {
                            Some(pdf) => draw(pdf, FIGURE_SCALE, paper, locale)
                                .await
                                .map(Rendered::Image),
                            None if cancel.is_cancelled() => Err(String::new()),
                            None => Ok(Rendered::Note(note_of(&outcome, locale))),
                        }
                    })
                    .await;
                    match compiled {
                        Ok(Ok(shown)) => shown,
                        Ok(Err(why)) if why.is_empty() => return,
                        Ok(Err(why)) => Rendered::Note(T::NoPreview.fill(locale, &[("why", &why)])),
                        Err(err) => Rendered::Note(T::NoPreview.fill(locale, &[("why", &err)])),
                    }
                }
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(figure) = &mut this.previews.figure {
                    figure.shown = Some(shown);
                    figure.busy = false;
                    cx.notify();
                }
            });
        }));
    }

    /// The figure's file changed: the figure at the cursor compiles again a second later.
    pub(super) fn figure_edited(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let rel = self.docs[ix].rel.clone();
        if self.previews.figure.as_ref().is_none_or(|f| f.rel != rel) {
            return;
        }
        let editor = self.docs[ix].editor.downgrade();
        self.previews.figure_wait = Some(cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(FIGURE_PAUSE).await;
            if let Some(editor) = editor.upgrade() {
                let _ = cx.update(|_, cx| editor.update(cx, EditorView::preview_figure));
            }
        }));
    }

    /// Closes the figure panel.
    pub fn close_figure_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.previews.figure_cancel.take() {
            cancel.cancel();
        }
        self.previews.figure = None;
        self.previews.figure_task = None;
        self.previews.figure_wait = None;
        cx.notify();
    }

    /// How many maths renderings are kept.
    pub fn maths_rendered(&self) -> usize {
        self.previews.maths.len()
    }

    /// How many of them are pictures.
    pub fn maths_pictures(&self) -> usize {
        let pictures = self.previews.maths.values();
        pictures.filter(|r| matches!(r, Rendered::Image(_))).count()
    }

    /// The figure panel shows (its environment's name).
    pub fn figure_preview(&self) -> Option<&str> {
        self.previews.figure.as_ref().map(|f| f.name.as_str())
    }

    /// The figure has a picture (not a note or nothing yet).
    pub fn figure_drawn(&self) -> bool {
        matches!(
            self.previews.figure.as_ref().and_then(|f| f.shown.as_ref()),
            Some(Rendered::Image(_))
        )
    }

    /// The panel under the editor: the figure, a note, or "Compiling…".
    pub(super) fn figure_panel(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let figure = self.previews.figure.as_ref()?;
        let hover = theme.bg_hover;
        let title = if figure.name == "selection" {
            tr(cx, T::PreviewOfSelection).to_owned()
        } else {
            spectrum_ui::tr_fill(cx, T::PreviewOf, &[("name", &figure.name)])
        };
        let body: AnyElement = match &figure.shown {
            Some(Rendered::Image(image)) => img(ImageSource::Image(image.clone()))
                .max_w_full()
                .max_h(px(260.))
                .object_fit(ObjectFit::ScaleDown)
                .into_any_element(),
            Some(Rendered::Note(note)) => div()
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(note.clone())
                .into_any_element(),
            None => div()
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(tr(cx, T::Compiling))
                .into_any_element(),
        };
        Some(
            div()
                .flex_none()
                .border_t_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(30.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_secondary)
                                .child(title),
                        )
                        .when(figure.busy && figure.shown.is_some(), |d| {
                            d.child(
                                div()
                                    .text_color(theme.text_tertiary)
                                    .child(tr(cx, T::Compiling)),
                            )
                        })
                        .child(
                            div()
                                .id("figure-close")
                                .h(px(22.))
                                .px(px(9.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .text_color(theme.text)
                                .hover(move |s| s.bg(hover))
                                .cursor_pointer()
                                .child(tr(cx, T::Done))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.close_figure_preview(cx)),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("figure-body")
                        .max_h(px(280.))
                        .overflow_y_scroll()
                        .p(px(10.))
                        .flex()
                        .justify_center()
                        .child(body),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bitmap_becomes_an_svg_of_half_its_size() {
        let image = crisp(4, 2, vec![255; 4 * 4 * 2]).unwrap();
        let svg = String::from_utf8(image.bytes().to_vec()).unwrap();
        assert!(svg.contains(r#"width="2" height="1""#));
        assert!(svg.contains("data:image/png;base64,"));
        assert!(crisp(4, 2, vec![0; 3]).is_none());
    }

    /// workspace-33, from the 3.1 audit.
    #[test]
    fn a_maths_preview_notices_a_changed_macros_file_or_package() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let write = |rel: &str, text: &str| std::fs::write(root.join(rel), text).unwrap();
        write(
            "main.tex",
            "\\documentclass{article}\n\\input{macros}\n\\begin{document}\n\\input{one}\n\\end{document}\n",
        );
        write("macros.tex", "\\newcommand{\\R}{x}\n");
        write("one.tex", "text\n");
        write("house.sty", "% nothing yet\n");
        let files: HashSet<PathBuf> = ["main.tex", "macros.tex", "one.tex", "house.sty"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let stamps = || preamble_stamps(root, Path::new("main.tex"), &files);
        let before = stamps();
        assert_eq!(before, stamps());
        // the text of the document is no part of it
        write("one.tex", "more text\n");
        assert_eq!(before, stamps());
        write("macros.tex", "\\newcommand{\\R}{x}\\newcommand{\\Q}{y}\n");
        let macros = stamps();
        assert_ne!(before, macros);
        write("house.sty", "\\newcommand{\\Z}{z}\n");
        assert_ne!(macros, stamps());
    }

    #[test]
    fn a_preview_is_trimmed_to_its_content_with_an_even_pad() {
        let page = image::Rgba([30, 30, 34, 255]);
        let ink = image::Rgba([230, 230, 230, 255]);
        // an align* row: blank \textwidth either side of the maths, a little above and below
        let mut wide = image::RgbaImage::from_pixel(900, 60, page);
        for x in 600..700 {
            for y in 20..40 {
                wide.put_pixel(x, y, ink);
            }
        }
        let trimmed = trim(wide);
        assert_eq!(
            trimmed.dimensions(),
            (100 + 2 * TRIM_PAD, 20 + 2 * TRIM_PAD)
        );
        assert_eq!(*trimmed.get_pixel(0, 0), page);
        assert_eq!(*trimmed.get_pixel(TRIM_PAD, TRIM_PAD), ink);
        assert_eq!(*trimmed.get_pixel(TRIM_PAD + 99, TRIM_PAD + 19), ink);
        assert_eq!(*trimmed.get_pixel(TRIM_PAD + 100, TRIM_PAD + 20), page);
        // nothing but page: left as it was
        let blank = image::RgbaImage::from_pixel(40, 10, page);
        assert_eq!(trim(blank.clone()), blank);
        // one pixel of content, at the very edge: padded evenly all round
        let mut dot = image::RgbaImage::from_pixel(50, 50, page);
        dot.put_pixel(49, 0, ink);
        let trimmed = trim(dot);
        assert_eq!(trimmed.dimensions(), (1 + 2 * TRIM_PAD, 1 + 2 * TRIM_PAD));
        assert_eq!(*trimmed.get_pixel(TRIM_PAD, TRIM_PAD), ink);
        // anti-aliasing a shade off the page isn't content
        let mut faint = image::RgbaImage::from_pixel(20, 20, page);
        faint.put_pixel(5, 5, image::Rgba([34, 34, 38, 255]));
        assert_eq!(trim(faint).dimensions(), (20, 20));
    }
}
