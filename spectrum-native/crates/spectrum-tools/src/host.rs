//! The reference tools the server adds to spectrum-ai's own (2.8's `bib_entries`, `bib_search`,
//! `literature_search` and `fetch_bibtex`): spectrum-references answers them, its requests going out through the
//! gate the session gave this process.

use std::path::{Path, PathBuf};

use futures::future::BoxFuture;
use serde_json::{Value, json};
use spectrum_ai::agent::{ToolAnswer, ToolContext, ToolError, ToolHost};
use spectrum_references::{Resolver, bib_entries, fetch_bibtex, literature_search, search_bib};

const TOOLS: [&str; 4] = [
    "bib_entries",
    "bib_search",
    "literature_search",
    "fetch_bibtex",
];

pub struct References {
    resolver: Resolver,
    /// The run's folder, whose `context.json` names the main file.
    state: PathBuf,
}

impl References {
    pub fn new(state: PathBuf) -> Self {
        Self {
            resolver: Resolver::default(),
            state,
        }
    }
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn answer(
    value: Result<impl serde::Serialize, spectrum_references::RefError>,
) -> Result<ToolAnswer, ToolError> {
    let value = value.map_err(|e| e.to_string())?;
    Ok(ToolAnswer::json(
        serde_json::to_value(value).map_err(|e| e.to_string())?,
    ))
}

impl ToolHost for References {
    fn offers(&self, tool: &str) -> bool {
        TOOLS.contains(&tool)
    }

    fn call<'a>(
        &'a self,
        tool: &'a str,
        input: Value,
        root: &'a Path,
    ) -> BoxFuture<'a, Result<ToolAnswer, ToolError>> {
        Box::pin(async move {
            let entries = || {
                let main = ToolContext::read(&self.state).main_file;
                bib_entries(
                    root,
                    input.get("file").and_then(Value::as_str),
                    main.as_deref(),
                )
            };
            match tool {
                "bib_entries" => answer(entries()),
                "bib_search" => {
                    answer(entries().and_then(|e| search_bib(e, text(&input, "query"))))
                }
                "literature_search" => {
                    let limit = input["limit"]
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .unwrap_or(5);
                    let papers =
                        literature_search(&self.resolver, text(&input, "query"), limit).await;
                    answer(papers.map(|papers| json!({ "papers": papers })))
                }
                "fetch_bibtex" => {
                    let year = match &input["year"] {
                        Value::Number(n) => n.to_string(),
                        other => other.as_str().unwrap_or_default().to_owned(),
                    };
                    answer(
                        fetch_bibtex(
                            &self.resolver,
                            text(&input, "id"),
                            text(&input, "author"),
                            &year,
                        )
                        .await,
                    )
                }
                other => Err(format!("{other} is not available here.").into()),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::Arc;

    use spectrum_ai::mcp::ToolsServer;

    use super::*;

    #[tokio::test]
    async fn the_server_offers_and_answers_the_reference_tools() {
        let dir = tempfile::tempdir().unwrap();
        let (root, state) = (dir.path().join("copy"), dir.path().join("state"));
        std::fs::create_dir_all(root.join("second")).unwrap();
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(
            root.join("main.tex"),
            "\\documentclass{article}\n\\bibliography{refs}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("refs.bib"),
            "@article{Vaswani2017,\n  title = {Attention Is All You Need},\n  author = {Vaswani, Ashish},\n  year = {2017},\n  doi = {10.5555/attn}\n}\n@book{Knuth1984,\n  title = {Literate Programming},\n  author = {Knuth, Donald},\n  date = {1984}\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("second/paper.tex"),
            "\\documentclass{article}\n\\bibliography{other}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("second/other.bib"),
            "@misc{Other2020,\n  title = {Other},\n  year = {2020}\n}\n",
        )
        .unwrap();
        let mut server = ToolsServer::new(root, state.clone());
        server.host = Arc::new(References::new(state));
        let names: Vec<&str> = server.tools().iter().map(|t| t.name).collect();
        for tool in TOOLS {
            assert!(names.contains(&tool), "{tool} is offered");
        }

        let listed = server.answer("bib_entries", None).await;
        let said = format!("{:?}", listed.content);
        assert!(said.contains("Vaswani2017") && said.contains("Knuth1984"));
        assert!(said.contains("1984") && said.contains("10.5555/attn"));
        assert!(!said.contains("Other2020"), "only the main file's .bib");

        let other = server
            .answer(
                "bib_entries",
                json!({ "file": "second/paper.tex" }).as_object().cloned(),
            )
            .await;
        assert!(format!("{:?}", other.content).contains("Other2020"));
        let missing = server
            .answer(
                "bib_entries",
                json!({ "file": "nope.tex" }).as_object().cloned(),
            )
            .await;
        assert_eq!(missing.is_error, Some(true));
        assert!(format!("{:?}", missing.content).contains("There is no document nope.tex"));

        let found = server
            .answer(
                "bib_search",
                json!({ "query": "VASWANI 2017" }).as_object().cloned(),
            )
            .await;
        let said = format!("{:?}", found.content);
        assert!(said.contains("Vaswani2017") && !said.contains("Knuth1984"));
        let blank = server
            .answer("bib_search", json!({ "query": "  " }).as_object().cloned())
            .await;
        assert!(format!("{:?}", blank.content).contains("Give words to search for."));
    }
}
