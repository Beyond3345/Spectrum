//! When a project syncs (session 8b): a quit commits and the next start pushes, an idle backup leaves
//! chats and research for Sync, a shared repository holds the personal files until the user answers, a
//! sync app's folder is refused, and losing the connection only waits. "GitHub" is a bare repository in a
//! temp folder behind a local stand-in for the API; nothing here touches the network.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/server.rs"]
mod server;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use server::{Server, json as reply};
use spectrum_core::paths::{SyncProvider, SyncRoot};
use spectrum_git::github::GitHub;
use spectrum_git::{Author, BackupOptions, GitError, ProjectSync, PullState};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

struct World {
    _dir: tempfile::TempDir,
    tmp: PathBuf,
    bare: PathBuf,
    engine: ProjectSync,
    /// Whether the repository has someone else in it.
    shared: Arc<AtomicBool>,
    _api: Server,
}

/// A project "Paper" (id p1) on this computer and an empty private repository octocat/Paper on "GitHub".
async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let tmp = dir.path().to_path_buf();
    let shared = Arc::new(AtomicBool::new(false));
    let people = shared.clone();
    let api = Server::start(move |req| {
        let path = req.path.split('?').next().unwrap_or("");
        match (req.method.as_str(), path) {
            ("GET", "/user/repos") => reply(200, json!([])),
            ("POST", "/user/repos") => reply(
                201,
                json!({ "name": req.json()["name"], "private": true, "owner": { "login": "octocat" } }),
            ),
            ("GET", "/repos/octocat/Paper") => reply(
                200,
                json!({ "id": 1, "full_name": "octocat/Paper", "private": true }),
            ),
            ("GET", "/repos/octocat/Paper/collaborators") => {
                if people.load(Ordering::SeqCst) {
                    reply(200, json!([{ "login": "octocat" }, { "login": "supervisor" }]))
                } else {
                    reply(200, json!([{ "login": "octocat" }]))
                }
            }
            _ => reply(404, json!({ "message": "Not Found" })),
        }
    })
    .await;
    let web = tmp.join("gh");
    let bare = web.join("octocat").join("Paper.git");
    git2::Repository::init_bare(&bare).unwrap();
    let web_url = format!("file://{}", web.to_str().unwrap().replace('\\', "/"));
    let web_url = if web_url.starts_with("file:///") {
        web_url
    } else {
        web_url.replacen("file://", "file:///", 1)
    };
    let engine = ProjectSync {
        github: GitHub::with_bases(&api.base, &web_url, "ghp_token").unwrap(),
        author: Author {
            name: "The Octocat".into(),
            email: "583231+octocat@users.noreply.github.com".into(),
        },
        machine_name: "Mac".into(),
        home: tmp.join("home"),
        sync_roots: Vec::new(),
        data_dir: None,
        research_merge: None,
    };
    let a = tmp.join("A");
    write(
        &a,
        ".spectrum/project.json",
        &json!({ "id": "p1", "name": "Paper", "createdAt": "2026-01-01T00:00:00.000Z", "updatedAt": "2026-01-01T00:00:00.000Z" }).to_string(),
    );
    write(&a, "main.tex", "\\documentclass{article}\nHello\n");
    World {
        _dir: dir,
        tmp,
        bare,
        engine,
        shared,
        _api: api,
    }
}

/// The files of GitHub's newest commit, and its message.
fn on_github(bare: &Path) -> (Vec<String>, String) {
    let repo = git2::Repository::open_bare(bare).unwrap();
    let Ok(head) = repo.refname_to_id("refs/heads/main") else {
        return (Vec::new(), String::new());
    };
    let commit = repo.find_commit(head).unwrap();
    let mut files = Vec::new();
    commit
        .tree()
        .unwrap()
        .walk(git2::TreeWalkMode::PreOrder, |dir, e| {
            if e.kind() == Some(git2::ObjectType::Blob) {
                files.push(format!("{dir}{}", e.name().unwrap_or_default()));
            }
            git2::TreeWalkResult::Ok
        })
        .unwrap();
    (files, commit.message().unwrap_or_default().to_owned())
}

fn now() -> BackupOptions {
    BackupOptions::default()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_quit_commits_and_the_next_start_pushes() {
    let w = world().await;
    let a = w.tmp.join("A");
    w.engine.back_up(&a, &now()).await.unwrap();
    assert!(w.engine.is_linked(&a));
    assert!(!w.engine.unpushed(&a));

    write(
        &a,
        "main.tex",
        "\\documentclass{article}\nTyped just before quitting\n",
    );
    let quitting = BackupOptions {
        quitting: true,
        ..BackupOptions::default()
    };
    w.engine.back_up(&a, &quitting).await.unwrap();
    assert!(w.engine.unpushed(&a), "committed here, not on GitHub yet");
    let repo = git2::Repository::open_bare(&w.bare).unwrap();
    let head = repo.refname_to_id("refs/heads/main").unwrap();
    let blob = repo
        .find_commit(head)
        .unwrap()
        .tree()
        .unwrap()
        .get_path(Path::new("main.tex"))
        .unwrap()
        .to_object(&repo)
        .unwrap();
    assert_eq!(
        blob.as_blob().unwrap().content(),
        b"\\documentclass{article}\nHello\n"
    );

    // next start: what the quit only committed goes up
    w.engine.back_up(&a, &now()).await.unwrap();
    assert!(!w.engine.unpushed(&a));
    let status = w.engine.status(&a).await.unwrap();
    assert_eq!((status.ahead, status.behind), (0, 0));
    assert!(status.last_backup.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_idle_backup_leaves_chats_and_research_for_sync_and_a_label_is_a_commit_of_its_own() {
    let w = world().await;
    let a = w.tmp.join("A");
    write(
        &a,
        ".spectrum/chats/c1.json",
        r#"{"id":"c1","messages":[]}"#,
    );
    write(
        &a,
        ".spectrum/research/s1.json",
        r#"{"id":"s1","results":[],"runs":[]}"#,
    );
    write(&a, ".spectrum/todos/t1.json", r#"{"id":"t1","text":"x"}"#);
    let idle = BackupOptions {
        idle: true,
        ..BackupOptions::default()
    };
    w.engine.back_up(&a, &idle).await.unwrap();
    let (files, message) = on_github(&w.bare);
    assert_eq!(message, "Backup from Mac");
    assert!(files.contains(&"main.tex".to_owned()));
    assert!(files.contains(&".spectrum/todos/t1.json".to_owned()));
    assert!(
        !files
            .iter()
            .any(|f| f.contains("/chats/") || f.contains("/research/"))
    );

    // leaving the project (or Sync) takes them
    w.engine.back_up(&a, &now()).await.unwrap();
    let (files, _) = on_github(&w.bare);
    assert!(files.contains(&".spectrum/chats/c1.json".to_owned()));
    assert!(files.contains(&".spectrum/research/s1.json".to_owned()));

    // nothing changed: a label still makes a commit
    let labelled = BackupOptions {
        label: "  Sent to my supervisor  ".into(),
        ..BackupOptions::default()
    };
    w.engine.back_up(&a, &labelled).await.unwrap();
    assert_eq!(on_github(&w.bare).1, "Sent to my supervisor");
    // and the commits are the account's, by its noreply address
    let repo = git2::Repository::open_bare(&w.bare).unwrap();
    let head = repo
        .find_commit(repo.refname_to_id("refs/heads/main").unwrap())
        .unwrap();
    assert_eq!(
        head.author().email().unwrap(),
        "583231+octocat@users.noreply.github.com"
    );
    // the token is nowhere in the repository's own files
    let config = fs::read_to_string(a.join(".git/config")).unwrap();
    assert!(!config.contains("ghp_token"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_repository_holds_chats_todos_notes_and_research_until_the_user_says() {
    let w = world().await;
    let a = w.tmp.join("A");
    w.engine.back_up(&a, &now()).await.unwrap();
    assert!(!w.engine.status(&a).await.unwrap().ask_personal);

    // a collaborator joins on GitHub
    w.shared.store(true, Ordering::SeqCst);
    for (dir, body) in [
        ("chats", r#"{"id":"x1","messages":[]}"#),
        ("todos", r#"{"id":"x1","text":"mine"}"#),
        ("notes", r#"{"id":"x1","text":"mine"}"#),
        ("research", r#"{"id":"x1","results":[],"runs":[]}"#),
    ] {
        write(&a, &format!(".spectrum/{dir}/x1.json"), body);
    }
    write(&a, "main.tex", "\\documentclass{article}\nShared now\n");
    w.engine.back_up(&a, &now()).await.unwrap();
    let (files, _) = on_github(&w.bare);
    let personal = |files: &[String]| {
        files
            .iter()
            .filter(|f| f.ends_with("/x1.json"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(personal(&files), [] as [String; 0], "held back");
    let status = w.engine.status(&a).await.unwrap();
    assert!(status.ask_personal && status.personal.is_none());
    for dir in ["chats", "todos", "notes", "research"] {
        assert!(
            a.join(format!(".spectrum/{dir}/x1.json")).exists(),
            "still here"
        );
    }

    // Leave them out: still held, and no longer asked
    w.engine.set_personal(&a, false).unwrap();
    w.engine.back_up(&a, &now()).await.unwrap();
    assert_eq!(personal(&on_github(&w.bare).0), [] as [String; 0]);
    let status = w.engine.status(&a).await.unwrap();
    assert!(!status.ask_personal);
    assert_eq!(status.personal, Some(false));

    // Back them up
    w.engine.set_personal(&a, true).unwrap();
    w.engine.back_up(&a, &now()).await.unwrap();
    assert_eq!(personal(&on_github(&w.bare).0).len(), 4);
    let settings: Value =
        serde_json::from_str(&fs::read_to_string(a.join(".spectrum/settings.json")).unwrap())
            .unwrap();
    assert_eq!(settings["github"]["personal"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sync_apps_folder_is_refused_and_says_which() {
    let mut w = world().await;
    let a = w.tmp.join("A");
    w.engine.sync_roots = vec![SyncRoot {
        path: w.tmp.clone(),
        provider: SyncProvider::Dropbox,
    }];
    let refused = w.engine.back_up(&a, &now()).await.unwrap_err();
    assert!(
        matches!(&refused, GitError::InSyncFolder { .. })
            && refused.to_string().contains("in Dropbox")
            && refused.to_string().contains("Move it out"),
        "{refused}"
    );
    assert!(!a.join(".git").exists(), "nothing was made");
    assert!(matches!(
        w.engine.initialise(&a),
        Err(GitError::InSyncFolder { .. })
    ));
    let status = w.engine.status(&a).await.unwrap();
    assert_eq!(status.sync_folder.as_deref(), Some("Dropbox"));
    assert!(!status.linked && !status.repo);
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_github_only_waits_and_nothing_here_changes() {
    let w = world().await;
    let a = w.tmp.join("A");
    w.engine.back_up(&a, &now()).await.unwrap();
    // "GitHub" goes away
    let away = w.bare.with_extension("away");
    fs::rename(&w.bare, &away).unwrap();
    write(
        &a,
        "main.tex",
        "\\documentclass{article}\nWritten offline\n",
    );
    let failed = w.engine.sync(&a, false).await.unwrap_err();
    assert!(
        !matches!(failed, GitError::SignedOut | GitError::SignInAgain),
        "{failed}"
    );
    assert_eq!(
        fs::read_to_string(a.join("main.tex")).unwrap(),
        "\\documentclass{article}\nWritten offline\n"
    );
    // back again: the retry goes through
    fs::rename(&away, &w.bare).unwrap();
    let synced = w.engine.sync(&a, false).await.unwrap();
    assert_eq!(synced.state, PullState::Current);
    assert!(!w.engine.unpushed(&a));
}
