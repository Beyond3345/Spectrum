//! GitHub sync in the app (session 8b): the hub every project's Back up, Pull, Sync and Link go through,
//! one at a time per project, and when a project syncs by itself. 2.8's `githubService.js` did this in the
//! backend: a pull when a project opens, a backup a minute after its last save and when it's left, a
//! commit on quitting that the next start pushes, and what waited for the connection tried again every
//! two minutes. The merge itself is spectrum-git's; this module only runs it on the Tokio runtime and
//! remembers what each project last ran into, for the GitHub tab and Home's GitHub view.

mod copies;
pub mod flow;
pub mod follow;
mod panel;
mod service;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, Global, Subscription, Task, WeakEntity,
};
use spectrum_git::{
    Backup, BackupOptions, GitError, ProjectStatus, PullResult, PullState, RepoProject, RepoRef,
};

use crate::runtime::spawn_tokio;
use crate::workspace::WorkspaceView;
use spectrum_i18n::research::Key;
use spectrum_i18n::{Locale, Message};

pub(crate) use copies::name_of;
pub use copies::{CompareLine, CopyBanner, compare, conflict_copies_in, use_copy};
pub(crate) use panel::standing_line;
pub use panel::{GitHubPanel, GitHubPanelEvent};
pub use service::{Engine, engine_for};

/// What the hub runs with: the engine, read afresh for each task (the account, token and this computer's
/// name may have changed in Settings). Blocking; called off the UI thread.
pub type EngineFn = Arc<dyn Fn() -> Result<Engine, GitError> + Send + Sync>;

/// 2.8 retried what waited for the connection every two minutes.
const RETRY_EVERY: Duration = Duration::from_secs(120);
/// A pull waits this long for a compile to finish, looking twice a second.
const BUSY_POLLS: usize = 240;

/// One GitHub task of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// `idle`: the minute after the last save, which leaves chats and research for Sync.
    BackUp {
        label: String,
        idle: bool,
    },
    Pull {
        allow_deletions: bool,
    },
    Sync {
        allow_deletions: bool,
    },
    Link {
        target: Option<RepoRef>,
        preview: bool,
        allow_deletions: bool,
    },
    Initialise,
    /// The answer for a shared repository; a yes backs the personal files up at once.
    Personal(bool),
    Status,
}

impl Job {
    /// The word the tab's spinner goes by.
    pub fn name(&self) -> &'static str {
        match self {
            Self::BackUp { .. } => "backup",
            Self::Pull { .. } => "pull",
            Self::Sync { .. } => "sync",
            Self::Link { .. } => "link",
            Self::Initialise => "init",
            Self::Personal(_) => "personal",
            Self::Status => "status",
        }
    }

    /// Whether it may write GitHub's files into the project.
    fn pulls(&self) -> bool {
        matches!(
            self,
            Self::Pull { .. } | Self::Sync { .. } | Self::Link { preview: false, .. }
        )
    }

    /// What is tried again when this waited for the connection, if anything.
    fn retry(&self) -> Option<Job> {
        match self {
            Self::BackUp { .. } => Some(Self::BackUp {
                label: String::new(),
                idle: false,
            }),
            Self::Pull { .. } => Some(Self::Pull {
                allow_deletions: false,
            }),
            Self::Sync { .. } => Some(Self::Sync {
                allow_deletions: false,
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    BackedUp(Backup),
    Pulled(PullResult),
    Status(Box<Standing>),
    Ok,
}

/// What the GitHub tab shows for a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub signed_in: bool,
    pub status: ProjectStatus,
    /// The repository's page on GitHub.
    pub url: Option<String>,
}

/// What a project's last backup, pull or sync ran into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// It only waits (the connection, a file changing, a compile) and is tried again by itself.
    pub waiting: bool,
    /// GitHub rejected or lacks credentials: show the Settings › GitHub sign-in action.
    pub sign_in: bool,
    pub message: String,
    retry: Job,
}

pub enum HubEvent {
    /// GitHub's changes were merged into the project at `root`.
    Pulled { root: PathBuf, result: PullResult },
    /// A task of the project's finished, or its problem changed.
    Changed(PathBuf),
}

/// What a pull, Sync or Link brought, for a notice (2.8's `pullSummary`).
pub fn pull_summary(r: &PullResult, locale: Locale) -> String {
    if r.state == PullState::Current || (r.from_theirs == 0 && r.conflicts == 0) {
        return Key::GitUpToDate.text(locale).into();
    }
    let files = count(locale, r.from_theirs, Key::GitFilesOne, Key::GitFilesMany);
    match r.conflicts {
        0 => Key::GitFromGitHub.fill(locale, &[("files", &files)]),
        1 => Key::GitFromGitHubOneCopy.fill(locale, &[("files", &files)]),
        n => Key::GitFromGitHubCopies.fill(locale, &[("files", &files), ("count", &n)]),
    }
}

/// A count as a whole phrase: `one` for exactly one, else `many` with `{count}` filled.
pub(crate) fn count(locale: Locale, n: usize, one: Key, many: Key) -> String {
    if n == 1 {
        one.text(locale).to_owned()
    } else {
        many.fill(locale, &[("count", &n)])
    }
}

/// One GitHub task at a time for each project.
fn lock_of(root: &Path) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> =
        LazyLock::new(Mutex::default);
    LOCKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(root.to_path_buf())
        .or_default()
        .clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, GitError> + Send + 'static,
) -> Result<T, GitError> {
    tokio::task::spawn_blocking(f)
        .await
        .unwrap_or_else(|_| Err(stopped()))
}

fn stopped() -> GitError {
    GitError::Refused("A GitHub task stopped unexpectedly.".into())
}

/// The task itself, on the Tokio runtime. `auto`: started by the app, so a project that isn't linked (or
/// an account that isn't signed in) is simply left alone.
async fn work(engine: EngineFn, root: PathBuf, job: Job, auto: bool) -> Result<Done, GitError> {
    let lock = lock_of(&root);
    let _one_at_a_time = lock.lock().await;
    let built = tokio::task::spawn_blocking(move || engine())
        .await
        .map_err(|_| stopped())?;
    let engine = match built {
        Ok(engine) => engine,
        Err(_) if auto => return Ok(Done::Ok),
        Err(err) => return Err(err),
    };
    let sync = engine.sync;
    if auto {
        let (s, r) = (sync.clone(), root.clone());
        let linked = tokio::task::spawn_blocking(move || s.is_linked(&r))
            .await
            .unwrap_or(false);
        if !engine.signed_in || !linked {
            return Ok(Done::Ok);
        }
    }
    let needs_account = !matches!(job, Job::Status | Job::Initialise);
    if needs_account && !engine.signed_in {
        return Err(GitError::SignedOut);
    }
    let data_dir = sync.data_dir.clone();
    let result = match job {
        Job::BackUp { label, idle } => {
            let options = BackupOptions {
                label,
                idle,
                quitting: false,
            };
            sync.back_up(&root, &options).await.map(Done::BackedUp)
        }
        Job::Pull { allow_deletions } => sync.pull(&root, allow_deletions).await.map(Done::Pulled),
        Job::Sync { allow_deletions } => sync.sync(&root, allow_deletions).await.map(Done::Pulled),
        Job::Link {
            target,
            preview,
            allow_deletions,
        } => sync
            .link(&root, target, preview, allow_deletions)
            .await
            .map(Done::Pulled),
        Job::Initialise => blocking(move || sync.initialise(&root))
            .await
            .map(|()| Done::Ok),
        Job::Personal(yes) => {
            let (s, r) = (sync.clone(), root.clone());
            blocking(move || s.set_personal(&r, yes)).await?;
            if yes {
                sync.back_up(&root, &BackupOptions::default())
                    .await
                    .map(Done::BackedUp)
            } else {
                Ok(Done::Ok)
            }
        }
        Job::Status => {
            let status = sync.status_with(&root, engine.signed_in).await?;
            let url = status
                .link
                .as_ref()
                .map(|l| sync.github.repo_url(&l.owner, &l.repo));
            Ok(Done::Status(Box::new(Standing {
                signed_in: engine.signed_in,
                status,
                url,
            })))
        }
    };
    if matches!(result, Err(GitError::SignInAgain))
        && let Some(dir) = data_dir
    {
        let _ = tokio::task::spawn_blocking(move || service::clear_session(&dir)).await;
    }
    result
}

/// A repository of the user's that is a Spectrum project, with the project here that it is (2.8's
/// `listRepoProjects`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoRow {
    pub repo: RepoProject,
    /// The project with that id on this computer.
    pub local: Option<PathBuf>,
    /// Linked to this repository from that folder, with its commits to back up and to pull as last checked.
    pub linked: bool,
    pub ahead: usize,
    pub behind: usize,
}

pub struct Hub {
    engine: EngineFn,
    problems: HashMap<PathBuf, Problem>,
    /// What each project's last commit left out (a key-like file, one over 100 MB).
    left: HashMap<PathBuf, Vec<String>>,
    running: HashMap<PathBuf, &'static str>,
    /// How many pulls, syncs and links of each project wait or run: they may bring the other
    /// computer's Zotero collection, which Zotero then waits for (Z7).
    pulls: HashMap<PathBuf, usize>,
    /// The backups waiting for a minute without a save.
    idle: HashMap<PathBuf, Task<()>>,
    /// The projects open in a workspace: a pull waits for their compile.
    open: HashMap<PathBuf, WeakEntity<WorkspaceView>>,
    idle_after: Duration,
    _retry: Task<()>,
    _quit: Subscription,
}

impl EventEmitter<HubEvent> for Hub {}

struct HubHandle(Entity<Hub>);

impl Global for HubHandle {}

/// The app's hub, made on first use.
pub fn hub(cx: &mut App) -> Entity<Hub> {
    if let Some(handle) = cx.try_global::<HubHandle>() {
        return handle.0.clone();
    }
    let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
    let engine: EngineFn = Arc::new(move || match &paths {
        Some(paths) => engine_for(paths),
        None => Err(GitError::SignedOut),
    });
    set_engine(engine, cx)
}

/// Replaces the hub's engine (tests point it at a stand-in for GitHub). Projects' problems start afresh.
pub fn set_engine(engine: EngineFn, cx: &mut App) -> Entity<Hub> {
    let hub = cx.new(|cx| Hub::new(engine, cx));
    cx.set_global(HubHandle(hub.clone()));
    hub
}

impl Hub {
    fn new(engine: EngineFn, cx: &mut Context<Self>) -> Self {
        // 2.8's SPECTRUM_GITHUB_IDLE_MS, for tests
        let idle_after = std::env::var("SPECTRUM_GITHUB_IDLE_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(Duration::from_secs(60), Duration::from_millis);
        let retry = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(RETRY_EVERY).await;
                if this.update(cx, Self::retry_waiting).is_err() {
                    break;
                }
            }
        });
        let quit = cx.on_app_quit(|hub, _| {
            hub.commit_waiting();
            async {}
        });
        Self {
            engine,
            problems: HashMap::new(),
            left: HashMap::new(),
            running: HashMap::new(),
            pulls: HashMap::new(),
            idle: HashMap::new(),
            open: HashMap::new(),
            idle_after,
            _retry: retry,
            _quit: quit,
        }
    }

    /// How long after the last save a project backs up (tests shorten it).
    pub fn set_idle_after(&mut self, after: Duration) {
        self.idle_after = after;
    }

    pub fn problem(&self, root: &Path) -> Option<&Problem> {
        self.problems.get(root)
    }

    pub fn left_out(&self, root: &Path) -> &[String] {
        self.left.get(root).map_or(&[], Vec::as_slice)
    }

    /// Shows `message` as what the project's last backup ran into (snapshots and tests).
    pub fn note_problem(
        &mut self,
        root: &Path,
        message: &str,
        waiting: bool,
        cx: &mut Context<Self>,
    ) {
        let problem = Problem {
            waiting,
            sign_in: false,
            message: message.to_owned(),
            retry: Job::BackUp {
                label: String::new(),
                idle: false,
            },
        };
        self.problems.insert(root.to_path_buf(), problem);
        cx.emit(HubEvent::Changed(root.to_path_buf()));
        cx.notify();
    }

    /// What is running for the project (`Job::name`), for the tab's spinners.
    pub fn running(&self, root: &Path) -> Option<&'static str> {
        self.running.get(root).copied()
    }

    /// Whether a pull, sync or link of the project waits or runs (2.8's `gitHubPulling`).
    pub fn pulling(&self, root: &Path) -> bool {
        self.pulls.contains_key(root)
    }

    /// Whether a backup is waiting for its minute.
    pub fn backup_waiting(&self, root: &Path) -> bool {
        self.idle.contains_key(root)
    }

    /// Runs `job` for the project, after any other GitHub task of its. A backup's, pull's or sync's
    /// failure is kept for the GitHub tab (one that waits is retried every 2 minutes).
    pub fn run(
        &mut self,
        root: PathBuf,
        job: Job,
        cx: &mut Context<Self>,
    ) -> Task<Result<Done, GitError>> {
        self.start(root, job, false, cx)
    }

    fn start(
        &mut self,
        root: PathBuf,
        job: Job,
        auto: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<Done, GitError>> {
        let engine = self.engine.clone();
        let workspace = job.pulls().then(|| self.open.get(&root).cloned()).flatten();
        if job != Job::Status {
            self.running.insert(root.clone(), job.name());
            cx.emit(HubEvent::Changed(root.clone()));
        }
        if job.pulls() {
            *self.pulls.entry(root.clone()).or_default() += 1;
        }
        cx.spawn(async move |this, cx| {
            let mut ready = Ok(());
            if let Some(workspace) = workspace {
                // a pull waits while a compile is changing the project's files, for 2 minutes at most
                // (6e: an agent's direct turn waits here too)
                for poll in 0.. {
                    let busy = workspace
                        .read_with(cx, |w, _| w.is_compiling())
                        .unwrap_or(false);
                    if !busy {
                        break;
                    }
                    if poll >= BUSY_POLLS {
                        ready = Err(GitError::Busy);
                        break;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(500))
                        .await;
                }
            }
            let done = match ready {
                Ok(()) => spawn_tokio(work(engine, root.clone(), job.clone(), auto))
                    .await
                    .unwrap_or_else(|_| Err(stopped())),
                Err(err) => Err(err),
            };
            let _ = this.update(cx, |hub, cx| hub.finished(&root, &job, &done, cx));
            done
        })
    }

    fn finished(
        &mut self,
        root: &Path,
        job: &Job,
        done: &Result<Done, GitError>,
        cx: &mut Context<Self>,
    ) {
        if *job != Job::Status {
            self.running.remove(root);
        }
        if job.pulls()
            && let Some(n) = self.pulls.get_mut(root)
        {
            *n -= 1;
            if *n == 0 {
                self.pulls.remove(root);
            }
        }
        if let Some(retry) = job.retry() {
            match done {
                Ok(_) => {
                    self.problems.remove(root);
                }
                Err(err) => {
                    tracing::warn!(%err, root = %root.display(), "a GitHub task didn't go through");
                    self.problems.insert(
                        root.to_path_buf(),
                        Problem {
                            waiting: err.is_waiting(),
                            sign_in: matches!(err, GitError::SignedOut | GitError::SignInAgain),
                            message: err.words(),
                            retry,
                        },
                    );
                }
            }
        }
        let pulled = match done {
            Ok(Done::BackedUp(backup)) => {
                if backup.left.is_empty() {
                    self.left.remove(root);
                } else {
                    self.left.insert(root.to_path_buf(), backup.left.clone());
                }
                backup.pulled.clone()
            }
            Ok(Done::Pulled(result)) => Some(result.clone()),
            _ => None,
        };
        if let Some(result) = pulled.filter(|r| r.state == PullState::Merged) {
            cx.emit(HubEvent::Pulled {
                root: root.to_path_buf(),
                result,
            });
        }
        if *job != Job::Status {
            cx.emit(HubEvent::Changed(root.to_path_buf()));
        }
        cx.notify();
    }

    /// A file of the project was saved: its backup a minute after the last one.
    pub fn backup_soon(&mut self, root: &Path, cx: &mut Context<Self>) {
        let (after, at) = (self.idle_after, root.to_path_buf());
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(after).await;
            let _ = this.update(cx, |hub, cx| {
                hub.idle.remove(&at);
                let job = Job::BackUp {
                    label: String::new(),
                    idle: true,
                };
                hub.start(at, job, true, cx).detach();
            });
        });
        self.idle.insert(root.to_path_buf(), timer);
    }

    /// The project was opened in `workspace`: pull, then push what an earlier quit only committed.
    /// Resolves `Done::Ok` for a project that isn't linked.
    pub fn opened(
        &mut self,
        root: &Path,
        workspace: WeakEntity<WorkspaceView>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Done, GitError>> {
        self.open.insert(root.to_path_buf(), workspace);
        let job = Job::Sync {
            allow_deletions: false,
        };
        self.start(root.to_path_buf(), job, true, cx)
    }

    /// The project was left: its backup now, chats and research sessions too.
    pub fn left(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.open.remove(root);
        self.idle.remove(root);
        let job = Job::BackUp {
            label: String::new(),
            idle: false,
        };
        self.start(root.to_path_buf(), job, true, cx).detach();
    }

    /// Quitting: the backups still waiting, and the open projects, are committed here and now; the next
    /// start pushes them (`resume`). Blocks for the commits, which ask GitHub nothing.
    fn commit_waiting(&mut self) {
        let roots: Vec<PathBuf> = self
            .idle
            .keys()
            .chain(self.open.keys())
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        self.idle.clear();
        if roots.is_empty() {
            return;
        }
        let Ok(engine) = (self.engine)() else {
            return;
        };
        for root in roots {
            if engine.sync.is_linked(&root)
                && let Err(err) = engine.sync.commit_now(&root)
            {
                tracing::warn!(%err, root = %root.display(), "couldn't commit before quitting");
            }
        }
    }

    /// At start: each linked project with commits GitHub hasn't had (an earlier quit's) is pushed.
    pub fn resume(&mut self, registry_file: PathBuf, cx: &mut Context<Self>) {
        let engine = self.engine.clone();
        cx.spawn(async move |this, cx| {
            let waiting = cx
                .background_spawn(async move {
                    let Some(engine) = engine().ok().filter(|e| e.signed_in) else {
                        return Vec::new();
                    };
                    spectrum_core::project::load_registry(&registry_file)
                        .map(|r| r.projects)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|p| p.path)
                        .filter(|root| root.is_dir() && engine.sync.unpushed(root))
                        .collect()
                })
                .await;
            let _ = this.update(cx, |hub, cx| {
                for root in waiting {
                    let job = Job::BackUp {
                        label: String::new(),
                        idle: false,
                    };
                    hub.start(root, job, true, cx).detach();
                }
            });
        })
        .detach();
    }

    /// What waited for the connection (or a file changing, or a compile) is tried again.
    fn retry_waiting(&mut self, cx: &mut Context<Self>) {
        let again: Vec<(PathBuf, Job)> = self
            .problems
            .iter()
            .filter(|(root, p)| p.waiting && !self.running.contains_key(*root))
            .map(|(root, p)| (root.clone(), p.retry.clone()))
            .collect();
        for (root, job) in again {
            self.start(root, job, true, cx).detach();
        }
    }

    /// Home's GitHub view: the user's repositories that are Spectrum projects, each with the project here.
    pub fn repos(
        &self,
        registry_file: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<Vec<RepoRow>, GitError>> {
        let engine = self.engine.clone();
        cx.background_spawn(async move {
            spawn_tokio(async move {
                let engine = tokio::task::spawn_blocking(move || engine())
                    .await
                    .map_err(|_| stopped())??;
                if !engine.signed_in {
                    return Err(GitError::SignedOut);
                }
                let data_dir = engine.sync.data_dir.clone();
                let repos = match engine.sync.github.list_repo_projects().await {
                    Ok(repos) => repos,
                    Err(GitError::SignInAgain) => {
                        if let Some(dir) = data_dir {
                            let _ =
                                tokio::task::spawn_blocking(move || service::clear_session(&dir))
                                    .await;
                        }
                        return Err(GitError::SignInAgain);
                    }
                    Err(err) => return Err(err),
                };
                let sync = engine.sync;
                blocking(move || {
                    let local: HashMap<String, PathBuf> =
                        spectrum_core::project::load_registry(&registry_file)?
                            .projects
                            .into_iter()
                            .filter(|p| p.path.is_dir())
                            .map(|p| (p.id, p.path))
                            .collect();
                    Ok(repos
                        .into_iter()
                        .map(|repo| {
                            let here = local.get(&repo.id).cloned();
                            let standing = here
                                .as_ref()
                                .and_then(|root| sync.linked_repo(root))
                                .filter(|(to, _, _)| {
                                    to.owner == repo.owner && to.repo == repo.repo
                                });
                            RepoRow {
                                linked: standing.is_some(),
                                ahead: standing.as_ref().map_or(0, |s| s.1),
                                behind: standing.as_ref().map_or(0, |s| s.2),
                                local: here,
                                repo,
                            }
                        })
                        .collect())
                })
                .await
            })
            .await
            .unwrap_or_else(|_| Err(stopped()))
        })
    }

    /// Get from GitHub: the repository cloned into `parent` and listed with the id its project.json has.
    pub fn get(
        &self,
        owner: String,
        repo: String,
        parent: PathBuf,
        registry_file: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<PathBuf, GitError>> {
        let engine = self.engine.clone();
        cx.background_spawn(async move {
            spawn_tokio(async move {
                let engine = tokio::task::spawn_blocking(move || engine())
                    .await
                    .map_err(|_| stopped())??;
                if !engine.signed_in {
                    return Err(GitError::SignedOut);
                }
                engine
                    .sync
                    .get_from_github(&owner, &repo, &parent, &registry_file)
                    .await
            })
            .await
            .unwrap_or_else(|_| Err(stopped()))
        })
    }

    /// The engine, for what isn't a queued task (Move to this computer reads its sync folders).
    pub fn engine(&self) -> EngineFn {
        self.engine.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pulled(from_theirs: usize, conflicts: usize) -> PullResult {
        PullResult {
            state: PullState::Merged,
            from_theirs,
            conflicts,
            changed_app: false,
            deleting: 0,
            problems: Vec::new(),
        }
    }

    #[test]
    fn a_pull_says_what_it_brought() {
        let en = Locale::EnAu;
        assert_eq!(pull_summary(&pulled(0, 0), en), "Up to date with GitHub.");
        assert_eq!(pull_summary(&pulled(1, 0), en), "1 file from GitHub.");
        assert_eq!(
            pull_summary(&pulled(3, 1), en),
            "3 files from GitHub, with 1 conflicted copy beside your own."
        );
        assert_eq!(
            pull_summary(&pulled(3, 2), en),
            "3 files from GitHub, with 2 conflicted copies beside your own."
        );
        let current = PullResult {
            state: PullState::Current,
            ..pulled(4, 0)
        };
        assert_eq!(pull_summary(&current, en), "Up to date with GitHub.");
        assert_eq!(
            pull_summary(&pulled(3, 2), Locale::ZhTw),
            "從 GitHub 取得 3 個檔案，並在你的檔案旁留下 2 個衝突副本。"
        );
    }

    #[test]
    fn only_backups_pulls_and_syncs_are_tried_again() {
        let sync = Job::Sync {
            allow_deletions: true,
        };
        assert_eq!(
            sync.retry(),
            Some(Job::Sync {
                allow_deletions: false
            }),
            "never deleting without asking again"
        );
        assert_eq!(Job::Status.retry(), None);
        assert_eq!(Job::Initialise.retry(), None);
        assert!(sync.pulls() && !Job::Status.pulls());
        let preview = Job::Link {
            target: None,
            preview: true,
            allow_deletions: false,
        };
        assert!(!preview.pulls(), "a preview writes nothing");
    }
}
