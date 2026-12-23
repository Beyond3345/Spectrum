//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::CheckpointNotFound => "Checkpoint not found.",
        Key::NotInCheckpoint => "That file isn’t in this checkpoint.",
        Key::SkippedFile => {
            "That file couldn’t be read when this checkpoint was saved, so it isn’t in it."
        }
        Key::NotArrived => {
            "Some of this checkpoint’s files haven’t arrived from your other computer yet. Try again once syncing has finished."
        }
        Key::OutsideProject => "That path isn’t inside the project.",
        Key::Changed => "A file changed while it was being pulled. Spectrum tries again shortly.",
        Key::Busy => "Waiting for a compile or an agent to finish before pulling from GitHub.",
        Key::LinkFirst => "This project is on GitHub as {owner}/{repo}. Link it here first.",
        Key::WouldDeleteOne => {
            "GitHub’s changes would delete 1 file here, so nothing was backed up. Choose Sync to look at them first."
        }
        Key::WouldDelete => {
            "GitHub’s changes would delete {count} files here, so nothing was backed up. Choose Sync to look at them first."
        }
        Key::SignedOut => "Sign in to GitHub in Settings › GitHub first.",
        Key::SignInAgain => "Sign in to GitHub again.",
        Key::Offline => "Couldn’t reach GitHub. Spectrum tries again when the connection is back.",
        Key::CheckpointTitle => "Checkpoint",
        Key::FileProblem => "File problem",
        Key::OpenGithubSettings => "Open Settings › GitHub",
        Key::CaseClash => {
            "“{a}” and “{b}” differ only in letter case, which macOS and Windows can’t keep apart. Rename one of them."
        }
        Key::NotAWindowsName => {
            "“{path}” can’t be a file name on Windows. Rename it on your other computer."
        }
        Key::LinkedFolder => {
            "“{path}” is in a folder that links outside the project, so Spectrum won’t pull GitHub’s changes into it. Replace the link with a folder, or leave it out on GitHub too."
        }
        Key::LinkedFolderShort => {
            "“{path}” is in a folder that links outside the project, so Spectrum won’t pull GitHub’s changes into it."
        }
        Key::NotAProjectPath => {
            "GitHub’s copy has a file named “{path}”, which can’t go in a project. Nothing was pulled."
        }
        Key::FileAndFolder => "“{path}” is both a file and a folder.",
        Key::SymbolicLink => {
            "“{item}” is a symbolic link, which sync apps don’t copy. Put what it points to in its place, then try again."
        }
        Key::PathTooLong => {
            "“{path}” would have a path of {length} characters there, more than Windows allows ({max}). Shorten its name or its folders’ names, then try again."
        }
        Key::CopyFailed => "“{path}” didn’t copy correctly. Try again.",
        Key::AlreadyHere => "“{name}” is already on this computer.",
        Key::FullFolderPath => "The location must be a full folder path.",
        Key::NewProjectsInSync => {
            "The folder new projects go in is in {provider} too. Choose another one in Settings › Projects first."
        }
        Key::NotListed => "“{name}” isn’t in the list of projects.",
        Key::NoFreeName => "Couldn’t find a free name for the repository on GitHub.",
        Key::TaskStopped => "A GitHub task stopped unexpectedly.",
        Key::NoAccessTo => "No access to {owner}/{repo}.",
        Key::NoAccess => "No access to that repository on GitHub.",
        Key::NotAProject => "This folder isn’t a Spectrum project.",
        Key::InSyncFolder => {
            "This folder is in {provider}, and sync apps damage Git repositories. Move it out of {provider} first."
        }
        Key::OriginUnusable => {
            "This project’s repository already has an origin Spectrum can’t use (an SSH address or another server), so Spectrum leaves it alone."
        }
        Key::PushRaced => {
            "GitHub refused the push: it changed again meanwhile. Spectrum tries again shortly."
        }
        Key::PushRefused => "GitHub refused the push: {reason}",
        Key::NotLinked => "This project isn’t linked to GitHub.",
        Key::ChooseRepoToLink => "Choose a repository to link.",
        Key::OtherOrigin => {
            "This project’s repository already sends its commits to {owner}/{repo}."
        }
        Key::AlreadyRepo => "This project is already a Git repository.",
        Key::ChooseRepo => "Choose a repository.",
        Key::NotSpectrumRepo => "{owner}/{repo} isn’t a Spectrum project.",
        Key::AlreadyHereLink => {
            "“{name}” is already on this computer. Link it from its GitHub tab instead."
        }
        Key::NoOrigin => "This project’s repository has no origin to sync with.",
        Key::RefusalWorktree => {
            "This project’s .git points to a repository elsewhere (a Git worktree or submodule), which Spectrum can’t sync."
        }
        Key::RefusalLocked => {
            "Another program is working in this project’s Git repository (.git/index.lock is there). Try again once it has finished."
        }
        Key::RefusalMerging => {
            "This project’s repository is in the middle of a merge or rebase. Finish or abort it in Git, then try again."
        }
        Key::RefusalDetached => {
            "This project’s repository has a commit checked out rather than a branch (a detached HEAD). Check out a branch in Git, then try again."
        }
        Key::RefusalSubmodules => {
            "This project’s repository uses submodules, which Spectrum can’t sync."
        }
        Key::RefusalLfs => {
            "This project’s repository uses Git LFS (or another filter), which Spectrum can’t sync."
        }
        Key::PullHalfDone => {
            "The pull from GitHub stopped part-way ({error}), and these files couldn’t be put back as they were: {files}. The checkpoint “Before pull from GitHub” has them as they were."
        }
        Key::SettingsHalfDone => {
            "Taking in the settings from GitHub stopped part-way ({error}), and these files couldn’t be put back as they were: {files}. The settings on GitHub are unchanged."
        }
        Key::LeftCase => {
            "“{path}” and another file differ only in letter case, which macOS and Windows can’t keep apart. Rename one of them"
        }
        Key::LeftSecret => "“{path}” looks like a password or key file",
        Key::LeftLarge => "“{path}” is over GitHub’s 100 MB limit",
        Key::LeftRepository => "the folder “{path}” has a Git repository of its own",
        Key::SettingsPublic => {
            "Your spectrum-settings repository on GitHub is public, so Spectrum won’t put your settings, personas and skills in it. Make it private on GitHub, then sync again."
        }
        Key::SettingsRaced => "GitHub’s settings changed meanwhile. Spectrum tries again shortly.",
        Key::NoGithubApp => {
            "This copy of Spectrum has no GitHub app to sign in with. Paste a token instead."
        }
        Key::SignInNotStarted => "GitHub didn’t start the sign-in.",
        Key::NotAToken => "That doesn’t look like a GitHub token.",
        Key::TokenRefused => "GitHub didn’t accept that token.",
    }
}
