//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here (a name, a symbol or a number), shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::unnecessary_wraps,
    clippy::too_many_lines
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::NeedsBegin => "圖需要 \\begin{tikzcd}。",
        Key::OptionsOpen => "圖的選項沒有關閉。",
        Key::NeedsEnd => "圖需要 \\end{tikzcd}。",
        Key::ABraceIsntClosed => "有大括號沒有關閉。",
        Key::AnOptionIsntClosed => "有選項沒有關閉。",
        Key::AQuoteIsntClosed => "有引號沒有關閉。",
        Key::Select => "選取",
        Key::Object => "物件",
        Key::Arrow => "箭頭",
        Key::Commutative => "交換圖",
        Key::FlipLabelSide => "翻轉標籤位置",
        Key::ReverseArrow => "反轉箭頭",
        Key::Label => "標籤",
        Key::Row => "列",
        Key::Column => "欄",
        Key::SwapLabelSide => "對調標籤位置",
        Key::ArrowKind => "箭頭種類",
        Key::Plain => "一般",
        Key::Double => "雙線（⇒）",
        Key::MapsTo => "映射（↦）",
        Key::Equal => "等號（=）",
        Key::Tail => "尾端（↣）",
        Key::Harpoon => "魚叉（⇀）",
        Key::Style => "樣式",
        Key::HookTail => "鉤狀尾端（↪）",
        Key::TwoHeads => "雙箭頭（↠）",
        Key::Dashed => "虛線",
        Key::Dotted => "點線",
        Key::ParallelShift => "平行偏移",
        Key::None => "無",
        Key::Left => "左",
        Key::Right => "右",
        Key::Curve => "曲線",
        Key::Straight => "直線",
        Key::BendLeft => "向左彎",
        Key::BendRight => "向右彎",
        Key::LoopSide => "迴圈位置",
        Key::Above => "上方",
        Key::Below => "下方",
    })
}
