//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here (a name, a symbol or code), shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CompiledPreview => "編譯預覽",
        Key::PreviewEmpty => "編譯後的圖表會顯示在這裡。",
        Key::Grid => "格線",
        Key::StudioCircuits => "電路",
        Key::StudioStructures => "結構與力學",
        Key::StudioMaths => "數學與幾何",
        Key::StudioPlots => "繪圖與資料",
        Key::StudioGraphs => "圖形與流程",
    })
}
