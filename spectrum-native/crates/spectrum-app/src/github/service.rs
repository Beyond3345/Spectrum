//! The engine a GitHub task runs with: spectrum-git's `ProjectSync` for the signed-in account, this
//! computer's name and the sync apps' folders. Read afresh for each task; blocking (the keystore, and on
//! the first run macOS's name for the computer).

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use spectrum_core::AppPaths;
use spectrum_core::keystore::{KeyStore, SystemSecretStore};
use spectrum_git::github::{GitHub, GitHubAuth};
use spectrum_git::{GitError, ProjectSync, ResearchMerge, default_machine_name, read_computer};
use spectrum_references::research::{ResearchResult, merge_results};

pub struct Engine {
    pub sync: ProjectSync,
    /// A token is in the keystore. Without one only what needs no account runs (Initialise, the tab's
    /// reading of the repository here).
    pub signed_in: bool,
}

/// How a research session changed on both computers joins its results: spectrum-references' own merge
/// (by DOI, arXiv id, then title, keeping this computer's decisions).
pub fn research_merge() -> Arc<ResearchMerge> {
    Arc::new(|ours: &[Value], theirs: &[Value]| {
        let parse = |list: &[Value]| -> Option<Vec<ResearchResult>> {
            list.iter()
                .map(|v| serde_json::from_value(v.clone()).ok())
                .collect()
        };
        let merged = parse(ours).zip(parse(theirs)).and_then(|(o, t)| {
            merge_results(&o, &t)
                .iter()
                .map(|r| serde_json::to_value(r).ok())
                .collect::<Option<Vec<Value>>>()
        });
        merged.unwrap_or_else(|| {
            // a result this version can't read: this computer's stay, with the ones only GitHub has
            let mut out = ours.to_vec();
            out.extend(
                theirs
                    .iter()
                    .filter(|t| !ours.iter().any(|o| o["id"] == t["id"]))
                    .cloned(),
            );
            out
        })
    })
}

/// Clears a stored GitHub session after GitHub rejects the token (401 / `SignInAgain`), so
/// Settings, Home, and Workspace agree the user needs to sign in again.
pub fn clear_session(data_dir: &std::path::Path) {
    let paths = AppPaths {
        data_dir: data_dir.to_path_buf(),
        projects_dir: data_dir.to_path_buf(),
        log_dir: data_dir.to_path_buf(),
    };
    let keys = KeyStore::new(SystemSecretStore::new(&paths));
    let _ = GitHubAuth::new(&paths, &keys).sign_out();
}

/// The engine for the app's data folder.
pub fn engine_for(paths: &AppPaths) -> Result<Engine, GitError> {
    let keys = KeyStore::new(SystemSecretStore::new(paths));
    let auth = GitHubAuth::new(paths, &keys);
    // github.json names the account once signed in (2.8's held its token too): without it nobody is, and
    // the keystore isn't asked
    let token = auth.account().and_then(|_| auth.token().ok());
    let machine_name =
        read_computer(&paths.data_dir).map_or_else(|_| default_machine_name(), |m| m.name);
    let home: PathBuf = std::env::home_dir().unwrap_or_default();
    Ok(Engine {
        signed_in: token.is_some(),
        sync: ProjectSync {
            github: GitHub::new(token.unwrap_or_default())?,
            author: auth.author(&machine_name),
            machine_name,
            sync_roots: spectrum_core::paths::detect_sync_roots(&home),
            home,
            data_dir: Some(paths.data_dir.clone()),
            research_merge: Some(research_merge()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn research_results_join_by_what_they_are_and_keep_this_computers_choice() {
        let merge = research_merge();
        let ours = [
            json!({ "id": "a", "title": "Dispersion in glass prisms", "doi": "10.1/abc", "decision": "keep" }),
        ];
        let theirs = [
            json!({ "id": "zz", "title": "Dispersion in glass prisms", "doi": "10.1/ABC" }),
            json!({ "id": "b", "title": "Another paper entirely", "year": 2021 }),
        ];
        let merged = merge(&ours, &theirs);
        assert_eq!(merged.len(), 2, "{merged:?}");
        assert_eq!(merged[0]["id"], "a");
        assert_eq!(merged[0]["decision"], "keep");
        assert_eq!(merged[1]["title"], "Another paper entirely");
    }
}
