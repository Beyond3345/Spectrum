//! Notices from spectrum-git (`GitError`) and the GitHub sync notes.
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;
crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// A checkpoint that isn't there any more.
        CheckpointNotFound,
        /// A file not in the checkpoint.
        NotInCheckpoint,
        /// A file the checkpoint couldn't read.
        SkippedFile,
        /// Checkpoint files still syncing.
        NotArrived,
        /// A path outside the project.
        OutsideProject,
        /// A file changed during a pull.
        Changed,
        /// A pull waiting for a compile or agent.
        Busy,
        /// A project already on GitHub.
        LinkFirst,
        /// A pull that would delete a file.
        WouldDeleteOne,
        /// A pull that would delete files.
        WouldDelete,
        /// Not signed in to GitHub.
        SignedOut,
        /// GitHub's token expired.
        SignInAgain,
        /// GitHub can't be reached.
        Offline,
        /// A checkpoint error: the title.
        CheckpointTitle,
        /// A file error: the title.
        FileProblem,
        /// Sign in: the action.
        OpenGithubSettings,
        /// Pull: two names differing in case.
        CaseClash,
        /// Pull: a name Windows can't have.
        NotAWindowsName,
        /// Pull: a folder linking outside the project.
        LinkedFolder,
        /// Pull: the same, shorter.
        LinkedFolderShort,
        /// Pull: GitHub's copy names the folder above or the repository's own folder.
        NotAProjectPath,
        /// Pull: a path both a file and a folder.
        FileAndFolder,
        /// Moving a project: a symbolic link.
        SymbolicLink,
        /// Moving a project: a path too long for Windows.
        PathTooLong,
        /// Moving a project: a bad copy.
        CopyFailed,
        /// Moving a project already on this computer.
        AlreadyHere,
        /// Moving a project: a relative location.
        FullFolderPath,
        /// Moving a project: the projects folder is synced too.
        NewProjectsInSync,
        /// Moving a project not in the list.
        NotListed,
        /// Making a repository: every name taken.
        NoFreeName,
        /// A background GitHub task panicked.
        TaskStopped,
        /// No access to the linked repository.
        NoAccessTo,
        /// No access to a repository.
        NoAccess,
        /// A folder without project.json.
        NotAProject,
        /// A repository in a sync app's folder.
        InSyncFolder,
        /// An origin Spectrum can't use.
        OriginUnusable,
        /// The push lost a race.
        PushRaced,
        /// GitHub refused a push with its reason.
        PushRefused,
        /// A project not linked to GitHub.
        NotLinked,
        /// Link with no repository chosen.
        ChooseRepoToLink,
        /// A repository pushing elsewhere.
        OtherOrigin,
        /// Initialise on a repository.
        AlreadyRepo,
        /// Clone with no repository chosen.
        ChooseRepo,
        /// A repository that isn't a Spectrum project.
        NotSpectrumRepo,
        /// Clone of a project already here.
        AlreadyHereLink,
        /// A repository without an origin.
        NoOrigin,
        /// A .git that points elsewhere.
        RefusalWorktree,
        /// Another program holds the index lock.
        RefusalLocked,
        /// A merge or rebase in progress.
        RefusalMerging,
        /// A detached HEAD.
        RefusalDetached,
        /// Submodules.
        RefusalSubmodules,
        /// Git LFS or another filter.
        RefusalLfs,
        /// A pull stopped part-way for `{error}` and `{files}` couldn't be put back.
        PullHalfDone,
        /// The same in the settings repository, which has no checkpoints.
        SettingsHalfDone,
        /// Backup note: a file left out for its case.
        LeftCase,
        /// Backup note: a file left out as a secret.
        LeftSecret,
        /// Backup note: a file over GitHub's limit.
        LeftLarge,
        /// Backup note: a folder left out because it holds a Git repository of its own.
        LeftRepository,
        /// The settings repository is public.
        SettingsPublic,
        /// The settings repository changed meanwhile.
        SettingsRaced,
        /// A build without a GitHub app id.
        NoGithubApp,
        /// GitHub didn't start the device sign-in.
        SignInNotStarted,
        /// A pasted token that isn't one.
        NotAToken,
        /// GitHub refused a pasted token.
        TokenRefused,
    }
}
