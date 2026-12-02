//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::NeedsTypst => Some("需要 Spectrum 內置的 Typst"),
        Key::GroupComputingSoftware => Some("軟件與自動機"),
        Key::TitleRcLadder => Some("RC 梯形網絡"),
        Key::BlurbBlockDiagram => Some("方塊、加法器，以及帶箭頭導網上的訊號"),
        Key::BlurbPlot => Some("座標軸上的函數與項目中的資料"),
        Key::BlurbFlowchart => Some("方框與箭頭，用你文件的字體編譯"),
        _ => None,
    }
}
