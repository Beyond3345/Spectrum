//! Research's agent tasks (2.8's `ResearchPanel.tsx`): Deep research, Draft related work and Verify claims, each
//! a prompt with the skill it loads (and a persona for the check), sent with the research session when one is
//! open. The agent workspace runs them.

use super::ResearchSession;

/// A task for the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResearchTask {
    /// The heading Research shows it under (`Deep research`).
    pub title: &'static str,
    pub skill: &'static str,
    pub persona: Option<&'static str>,
    /// Propose a plan first, for the user to change.
    pub plan: bool,
    pub prompt: String,
    /// The research session sent with it.
    pub research: Option<String>,
}

/// Plans first: the questions, where to search, how many papers to read in full.
pub fn deep_research(question: &str, session: Option<&str>) -> ResearchTask {
    ResearchTask {
        title: "Deep research",
        skill: "literature-review",
        persona: None,
        plan: true,
        prompt: format!(
            "Carry on the research session sent with this message, on “{question}”. First propose a plan: the questions to answer, the sources and phrasings to search, and how many papers to read in full. Once it is approved, search further and follow the references and citations of the papers kept so far. Read the papers that matter with read_source, which gives the open full text page by page (or the abstract when there is none). Write research/notes/<key>.md for each paper you read: copy read_source’s “Read:” line into it, and give every point a quote with its page. Then write research/reading-list.md grouped by theme. Propose .bib entries for the papers worth citing with fetch_bibtex, checked against the project’s .bib so none is added twice."
        ),
        research: session.map(str::to_owned),
    }
}

pub fn related_work(session: Option<&ResearchSession>) -> ResearchTask {
    ResearchTask {
        title: "Draft related work",
        skill: "spectrum-related-work",
        persona: None,
        plan: false,
        prompt: match session {
            Some(s) => format!(
                "Draft or improve the related work section from the papers kept in the research session sent with this message, on “{}”. Group them by theme, cite only keys in the project’s .bib (propose entries for kept papers that aren’t there yet) and show where this project’s contribution fits.",
                s.question
            ),
            None => "Draft or improve the related work section from the project’s .bib. Group prior work by theme, cite only keys that are in the .bib (propose entries for anything missing) and show where this project’s contribution fits.".into(),
        },
        research: session.map(|s| s.id.clone()),
    }
}

pub fn verify_claims(session: Option<&ResearchSession>) -> ResearchTask {
    ResearchTask {
        title: "Verify claims",
        skill: "spectrum-verify-claims",
        persona: Some("critical-reviewer"),
        plan: false,
        prompt: format!(
            "Check the claims in the open file (when it is the main document, in the files it brings in with \\input or \\include, in reading order) against the sources they cite{}. Run check_references on the keys first. Read each source with read_source, and record every claim with record_claim: its file and line, its keys, the rating and, for a rating that says what the source says, the source’s own words. Don’t rewrite the text.",
            if session.is_some() {
                ", using the research session sent with this message to find the papers"
            } else {
                ""
            }
        ),
        research: session.map(|s| s.id.clone()),
    }
}

/// A research session as the agent reads it (2.8's `sessionContext`): its question, runs and results, the first
/// 100 results with abstracts cut to 400 characters.
pub fn session_context(session: &ResearchSession) -> String {
    let runs: Vec<serde_json::Value> = session
        .runs
        .iter()
        .map(|r| serde_json::json!({ "at": r.at, "queries": r.queries, "perSource": r.per_source }))
        .collect();
    let results: Vec<serde_json::Value> = session
        .results
        .iter()
        .take(100)
        .filter_map(|r| {
            let mut r = r.clone();
            r.abstract_text = r.abstract_text.chars().take(400).collect();
            serde_json::to_value(r).ok()
        })
        .collect();
    serde_json::json!({ "question": session.question, "runs": runs, "results": results })
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_reads_a_session_with_abstracts_cut_short() {
        let s = ResearchSession {
            question: "attention".into(),
            results: (0..120)
                .map(|i| crate::research::ResearchResult {
                    title: format!("Paper {i}"),
                    abstract_text: "a".repeat(1000),
                    ..crate::research::ResearchResult::default()
                })
                .collect(),
            ..ResearchSession::default()
        };
        let v: serde_json::Value = serde_json::from_str(&session_context(&s)).unwrap_or_default();
        assert_eq!(v["question"], "attention");
        assert_eq!(v["results"].as_array().map(Vec::len), Some(100));
        assert!(v.to_string().len() < 100 * 600);
    }

    #[test]
    fn tasks_carry_their_skill_and_session() {
        let s = ResearchSession {
            id: "s1".into(),
            question: "attention".into(),
            ..ResearchSession::default()
        };
        let deep = deep_research("attention", Some("s1"));
        assert!(deep.plan && deep.prompt.contains("“attention”"));
        assert_eq!(deep.research.as_deref(), Some("s1"));
        assert!(related_work(Some(&s)).prompt.contains("on “attention”"));
        assert!(related_work(None).research.is_none());
        let check = verify_claims(Some(&s));
        assert_eq!(
            (check.skill, check.persona),
            ("spectrum-verify-claims", Some("critical-reviewer"))
        );
        assert!(check.prompt.contains("using the research session"));
        assert!(!verify_claims(None).prompt.contains("research session"));
    }
}
