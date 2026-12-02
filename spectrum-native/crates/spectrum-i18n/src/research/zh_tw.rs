//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Research => "研究",
        Key::References => "參考文獻",
        Key::Todos => "待辦事項",
        Key::Checkpoints => "檢查點",
        Key::Versions => "版本",

        // ── group A: Research and References (research/*, references/*) ──
        // ── end group A ──

        // ── group B: Insights, To-dos, Checkpoints and Versions ──
        // ── end group B ──

        // ── group C: Insert figure and table, Review ──
        // ── end group C ──

        // ── group D: GitHub and Git, Convert, Jyutping, grammar panel, Logs and Tools ──
        // ── end group D ──
    })
}
