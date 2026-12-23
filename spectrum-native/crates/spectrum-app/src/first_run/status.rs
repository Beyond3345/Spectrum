//! What the setup page's cards say: the engines found on this computer and whether a model is set
//! (2.8's `firstRun.ts`: `texName`, `hasModel`). Blocking: background only.

use spectrum_compile::{EngineManifest, Engines, bundled_dir, system_search_path, with_tex_folder};
use spectrum_core::AppPaths;
use spectrum_core::settings::{AppSettings, load_app_settings};
use std::path::Path;

/// The document engines as the setup page shows them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EngineStatus {
    /// The TeX the compiles use ([`tex_name`]); `None` when there is none.
    pub tex: Option<String>,
    /// The built-in Tectonic compiles when there is no TeX.
    pub tectonic: bool,
    /// The built-in Typst's version, when this build carries it.
    pub typst: Option<String>,
    /// Pandoc is there for Markdown's PDF export.
    pub pandoc: bool,
    /// A model for the assistant and agents: a provider chosen, or a key given.
    pub model: bool,
}

/// [`tex_name`] for a TeX it can't name; the setup page says it in the UI's language.
pub const UNNAMED_TEX: &str = "the TeX on this computer";

/// The TeX the compiles use, by the folder its pdflatex (or latexmk, xelatex, lualatex) is in, links
/// followed: "TeX Live 2026", "`MiKTeX`", `MacTeX`'s "TeX Live", or [`UNNAMED_TEX`].
pub fn tex_name(found: &Path) -> String {
    let text = found.to_string_lossy().replace('\\', "/");
    let lower = text.to_lowercase();
    if let Some(at) = lower.find("texlive/") {
        let year = &lower[at + 8..];
        if year.len() > 4
            && year.as_bytes()[4] == b'/'
            && year[..4].bytes().all(|b| b.is_ascii_digit())
        {
            return format!("TeX Live {}", &year[..4]);
        }
    }
    if lower.contains("miktex") {
        return "MiKTeX".into();
    }
    if lower.contains("texbin") || lower.contains("texlive") {
        return "TeX Live".into();
    }
    UNNAMED_TEX.into()
}

/// Looks for the engines (the login shell's PATH: up to 4 s) and reads the model settings.
pub fn detect(paths: &AppPaths) -> EngineStatus {
    let settings = load_app_settings(&paths.settings_file()).unwrap_or_default();
    let mut search = system_search_path();
    if !settings.tex_folder.is_empty()
        && let Some(with) = with_tex_folder(Path::new(&settings.tex_folder), &search)
    {
        search = with;
    }
    let manifest = match EngineManifest::bundled() {
        Ok(m) => m,
        Err(err) => {
            tracing::warn!(%err, "can't read the engines manifest");
            return EngineStatus::default();
        }
    };
    let engines = Engines::new(paths, bundled_dir(), search, &manifest);
    let tex = ["pdflatex", "latexmk", "xelatex", "lualatex"]
        .into_iter()
        .find_map(|name| engines.find(name))
        .map(|found| tex_name(&std::fs::canonicalize(&found).unwrap_or(found)));
    EngineStatus {
        tex,
        tectonic: engines.tectonic().is_some(),
        typst: engines
            .typst(None)
            .map(|_| engines.built_in_typst_version().to_owned()),
        pandoc: engines.pandoc().is_some(),
        model: has_model(&settings),
    }
}

/// Whether the settings name a model for the assistant and agents: a provider chosen, or a key given.
pub(super) fn has_model(settings: &AppSettings) -> bool {
    !settings.llm_provider.is_empty() || !settings.llm_api_key.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_tex_as_2_8_does() {
        let name = |p: &str| tex_name(Path::new(p));
        assert_eq!(
            name("/usr/local/texlive/2026/bin/universal-darwin/pdflatex"),
            "TeX Live 2026"
        );
        assert_eq!(
            name(r"C:\texlive\2025\bin\windows\pdflatex.exe"),
            "TeX Live 2025"
        );
        assert_eq!(
            name(r"C:\Program Files\MiKTeX\miktex\bin\x64\pdflatex.exe"),
            "MiKTeX"
        );
        assert_eq!(name("/Library/TeX/texbin/pdflatex"), "TeX Live");
        assert_eq!(
            name("/opt/homebrew/bin/pdflatex"),
            "the TeX on this computer"
        );
    }
}
