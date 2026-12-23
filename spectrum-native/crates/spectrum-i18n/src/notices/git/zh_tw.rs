//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CheckpointNotFound => "找不到檢查點。",
        Key::NotInCheckpoint => "這個檢查點中沒有該檔案。",
        Key::SkippedFile => "儲存這個檢查點時無法讀取該檔案，因此它不在其中。",
        Key::NotArrived => {
            "這個檢查點的部分檔案尚未從你的另一台電腦同步過來。請在同步完成後再試一次。"
        }
        Key::OutsideProject => "該路徑不在專案內。",
        Key::Changed => "有檔案在拉取期間發生變更。Spectrum 稍後會再試一次。",
        Key::Busy => "正在等待編譯或代理程式完成，然後再從 GitHub 拉取。",
        Key::LinkFirst => "這個專案在 GitHub 上是 {owner}/{repo}。請先在這裡連結它。",
        Key::WouldDeleteOne => {
            "GitHub 的變更會刪除這裡的 1 個檔案，因此沒有備份任何內容。請先選擇「同步」查看這些變更。"
        }
        Key::WouldDelete => {
            "GitHub 的變更會刪除這裡的 {count} 個檔案，因此沒有備份任何內容。請先選擇「同步」查看這些變更。"
        }
        Key::SignedOut => "請先到「設定 › GitHub」登入 GitHub。",
        Key::SignInAgain => "請重新登入 GitHub。",
        Key::Offline => "無法連線到 GitHub。連線恢復後，Spectrum 會再試一次。",
        Key::CheckpointTitle => "檢查點",
        Key::FileProblem => "檔案問題",
        Key::OpenGithubSettings => "開啟「設定 › GitHub」",
        Key::CaseClash => {
            "「{a}」和「{b}」只有大小寫不同，macOS 和 Windows 無法區分。請重新命名其中一個。"
        }
        Key::NotAWindowsName => {
            "「{path}」不能作為 Windows 上的檔名。請在你的另一台電腦上重新命名。"
        }
        Key::LinkedFolder => {
            "「{path}」位於連結到專案以外的資料夾中，因此 Spectrum 不會將 GitHub 的變更拉取到其中。請以資料夾取代該連結，或在 GitHub 上也將它排除。"
        }
        Key::LinkedFolderShort => {
            "「{path}」位於連結到專案以外的資料夾中，因此 Spectrum 不會將 GitHub 的變更拉取到其中。"
        }
        Key::NotAProjectPath => {
            "GitHub 上的版本有一個名為「{path}」的檔案，無法放進專案，因此沒有拉取任何內容。"
        }
        Key::FileAndFolder => "「{path}」同時是檔案也是資料夾。",
        Key::SymbolicLink => {
            "「{item}」是符號連結，同步 App 不會複製它。請將它指向的內容放在原處，然後再試一次。"
        }
        Key::PathTooLong => {
            "「{path}」在那裡的路徑會有 {length} 個字元，超過 Windows 允許的上限（{max}）。請縮短它或所在資料夾的名稱，然後再試一次。"
        }
        Key::CopyFailed => "「{path}」沒有正確複製。請再試一次。",
        Key::AlreadyHere => "「{name}」已在這台電腦上。",
        Key::FullFolderPath => "位置必須是完整的資料夾路徑。",
        Key::NewProjectsInSync => {
            "新專案存放的資料夾也在 {provider} 中。請先到「設定 › 專案」選擇其他資料夾。"
        }
        Key::NotListed => "「{name}」不在專案清單中。",
        Key::NoFreeName => "在 GitHub 上找不到可用的存放庫名稱。",
        Key::TaskStopped => "GitHub 工作意外停止。",
        Key::NoAccessTo => "無法存取 {owner}/{repo}。",
        Key::NoAccess => "無法存取 GitHub 上的該存放庫。",
        Key::NotAProject => "這個資料夾不是 Spectrum 專案。",
        Key::InSyncFolder => {
            "這個資料夾位於 {provider} 中，而同步 App 會損壞 Git 存放庫。請先將它移出 {provider}。"
        }
        Key::OriginUnusable => {
            "這個專案的存放庫已有 Spectrum 無法使用的 origin（SSH 位址或其他伺服器），因此 Spectrum 不會更動它。"
        }
        Key::PushRaced => "GitHub 拒絕了推送：它在這段期間又有變更。Spectrum 稍後會再試一次。",
        Key::PushRefused => "GitHub 拒絕了推送：{reason}",
        Key::NotLinked => "這個專案尚未連結到 GitHub。",
        Key::ChooseRepoToLink => "請選擇要連結的存放庫。",
        Key::OtherOrigin => "這個專案的存放庫已將提交推送到 {owner}/{repo}。",
        Key::AlreadyRepo => "這個專案已經是 Git 存放庫。",
        Key::ChooseRepo => "請選擇存放庫。",
        Key::NotSpectrumRepo => "{owner}/{repo} 不是 Spectrum 專案。",
        Key::AlreadyHereLink => "「{name}」已在這台電腦上。請改從它的 GitHub 標籤頁連結。",
        Key::NoOrigin => "這個專案的存放庫沒有可同步的 origin。",
        Key::RefusalWorktree => {
            "這個專案的 .git 指向其他位置的存放庫（Git worktree 或子模組），Spectrum 無法同步。"
        }
        Key::RefusalLocked => {
            "有其他程式正在使用這個專案的 Git 存放庫（.git/index.lock 存在）。請在它完成後再試一次。"
        }
        Key::RefusalMerging => {
            "這個專案的存放庫正在進行合併或 rebase。請在 Git 中完成或中止它，然後再試一次。"
        }
        Key::RefusalDetached => {
            "這個專案的存放庫簽出的是某個提交而非分支（detached HEAD）。請在 Git 中簽出分支，然後再試一次。"
        }
        Key::RefusalSubmodules => "這個專案的存放庫使用了子模組，Spectrum 無法同步。",
        Key::RefusalLfs => "這個專案的存放庫使用了 Git LFS（或其他過濾器），Spectrum 無法同步。",
        Key::PullHalfDone => {
            "從 GitHub 拉取時中途停止（{error}），而且無法將這些檔案還原成原本的內容：{files}。檢查點「Before pull from GitHub」保留了它們原本的內容。"
        }
        Key::SettingsHalfDone => {
            "從 GitHub 取回設定時中途停止（{error}），而且無法將這些檔案還原成原本的內容：{files}。GitHub 上的設定沒有更動。"
        }
        Key::LeftCase => {
            "「{path}」與另一個檔案只有大小寫不同，macOS 和 Windows 無法區分。請重新命名其中一個"
        }
        Key::LeftSecret => "「{path}」看起來像是密碼或金鑰檔案",
        Key::LeftLarge => "「{path}」超過 GitHub 的 100 MB 上限",
        Key::LeftRepository => "資料夾「{path}」有自己的 Git 存放庫",
        Key::SettingsPublic => {
            "你在 GitHub 上的 spectrum-settings 存放庫是公開的，因此 Spectrum 不會將你的設定、角色和技能放進去。請在 GitHub 上將它設為私人，然後再同步一次。"
        }
        Key::SettingsRaced => "GitHub 上的設定在這段期間有變更。Spectrum 稍後會再試一次。",
        Key::NoGithubApp => "這份 Spectrum 沒有可用來登入的 GitHub App。請改為貼上權杖。",
        Key::SignInNotStarted => "GitHub 沒有開始登入程序。",
        Key::NotAToken => "這看起來不像 GitHub 權杖。",
        Key::TokenRefused => "GitHub 不接受這個權杖。",
    })
}
