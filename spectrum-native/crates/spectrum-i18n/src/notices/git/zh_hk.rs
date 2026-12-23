//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::OutsideProject => Some("該路徑不在項目內。"),
        Key::NotAProjectPath => {
            Some("GitHub 上的版本有一個名為「{path}」的檔案，無法放進項目，因此沒有拉取任何內容。")
        }
        Key::LinkFirst => Some("這個項目在 GitHub 上是 {owner}/{repo}。請先在這裡連結它。"),
        Key::NotListed => Some("「{name}」不在項目清單中。"),
        Key::NotAProject => Some("這個資料夾不是 Spectrum 項目。"),
        Key::NotLinked => Some("這個項目尚未連結到 GitHub。"),
        Key::OtherOrigin => Some("這個項目的存放庫已將提交推送到 {owner}/{repo}。"),
        Key::AlreadyRepo => Some("這個項目已經是 Git 存放庫。"),
        Key::NotSpectrumRepo => Some("{owner}/{repo} 不是 Spectrum 項目。"),
        Key::NoOrigin => Some("這個項目的存放庫沒有可同步的 origin。"),
        Key::RefusalSubmodules => Some("這個項目的存放庫使用了子模組，Spectrum 無法同步。"),
        Key::RefusalLfs => {
            Some("這個項目的存放庫使用了 Git LFS（或其他過濾器），Spectrum 無法同步。")
        }
        Key::LinkedFolder => Some(
            "「{path}」位於連結到項目以外的資料夾中，因此 Spectrum 不會將 GitHub 的變更拉取到其中。請以資料夾取代該連結，或在 GitHub 上也將它排除。",
        ),
        Key::LinkedFolderShort => Some(
            "「{path}」位於連結到項目以外的資料夾中，因此 Spectrum 不會將 GitHub 的變更拉取到其中。",
        ),
        Key::NewProjectsInSync => {
            Some("新項目存放的資料夾也在 {provider} 中。請先到「設定 › 項目」選擇其他資料夾。")
        }
        Key::OriginUnusable => Some(
            "這個項目的存放庫已有 Spectrum 無法使用的 origin（SSH 位址或其他伺服器），因此 Spectrum 不會更動它。",
        ),
        Key::RefusalWorktree => Some(
            "這個項目的 .git 指向其他位置的存放庫（Git worktree 或子模組），Spectrum 無法同步。",
        ),
        Key::RefusalLocked => Some(
            "有其他程式正在使用這個項目的 Git 存放庫（.git/index.lock 存在）。請在它完成後再試一次。",
        ),
        Key::RefusalMerging => {
            Some("這個項目的存放庫正在進行合併或 rebase。請在 Git 中完成或中止它，然後再試一次。")
        }
        Key::RefusalDetached => Some(
            "這個項目的存放庫簽出的是某個提交而非分支（detached HEAD）。請在 Git 中簽出分支，然後再試一次。",
        ),
        _ => None,
    }
}
