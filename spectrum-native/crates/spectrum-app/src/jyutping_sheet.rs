//! The toolbar's 粵 (2.8's `JyutpingSheet.tsx`, I25/I27/I28/I30): Jyutping over the Chinese text with xjyutping,
//! added as the project compiles or written into the preamble, its options and Chinese font, and a compiled preview of
//! a line. Changes are saved to the project (`.spectrum/settings.json` `jyutping`) half a second after they're made;
//! closing it after a change, with the package in the preamble, brings the preamble up to date. The preamble and the
//! wraps edit the documents, so the workspace does them (`JyutpingEvent`).

mod view;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Image, Subscription,
    Task, Window,
};
use spectrum_compile::{CancelToken, CompileRequest, LatexEngine, Trust};
use spectrum_convert::jyutping::{
    BundledFont, JYUTPING_SAMPLE, JyutpingEngine, JyutpingMode, JyutpingOptions, JyutpingSetting,
    Lazy, SourceKind, bundled_fonts, default_cjk_font, preview_document, preview_problem,
    stored_setting, xjyutping_source,
};
use spectrum_core::settings::CompileEngine;
use spectrum_ui::input::{InputEvent, InputState};

use crate::runtime::spawn_tokio;
use spectrum_i18n::Message as _;
use spectrum_i18n::research::Key;

/// What the sheet asks the workspace to do to the documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JyutpingEvent {
    /// Add to (or update) the main document's preamble, or remove the package from it.
    Preamble {
        setting: Box<JyutpingSetting>,
        remove: bool,
    },
    /// Wrap the open file's selection, or insert an empty scope at the cursor.
    Wrap(WrapAsk),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapAsk {
    Scope,
    Star,
    Insert,
}

/// The text options, each a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKey {
    Ratio,
    Vsep,
    Hsep,
    Font,
    Format,
    Multiple,
    /// Cell width, when Fixed.
    Width,
}

impl TextKey {
    const ALL: [Self; 7] = [
        Self::Ratio,
        Self::Vsep,
        Self::Hsep,
        Self::Font,
        Self::Format,
        Self::Multiple,
        Self::Width,
    ];

    fn slot(self, o: &mut JyutpingOptions) -> &mut Option<String> {
        match self {
            Self::Ratio => &mut o.ratio,
            Self::Vsep => &mut o.vsep,
            Self::Hsep => &mut o.hsep,
            Self::Font => &mut o.font,
            Self::Format => &mut o.format,
            Self::Multiple => &mut o.multiple,
            Self::Width => &mut o.width,
        }
    }
}

/// What the package and fonts are, read off the UI thread when the sheet opens.
#[derive(Debug, Clone)]
pub struct Info {
    pub version: Option<String>,
    pub from_folder: bool,
    pub folder_problem: Option<String>,
    /// Traditional first.
    pub fonts: Vec<&'static BundledFont>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewState {
    Idle,
    Compiling,
    /// Drawn; the characters the font lacks, which it leaves out.
    Shown(String),
    Failed(String),
}

/// What the sheet needs from the workspace.
pub struct JyutpingContext {
    pub root: PathBuf,
    pub cache: PathBuf,
    pub engine: CompileEngine,
    pub user_folder: Option<PathBuf>,
    pub bundled: Option<PathBuf>,
    pub fonts_dir: Option<PathBuf>,
    pub initial: Option<JyutpingSetting>,
    /// The main document loads xjyutping already.
    pub loaded: bool,
    /// The open file is a .tex, and whether it has a selection.
    pub can_wrap: bool,
    pub has_selection: bool,
}

pub struct JyutpingSheet {
    cx_: JyutpingContext,
    mode: JyutpingMode,
    options: JyutpingOptions,
    /// `None`: the default font for the script, which follows a change of script.
    font_choice: Option<String>,
    other: bool,
    loaded: bool,
    busy: bool,
    fields: Vec<(TextKey, Entity<InputState>)>,
    other_font: Entity<InputState>,
    sample: Entity<InputState>,
    info: Option<Result<Info, String>>,
    preview: PreviewState,
    image: Option<Arc<Image>>,
    /// What was last saved, and what the sheet opened with.
    saved: Option<JyutpingSetting>,
    opened: Option<JyutpingSetting>,
    save_task: Option<Task<()>>,
    preview_task: Option<Task<()>>,
    preview_cancel: Option<CancelToken>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<JyutpingEvent> for JyutpingSheet {}

impl Focusable for JyutpingSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// The characters a compile's log says the font lacks, each once.
fn missing_characters(diagnostics: &[spectrum_compile::Diagnostic]) -> String {
    let mut missing = String::new();
    for c in diagnostics
        .iter()
        .filter_map(spectrum_compile::Diagnostic::missing_char)
    {
        if !missing.contains(c) {
            missing.push(c);
        }
    }
    missing
}

/// The engine the preview compiles with: `LuaLaTeX` when it's the project's, else `XeLaTeX`.
pub fn preview_engine(engine: CompileEngine) -> (LatexEngine, JyutpingEngine) {
    if engine == CompileEngine::LuaLatex {
        (LatexEngine::LuaLatex, JyutpingEngine::Lualatex)
    } else {
        (LatexEngine::XeLatex, JyutpingEngine::Xelatex)
    }
}

/// The `cjkFont` value of a bundled font's id.
pub fn bundled(id: &str) -> String {
    if id.starts_with("bundled:") {
        id.to_owned()
    } else {
        format!("bundled:{id}")
    }
}

impl JyutpingSheet {
    pub fn new(ask: JyutpingContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial = ask.initial.clone();
        let options = initial
            .as_ref()
            .map(|s| s.options.clone())
            .unwrap_or_default();
        let stored_font = initial
            .as_ref()
            .and_then(|s| s.cjk_font.clone())
            .filter(|f| !f.is_empty());
        let other = stored_font
            .as_ref()
            .is_some_and(|f| !f.starts_with("bundled:"));
        // a stored font that is a default is the default, so it follows the script again
        let font_choice = stored_font.filter(|f| {
            other
                || ![
                    spectrum_convert::jyutping::DEFAULT_FONTS.tc,
                    spectrum_convert::jyutping::DEFAULT_FONTS.sc,
                ]
                .contains(&f.as_str())
        });
        let mut subscriptions = Vec::new();
        let mut field =
            |value: String, placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(placeholder.to_owned())
                        .default_value(value)
                });
                subscriptions.push(cx.subscribe_in(
                    &input,
                    window,
                    |this, _, e: &InputEvent, window, cx| {
                        if let InputEvent::Change = e {
                            this.fields_changed(window, cx);
                        }
                    },
                ));
                input
            };
        let defaults = spectrum_convert::jyutping::jyutping_defaults();
        let mut fields = Vec::new();
        for key in TextKey::ALL {
            let mut o = options.clone();
            let mut d = defaults.clone();
            let value = key.slot(&mut o).clone().unwrap_or_default();
            let placeholder = match key {
                TextKey::Format => "\\color{gray}".to_owned(),
                TextKey::Multiple => "\\color{red}".to_owned(),
                TextKey::Width => "1.8em".to_owned(),
                _ => key.slot(&mut d).clone().unwrap_or_default(),
            };
            let value = if key == TextKey::Width && matches!(value.as_str(), "auto" | "natural") {
                String::new()
            } else {
                value
            };
            fields.push((key, field(value, &placeholder, window, cx)));
        }
        let other_font = field(
            font_choice.clone().filter(|_| other).unwrap_or_default(),
            spectrum_ui::tr(cx, Key::JyutpingFontPlaceholder),
            window,
            cx,
        );
        let sample = field(JYUTPING_SAMPLE.to_owned(), "", window, cx);
        let mut sheet = Self {
            mode: initial.as_ref().map_or(JyutpingMode::Off, |s| s.mode),
            options,
            font_choice,
            other,
            loaded: ask.loaded,
            busy: false,
            fields,
            other_font,
            sample,
            info: None,
            preview: PreviewState::Idle,
            image: None,
            saved: initial.clone(),
            opened: initial,
            save_task: None,
            preview_task: None,
            preview_cancel: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
            cx_: ask,
        };
        sheet.read_info(cx);
        sheet
    }

    fn read_info(&mut self, cx: &mut Context<Self>) {
        let (user, bundled_dir, fonts_dir) = (
            self.cx_.user_folder.clone(),
            self.cx_.bundled.clone(),
            self.cx_.fonts_dir.clone(),
        );
        let missing = spectrum_ui::tr(cx, Key::JyutpingCopyMissing);
        let read = cx.background_spawn(async move {
            let Some(bundled_dir) = bundled_dir else {
                return Err(missing.to_owned());
            };
            let source = xjyutping_source(user.as_deref(), &bundled_dir);
            let mut fonts = fonts_dir.as_deref().map(bundled_fonts).unwrap_or_default();
            fonts.sort_by_key(|f| f.script != "tc");
            Ok(Info {
                version: source.version,
                from_folder: source.source == SourceKind::Folder,
                folder_problem: source.folder_problem,
                fonts,
            })
        });
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            let info = read.await;
            let _ = this.update(cx, |this, cx| {
                this.info = Some(info);
                this.refresh_preview(Duration::ZERO, cx);
                cx.notify();
            });
        }));
    }

    pub fn info(&self) -> Option<&Result<Info, String>> {
        self.info.as_ref()
    }

    pub fn mode(&self) -> JyutpingMode {
        self.mode
    }

    pub fn options(&self) -> &JyutpingOptions {
        &self.options
    }

    pub fn preview_state(&self) -> &PreviewState {
        &self.preview
    }

    /// The font in use: the chosen one, else the script's default.
    pub fn font(&self) -> String {
        match &self.font_choice {
            Some(f) if !f.trim().is_empty() => {
                if self.other {
                    f.trim().to_owned()
                } else {
                    f.clone()
                }
            }
            _ => default_cjk_font(&self.options).to_owned(),
        }
    }

    /// The setting as it stands, whatever the mode.
    pub fn current(&self) -> JyutpingSetting {
        JyutpingSetting {
            mode: self.mode,
            options: spectrum_convert::jyutping::clean_options(&self.options),
            cjk_font: Some(self.font()),
        }
    }

    /// What's stored: `None` when it's off with no options and the default font.
    pub fn stored(&self) -> Option<JyutpingSetting> {
        stored_setting(
            self.mode,
            &self.options,
            self.font_choice.as_deref(),
            self.other,
        )
    }

    pub fn set_mode(&mut self, mode: JyutpingMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.changed(false, cx);
    }

    pub fn set_choice(&mut self, f: impl FnOnce(&mut JyutpingOptions), cx: &mut Context<Self>) {
        f(&mut self.options);
        self.changed(true, cx);
    }

    pub fn set_lazy(&mut self, lazy: Lazy, cx: &mut Context<Self>) {
        self.set_choice(|o| o.lazy = Some(lazy), cx);
    }

    /// The Chinese font menu: a bundled font's id, or `None` for "Other font installed on this computer…".
    pub fn pick_font(&mut self, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = id {
            let value = bundled(id);
            self.other = false;
            self.font_choice = (value != default_cjk_font(&self.options)).then_some(value);
        } else {
            self.other = true;
            let typed = self.other_font.read(cx).value().to_string();
            self.font_choice = Some(typed);
            self.other_font.update(cx, |i, cx| i.focus(window, cx));
        }
        self.changed(true, cx);
    }

    fn fields_changed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        for (key, input) in &self.fields {
            let value = input.read(cx).value().to_string();
            let slot = key.slot(&mut self.options);
            if *key == TextKey::Width {
                // the Fixed width's length; Auto and Natural are the segmented choice's
                if !matches!(slot.as_deref(), None | Some("auto" | "natural")) || !value.is_empty()
                {
                    *slot = Some(value).filter(|v| !v.is_empty());
                }
            } else {
                *slot = Some(value).filter(|v| !v.is_empty());
            }
        }
        if self.other {
            self.font_choice = Some(self.other_font.read(cx).value().to_string());
        }
        self.changed(true, cx);
    }

    /// Reset to defaults: every option and the font.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.options = JyutpingOptions::default();
        self.font_choice = None;
        self.other = false;
        for (_, input) in &self.fields {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
        self.changed(true, cx);
    }

    /// A change: saved after half a second, the preview (when what it shows changed) after a little more.
    fn changed(&mut self, preview: bool, cx: &mut Context<Self>) {
        let root = self.cx_.root.clone();
        self.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let _ = this.update(cx, |this, cx| this.save(&root, cx));
        }));
        if preview {
            self.refresh_preview(Duration::from_millis(600), cx);
        }
        cx.notify();
    }

    /// Writes the setting to the project when it differs from what's saved.
    fn save(&mut self, root: &std::path::Path, cx: &mut Context<Self>) {
        let stored = self.stored();
        if stored == self.saved || self.info.is_none() {
            return;
        }
        self.saved.clone_from(&stored);
        let root = root.to_path_buf();
        crate::saving::save_or_say(cx, move || {
            let value = stored.map(|s| serde_json::to_value(s).unwrap_or_default());
            spectrum_core::settings::update_project_settings(&root, |p| p.jyutping = value)
                .map_err(|e| e.notice())
        });
    }

    /// Compiles the sample with the options and font, after `pause`; a newer change stops the one before.
    fn refresh_preview(&mut self, pause: Duration, cx: &mut Context<Self>) {
        let Some(Ok(_)) = &self.info else {
            return;
        };
        if let Some(cancel) = self.preview_cancel.take() {
            cancel.cancel();
        }
        let text = self.sample.read(cx).value().to_string();
        if let Some(problem) = preview_problem(&text) {
            self.preview = PreviewState::Failed(problem);
            return;
        }
        let (latex, kind) = preview_engine(self.cx_.engine);
        let document = match preview_document(&text, &self.current().options, &self.font(), kind) {
            Ok(d) => d,
            Err(err) => {
                self.preview = PreviewState::Failed(err.to_string());
                return;
            }
        };
        let cancel = CancelToken::new();
        self.preview_cancel = Some(cancel.clone());
        let toolchain = crate::workspace::toolchain(cx);
        let (user, bundled_dir, fonts_dir) = (
            self.cx_.user_folder.clone(),
            self.cx_.bundled.clone(),
            self.cx_.fonts_dir.clone(),
        );
        let out = self.cx_.cache.join("preview").join("jyutping");
        let failed = Key::JyutpingPreviewDidntCompile.text(spectrum_ui::locale(cx));
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let _ = this.update(cx, |this, cx| {
                this.preview = PreviewState::Compiling;
                cx.notify();
            });
            let Some(tools) = toolchain.await else {
                return;
            };
            let drawn = spawn_tokio(async move {
                let src = out.join("src");
                std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
                std::fs::write(src.join("preview.tex"), &document).map_err(|e| e.to_string())?;
                let mut request = CompileRequest::new(
                    src.clone(),
                    PathBuf::from("preview.tex"),
                    out.join("build"),
                );
                request.engine = latex;
                request.trust = Trust::Normal;
                let fonts = fonts_dir.unwrap_or_default();
                if let Some(bundled_dir) = &bundled_dir {
                    let search = spectrum_convert::jyutping::jyutping_search(
                        user.as_deref(),
                        bundled_dir,
                        &fonts,
                    );
                    request.tex_dirs.extend(search.tex);
                }
                request.font_dirs.push(fonts);
                let outcome = spectrum_compile::compile(&tools, &request, None, &cancel).await;
                if cancel.is_cancelled() {
                    return Err(String::new());
                }
                match &outcome.pdf {
                    Some(pdf) => crate::workspace::draw_pdf_page(pdf, 1.0)
                        .await
                        .map(|image| (image, missing_characters(&outcome.diagnostics))),
                    None => Err(outcome.error.clone().unwrap_or_else(|| failed.to_owned())),
                }
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match drawn {
                    Ok((image, missing)) => {
                        this.image = Some(image);
                        this.preview = PreviewState::Shown(missing);
                    }
                    Err(why) if why.is_empty() => return,
                    Err(why) => this.preview = PreviewState::Failed(why),
                }
                cx.notify();
            });
        }));
    }

    /// Add to / Update / Remove from preamble.
    pub fn preamble(&mut self, remove: bool, cx: &mut Context<Self>) {
        self.busy = true;
        cx.emit(JyutpingEvent::Preamble {
            setting: Box::new(self.current()),
            remove,
        });
        cx.notify();
    }

    /// The workspace's answer: whether the document loads xjyutping now (`None`: it couldn't be changed).
    pub fn preamble_done(&mut self, loaded: Option<bool>, cx: &mut Context<Self>) {
        self.busy = false;
        if let Some(loaded) = loaded {
            self.loaded = loaded;
        }
        cx.notify();
    }

    /// The wraps close the sheet after them, so a preamble brought up to date starts from the wrapped text.
    pub fn wrap(&mut self, ask: WrapAsk, cx: &mut Context<Self>) {
        cx.emit(JyutpingEvent::Wrap(ask));
        self.close(cx);
    }

    /// Done (or a click outside): the last change saved, the preamble brought up to date when it holds the package.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        let root = self.cx_.root.clone();
        self.save(&root, cx);
        let changed = self.stored() != self.opened;
        if changed && self.info.is_some() && self.mode == JyutpingMode::Manual && self.loaded {
            cx.emit(JyutpingEvent::Preamble {
                setting: Box::new(self.current()),
                remove: false,
            });
        }
        if let Some(cancel) = self.preview_cancel.take() {
            cancel.cancel();
        }
        cx.emit(JyutpingEvent::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// visual-18: what the font lacks is named, each character once.
    #[test]
    fn the_characters_a_font_lacks_come_from_the_log() {
        let log = "Missing character: There is no 粵 (U+7CB5) in font LMRoman10-Regular!\n\
                   Missing character: There is no 語 (U+8A9E) in font LMRoman10-Regular!\n\
                   Missing character: There is no 粵 (U+7CB5) in font LMRoman10-Regular!\n";
        let found = spectrum_compile::parse_tex_log(log, std::path::Path::new("/p"));
        assert_eq!(missing_characters(&found), "粵語");
        assert_eq!(missing_characters(&[]), "");
    }

    #[test]
    fn the_preview_uses_lualatex_only_when_the_project_does() {
        assert_eq!(
            preview_engine(CompileEngine::LuaLatex).0,
            LatexEngine::LuaLatex
        );
        assert_eq!(preview_engine(CompileEngine::Auto).0, LatexEngine::XeLatex);
        assert_eq!(
            preview_engine(CompileEngine::PdfLatex).1,
            JyutpingEngine::Xelatex
        );
        assert_eq!(bundled("noto-serif-tc"), "bundled:noto-serif-tc");
        assert_eq!(bundled("bundled:lxgw-wenkai-sc"), "bundled:lxgw-wenkai-sc");
    }

    #[test]
    fn each_text_option_has_its_field() {
        let mut o = JyutpingOptions::default();
        for key in TextKey::ALL {
            *key.slot(&mut o) = Some("x".into());
        }
        assert_eq!(o.ratio.as_deref(), Some("x"));
        assert_eq!(o.width.as_deref(), Some("x"));
        assert_eq!(o.multiple.as_deref(), Some("x"));
    }
}
