//! GitHub sync in the workspace (no network): "GitHub" is a remote repository in a temp folder, and the hub's
//! engine points at it. A linked project pulls when it opens, with GitHub's version of a clashing file
//! beside this computer's and the banner offering it; Use this copy and Delete copy keep everything; a
//! save backs the project up a moment later; and leaving it backs it up at once.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use spectrum_app::github::{self, Engine, EngineFn, Job};
use spectrum_app::shell::ShellView;
use spectrum_app::workspace::WorkspaceView;
use spectrum_core::AppPaths;
use spectrum_git::github::GitHub;
use spectrum_git::{Author, ProjectSync};
use spectrum_theme::{ColourStyle, ThemeMode, ToolsTab};

const PROJECT: &str = r#"{"id":"p1","name":"Paper","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z"}"#;
const LINK: &str =
    r#"{"github":{"owner":"octocat","repo":"Paper","projectId":"p1","personal":true}}"#;

fn doc(change: &[(usize, &str)]) -> String {
    (0..12)
        .map(|i| {
            change
                .iter()
                .find(|(at, _)| *at == i)
                .map_or_else(|| format!("line {i}"), |(_, text)| (*text).to_owned())
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn write(root: &Path, rel: &str, text: &str) {
    let file = root.join(rel);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

struct World {
    _dir: tempfile::TempDir,
    base: PathBuf,
    /// This computer's copy and the other computer's.
    a: PathBuf,
    b: PathBuf,
    remote: PathBuf,
    sync: ProjectSync,
    rt: tokio::runtime::Runtime,
}

impl World {
    /// The other computer syncs.
    fn sync_b(&self) {
        self.rt.block_on(self.sync.sync(&self.b, false)).unwrap();
    }

    fn on_github(&self, rel: &str) -> Option<String> {
        let repo = git2::Repository::open_bare(&self.remote).unwrap();
        let head = repo.refname_to_id("refs/heads/main").ok()?;
        let entry = repo
            .find_commit(head)
            .unwrap()
            .tree()
            .unwrap()
            .get_path(Path::new(rel))
            .ok()?;
        let blob = repo.find_blob(entry.id()).unwrap();
        Some(String::from_utf8_lossy(blob.content()).into_owned())
    }
}

/// Two computers' copies of "Paper", both linked to octocat/Paper on a stand-in GitHub.
fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    // without Windows' \\?\ prefix, which no file:// URL can carry
    let base = spectrum_core::paths::real_path(dir.path()).unwrap();
    let web = base.join("gh");
    let remote = web.join("octocat").join("Paper.git");
    git2::Repository::init_bare(&remote).unwrap();
    let web_url = format!("file://{}", web.to_str().unwrap().replace('\\', "/"));
    let web_url = if web_url.starts_with("file:///") {
        web_url
    } else {
        web_url.replacen("file://", "file:///", 1)
    };
    // the API is never reached: both copies are linked already, and the sharing question is answered
    let sync = ProjectSync {
        github: GitHub::with_bases("http://127.0.0.1:9", &web_url, "token").unwrap(),
        author: Author {
            name: "The Octocat".into(),
            email: "583231+octocat@users.noreply.github.com".into(),
        },
        machine_name: "Mac".into(),
        home: base.join("home"),
        sync_roots: Vec::new(),
        data_dir: None,
        research_merge: None,
    };
    let (a, b) = (base.join("paper"), base.join("other"));
    write(&a, ".spectrum/project.json", PROJECT);
    write(&a, ".spectrum/settings.json", LINK);
    write(&a, "main.tex", &doc(&[]));
    write(&a, "clash.tex", &doc(&[]));
    let repo = git2::Repository::init(&a).unwrap();
    repo.set_head("refs/heads/main").unwrap();
    let url = sync.github.repo_url("octocat", "Paper");
    repo.remote("origin", &url).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(sync.back_up(&a, &spectrum_git::BackupOptions::default()))
        .unwrap();
    // as on GitHub, where the default branch is the one first pushed
    git2::Repository::open_bare(&remote)
        .unwrap()
        .set_head("refs/heads/main")
        .unwrap();
    git2::Repository::clone(&url, &b).unwrap();
    World {
        _dir: dir,
        base,
        a,
        b,
        remote,
        sync,
        rt,
    }
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    w: &World,
) -> (
    &'a mut VisualTestContext,
    Entity<ShellView>,
    Entity<WorkspaceView>,
) {
    cx.executor().allow_parking();
    spectrum_app::runtime::init().unwrap();
    let data = w.base.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let paths = AppPaths::new(data.clone(), data.join("logs"), w.base.join("Spectrum"));
    cx.update(|cx| spectrum_app::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let sync = w.sync.clone();
    let engine: EngineFn = Arc::new(move || {
        Ok(Engine {
            sync: sync.clone(),
            signed_in: true,
        })
    });
    cx.update(|cx| {
        github::set_engine(engine, cx)
            .update(cx, |hub, _| hub.set_idle_after(Duration::from_millis(40)));
    });
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| ShellView::new(paths, window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1280.), px(800.)));
    let root = w.a.clone();
    cx.update(|window, cx| shell.update(cx, |s, cx| s.open_project(root, window, cx)));
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    wait(cx);
    (cx, shell, workspace)
}

fn wait(cx: &mut VisualTestContext) {
    for _ in 0..60 {
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Waits until `done`, for the tasks that run on the Tokio runtime.
fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..400 {
        // the timers (the backup after a save) run on the test's clock
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never happened: {what}");
}

#[gpui_kit::test]
fn a_linked_project_pulls_on_open_and_offers_githubs_copy_of_a_clash(cx: &mut TestAppContext) {
    let w = world();
    // the other computer changed both files and backed up; this one changed them too meanwhile
    write(&w.b, "main.tex", &doc(&[(1, "from the other computer")]));
    write(&w.b, "clash.tex", &doc(&[(5, "theirs")]));
    write(&w.b, "new.tex", "new there\n");
    w.sync_b();
    write(&w.a, "main.tex", &doc(&[(10, "from this computer")]));
    write(&w.a, "clash.tex", &doc(&[(5, "mine")]));

    let (cx, _shell, workspace) = open(cx, &w);
    until(cx, "the pull on open", |cx| {
        cx.read(|cx| !workspace.read(cx).conflict_copies().is_empty())
    });
    assert_eq!(
        read(&w.a, "main.tex"),
        doc(&[(1, "from the other computer"), (10, "from this computer")])
    );
    assert_eq!(read(&w.a, "new.tex"), "new there\n");
    assert_eq!(
        read(&w.a, "clash.tex"),
        doc(&[(5, "mine")]),
        "this computer’s stays"
    );
    let (copy, original) = cx.read(|cx| {
        let copies = workspace.read(cx).conflict_copies();
        assert_eq!(copies.len(), 1);
        let (c, o) = copies.iter().next().unwrap();
        (c.clone(), o.clone())
    });
    assert_eq!(original, "clash.tex");
    assert!(
        copy.starts_with("clash (GitHub’s conflicted copy "),
        "{copy}"
    );
    assert_eq!(read(&w.a, &copy), doc(&[(5, "theirs")]));
    // and GitHub has the merge, so the other computer gets this one's line
    until(cx, "the push after the pull", |_| {
        w.on_github("main.tex")
            .is_some_and(|t| t.contains("from this computer"))
    });

    // Tools › GitHub shows how it stands
    cx.update(|window, cx| {
        workspace.update(cx, |w, cx| w.set_tools_tab(ToolsTab::Github, window, cx));
    });
    let panel = cx
        .read(|cx| workspace.read(cx).github_panel().cloned())
        .unwrap();
    until(cx, "the tab reads the repository", |cx| {
        cx.read(|cx| panel.read(cx).standing().is_some())
    });
    cx.read(|cx| {
        let standing = panel.read(cx).standing().unwrap();
        assert!(standing.signed_in && standing.status.linked);
        assert_eq!((standing.status.ahead, standing.status.behind), (0, 0));
        assert_eq!(standing.status.link.as_ref().unwrap().repo, "Paper");
        assert!(
            standing
                .url
                .as_ref()
                .unwrap()
                .ends_with("/octocat/Paper.git")
        );
    });

    // Compare shows the one line that differs
    cx.update(|window, cx| workspace.update(cx, |w, cx| w.compare_copy(window, cx)));
    until(cx, "the comparison", |cx| {
        cx.read(|cx| workspace.read(cx).github_sheet_open())
    });
    cx.update(|_, cx| workspace.update(cx, WorkspaceView::close_github_sheet));

    // Use this copy: GitHub's takes the original's place, which stays in a checkpoint
    let (c, o) = (copy.clone(), original.clone());
    cx.update(|window, cx| workspace.update(cx, |w, cx| w.use_copy(c, o, window, cx)));
    until(cx, "the copy is used", |_| !w.a.join(&copy).exists());
    assert_eq!(read(&w.a, "clash.tex"), doc(&[(5, "theirs")]));
    until(cx, "the banner goes", |cx| {
        cx.read(|cx| workspace.read(cx).conflict_copies().is_empty())
    });
    let list = spectrum_git::history::list(&w.a).unwrap();
    assert!(
        list[0].label.starts_with("Before using clash"),
        "{}",
        list[0].label
    );
    assert_eq!(
        spectrum_git::history::read_file(&w.a, list[0].id, "clash.tex").unwrap(),
        doc(&[(5, "mine")]).into_bytes()
    );
}

#[gpui_kit::test]
fn a_save_backs_up_a_moment_later_and_leaving_backs_up_at_once(cx: &mut TestAppContext) {
    let w = world();
    let (cx, shell, workspace) = open(cx, &w);
    cx.update(|window, cx| {
        workspace.update(cx, |w, cx| w.open(Path::new("main.tex"), window, cx));
    });
    until(cx, "the file opens", |cx| {
        cx.read(|cx| workspace.read(cx).editor().is_some())
    });
    // typed and saved: the backup follows by itself
    let editor = cx.read(|cx| workspace.read(cx).editor()).unwrap();
    cx.update(|window, cx| {
        editor.update(cx, |e, cx| e.type_text("typed here ", cx));
        workspace.update(cx, |w, cx| w.save_active(window, cx));
    });
    until(cx, "the backup after the save", |_| {
        w.on_github("main.tex")
            .is_some_and(|t| t.contains("typed here"))
    });

    // a chat written since waits for Sync or for leaving; a manual Sync takes it
    write(
        &w.a,
        ".spectrum/chats/c1.json",
        r#"{"id":"c1","messages":[]}"#,
    );
    cx.update(|window, cx| workspace.update(cx, |w, cx| w.sync_with_github(window, cx)));
    until(cx, "Sync takes the chat", |_| {
        w.on_github(".spectrum/chats/c1.json").is_some()
    });

    // changed outside the editor, then the project is left: backed up at once
    write(&w.a, "notes.tex", "written just before leaving\n");
    cx.update(|window, cx| shell.update(cx, |s, cx| s.show_home(window, cx)));
    drop(workspace);
    until(cx, "the backup on leaving", |_| {
        w.on_github("notes.tex").is_some()
    });
}

/// Z7: while a pull waits or runs, the hub says so, and Zotero waits for the other computer's
/// collection instead of making another (2.8's `gitHubPulling`).
#[gpui_kit::test]
fn a_pull_under_way_is_known_until_it_ends(cx: &mut TestAppContext) {
    let w = world();
    let (cx, _shell, _workspace) = open(cx, &w);
    let root = w.a.clone();
    until(cx, "the pull on open ends", |cx| {
        cx.update(|_, cx| !github::hub(cx).read(cx).pulling(&root))
    });
    let task = cx.update(|_, cx| {
        github::hub(cx).update(cx, |hub, cx| {
            let task = hub.run(
                root.clone(),
                Job::Pull {
                    allow_deletions: false,
                },
                cx,
            );
            assert!(hub.pulling(&root));
            // a backup brings nothing in
            assert!(!hub.pulling(&w.b));
            task
        })
    });
    task.detach();
    until(cx, "the pull ends", |cx| {
        cx.update(|_, cx| !github::hub(cx).read(cx).pulling(&root))
    });
}

#[gpui_kit::test]
fn a_project_that_was_never_a_repository_is_left_alone(cx: &mut TestAppContext) {
    let w = world();
    std::fs::remove_dir_all(w.a.join(".git")).unwrap();
    let (cx, _shell, workspace) = open(cx, &w);
    wait(cx);
    assert!(!w.a.join(".git").exists());
    cx.update(|window, cx| {
        workspace.update(cx, |w, cx| w.set_tools_tab(ToolsTab::Github, window, cx));
    });
    let panel = cx
        .read(|cx| workspace.read(cx).github_panel().cloned())
        .unwrap();
    until(cx, "the tab reads the folder", |cx| {
        cx.read(|cx| panel.read(cx).standing().is_some())
    });
    cx.read(|cx| {
        let standing = panel.read(cx).standing().unwrap();
        assert!(!standing.status.repo && !standing.status.linked);
        // the project's settings still name the repository: Link is offered, nothing was written
        assert_eq!(standing.status.link.as_ref().unwrap().repo, "Paper");
    });
    // Initialise only makes it a repository without touching GitHub
    cx.update(|window, cx| {
        workspace.update(cx, |w, cx| w.github_run(Job::Initialise, window, cx));
    });
    until(cx, "git init", |_| w.a.join(".git").exists());
}
