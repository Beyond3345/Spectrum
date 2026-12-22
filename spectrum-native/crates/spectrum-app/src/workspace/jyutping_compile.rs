//! Jyutping in a compile (2.8's `compileJyutping` and `jyutpingEngine`): the xjyutping folders (Settings' own
//! first, then Spectrum's) and the bundled CJK fonts on TeX's search paths in every LaTeX compile; a document that
//! loads xjyutping, or one the project's auto mode adds it to, compiled with `XeLaTeX` or `LuaLaTeX`, auto mode's
//! from a copy with the readings added. spectrum-convert reads and writes the Jyutping; spectrum-compile runs the
//! copy (`source_copy`) and gives its log and `SyncTeX` back as the project's.

use spectrum_compile::{CompileOutcome, CompileRequest, LatexEngine, SourceCopy, Toolchain};
use spectrum_convert::jyutping::{
    JyutpingDocument, JyutpingEngine, jyutping_document, jyutping_search, resolve_setting,
    write_auto_copy,
};
use std::path::{Path, PathBuf};

use super::WorkspaceView;
use spectrum_i18n::research::Key;
use spectrum_i18n::{Locale, Message};

/// No XeLaTeX or LuaLaTeX was found (`pick_engine`'s only error; the words are the research area's).
const ENGINE_ERROR: &str = "no XeLaTeX or LuaLaTeX";

/// A folder Spectrum carries: `$<var>`, the app bundle's `Resources/<bundled>`, beside the executable, else (in
/// a debug build) this checkout's (`<repo>`), when it holds `probe`. A release build never looks in the checkout: a
/// package that lacks the folder would work on the Mac that built it and nowhere else.
fn resource(var: &str, bundled: &str, repo: &str, probe: &str) -> Option<PathBuf> {
    let has = |d: &Path| d.join(probe).is_file();
    if let Some(dir) = std::env::var_os(var).map(PathBuf::from) {
        return has(&dir).then_some(dir);
    }
    let exe = std::env::current_exe().ok();
    let beside = exe.as_deref().and_then(Path::parent);
    let candidates = beside
        .into_iter()
        .flat_map(|dir| [dir.join("../Resources").join(bundled), dir.join(bundled)])
        .chain(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .filter(|_| cfg!(debug_assertions))
                .map(|a| a.join(repo)),
        );
    candidates.into_iter().find(|d| has(d))
}

/// Spectrum's copy of xjyutping.
pub(crate) fn bundled_xjyutping() -> Option<PathBuf> {
    resource(
        "SPECTRUM_XJYUTPING",
        "xjyutping",
        "vendor/xjyutping",
        "xjyutping.sty",
    )
}

/// The bundled CJK fonts.
pub(crate) fn bundled_cjk_fonts() -> Option<PathBuf> {
    resource(
        "SPECTRUM_FONTS_DIR",
        "fonts/cjk",
        "src-tauri/resources/fonts/cjk",
        "NotoSerifTC-Regular.otf",
    )
}

/// What a compile needs to know of Jyutping, read on the UI thread and used off it.
pub(super) struct JyutpingAsk {
    /// The UI's language, for the error a compile shows.
    locale: Locale,
    user_folder: Option<PathBuf>,
    bundled: Option<PathBuf>,
    fonts: Option<PathBuf>,
    /// Where auto mode's copies go (`<cache>/jyutping`).
    base: PathBuf,
}

/// What Jyutping changed in a compile, to finish once it ends.
#[derive(Default)]
pub(super) struct Prepared {
    note: Option<String>,
    copy: Option<PathBuf>,
}

impl Prepared {
    /// The engine note at the head of the log; auto mode's copy removed.
    pub(super) fn finish(self, outcome: &mut CompileOutcome) {
        if let Some(note) = self.note {
            outcome.log = format!("{note}\n{}", outcome.log);
        }
        if let Some(copy) = self.copy {
            let _ = std::fs::remove_dir_all(copy);
        }
    }
}

impl JyutpingAsk {
    pub(super) fn new(view: &WorkspaceView, cx: &gpui_kit::App) -> Self {
        Self {
            locale: spectrum_ui::locale(cx),
            user_folder: Some(PathBuf::from(&view.settings.xjyutping_folder))
                .filter(|f| !f.as_os_str().is_empty()),
            bundled: bundled_xjyutping(),
            fonts: bundled_cjk_fonts(),
            base: view.cache_dir.join("jyutping"),
        }
    }

    /// Sets up `request` for Jyutping (blocking file IO: run off the UI thread). `Err` is why it can't compile.
    pub(super) fn prepare(
        &self,
        request: &mut CompileRequest,
        tools: &Toolchain,
    ) -> Result<Prepared, String> {
        let is_tex = request
            .main_file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"));
        if !is_tex {
            return Ok(Prepared::default());
        }
        let fonts = self.fonts.clone().unwrap_or_default();
        if let Some(bundled) = &self.bundled {
            let search = jyutping_search(self.user_folder.as_deref(), bundled, &fonts);
            request.tex_dirs.extend(search.tex);
        } else if let Some(user) = &self.user_folder {
            request.tex_dirs.push(user.clone());
        }
        if self.fonts.is_some() {
            request.font_dirs.push(fonts.clone());
        }
        let root = request.project_root.clone();
        let abs = root.join(&request.main_file);
        let project = spectrum_core::settings::read_project_settings(&root)
            .ok()
            .and_then(|s| s.jyutping);
        let setting = resolve_setting(None, false, project.as_ref());
        let Some(doc) = jyutping_document(&root, &abs, setting.as_ref()) else {
            return Ok(Prepared::default());
        };
        let lua = match &doc {
            JyutpingDocument::Loads { lua } => *lua,
            JyutpingDocument::Auto(auto) => auto.lua,
        };
        let (engine, note) = pick_engine(
            request.engine,
            lua,
            &std::fs::read_to_string(&abs).unwrap_or_default(),
            |name| spectrum_compile::find_executable(name, tools.engines.search_path()).is_some(),
        )
        .map_err(|_| Key::JyutpingEngineError.text(self.locale).to_owned())?;
        match engine {
            Picked::Engine(engine) => request.engine = engine,
            Picked::Latexmk(runs) => request.latexmk_engine = Some(runs),
        }
        let mut prepared = Prepared { note, copy: None };
        if let JyutpingDocument::Auto(auto) = doc {
            let runs = match engine {
                Picked::Engine(e) | Picked::Latexmk(e) => e,
            };
            let kind = JyutpingEngine::from_name(runs.name()).unwrap_or_default();
            let copy = write_auto_copy(&root, &abs, &auto, kind, &self.base, &fonts)
                .map_err(|e| e.to_string())?;
            prepared.copy = Some(copy.root.clone());
            request.source_copy = Some(SourceCopy {
                root: copy.root,
                main: copy.main,
            });
        }
        Ok(prepared)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Picked {
    Engine(LatexEngine),
    /// latexmk running this engine.
    Latexmk(LatexEngine),
}

/// 2.8's `jyutpingEngine`: `XeLaTeX` or `LuaLaTeX` as the project chose, latexmk running one of them, otherwise
/// `XeLaTeX` (or `LuaLaTeX` for a LuaTeX-ja document, or when it's the one installed), with a note when it isn't
/// the engine the compile would have used. ponytail: for Auto, "would have used" is read from the preamble
/// loading fontspec or xeCJK, not from Auto's whole choice.
fn pick_engine(
    asked: LatexEngine,
    lua: bool,
    tex: &str,
    installed: impl Fn(&str) -> bool,
) -> Result<(Picked, Option<String>), String> {
    match asked {
        LatexEngine::XeLatex | LatexEngine::LuaLatex => return Ok((Picked::Engine(asked), None)),
        LatexEngine::Latexmk => {
            let runs = if lua {
                LatexEngine::LuaLatex
            } else {
                LatexEngine::XeLatex
            };
            return Ok((Picked::Latexmk(runs), None));
        }
        _ => {}
    }
    let order = if lua {
        [LatexEngine::LuaLatex, LatexEngine::XeLatex]
    } else {
        [LatexEngine::XeLatex, LatexEngine::LuaLatex]
    };
    let choice = order
        .into_iter()
        .find(|e| installed(e.name()))
        .ok_or_else(|| ENGINE_ERROR.to_owned())?;
    let usual = asked == LatexEngine::Auto
        && (tex.contains("{fontspec}") || tex.contains("{xeCJK}") || tex.contains("luatexja"));
    let name = if choice == LatexEngine::XeLatex {
        "XeLaTeX"
    } else {
        "LuaLaTeX"
    };
    let note = (!usual).then(|| {
        format!("[spectrum note] This compile used {name}, as Jyutping (xjyutping) needs XeLaTeX or LuaLaTeX.")
    });
    Ok((Picked::Engine(choice), note))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jyutping_picks_a_unicode_engine() {
        let all = |_: &str| true;
        assert_eq!(
            pick_engine(LatexEngine::XeLatex, false, "", all).unwrap(),
            (Picked::Engine(LatexEngine::XeLatex), None)
        );
        assert_eq!(
            pick_engine(LatexEngine::Latexmk, true, "", all).unwrap().0,
            Picked::Latexmk(LatexEngine::LuaLatex)
        );
        let (picked, note) = pick_engine(LatexEngine::PdfLatex, false, "", all).unwrap();
        assert_eq!(picked, Picked::Engine(LatexEngine::XeLatex));
        assert!(note.unwrap().contains("XeLaTeX"));
        let (_, note) =
            pick_engine(LatexEngine::Auto, false, "\\usepackage{fontspec}", all).unwrap();
        assert!(note.is_none(), "Auto would have used XeLaTeX anyway");
        let only_lua = |name: &str| name == "lualatex";
        assert_eq!(
            pick_engine(LatexEngine::Tectonic, false, "", only_lua)
                .unwrap()
                .0,
            Picked::Engine(LatexEngine::LuaLatex)
        );
        assert!(pick_engine(LatexEngine::Auto, false, "", |_| false).is_err());
    }

    #[test]
    fn spectrum_s_xjyutping_is_found_in_this_checkout() {
        assert!(bundled_xjyutping().is_some_and(|d| d.join("xjyutping.lua").is_file()));
    }
}
