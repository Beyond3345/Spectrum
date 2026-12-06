//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here (a name, a symbol or a number), shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::unnecessary_wraps,
    clippy::too_many_lines
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::NeedsBegin => "图需要 \\begin{tikzcd}。",
        Key::OptionsOpen => "图的选项没有关闭。",
        Key::NeedsEnd => "图需要 \\end{tikzcd}。",
        Key::ABraceIsntClosed => "有大括号没有关闭。",
        Key::AnOptionIsntClosed => "有选项没有关闭。",
        Key::AQuoteIsntClosed => "有引号没有关闭。",
        Key::Select => "选中",
        Key::Object => "对象",
        Key::Arrow => "箭头",
        Key::Commutative => "交换图",
        Key::FlipLabelSide => "翻转标签位置",
        Key::ReverseArrow => "反转箭头",
        Key::Label => "标签",
        Key::Row => "列",
        Key::Column => "栏",
        Key::SwapLabelSide => "对调标签位置",
        Key::ArrowKind => "箭头种类",
        Key::Plain => "一般",
        Key::Double => "双线（⇒）",
        Key::MapsTo => "映射（↦）",
        Key::Equal => "等号（=）",
        Key::Tail => "尾端（↣）",
        Key::Harpoon => "鱼叉（⇀）",
        Key::Style => "样式",
        Key::HookTail => "钩状尾端（↪）",
        Key::TwoHeads => "双箭头（↠）",
        Key::Dashed => "虚线",
        Key::Dotted => "点线",
        Key::ParallelShift => "平行偏移",
        Key::None => "无",
        Key::Left => "左",
        Key::Right => "右",
        Key::Curve => "曲线",
        Key::Straight => "直线",
        Key::BendLeft => "向左弯",
        Key::BendRight => "向右弯",
        Key::LoopSide => "回圈位置",
        Key::Above => "上方",
        Key::Below => "下方",
    })
}
