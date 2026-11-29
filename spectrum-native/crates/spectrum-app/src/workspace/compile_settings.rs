//! The compile menu's settings and actions (2.8's `compileChoice`, `useForAllProjects`, `toggleTrust`,
//! `recompileAll`, the syntax check and Typst's exports): a project's own choices in its
//! `.spectrum/settings.json`, which can go back to the app's default or become it.

use super::compile::{CompileAsk, compile_options, is_document, toolchain};
use super::{Jump, WorkspaceView};
use crate::runtime::spawn_tokio;
use crate::shell::Paths;
use gpui_kit::{Context, Window};
use serde_json::{Map, Value};
use spectrum_compile::{
    CancelToken, Downloader, EngineDownload, EngineManifest, TypstExport, export_typst,
};
use spectrum_core::UserNotice;
use spectrum_core::settings::{self, PdfPageLight};
use spectrum_pdf::PageColour;
use spectrum_ui::{Tone, show_notice};
use std::path::{Path, PathBuf};

/// What the compile menu reads from disk when it opens.
#[derive(Debug, Clone, Default)]
pub struct MenuInfo {
    /// The project's documents (a `.tex` with a `\documentclass`, a `.typ`, a `.md`).
    pub docs: Vec<PathBuf>,
    /// Trust this project (`None` until read, or where there's no app folder).
    pub trusted: Option<bool>,
    /// The compile target's `% !TEX recipe`.
    pub recipe: Option<String>,
    /// Typst versions downloaded, and the built-in one.
    pub typst: Vec<String>,
    pub typst_built_in: Option<String>,
}

const TRUST_MESSAGE: &str = "Its LaTeX compiles will run unconfined and with full shell escape, so the document and its packages can run programs on this computer. Trust only a project that is yours or that you have checked.";

/// A project's documents: every `.typ` and `.md`, and each `.tex` with a `\documentclass` near its top.
pub(super) fn documents(root: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
    let mut docs: Vec<PathBuf> = files
        .iter()
        .filter(|f| is_document(f))
        .filter(|f| {
            let tex = f
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"));
            !tex || std::fs::read(root.join(f)).is_ok_and(|bytes| {
                let top = &bytes[..bytes.len().min(16_384)];
                String::from_utf8_lossy(top).lines().any(|l| {
                    l.split('%')
                        .next()
                        .is_some_and(|c| c.contains("\\documentclass"))
                })
            })
        })
        .cloned()
        .collect();
    docs.sort();
    docs
}

/// A document's `% !TEX recipe = …`, as written.
fn recipe_of(text: &str) -> Option<String> {
    text.lines().take(200).find_map(|line| {
        let rest = line.trim_start().strip_prefix('%')?.trim_start();
        let rest = rest.strip_prefix("!TEX")?.trim_start();
        let value = rest
            .strip_prefix("recipe")?
            .trim_start()
            .strip_prefix('=')?;
        Some(value.trim().to_owned()).filter(|v| !v.is_empty())
    })
}

impl WorkspaceView {
    /// The project's own compile choices, as kept.
    pub fn project_compile(&self) -> &Map<String, Value> {
        &self.project_compile
    }

    /// What the compile menu read when it last opened.
    pub fn menu_info(&self) -> &MenuInfo {
        &self.menu_info
    }

    pub fn is_compile_menu_open(&self) -> bool {
        self.compile_menu
    }

    /// Opens or closes the compile menu, reading what it lists off the UI thread.
    pub fn toggle_compile_menu(&mut self, cx: &mut Context<Self>) {
        self.compile_menu = !self.compile_menu;
        cx.notify();
        if !self.compile_menu {
            return;
        }
        let root = self.root.clone();
        let files: Vec<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let target = self.compile_target();
        let paths = cx.try_global::<Paths>().map(|p| p.0.clone());
        let id = self.project_id.clone();
        let tools = toolchain(cx);
        self.menu_task = cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let recipe = target
                        .and_then(|t| std::fs::read_to_string(root.join(t)).ok())
                        .and_then(|text| recipe_of(&text));
                    MenuInfo {
                        docs: documents(&root, &files),
                        trusted: paths.map(|p| spectrum_compile::is_trusted(&p, &id, &root)),
                        recipe,
                        ..MenuInfo::default()
                    }
                })
                .await;
            let mut info = read;
            if let Some(tools) = tools.await {
                info.typst = tools.engines.installed_typst();
                info.typst_built_in = tools
                    .manifest
                    .as_ref()
                    .map(|m| m.typst.built_in.clone())
                    .or_else(|| EngineManifest::bundled().ok().map(|m| m.typst.built_in));
            }
            let _ = this.update(cx, |this, cx| {
                this.menu_info = info;
                cx.notify();
            });
        });
    }

    /// Chooses one compile setting for this project (`None`: back to the app's default), kept in its
    /// `.spectrum/settings.json` (2.8's `setCompileOption`).
    pub fn set_compile_option(&mut self, key: &str, value: Option<Value>, cx: &mut Context<Self>) {
        match &value {
            Some(v) => self.project_compile.insert(key.to_owned(), v.clone()),
            None => self.project_compile.remove(key),
        };
        let own = Value::Object(self.project_compile.clone());
        self.options = compile_options(&self.settings.compile_defaults, Some(&own));
        self.colour_pages(cx);
        cx.notify();
        let root = self.root.clone();
        let key = key.to_owned();
        cx.background_executor()
            .spawn(async move {
                let saved = settings::update_project_settings(&root, |s| {
                    let mut own = s
                        .compile
                        .take()
                        .and_then(|v| v.as_object().cloned())
                        .unwrap_or_default();
                    match value {
                        Some(v) => own.insert(key, v),
                        None => own.remove(&key),
                    };
                    s.compile = Some(Value::Object(own));
                });
                if let Err(err) = saved {
                    tracing::warn!(%err, "can't keep the project's compile choice");
                }
            })
            .detach();
    }

    /// Use for all projects: the project's choice becomes the app's default, and the project follows it.
    pub fn use_for_all_projects(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(value) = self.project_compile.get(key).cloned() else {
            return;
        };
        let Some(file) = cx.try_global::<Paths>().map(|p| p.0.settings_file()) else {
            return;
        };
        let mut defaults =
            serde_json::to_value(&self.settings.compile_defaults).unwrap_or_default();
        if let Some(map) = defaults.as_object_mut() {
            map.insert(key.to_owned(), value);
        }
        let Ok(defaults) = serde_json::from_value::<settings::CompileDefaults>(defaults) else {
            return;
        };
        self.settings.compile_defaults = defaults.clone();
        self.set_compile_option(key, None, cx);
        let saved = cx.background_executor().spawn(async move {
            settings::update_app_settings(&file, |s| s.compile_defaults = defaults)
        });
        cx.spawn_in(window, async move |_, cx| {
            if let Err(err) = saved.await {
                let _ = cx.update(|window, cx| {
                    let notice = UserNotice::new("Couldn’t save the default", err.to_string());
                    show_notice(window, cx, &notice, Tone::Error);
                });
            }
        })
        .detach();
    }

    /// One of the app-wide switches the menu shows (the syntax check, the precompiled preamble).
    pub fn set_app_compile_switch(&mut self, key: &str, on: bool, cx: &mut Context<Self>) {
        let mut defaults =
            serde_json::to_value(&self.settings.compile_defaults).unwrap_or_default();
        if let Some(map) = defaults.as_object_mut() {
            map.insert(key.to_owned(), Value::Bool(on));
        }
        let Ok(defaults) = serde_json::from_value::<settings::CompileDefaults>(defaults) else {
            return;
        };
        self.settings.compile_defaults = defaults.clone();
        let own = Value::Object(self.project_compile.clone());
        self.options = compile_options(&defaults, Some(&own));
        cx.notify();
        if let Some(file) = cx.try_global::<Paths>().map(|p| p.0.settings_file()) {
            cx.background_executor()
                .spawn(async move {
                    if let Err(err) =
                        settings::update_app_settings(&file, |s| s.compile_defaults = defaults)
                    {
                        tracing::warn!(%err, "can't keep the compile switch");
                    }
                })
                .detach();
        }
    }

    /// The page colour a compile gives the PDF (Compile with page colour), as `#rrggbb`; `None` for white or off.
    pub fn page_colour(&self) -> Option<String> {
        let light: PdfPageLight =
            serde_json::from_value(self.project_compile.get("pageColour")?.clone()).ok()?;
        let [r, g, b] = PageColour::from(light).paper();
        (light != PdfPageLight::White).then(|| format!("#{r:02x}{g:02x}{b:02x}"))
    }

    pub fn compiles_with_page_colour(&self) -> bool {
        self.project_compile.contains_key("pageColour")
    }

    /// Compile with page colour on (the light page colour Settings show) or off.
    pub fn toggle_page_colour(&mut self, cx: &mut Context<Self>) {
        let value = (!self.compiles_with_page_colour())
            .then(|| serde_json::to_value(self.settings.pdf_page_light).ok())
            .flatten();
        self.set_compile_option("pageColour", value, cx);
    }

    /// Only the open chapter (until the project closes, as 2.8).
    pub fn chapter_only(&self) -> bool {
        self.chapter_only
    }

    pub fn set_chapter_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.chapter_only = on;
        cx.notify();
    }

    /// Trust this project: asks first; off again at once.
    pub fn toggle_trust(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(paths) = cx.try_global::<Paths>().map(|p| p.0.clone()) else {
            return;
        };
        let trusted = self.menu_info.trusted.unwrap_or(false);
        let (id, root) = (self.project_id.clone(), self.root.clone());
        let this = cx.entity().downgrade();
        let apply = move |on: bool, window: &mut Window, cx: &mut gpui_kit::App| {
            let (paths, id, root, this) = (paths.clone(), id.clone(), root.clone(), this.clone());
            let saved = cx
                .background_executor()
                .spawn(async move { spectrum_compile::set_trusted(&paths, &id, &root, on) });
            window
                .spawn(cx, async move |cx| {
                    let result = saved.await;
                    let _ = cx.update(|window, cx| match result {
                        Ok(now) => {
                            let _ = this.update(cx, |this, cx| {
                                this.menu_info.trusted = Some(now);
                                cx.notify();
                            });
                        }
                        Err(err) => {
                            let notice =
                                UserNotice::new("Couldn’t change the trust", err.to_string());
                            show_notice(window, cx, &notice, Tone::Error);
                        }
                    });
                })
                .detach();
        };
        self.compile_menu = false;
        if trusted {
            apply(false, window, cx);
        } else {
            spectrum_ui::confirm(
                window,
                cx,
                "Trust this project?".to_owned(),
                TRUST_MESSAGE.to_owned(),
                "Trust".to_owned(),
                move |window, cx| apply(true, window, cx),
            );
        }
        cx.notify();
    }

    /// Recompile all: every document in the project, one after another, each in full.
    pub fn recompile_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut docs = self.menu_info.docs.clone();
        if docs.is_empty() {
            return;
        }
        // compiled in order: the queue is popped from its end
        docs.reverse();
        let first = docs.pop();
        self.recompile_queue = docs;
        self.compile_menu = false;
        self.compile_with(
            CompileAsk {
                doc: first,
                whole: true,
                fresh: false,
                ..CompileAsk::default()
            },
            window,
            cx,
        );
    }

    /// The syntax check before compiling (2.8's `syntaxCheckPasses`): TexLab's errors in the open LaTeX files.
    /// With some, the first is shown and "Compile anyway?" asked; `true` when there are none. ponytail: only
    /// the open files are checked, as TexLab reports on those.
    pub(super) fn syntax_check_passes(
        &mut self,
        main: &Path,
        ask: &CompileAsk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let latex = main
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"));
        if !latex {
            return true;
        }
        let mut errors: Vec<(PathBuf, usize, String)> = Vec::new();
        for doc in &self.docs {
            if !doc
                .rel
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("tex"))
            {
                continue;
            }
            for (line, message) in &doc.lsp_errors {
                errors.push((doc.rel.clone(), *line, message.clone()));
            }
        }
        if errors.is_empty() {
            return true;
        }
        let mut listed: Vec<String> = errors
            .iter()
            .take(6)
            .map(|(file, line, message)| {
                format!(
                    "{}, line {}: {message}",
                    super::compile::slashed(file),
                    line + 1
                )
            })
            .collect();
        if errors.len() > 6 {
            listed.push(format!("and {} more", errors.len() - 6));
        }
        let count = if errors.len() == 1 {
            "1 syntax error".to_owned()
        } else {
            format!("{} syntax errors", errors.len())
        };
        let message = format!("TexLab found {count}:\n{}", listed.join("\n"));
        let (file, line, _) = errors[0].clone();
        self.jump_to(&file, Jump::Line(line), window, cx);
        let this = cx.entity().downgrade();
        let again = CompileAsk {
            checked: true,
            ..ask.clone()
        };
        spectrum_ui::confirm(
            window,
            cx,
            "Compile anyway?".to_owned(),
            message,
            "Compile anyway".to_owned(),
            move |window, cx| {
                let again = again.clone();
                let _ = this.update(cx, |this, cx| this.compile_with(again, window, cx));
            },
        );
        false
    }

    /// Exports the open Typst document (PDF/A, PDF/UA, PNG, SVG, HTML) to a place the person picks; a failed
    /// export lists each place in Logs and marks the editor, as a compile does.
    pub fn export_typst(
        &mut self,
        format: TypstExport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compile_menu = false;
        let Some(main) = self
            .compile_target()
            .filter(|m| m.extension().is_some_and(|e| e == "typ"))
        else {
            let notice = UserNotice::new(
                "There’s no Typst document to export",
                "Open or set a .typ file as the main file.",
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        };
        let request = {
            let mut request = self.compile_request(&main);
            request.out_dir = self.cache_dir.join("export").join(&main);
            request
        };
        let folder = self.root.join(main.parent().unwrap_or(Path::new("")));
        let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Export here".into()),
        });
        let tools = toolchain(cx);
        let label = export_label(format);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut dirs))) = picked.await else {
                return;
            };
            let out = dirs.pop().unwrap_or(folder);
            let Some(tools) = tools.await else { return };
            let outcome = spawn_tokio(async move {
                export_typst(&tools, &request, format, &out, &CancelToken::new()).await
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(outcome) => {
                    if let Some(file) = &outcome.file {
                        let notice = UserNotice::new(
                            format!("Exported {label}"),
                            file.display().to_string(),
                        );
                        show_notice(window, cx, &notice, Tone::Success);
                        return;
                    }
                    let detail = outcome
                        .error
                        .clone()
                        .unwrap_or_else(|| "Typst made no file.".to_owned());
                    show_notice(
                        window,
                        cx,
                        &UserNotice::new("Couldn’t export", detail),
                        Tone::Error,
                    );
                    if !outcome.diagnostics.is_empty() {
                        this.diagnostics = outcome.diagnostics;
                        this.log = format!(
                            "Export: {label}\nDocument: {}\n\n{}",
                            main.display(),
                            outcome.log
                        );
                        for ix in 0..this.docs.len() {
                            this.mark_compile(ix, cx);
                        }
                        this.tools_open = true;
                        cx.notify();
                    }
                }
                Err(err) => tracing::error!(%err, "the export didn't run"),
            });
        })
        .detach();
    }

    /// Downloads Spectrum's Biber (Logs' notice), then compiles again so the notice goes.
    pub fn download_biber(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.biber_download.is_some() {
            return;
        }
        let tools = toolchain(cx);
        self.biber_download = Some(cx.spawn_in(window, async move |this, cx| {
            let result = match tools.await {
                Some(tools) => spawn_tokio(async move {
                    let manifest = match tools.manifest.clone() {
                        Some(m) => (*m).clone(),
                        None => EngineManifest::bundled().map_err(|e| e.to_string())?,
                    };
                    Downloader::new(tools.engines.clone(), manifest)
                        .install(&EngineDownload::Biber, None, &CancelToken::new())
                        .await
                        .map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r),
                None => Err("Spectrum couldn’t read its list of engines.".to_owned()),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.biber_download = None;
                match result {
                    Ok(_) => {
                        show_notice(
                            window,
                            cx,
                            &UserNotice::new("Downloaded Biber", ""),
                            Tone::Success,
                        );
                        // the engines are found again with it
                        super::compile::forget_toolchain(cx);
                        this.compile(false, window, cx);
                    }
                    Err(err) => {
                        show_notice(
                            window,
                            cx,
                            &UserNotice::new("Couldn’t download Biber", err),
                            Tone::Error,
                        );
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    pub fn is_downloading_biber(&self) -> bool {
        self.biber_download.is_some()
    }
}

/// How the menu and notices name an export.
pub(super) fn export_label(format: TypstExport) -> &'static str {
    match format {
        TypstExport::PdfA => "PDF/A-2b",
        TypstExport::PdfUa => "PDF/UA-1",
        TypstExport::Png => "PNG",
        TypstExport::Svg => "SVG",
        TypstExport::Html => "HTML",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_and_recipes_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("main.tex"), "% a thesis\n\\documentclass{book}\n").unwrap();
        std::fs::write(
            root.join("chapter.tex"),
            "\\chapter{One}\n% \\documentclass{x}\n",
        )
        .unwrap();
        std::fs::write(root.join("notes.md"), "# Notes").unwrap();
        std::fs::write(root.join("refs.bib"), "").unwrap();
        let files: Vec<PathBuf> = ["main.tex", "chapter.tex", "notes.md", "refs.bib"]
            .map(PathBuf::from)
            .to_vec();
        assert_eq!(
            documents(root, &files),
            [PathBuf::from("main.tex"), PathBuf::from("notes.md")]
        );
        assert_eq!(
            recipe_of("% !TEX recipe = pdflatex; biber %DOC%; pdflatex\n\\documentclass{article}"),
            Some("pdflatex; biber %DOC%; pdflatex".to_owned())
        );
        assert_eq!(recipe_of("% !TEX program = xelatex"), None);
    }
}
