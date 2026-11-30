//! The rest of Spectrum as the agent's tools reach it (`spectrum_ai::agent::ToolHost`): skills, the
//! bibliography, web search, checking references against their sources, and pages of a PDF as pictures.
//! Everything a turn reads once (skills on, the project's notes) is read before it starts, off the UI thread.
//! `literature_search`, `read_source` and `record_claim` (AG11, RS10) as 2.8's research tools answered them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use futures::future::BoxFuture;
use serde_json::{Value, json};
use spectrum_ai::agent::{SkillLine, ToolAnswer, ToolError, ToolHost, skill_text};
use spectrum_ai::skills::SkillStore;
use spectrum_core::AppPaths;
use spectrum_pdf::{PageColour, PdfEngine, PixelRect, RenderRequest, page_pixels};
use spectrum_references::{
    BibEntry, Located, Resolver, SearchConfig, SourceAsk, SourceText, locate_source, place_quote,
    prepare_claim, read_source_answer, write_claim,
};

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
    /// Sources read this turn, the last six, so reading on costs no second download.
    kept: Mutex<Vec<(String, Arc<SourceText>)>>,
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
            kept: Mutex::default(),
        }
    }

    /// A source's text: from this turn's last six, else found and read (a PDF's pages by PDFium).
    async fn source(&self, ask: &SourceAsk) -> Result<Arc<SourceText>, ToolError> {
        let resolver = self
            .resolver
            .as_ref()
            .ok_or("Lookups aren’t available here.")?;
        let id = format!("{}|{}|{}|{}", ask.doi, ask.arxiv, ask.key, ask.path);
        let cached = self
            .kept
            .lock()
            .ok()
            .and_then(|k| k.iter().find(|(i, _)| *i == id).map(|(_, s)| s.clone()));
        if let Some(src) = cached {
            return Ok(src);
        }
        let entries = self.entries(None);
        let located = locate_source(resolver, &self.root, &entries, ask)
            .await
            .map_err(|e| e.notice().detail)?;
        let src = Arc::new(match located {
            Located::File { file, place } => SourceText {
                full: true,
                place,
                pages: pdf_pages(&file).await?,
                ..SourceText::default()
            },
            Located::Download {
                bytes,
                place,
                title,
                retracted,
            } => {
                let file = std::env::temp_dir().join(format!(
                    "spectrum-source-{}-{}.pdf",
                    std::process::id(),
                    crate::agent::thread::new_id()
                ));
                std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
                let pages = pdf_pages(&file).await;
                let _ = std::fs::remove_file(&file);
                SourceText {
                    full: true,
                    place,
                    title,
                    retracted,
                    pages: pages?,
                    ..SourceText::default()
                }
            }
            Located::Abstract {
                place,
                title,
                retracted,
                text,
                failures,
            } => SourceText {
                full: false,
                place,
                title,
                retracted,
                abstract_text: text,
                failures,
                ..SourceText::default()
            },
        });
        if let Ok(mut kept) = self.kept.lock() {
            kept.push((id, src.clone()));
            if kept.len() > 6 {
                kept.remove(0);
            }
        }
        Ok(src)
    }

    /// The research tools: BibTeX matched by code, papers, a source's pages, a checked claim.
    async fn research(&self, tool: &str, input: &Value) -> Result<ToolAnswer, ToolError> {
        match tool {
            "fetch_bibtex" => {
                let resolver = self
                    .resolver
                    .as_ref()
                    .ok_or("Lookups aren’t available here.")?;
                let year = match &input["year"] {
                    Value::Number(n) => n.to_string(),
                    other => other.as_str().unwrap_or_default().to_owned(),
                };
                let found = spectrum_references::fetch_bibtex(
                    resolver,
                    text(input, "id"),
                    text(input, "author"),
                    &year,
                )
                .await
                .map_err(|e| e.notice().detail)?;
                Ok(ToolAnswer::json(
                    serde_json::to_value(found).unwrap_or(Value::Null),
                ))
            }
            "literature_search" => {
                let resolver = self
                    .resolver
                    .as_ref()
                    .ok_or("Lookups aren’t available here.")?;
                let limit = input["limit"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(5);
                let papers =
                    spectrum_references::literature_search(resolver, text(input, "query"), limit)
                        .await
                        .map_err(|e| e.notice().detail)?;
                Ok(ToolAnswer::json(json!({ "papers": papers })))
            }
            "read_source" => {
                let src = self.source(&SourceAsk::from_input(input)).await?;
                let pages = match &input["pages"] {
                    Value::Number(n) => n.to_string(),
                    other => other.as_str().unwrap_or_default().to_owned(),
                };
                let today = chrono::Local::now().format("%-d %B %Y").to_string();
                let (answer, _) = read_source_answer(&src, &pages, &today);
                Ok(ToolAnswer::text(answer))
            }
            "record_claim" => self.record_claim(input).await,
            other => Err(format!("{other} is not available here.").into()),
        }
    }

    /// `record_claim`: checked against its file, the bibliography and its source, then kept.
    async fn record_claim(&self, input: &Value) -> Result<ToolAnswer, ToolError> {
        let file = text(input, "file");
        let rel = Path::new(file);
        let inside = !file.is_empty()
            && rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
        let file_text = inside
            .then(|| std::fs::read_to_string(self.root.join(rel)).ok())
            .flatten();
        let known: std::collections::HashSet<String> = self
            .entries(None)
            .into_iter()
            .map(|(e, _, _)| e.key)
            .collect();
        let (mut row, ask) = prepare_claim(
            input,
            file_text.as_deref(),
            &known,
            crate::agent::thread::new_id(),
            crate::agent::thread::now(),
        )
        .map_err(|e| e.notice().detail)?;
        if let Some(ask) = ask {
            let src = self.source(&ask).await?;
            let page = input.get("page").and_then(Value::as_u64).unwrap_or(0);
            place_quote(&mut row, &src, usize::try_from(page).unwrap_or(0))
                .map_err(|e| e.notice().detail)?;
        }
        write_claim(&self.root, &row).map_err(|e| e.notice().detail)?;
        Ok(ToolAnswer::json(
            serde_json::to_value(&row).unwrap_or(Value::Null),
        ))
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
            "fetch_bibtex" | "check_references" | "literature_search" | "read_source" => {
                self.resolver.is_some()
            }
            "bib_entries" | "bib_search" | "view_pdf_page" | "preview_figure" | "record_claim" => {
                true
            }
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
                "fetch_bibtex" | "literature_search" | "read_source" | "record_claim" => {
                    self.research(tool, &input).await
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

/// Every page's text (400 at most), its lines kept and runs of spaces made one, by PDFium.
async fn pdf_pages(file: &Path) -> Result<Vec<String>, ToolError> {
    let engine = PdfEngine::shared().map_err(|e| e.to_string())?;
    let doc = engine.open(file).await.map_err(|e| e.to_string())?;
    let mut pages = Vec::new();
    for page in 0..u32::try_from(doc.pages.len().min(400)).unwrap_or(0) {
        let lines = engine.lines(doc.id, page).await.unwrap_or_default();
        let text: Vec<String> = lines
            .iter()
            .map(|l| l.text.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        pages.push(text.join("\n").trim().to_owned());
    }
    engine.close(doc.id);
    Ok(pages)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// RS10: `record_claim` keeps a checked claim in the ledger and refuses one that isn't where it says.
    #[test]
    fn record_claim_keeps_a_checked_claim_in_the_ledger() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        std::fs::write(
            root.join("main.tex"),
            "\\documentclass{article}\n\\addbibresource{refs.bib}\n\\begin{document}\nTransformers replaced recurrent networks for translation \\cite{vaswani}.\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("refs.bib"),
            "@article{vaswani,\n  title = {Attention Is All You Need},\n  year = {2017}\n}\n",
        )
        .unwrap();
        let host = AppHost::gather(root.clone(), Some("main.tex".into()), None, None);
        assert!(host.offers("record_claim"));
        assert!(
            !host.offers("read_source"),
            "no lookups without the app's services"
        );
        let call =
            |input: Value| futures::executor::block_on(host.call("record_claim", input, &root));
        let kept = call(json!({
            "claim": "Transformers replaced recurrent networks for translation",
            "file": "main.tex", "line": 4, "keys": ["vaswani"], "rating": "needs-source"
        }))
        .unwrap();
        assert_eq!(kept.value["rating"], "needs-source");
        let ledger = spectrum_references::list_claims(&root);
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].keys, ["vaswani"]);
        let refused = |input: Value| call(input).err().map(|e| e.message).unwrap_or_default();
        assert!(
            refused(json!({
                "claim": "Transformers replaced recurrent networks", "file": "main.tex", "line": 1,
                "rating": "not-checkable"
            }))
            .contains("not at main.tex:1")
        );
        assert!(
            refused(json!({
                "claim": "Transformers replaced recurrent networks", "file": "../main.tex", "line": 4,
                "rating": "not-checkable"
            }))
            .contains("There is no file")
        );
        assert_eq!(spectrum_references::list_claims(&root).len(), 1);
    }
}
