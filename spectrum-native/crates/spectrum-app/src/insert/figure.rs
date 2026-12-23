#![allow(
    clippy::too_many_lines,
    reason = "GPUI element trees read top to bottom"
)]
//! Insert figure (Blueprint 13A): the drop zone, the tile picker of project figures and diagrams,
//! the multi-image layouts, caption, label, alt text, size and crop, and placement.

use super::images::NewImage;
use super::model::{
    figure_label, figure_set_label, figure_set_packages, toggle_placement, unique_name,
};
use super::widgets::{chip, field, heading, note, tick, with_code};
use super::{FloatsContext, FloatsPanel, Generated, InsertRequest};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ObjectFit, ParentElement,
    PathPromptOptions, Styled, StyledImage, Window, div, img, prelude::*, px,
};
use spectrum_convert::floats::{
    FigureAlign, FigureLabels, FigureLayout, FigureOptions, FigurePanel, FigureSet, FigureSize,
    SizeMode, diagram_latex, figure_latex, figure_markdown, figure_set_latex, figure_set_typst,
    figure_typst, figure_typst_include, placement_of,
};
use spectrum_editor::Language;
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_theme::{SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::input::{Input, InputState, Sizable as _};
use spectrum_ui::{SpectrumIcon, icon, tr, tr_fill};
use std::collections::HashSet;
use std::rc::Rc;

/// Files the tile picker lists.
const FIGURE_FILES: [&str; 9] = [
    "png", "jpg", "jpeg", "pdf", "svg", "eps", "gif", "webp", "heic",
];

#[derive(Clone)]
enum Source {
    Project(String),
    New(Rc<NewImage>),
}

struct Panel {
    source: Source,
    caption: Entity<InputState>,
    alt: Entity<InputState>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Single,
    Sub,
    Grid,
    Separate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sizing {
    Share,
    Width,
    Height,
    Scale,
}

#[allow(clippy::struct_excessive_bools)]
pub(super) struct FigureTool {
    tiles: Vec<String>,
    new: Vec<Rc<NewImage>>,
    picked: Vec<Panel>,
    layout: Layout,
    columns: usize,
    tops: bool,
    /// Sub-figures and grids letter their images (a), (b); off: one caption alone.
    letters: bool,
    caption: Entity<InputState>,
    label: Entity<InputState>,
    alt: Entity<InputState>,
    sizing: Sizing,
    amount: Entity<InputState>,
    fit_box: bool,
    box_w: Entity<InputState>,
    box_h: Entity<InputState>,
    crop: bool,
    trim: [Entity<InputState>; 4],
    placement: String,
    span: bool,
    pub busy: bool,
    pub error: Option<String>,
}

fn input(
    window: &mut Window,
    cx: &mut Context<FloatsPanel>,
    value: &str,
    placeholder: &str,
) -> Entity<InputState> {
    let (value, placeholder) = (value.to_owned(), placeholder.to_owned());
    let state = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    });
    // every keystroke writes the source again
    cx.subscribe(&state, |_, _, _: &spectrum_ui::input::InputEvent, cx| {
        cx.notify();
    })
    .detach();
    state
}

fn value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().trim().to_owned()
}

fn number(state: &Entity<InputState>, cx: &App, fallback: f64) -> f64 {
    value(state, cx)
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n > 0.)
        .unwrap_or(fallback)
}

/// The project's figures and composer diagrams (`.tex` and `.typ` under a `diagrams` folder),
/// leaving out PDFs a document of the project compiles to.
fn project_tiles(context: &FloatsContext) -> Vec<String> {
    let built: HashSet<String> = context
        .files
        .iter()
        .filter_map(|f| {
            let (stem, ext) = f.rsplit_once('.')?;
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "tex" | "typ" | "md" | "markdown"
            )
            .then(|| format!("{stem}.pdf"))
        })
        .collect();
    context
        .files
        .iter()
        .filter(|f| {
            let ext = super::model::ext_of(f);
            (FIGURE_FILES.contains(&ext.as_str()) && !built.contains(*f))
                || (matches!(ext.as_str(), "tex" | "typ") && is_diagram(f))
        })
        .cloned()
        .collect()
}

fn is_diagram(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|d| d == "diagrams")
        && matches!(super::model::ext_of(path).as_str(), "tex" | "typ")
}

fn kind_label(path: &str) -> String {
    match super::model::ext_of(path).as_str() {
        "tex" => "TikZ".into(),
        "typ" => "Typst".into(),
        "jpg" | "jpeg" => "JPEG".into(),
        "webp" => "WebP".into(),
        other => other.to_uppercase(),
    }
}

/// Why a Typst project can't show a diagram's PDF: Typst reads PDF images from 0.14 (2.8's check).
fn pdf_refused(image: &str, typst: bool, version: &str, locale: Locale) -> Option<String> {
    (typst
        && std::path::Path::new(image)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        && !version.is_empty()
        && !spectrum_compile::at_least(version, "0.14"))
    .then(|| R::FigurePdfRefused.fill(locale, &[("version", &version)]))
}

/// A composer diagram's image beside it: its PDF, else its PNG; Markdown the PNG first.
fn image_of(path: &str, files: &[String], markdown: bool) -> Option<String> {
    let stem = path.rsplit_once('.').map_or(path, |(s, _)| s);
    let order = if markdown {
        ["png", "pdf"]
    } else {
        ["pdf", "png"]
    };
    order
        .iter()
        .map(|ext| format!("{stem}.{ext}"))
        .find(|p| files.contains(p))
}

impl FigureTool {
    pub(super) fn new(
        context: &FloatsContext,
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) -> Self {
        let hints = [R::FigureCaptionHint, R::FigureLabelHint, R::FigureAltHint].map(|k| tr(cx, k));
        Self {
            tiles: project_tiles(context),
            new: Vec::new(),
            picked: Vec::new(),
            layout: Layout::Single,
            columns: 2,
            tops: false,
            letters: true,
            caption: input(window, cx, "", hints[0]),
            label: input(window, cx, "", hints[1]),
            alt: input(window, cx, "", hints[2]),
            sizing: Sizing::Share,
            amount: input(window, cx, "0.75", ""),
            fit_box: false,
            box_w: input(window, cx, "80", "mm"),
            box_h: input(window, cx, "60", "mm"),
            crop: false,
            trim: std::array::from_fn(|_| input(window, cx, "0", "mm")),
            placement: "H".into(),
            span: false,
            busy: false,
            error: None,
        }
    }

    pub(super) fn refresh_tiles(&mut self, context: &FloatsContext) {
        self.tiles = project_tiles(context);
    }

    fn several(&self, context: &FloatsContext) -> bool {
        self.layout != Layout::Single && context.language != Some(Language::Markdown)
    }

    fn panel(source: Source, window: &mut Window, cx: &mut Context<FloatsPanel>) -> Panel {
        let (caption, alt) = (
            tr(cx, R::FigurePanelCaptionHint),
            tr(cx, R::FigurePanelAltHint),
        );
        Panel {
            source,
            caption: input(window, cx, "", caption),
            alt: input(window, cx, "", alt),
        }
    }

    fn pick(
        &mut self,
        source: Source,
        several: bool,
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) {
        let panel = Self::panel(source, window, cx);
        if several {
            self.picked.push(panel);
        } else {
            self.picked = vec![panel];
        }
    }

    pub(super) fn pick_project(
        &mut self,
        rel: &str,
        several: bool,
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) {
        if several && self.layout == Layout::Single {
            self.set_layout(Layout::Sub, window, cx);
        }
        let source = Source::Project(rel.to_owned());
        if self.is_picked(&source).is_none() {
            self.pick(source, several, window, cx);
        }
    }

    /// A share of the line is ¾ for one image and the whole panel for each of several (2.8's
    /// defaults), so a switch between them puts the other one in.
    fn set_layout(&mut self, layout: Layout, window: &mut Window, cx: &mut Context<FloatsPanel>) {
        let was_single = self.layout == Layout::Single;
        self.layout = layout;
        if layout == Layout::Single {
            self.picked.truncate(1);
        }
        if self.sizing == Sizing::Share && was_single != (layout == Layout::Single) {
            let share = if layout == Layout::Single {
                "0.75"
            } else {
                "1"
            };
            self.amount
                .update(cx, |s, cx| s.set_value(share, window, cx));
        }
    }

    #[allow(clippy::too_many_arguments, reason = "every field the tool has")]
    pub(super) fn set_text(
        &mut self,
        caption: &str,
        label: &str,
        alt: &str,
        panels: &[&str],
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) {
        let own = self
            .picked
            .iter()
            .map(|p| &p.caption)
            .zip(panels.iter().copied());
        let fields = [
            (&self.caption, caption),
            (&self.label, label),
            (&self.alt, alt),
        ];
        for (state, text) in fields.into_iter().chain(own) {
            let text = text.to_owned();
            state.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    /// An image read from a drop, a paste or the file chooser: listed first and picked.
    pub(super) fn add_new(
        &mut self,
        image: NewImage,
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) {
        let image = Rc::new(image);
        self.new.insert(0, image.clone());
        self.error = None;
        let several = self.layout != Layout::Single;
        self.pick(Source::New(image), several, window, cx);
    }

    fn is_picked(&self, source: &Source) -> Option<usize> {
        self.picked.iter().position(|p| match (&p.source, source) {
            (Source::Project(a), Source::Project(b)) => a == b,
            (Source::New(a), Source::New(b)) => Rc::ptr_eq(a, b),
            _ => false,
        })
    }

    fn size(&self, cx: &App) -> FigureSize {
        let amount = |fallback| number(&self.amount, cx, fallback);
        let mut size = FigureSize {
            mode: SizeMode::Line,
            fraction: amount(0.75).min(1.),
            width: 80.,
            height: 60.,
            scale: 0.5,
            trim: None,
        };
        match self.sizing {
            Sizing::Share => {}
            Sizing::Width => {
                size.mode = SizeMode::Width;
                size.width = amount(80.);
            }
            Sizing::Height => {
                size.mode = SizeMode::Height;
                size.height = amount(60.);
            }
            Sizing::Scale => {
                size.mode = SizeMode::Scale;
                size.scale = amount(0.5);
                size.fraction = 1.;
            }
        }
        if self.fit_box {
            size.mode = SizeMode::Box;
            size.width = number(&self.box_w, cx, 80.);
            size.height = number(&self.box_h, cx, 60.);
        }
        if self.crop {
            let t = |i: usize| {
                value(&self.trim[i], cx)
                    .parse::<f64>()
                    .unwrap_or(0.)
                    .max(0.)
            };
            size.trim = Some([t(0), t(1), t(2), t(3)]);
        }
        size
    }

    pub(super) fn generated(&self, context: &FloatsContext, cx: &App) -> Generated {
        let mut request = InsertRequest::default();
        let locale = spectrum_ui::locale(cx);
        let problem = |text: &str| Generated {
            text: String::new(),
            request: InsertRequest::default(),
            problem: Some(text.to_owned()),
        };
        if context.language.is_none() {
            return problem(tr(cx, R::InsertNeedsDocument));
        }
        if self.picked.is_empty() {
            return problem(tr(cx, R::FigureNeedsImage));
        }
        let language = context.language;
        let several = self.several(context);
        let used = if several {
            &self.picked[..]
        } else {
            &self.picked[..1]
        };
        // never over an existing file, and two new images can't share a name either
        let mut taken: HashSet<String> = context.files.iter().map(|f| f.to_lowercase()).collect();
        let mut paths = Vec::new();
        for panel in used {
            match &panel.source {
                Source::Project(rel) => paths.push(rel.clone()),
                Source::New(image) => {
                    let name = unique_name(&image.name, &taken, "figures");
                    let rel = format!("figures/{name}");
                    taken.insert(rel.to_lowercase());
                    request.save.push((rel.clone(), image.bytes.clone()));
                    paths.push(rel);
                }
            }
        }
        let caption = value(&self.caption, cx);
        let typed_label = value(&self.label, cx);
        let alt = value(&self.alt, cx);
        let (placement, span) = (self.placement.clone(), self.span);
        let latex = context.latex();
        let markdown = language == Some(Language::Markdown);
        let typst = language == Some(Language::Typst);
        let text;
        let mut packages = vec!["graphicx"];
        if several {
            // a diagram in a set goes in as its picture
            let mut images = Vec::new();
            for path in &paths {
                if is_diagram(path) {
                    match image_of(path, &context.files, false) {
                        Some(image) => {
                            if let Some(why) =
                                pdf_refused(&image, typst, &context.typst_version, locale)
                            {
                                return problem(&why);
                            }
                            images.push(image);
                        }
                        None => {
                            return problem(
                                &R::FigureDiagramNotCompiled.fill(locale, &[("path", &path)]),
                            );
                        }
                    }
                } else {
                    images.push(path.clone());
                }
            }
            let set = FigureSet {
                panels: used
                    .iter()
                    .zip(&images)
                    .map(|(p, path)| {
                        let own = value(&p.alt, cx);
                        FigurePanel {
                            path: path.clone(),
                            caption: value(&p.caption, cx),
                            label: figure_label(path),
                            alt: if own.is_empty() { alt.clone() } else { own },
                        }
                    })
                    .collect(),
                layout: if self.layout == Layout::Grid {
                    FigureLayout::Grid
                } else {
                    FigureLayout::Row
                },
                columns: self.columns,
                labels: match (self.layout, self.letters) {
                    (Layout::Separate, _) => FigureLabels::Separate,
                    (_, true) => FigureLabels::Sub,
                    (_, false) => FigureLabels::None,
                },
                align: if self.tops {
                    FigureAlign::Top
                } else {
                    FigureAlign::Bottom
                },
                size: self.size(cx),
                caption: caption.clone(),
                label: if typed_label.is_empty() {
                    figure_set_label(&caption, &images[0])
                } else {
                    typed_label
                },
                placement,
                span,
                markup: false,
            };
            text = if typst {
                figure_set_typst(&set)
            } else {
                figure_set_latex(&set)
            };
            packages = figure_set_packages(&set);
            request.typst_subfigure = typst && set.labels == FigureLabels::Sub;
        } else {
            let path = paths[0].clone();
            let mut options = FigureOptions {
                label: if typed_label.is_empty() {
                    figure_label(&path)
                } else {
                    typed_label
                },
                path: path.clone(),
                width: Some(self.size(cx).fraction),
                caption,
                placement,
                span,
                size: Some(self.size(cx)),
                markup: false,
                alt,
            };
            let ext = super::model::ext_of(&path);
            text = if is_diagram(&path) && ext == "tex" && latex {
                request.first.push("standalone".into());
                request.diagrams.push(path);
                options.width = (self.sizing == Sizing::Share)
                    .then_some(options.size.as_ref().map_or(1., |s| s.fraction));
                diagram_latex(&options)
            } else if is_diagram(&path) && ext == "typ" && typst {
                figure_typst_include(&options)
            } else {
                if is_diagram(&path) {
                    match image_of(&path, &context.files, markdown) {
                        Some(image) => {
                            if let Some(why) =
                                pdf_refused(&image, typst, &context.typst_version, locale)
                            {
                                return problem(&why);
                            }
                            options.path = image;
                        }
                        None => {
                            return problem(
                                &R::FigureDiagramNotCompiled.fill(locale, &[("path", &path)]),
                            );
                        }
                    }
                }
                if typst {
                    figure_typst(&options)
                } else if markdown {
                    figure_markdown(&options)
                } else {
                    figure_latex(&options)
                }
            };
        }
        if latex {
            request.packages = packages.iter().map(|p| (*p).to_owned()).collect();
            if placement_of(&self.placement, self.span) == "H" {
                request.packages.push("float".into());
            }
        }
        let saved = request.save.len();
        request.done = match saved {
            0 if paths.len() == 1 => R::FigureDoneOne.fill(locale, &[("path", &paths[0])]),
            0 => R::FigureDoneImages.fill(locale, &[("count", &paths.len())]),
            1 => R::FigureDoneSavedOne.fill(locale, &[("path", &request.save[0].0)]),
            n => R::FigureDoneSaved.fill(locale, &[("count", &n)]),
        };
        Generated {
            text,
            request,
            problem: None,
        }
    }

    fn choose(window: &mut Window, cx: &mut Context<FloatsPanel>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr(cx, R::FigureChoosePrompt).into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let _ = this.update_in(cx, |this, window, cx| this.add_files(paths, window, cx));
            }
        })
        .detach();
    }

    fn drop_zone(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        let paste = if cfg!(target_os = "macos") {
            "⌘V"
        } else {
            "Ctrl+V"
        };
        let hover = theme.bg_hover;
        div()
            .id("drop-zone")
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_dashed()
            .border_color(theme.border_strong)
            .bg(theme.bg_subtle)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .drag_over::<gpui_kit::ExternalPaths>(move |s, _, _, _| s.bg(hover))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(if self.busy {
                        tr(cx, R::FigureReading).to_owned()
                    } else {
                        tr_fill(cx, R::FigureDropHint, &[("paste", &paste)])
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .children(with_code(theme, tr(cx, R::FigureSavedIn), "figures/")),
            )
            .on_click(cx.listener(|_, _, window, cx| Self::choose(window, cx)))
    }

    fn tile(
        &self,
        ix: usize,
        source: Source,
        context: &FloatsContext,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> AnyElement {
        let tint = theme.toolbar(ToolbarSlot::Figure).text;
        let picked = self.is_picked(&source);
        let several = self.several(context);
        let (name, kind, preview): (String, String, Option<gpui_kit::ImageSource>) = match &source {
            Source::Project(rel) => {
                let ext = super::model::ext_of(rel);
                let raster = matches!(
                    ext.as_str(),
                    "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg"
                );
                (
                    rel.rsplit('/').next().unwrap_or(rel).to_owned(),
                    kind_label(rel),
                    raster.then(|| context.root.join(rel).into()),
                )
            }
            Source::New(image) => (
                image.name.clone(),
                tr(cx, R::FigureTileNew).into(),
                image.preview.clone().map(Into::into),
            ),
        };
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(s, _)| s)
            .to_owned();
        let badge = picked.filter(|_| several).map(|i| match self.layout {
            Layout::Separate => format!("{}", i + 1),
            _ => format!("({})", char::from(b'a' + u8::try_from(i % 26).unwrap_or(0))),
        });
        let glyph = if is_diagram(&name) || kind == "TikZ" || kind == "Typst" {
            SpectrumIcon::FileDiagram
        } else {
            SpectrumIcon::FileImage
        };
        let preview_box = div()
            .h(px(44.))
            .rounded(px(4.))
            .bg(theme.bg_panel)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.5))
            .text_color(theme.text_tertiary)
            .child(match preview {
                Some(source) => img(source)
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .with_fallback(move || {
                        icon(glyph, 18., gpui_kit::hsla(0., 0., 0.5, 1.)).into_any_element()
                    })
                    .into_any_element(),
                None => icon(glyph, 18., theme.text_tertiary).into_any_element(),
            });
        let hover = theme.bg_hover;
        div()
            .id(("tile", ix))
            .min_w_0()
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(8.))
            .cursor_pointer()
            .map(|d| {
                if picked.is_some() {
                    d.border_2().border_color(tint).bg(tint.opacity(0.08))
                } else {
                    d.border_1()
                        .border_color(theme.border)
                        .bg(theme.bg_subtle)
                        .hover(move |s| s.bg(hover))
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(14.))
                    .children(badge.map(|b| {
                        div()
                            .px(px(4.))
                            .rounded(px(4.))
                            .bg(tint)
                            .text_color(spectrum_theme::ink_on(tint))
                            .text_size(px(9.))
                            .font_family(editor_font_family())
                            .font_weight(FontWeight::BOLD)
                            .child(b)
                    }))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(theme.text_tertiary)
                            .child(kind),
                    ),
            )
            .child(preview_box)
            .child(
                div()
                    .text_size(px(9.5))
                    .truncate()
                    .map(|d| {
                        if picked.is_some() {
                            d.font_weight(FontWeight::SEMIBOLD).text_color(theme.text)
                        } else {
                            d.text_color(theme.text_secondary)
                        }
                    })
                    .child(if picked.is_some() { stem } else { name }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                let several = this.figure.several(&this.context);
                let tool = &mut this.figure;
                match tool.is_picked(&source) {
                    // a second click takes it out; picked again, it goes last: that's the reorder
                    Some(i) => {
                        tool.picked.remove(i);
                    }
                    None => tool.pick(source.clone(), several, window, cx),
                }
                cx.notify();
            }))
            .into_any_element()
    }

    pub(super) fn left(
        &self,
        context: &FloatsContext,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        let tint = theme.toolbar(ToolbarSlot::Figure).text;
        let several = self.several(context);
        let mut sources: Vec<Source> = self.new.iter().cloned().map(Source::New).collect();
        sources.extend(self.tiles.iter().cloned().map(Source::Project));
        let tiles: Vec<AnyElement> = sources
            .into_iter()
            .enumerate()
            .map(|(ix, s)| self.tile(ix, s, context, theme, cx))
            .collect();
        let empty = tiles.is_empty();
        let (columns_label, letters_label) = (tr(cx, R::FigureColumns), tr(cx, R::FigureLetters));
        let layouts = [
            (Layout::Single, "single", R::FigureLayoutSingle),
            (Layout::Sub, "sub", R::FigureLayoutSub),
            (Layout::Grid, "grid", R::FigureLayoutGrid),
            (Layout::Separate, "separate", R::FigureLayoutSeparate),
        ]
        .map(|(layout, id, key)| (layout, id, tr(cx, key)));
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.drop_zone(theme, cx))
            .children(self.error.as_ref().map(|e| note(theme, e, true)))
            .children(self.picked.iter().find_map(|p| match &p.source {
                Source::New(i) if !i.note.is_empty() => Some(note(theme, &i.note, false)),
                _ => None,
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .gap(px(4.))
                            .child(heading(theme, tr(cx, R::FigureProjectHeading)))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(tint)
                                    .child(tr_fill(
                                        cx,
                                        R::FigureSelected,
                                        &[("count", &self.picked.len())],
                                    )),
                            ),
                    )
                    .when(empty, |d| {
                        d.child(note(theme, tr(cx, R::FigureNoneInProject), false))
                    })
                    .when(!empty, |d| {
                        d.child(div().grid().grid_cols(4).gap(px(6.)).children(tiles))
                    }),
            )
            .when(context.language != Some(Language::Markdown), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.bg_subtle)
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .justify_between()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .child(tr(cx, R::FigureMultiLayout)),
                                )
                                .child(tick(
                                    "tops",
                                    tr(cx, R::FigureAlignTops),
                                    self.tops,
                                    theme,
                                    cx.listener(|this, _, _, cx| {
                                        this.figure.tops = !this.figure.tops;
                                        cx.notify();
                                    }),
                                )),
                        )
                        .child(div().flex().flex_wrap().gap(px(4.)).children(
                            layouts.into_iter().map(|(layout, id, label)| {
                                chip(id, label, self.layout == layout, tint, theme).on_click(
                                    cx.listener(move |this, _, window, cx| {
                                        this.figure.set_layout(layout, window, cx);
                                        cx.notify();
                                    }),
                                )
                            }),
                        ))
                        .when(self.layout == Layout::Grid, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .text_size(px(10.5))
                                    .text_color(theme.text_secondary)
                                    .child(columns_label)
                                    .children((2..=4).map(|n| {
                                        chip(
                                            ("cols", n),
                                            n.to_string(),
                                            self.columns == n,
                                            tint,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.figure.columns = n;
                                                cx.notify();
                                            }),
                                        )
                                    })),
                            )
                        })
                        .when(matches!(self.layout, Layout::Sub | Layout::Grid), |d| {
                            d.child(tick(
                                "letters",
                                letters_label,
                                self.letters,
                                theme,
                                cx.listener(|this, _, _, cx| {
                                    this.figure.letters = !this.figure.letters;
                                    cx.notify();
                                }),
                            ))
                        }),
                )
            })
            .when(several && !self.picked.is_empty(), |d| {
                d.child(self.panel_rows(context, theme))
            })
    }

    /// Each picked image's own caption (and alt text in Typst), in order.
    fn panel_rows(
        &self,
        context: &FloatsContext,
        theme: &SpectrumTheme,
    ) -> impl IntoElement + use<> {
        let typst = context.language == Some(Language::Typst);
        let captioned = self.layout == Layout::Separate || self.letters;
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(self.picked.iter().enumerate().map(|(i, p)| {
                let name = match &p.source {
                    Source::Project(rel) => rel.rsplit('/').next().unwrap_or(rel).to_owned(),
                    Source::New(image) => image.name.clone(),
                };
                let mark = match self.layout {
                    Layout::Separate => format!("{}", i + 1),
                    _ => format!("({})", char::from(b'a' + u8::try_from(i % 26).unwrap_or(0))),
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(84.))
                            .truncate()
                            .text_color(theme.text_secondary)
                            .child(format!("{mark} {name}")),
                    )
                    .when(captioned, |d| d.child(boxed(theme, &p.caption)))
                    .when(typst, |d| d.child(boxed(theme, &p.alt)))
            }))
    }

    /// The label an empty box gives in the document.
    fn automatic_label(&self, context: &FloatsContext, cx: &App) -> String {
        let first = match self.picked.first().map(|p| &p.source) {
            Some(Source::Project(rel)) => rel.clone(),
            Some(Source::New(image)) => {
                let taken = context.files.iter().map(|f| f.to_lowercase()).collect();
                unique_name(&image.name, &taken, "figures")
            }
            None => return "fig:name".into(),
        };
        if self.several(context) && self.layout != Layout::Separate {
            figure_set_label(&value(&self.caption, cx), &first)
        } else {
            figure_label(&first)
        }
    }

    pub(super) fn right(
        &self,
        context: &FloatsContext,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        let typst = context.language == Some(Language::Typst);
        let markdown = context.language == Some(Language::Markdown);
        let alt_ready = !value(&self.alt, cx).is_empty();
        let auto_label = self.automatic_label(context, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        field(theme, tr(cx, R::InsertCaption))
                            .flex_1()
                            .child(Input::new(&self.caption).appearance(false).xsmall()),
                    )
                    .child(
                        field(theme, tr(cx, R::InsertLabel))
                            .w(px(150.))
                            .flex_none()
                            .font_family(editor_font_family())
                            .child(Input::new(&self.label).appearance(false).xsmall())
                            .when(value(&self.label, cx).is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(theme.text_tertiary)
                                        .truncate()
                                        .child(tr_fill(
                                            cx,
                                            R::InsertAutomatic,
                                            &[("label", &auto_label)],
                                        )),
                                )
                            }),
                    ),
            )
            .child(
                field(
                    theme,
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(6.))
                        .child(tr(cx, R::FigureAltField))
                        .child(if alt_ready {
                            div()
                                .flex()
                                .gap(px(3.))
                                .items_center()
                                .text_color(theme.green_text())
                                .child(icon(SpectrumIcon::Check, 10., theme.green))
                                .child(tr(cx, R::FigureAltReady))
                        } else if typst {
                            div()
                                .text_color(theme.amber_text())
                                .child(tr(cx, R::FigureAltNeeded))
                        } else {
                            div().child(tr(cx, R::FigureAltUsedByTypst))
                        }),
                )
                .child(Input::new(&self.alt).appearance(false).xsmall()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(self.size_box(theme, cx))
                    .when(!markdown, |d| {
                        d.child(self.placement_box(typst, "figure*", theme, cx))
                    }),
            )
    }

    fn size_box(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        let (mode, unit) = match self.sizing {
            Sizing::Share => (R::FigureSizeShare, "\\linewidth"),
            Sizing::Width => (R::FigureSizeWidth, "mm"),
            Sizing::Height => (R::FigureSizeHeight, "mm"),
            Sizing::Scale => (R::FigureSizeScale, "×"),
        };
        let mode = tr(cx, mode);
        let items = [
            (Sizing::Share, R::FigureSizeShareItem),
            (Sizing::Width, R::FigureSizeWidthItem),
            (Sizing::Height, R::FigureSizeHeightItem),
            (Sizing::Scale, R::FigureSizeScale),
        ]
        .map(|(sizing, key)| (sizing, tr(cx, key)));
        let entity = cx.entity().downgrade();
        let menu = spectrum_ui::menu_button(
            "size-mode",
            div()
                .text_size(px(10.5))
                .font_family(editor_font_family())
                .text_color(theme.text)
                .child(format!("{mode} ▾")),
            move |mut menu, _, _| {
                for (sizing, label) in items {
                    let entity = entity.clone();
                    menu = menu.item(spectrum_ui::menu::PopupMenuItem::new(label).on_click(
                        move |_, window, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.figure.sizing = sizing;
                                let amount = match sizing {
                                    Sizing::Share => "0.75",
                                    Sizing::Width => "80",
                                    Sizing::Height => "60",
                                    Sizing::Scale => "0.5",
                                };
                                this.figure
                                    .amount
                                    .update(cx, |s, cx| s.set_value(amount, window, cx));
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            },
        );
        let trims = [
            R::FigureTrimLeft,
            R::FigureTrimBottom,
            R::FigureTrimRight,
            R::FigureTrimTop,
        ]
        .map(|key| tr(cx, key));
        div()
            .flex_1()
            .min_w(px(190.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .child(heading(theme, tr(cx, R::FigureSizeCrop)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .when(!self.fit_box, |d| {
                        d.child(menu).child(small(theme, &self.amount, 64.)).child(
                            div()
                                .text_size(px(10.))
                                .font_family(editor_font_family())
                                .text_color(theme.text_secondary)
                                .child(unit),
                        )
                    })
                    .when(self.fit_box, |d| {
                        d.child(small(theme, &self.box_w, 40.))
                            .child("×")
                            .child(small(theme, &self.box_h, 40.))
                            .child(div().text_size(px(10.)).child("mm"))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(tick(
                        "fit-box",
                        tr(cx, R::FigureFitBox),
                        self.fit_box,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.figure.fit_box = !this.figure.fit_box;
                            cx.notify();
                        }),
                    ))
                    .child(tick(
                        "crop",
                        tr(cx, R::FigureCropEdges),
                        self.crop,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.figure.crop = !this.figure.crop;
                            cx.notify();
                        }),
                    )),
            )
            .when(self.crop, |d| {
                d.child(div().flex().flex_wrap().gap(px(4.)).children(
                    trims.iter().zip(&self.trim).map(|(name, state)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .text_size(px(10.))
                            .text_color(theme.text_tertiary)
                            .child(*name)
                            .child(small(theme, state, 30.))
                    }),
                ))
            })
    }

    pub(super) fn placement_box(
        &self,
        typst: bool,
        starred: &'static str,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        placement_box(
            &self.placement,
            self.span,
            typst,
            starred,
            ToolbarSlot::Figure,
            theme,
            cx,
            |this| (&mut this.figure.placement, &mut this.figure.span),
        )
    }
}

/// A field without the kit's frame, in a small bordered box.
pub(super) fn small(
    theme: &SpectrumTheme,
    state: &Entity<InputState>,
    width: f32,
) -> impl IntoElement + use<> {
    div()
        .w(px(width))
        .h(px(22.))
        .px(px(4.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(10.5))
        .font_family(editor_font_family())
        .child(Input::new(state).appearance(false).xsmall())
}

fn boxed(theme: &SpectrumTheme, state: &Entity<InputState>) -> impl IntoElement + use<> {
    div()
        .flex_1()
        .min_w_0()
        .h(px(24.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .child(Input::new(state).appearance(false).xsmall())
}

/// PLACEMENT: LaTeX's letters, or Typst's places; Span both columns.
#[allow(clippy::too_many_arguments, reason = "shared by both tools")]
pub(super) fn placement_box(
    letters: &str,
    span: bool,
    typst: bool,
    starred: &'static str,
    slot: ToolbarSlot,
    theme: &SpectrumTheme,
    cx: &mut Context<FloatsPanel>,
    field_of: fn(&mut FloatsPanel) -> (&mut String, &mut bool),
) -> impl IntoElement + use<> {
    let tint = theme.toolbar(slot).text;
    let (heading_text, span_text) = (
        tr(cx, R::InsertPlacementHeading),
        tr(cx, R::InsertSpanColumns),
    );
    let chips: Vec<AnyElement> = if typst {
        [
            ("H", R::InsertPlaceInText),
            ("t", R::InsertPlaceTop),
            ("b", R::InsertPlaceBottom),
            ("tb", R::InsertPlaceTopOrBottom),
        ]
        .map(|(value, key)| (value, tr(cx, key)))
        .into_iter()
        .map(|(value, label)| {
            let (t, b) = (letters.contains('t'), letters.contains('b'));
            let on = match value {
                "tb" => t && b,
                "t" => t && !b,
                "b" => b && !t,
                _ => !t && !b,
            };
            chip(value, label, on, tint, theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    *field_of(this).0 = value.into();
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect()
    } else {
        "Hhtbp!"
            .chars()
            .map(|letter| {
                let usable = !span || "!tp".contains(letter);
                chip(
                    ("letter", letter as usize),
                    letter.to_string(),
                    letters.contains(letter),
                    tint,
                    theme,
                )
                .when(!usable, |d| d.opacity(0.4))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let place = field_of(this).0;
                    *place = toggle_placement(place, letter);
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect()
    };
    div()
        .flex_1()
        .min_w(px(170.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_subtle)
        .child(heading(theme, heading_text))
        .child(div().flex().flex_wrap().gap(px(3.)).children(chips))
        .child(tick(
            "span",
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(3.))
                .child(span_text)
                .when(!typst, |d| d.child(super::widgets::code(theme, starred))),
            span,
            theme,
            cx.listener(move |this, _, _, cx| {
                let span = field_of(this).1;
                *span = !*span;
                cx.notify();
            }),
        ))
}

#[cfg(test)]
mod tests;
