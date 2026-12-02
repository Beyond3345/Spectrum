//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CompiledPreview => "編譯預覽",
        Key::PreviewEmpty => "編譯後的圖表會顯示在這裡。",
        Key::Grid => "格線",
    })
}
