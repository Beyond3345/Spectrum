//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CheckpointNotFound => "找不到检查点。",
        Key::NotInCheckpoint => "这个检查点中没有该文件。",
        Key::SkippedFile => "保存这个检查点时无法读取该文件，因此它不在其中。",
        Key::NotArrived => {
            "这个检查点的部分文件尚未从你的另一台电脑同步过来。请在同步完成后再试一次。"
        }
        Key::OutsideProject => "该路径不在项目内。",
        Key::Changed => "有文件在拉取期间发生变更。Spectrum 稍后会再试一次。",
        Key::Busy => "正在等待编译或智能体完成，然后再从 GitHub 拉取。",
        Key::LinkFirst => "这个项目在 GitHub 上是 {owner}/{repo}。请先在这里链接它。",
        Key::WouldDeleteOne => {
            "GitHub 的变更会删除这里的 1 个文件，因此没有备份任何内容。请先选择“同步”查看这些变更。"
        }
        Key::WouldDelete => {
            "GitHub 的变更会删除这里的 {count} 个文件，因此没有备份任何内容。请先选择“同步”查看这些变更。"
        }
        Key::SignedOut => "请先到“设置 › GitHub”登录 GitHub。",
        Key::SignInAgain => "请重新登录 GitHub。",
        Key::Offline => "无法连接到 GitHub。连接恢复后，Spectrum 会再试一次。",
        Key::CheckpointTitle => "检查点",
        Key::FileProblem => "文件问题",
        Key::OpenGithubSettings => "打开“设置 › GitHub”",
        Key::CaseClash => {
            "“{a}”和“{b}”只有大小写不同，macOS 和 Windows 无法区分。请重命名其中一个。"
        }
        Key::NotAWindowsName => "“{path}”不能作为 Windows 上的文件名。请在你的另一台电脑上重命名。",
        Key::LinkedFolder => {
            "“{path}”位于链接到项目以外的文件夹中，因此 Spectrum 不会将 GitHub 的变更拉取到其中。请以文件夹替换该链接，或在 GitHub 上也将它排除。"
        }
        Key::LinkedFolderShort => {
            "“{path}”位于链接到项目以外的文件夹中，因此 Spectrum 不会将 GitHub 的变更拉取到其中。"
        }
        Key::NotAProjectPath => {
            "GitHub 上的版本有一个名为“{path}”的文件，无法放进项目，因此没有拉取任何内容。"
        }
        Key::FileAndFolder => "“{path}”同时是文件也是文件夹。",
        Key::SymbolicLink => {
            "“{item}”是符号链接，同步 App 不会复制它。请将它指向的内容放在原处，然后再试一次。"
        }
        Key::PathTooLong => {
            "“{path}”在那里的路径会有 {length} 个字符，超过 Windows 允许的上限（{max}）。请缩短它或所在文件夹的名称，然后再试一次。"
        }
        Key::CopyFailed => "“{path}”没有正确复制。请再试一次。",
        Key::AlreadyHere => "“{name}”已在这台电脑上。",
        Key::FullFolderPath => "位置必须是完整的文件夹路径。",
        Key::NewProjectsInSync => {
            "新项目存放的文件夹也在 {provider} 中。请先到“设置 › 项目”选择其他文件夹。"
        }
        Key::NotListed => "“{name}”不在项目列表中。",
        Key::NoFreeName => "在 GitHub 上找不到可用的仓库名称。",
        Key::TaskStopped => "GitHub 工作意外停止。",
        Key::NoAccessTo => "无法访问 {owner}/{repo}。",
        Key::NoAccess => "无法访问 GitHub 上的该仓库。",
        Key::NotAProject => "这个文件夹不是 Spectrum 项目。",
        Key::InSyncFolder => {
            "这个文件夹位于 {provider} 中，而同步 App 会损坏 Git 仓库。请先将它移出 {provider}。"
        }
        Key::OriginUnusable => {
            "这个项目的仓库已有 Spectrum 无法使用的 origin（SSH 地址或其他服务器），因此 Spectrum 不会改动它。"
        }
        Key::PushRaced => "GitHub 拒绝了推送：它在这段期间又有变更。Spectrum 稍后会再试一次。",
        Key::PushRefused => "GitHub 拒绝了推送：{reason}",
        Key::NotLinked => "这个项目尚未链接到 GitHub。",
        Key::ChooseRepoToLink => "请选择要链接的仓库。",
        Key::OtherOrigin => "这个项目的仓库已将提交推送到 {owner}/{repo}。",
        Key::AlreadyRepo => "这个项目已经是 Git 仓库。",
        Key::ChooseRepo => "请选择仓库。",
        Key::NotSpectrumRepo => "{owner}/{repo} 不是 Spectrum 项目。",
        Key::AlreadyHereLink => "“{name}”已在这台电脑上。请改从它的 GitHub 标签页链接。",
        Key::NoOrigin => "这个项目的仓库没有可同步的 origin。",
        Key::RefusalWorktree => {
            "这个项目的 .git 指向其他位置的仓库（Git worktree 或子模块），Spectrum 无法同步。"
        }
        Key::RefusalLocked => {
            "有其他程序正在使用这个项目的 Git 仓库（.git/index.lock 存在）。请在它完成后再试一次。"
        }
        Key::RefusalMerging => {
            "这个项目的仓库正在进行合并或 rebase。请在 Git 中完成或中止它，然后再试一次。"
        }
        Key::RefusalDetached => {
            "这个项目的仓库检出的是某个提交而非分支（detached HEAD）。请在 Git 中检出分支，然后再试一次。"
        }
        Key::RefusalSubmodules => "这个项目的仓库使用了子模块，Spectrum 无法同步。",
        Key::RefusalLfs => "这个项目的仓库使用了 Git LFS（或其他过滤器），Spectrum 无法同步。",
        Key::PullHalfDone => {
            "从 GitHub 拉取时中途停止（{error}），并且无法将这些文件恢复成原来的内容：{files}。检查点“Before pull from GitHub”保留了它们原来的内容。"
        }
        Key::SettingsHalfDone => {
            "从 GitHub 取回设置时中途停止（{error}），并且无法将这些文件恢复成原来的内容：{files}。GitHub 上的设置没有改动。"
        }
        Key::LeftCase => {
            "“{path}”与另一个文件只有大小写不同，macOS 和 Windows 无法区分。请重命名其中一个"
        }
        Key::LeftSecret => "“{path}”看起来像是密码或密钥文件",
        Key::LeftLarge => "“{path}”超过 GitHub 的 100 MB 上限",
        Key::LeftRepository => "文件夹“{path}”有自己的 Git 仓库",
        Key::SettingsPublic => {
            "你在 GitHub 上的 spectrum-settings 仓库是公开的，因此 Spectrum 不会将你的设置、角色和技能放进去。请在 GitHub 上将它设为私人，然后再同步一次。"
        }
        Key::SettingsRaced => "GitHub 上的设置在这段期间有变更。Spectrum 稍后会再试一次。",
        Key::NoGithubApp => "这份 Spectrum 没有可用来登录的 GitHub App。请改为粘贴令牌。",
        Key::SignInNotStarted => "GitHub 没有开始登录程序。",
        Key::NotAToken => "这看起来不像 GitHub 令牌。",
        Key::TokenRefused => "GitHub 不接受这个令牌。",
    })
}
