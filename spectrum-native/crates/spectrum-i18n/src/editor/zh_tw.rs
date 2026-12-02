//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::FindCount => "第 {active} 個，共 {total} 個",
        Key::FoundCount => "找到 {total} 個",
        Key::NoResults => "沒有結果",
        Key::GoToLine => "前往行",
    })
}
