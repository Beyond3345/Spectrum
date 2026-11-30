//! The rest of Spectrum as the agent's tools reach it (`spectrum_ai::agent::ToolHost`): skills, the
//! bibliography, web search, checking references against their sources, and pages of a PDF as pictures.
//! Everything a turn reads once (skills on, the project's notes) is read before it starts, off the UI thread.
//! ponytail: `literature_search`, `read_source` and `record_claim` aren't offered here yet (the research
//! panel has them); the model is told only of the tools that are.

use std::path::{Path, PathBuf};

use futures::future::BoxFuture;
use serde_json::{Value, json};
use spectrum_ai::agent::{SkillLine, ToolAnswer, ToolError, ToolHost, skill_text};
use spectrum_ai::skills::SkillStore;
use spectrum_core::AppPaths;
use spectrum_pdf::{PageColour, PdfEngine, PixelRect, RenderRequest, page_pixels};
use spectrum_references::{BibEntry, Resolver, SearchConfig};

/// What a turn's host knows, gathered before the turn.
pub struct AppHost {
    pub root: PathBuf,
    /// The document whose bibliography `bib_entries` reads (the main file).
    pub doc: Option<String>,
    pub skills: Vec<SkillLine>,
    pub notes: String,
    store: Option<SkillStore>,
    resolver: Option<Resolver>,
    search: Option<SearchConfig>,
}

impl AppHost {
    /// Reads the skills on in the project, the approved `AGENTS.md` and memory, and the search settings.
    /// Blocking.
    pub fn gather(
        root: PathBuf,
        doc: Option<String>,
        link: Option<&crate::instructions::ProjectLink>,
        paths: Option<&AppPaths>,
    ) -> Self {
        let store = paths.map(crate::instructions::skill_store);
        let skills = store
            .as_ref()
            .and_then(|s| s.active(Some(&root)).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|s| SkillLine {
                id: s.id,
                description: s.description,
            })
            .collect();
        let notes = match (link, paths) {
            (Some(link), Some(paths)) => spectrum_ai::instructions::project_notes(
                &link.root,
                &link.cache_dir,
                &paths.data_dir,
                &link.id,
            ),
            _ => String::new(),
        };
        let services = paths.map(|p| crate::research::services::load(Some(p)));
        let (resolver, search) = match services {
            Some(s) => (Some(s.resolver), s.search),
            None => (None, None),
        };
        Self {
            root,
            doc,
            skills,
            notes,
            store,
            resolver,
            search,
        }
    }

    /// The bibliography's entries with their file and line.
    fn entries(&self, file: Option<&str>) -> Vec<(BibEntry, String, usize)> {
        let doc = self.doc.clone().unwrap_or_default();
        spectrum_references::review::verify_entries(&self.root, &doc)
            .entries
            .into_iter()
            .filter(|(_, f, _)| file.is_none_or(|want| f == want))
            .collect()
    }
}

fn brief(entries: &[(BibEntry, String, usize)]) -> Value {
    Value::Array(
        entries
            .iter()
            .take(500)
            .map(|(e, file, line)| {
                json!({
                    "key": e.key, "type": e.kind, "title": e.get("title"), "author": e.get("author"),
                    "year": if e.has("year") { e.get("year") } else { e.get("date") }, "file": file, "line": line,
                })
            })
            .collect(),
    )
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(Value::as_str).unwrap_or("")
}

impl ToolHost for AppHost {
    fn offers(&self, tool: &str) -> bool {
        match tool {
            "load_skill" | "read_skill_file" => self.store.is_some(),
            "web_search" => self.search.is_some() && self.resolver.is_some(),
            "fetch_bibtex" | "check_references" => self.resolver.is_some(),
            "bib_entries" | "bib_search" | "view_pdf_page" | "preview_figure" => true,
            _ => false,
        }
    }

    fn call<'a>(
        &'a self,
        tool: &'a str,
        input: Value,
        _root: &'a Path,
    ) -> BoxFuture<'a, Result<ToolAnswer, ToolError>> {
        Box::pin(async move {
            match tool {
                "load_skill" => {
                    let store = self.store.as_ref().ok_or("Skills aren’t available here.")?;
                    let skill = store
                        .load(text(&input, "id"))
                        .map_err(|e| e.notice().detail)?;
                    let mut body = skill.body;
                    if !skill.files.is_empty() {
                        body.push_str("\n\nFiles: ");
                        body.push_str(&skill.files.join(", "));
                    }
                    Ok(ToolAnswer::text(skill_text(&skill.id, &body)))
                }
                "read_skill_file" => {
                    let store = self.store.as_ref().ok_or("Skills aren’t available here.")?;
                    let id = text(&input, "id");
                    let read = store
                        .read_file(id, text(&input, "path"))
                        .map_err(|e| e.notice().detail)?;
                    Ok(ToolAnswer::text(skill_text(id, &read)))
                }
                "bib_entries" => {
                    let file = input.get("file").and_then(Value::as_str);
                    let entries = self.entries(file);
                    if entries.is_empty() {
                        return Ok(ToolAnswer::text("The project has no bibliography entries."));
                    }
                    Ok(ToolAnswer {
                        value: brief(&entries),
                        ..ToolAnswer::default()
                    })
                }
                "bib_search" => {
                    let query = text(&input, "query").to_lowercase();
                    let file = input.get("file").and_then(Value::as_str);
                    let found: Vec<_> = self
                        .entries(file)
                        .into_iter()
                        .filter(|(e, _, _)| {
                            [
                                e.key.as_str(),
                                e.get("title"),
                                e.get("author"),
                                e.get("year"),
                            ]
                            .iter()
                            .any(|t| t.to_lowercase().contains(&query))
                        })
                        .collect();
                    Ok(ToolAnswer {
                        value: brief(&found),
                        ..ToolAnswer::default()
                    })
                }
                "web_search" => {
                    let (Some(resolver), Some(search)) = (&self.resolver, &self.search) else {
                        return Err("Web search isn’t set up: Settings › Search & Web.".into());
                    };
                    let hits =
                        spectrum_references::web_search(resolver, search, text(&input, "query"), 8)
                            .await
                            .map_err(|e| e.notice().detail)?;
                    Ok(ToolAnswer {
                        value: Value::Array(
                            hits.iter()
                                .map(|h| json!({ "title": h.rec.title, "url": h.rec.url, "summary": h.summary }))
                                .collect(),
                        ),
                        ..ToolAnswer::default()
                    })
                }
                "fetch_bibtex" => {
                    let resolver = self
                        .resolver
                        .as_ref()
                        .ok_or("Lookups aren’t available here.")?;
                    let id = text(&input, "id").trim();
                    let record = if id.starts_with("10.") || id.contains("doi.org/") {
                        resolver
                            .record_from_doi(id.trim_start_matches("https://doi.org/"))
                            .await
                    } else {
                        resolver
                            .record_from_arxiv(id.trim_start_matches("arXiv:"))
                            .await
                    }
                    .map_err(|e| e.notice().detail)?;
                    let key = spectrum_references::base_key(&record);
                    Ok(ToolAnswer::text(spectrum_references::to_bibtex(
                        &record,
                        &key,
                        spectrum_references::Style::default(),
                    )))
                }
                "check_references" => {
                    let resolver = self
                        .resolver
                        .as_ref()
                        .ok_or("Lookups aren’t available here.")?;
                    let keys: Vec<&str> = input
                        .get("keys")
                        .and_then(Value::as_array)
                        .map(|k| k.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    let entries: Vec<_> = self
                        .entries(input.get("file").and_then(Value::as_str))
                        .into_iter()
                        .filter(|(e, _, _)| keys.is_empty() || keys.contains(&e.key.as_str()))
                        .collect();
                    let rows =
                        spectrum_references::review::check_references(resolver, &entries).await;
                    Ok(ToolAnswer {
                        value: serde_json::to_value(rows).unwrap_or(Value::Null),
                        ..ToolAnswer::default()
                    })
                }
                other => Err(format!("{other} is not available here.").into()),
            }
        })
    }

    fn render_page<'a>(
        &'a self,
        pdf: &'a Path,
        page: u32,
        ppi: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, ToolError>> {
        Box::pin(page_png(pdf.to_path_buf(), page, ppi))
    }

    fn skills(&self) -> Vec<SkillLine> {
        self.skills.clone()
    }

    fn project_notes(&self) -> String {
        self.notes.clone()
    }
}

/// A page (from 1) of a PDF as a PNG at `ppi`, by PDFium.
pub async fn page_png(pdf: PathBuf, page: u32, ppi: u32) -> Result<Vec<u8>, ToolError> {
    let engine = PdfEngine::shared().map_err(|e| e.to_string())?;
    let doc = engine.open(&pdf).await.map_err(|e| e.to_string())?;
    let index = page.saturating_sub(1);
    let Some(size) = doc.pages.get(index as usize).copied() else {
        engine.close(doc.id);
        return Err(format!("The PDF has {} pages.", doc.pages.len()).into());
    };
    #[allow(clippy::cast_precision_loss, reason = "a resolution")]
    let scale = ppi.max(18) as f32 / 72.;
    let (width, height) = page_pixels(size, scale);
    let rendered = engine
        .render(RenderRequest {
            doc: doc.id,
            page: index,
            scale,
            colour: PageColour::White,
            rects: vec![PixelRect {
                x: 0,
                y: 0,
                width,
                height,
            }],
        })
        .await;
    engine.close(doc.id);
    let bitmap = rendered
        .map_err(|e| e.to_string())?
        .into_iter()
        .next()
        .ok_or("The page couldn’t be drawn.")?;
    let mut rgba = bitmap.bgra;
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let image = image::RgbaImage::from_raw(bitmap.rect.width, bitmap.rect.height, rgba)
        .ok_or("The page couldn’t be drawn.")?;
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png)
}
