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
        _ => None,
    }
}
