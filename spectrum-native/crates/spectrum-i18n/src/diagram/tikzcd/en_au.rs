//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // strings that read the same; one table
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::NeedsBegin => "The picture needs \\begin{tikzcd}.",
        Key::OptionsOpen => "The picture's options aren’t closed.",
        Key::NeedsEnd => "The picture needs \\end{tikzcd}.",
        Key::ABraceIsntClosed => "A brace isn’t closed.",
        Key::AnOptionIsntClosed => "An option isn’t closed.",
        Key::AQuoteIsntClosed => "A quote isn’t closed.",
        Key::Select => "Select",
        Key::Object => "Object",
        Key::Arrow => "Arrow",
        Key::Commutative => "Commutative",
        Key::FlipLabelSide => "Flip label side",
        Key::ReverseArrow => "Reverse arrow",
        Key::Label => "Label",
        Key::Row => "Row",
        Key::Column => "Column",
        Key::SwapLabelSide => "Swap label side",
        Key::ArrowKind => "Arrow kind",
        Key::Plain => "Plain",
        Key::Double => "Double (⇒)",
        Key::MapsTo => "Maps to (↦)",
        Key::Equal => "Equal (=)",
        Key::Tail => "Tail (↣)",
        Key::Harpoon => "Harpoon (⇀)",
        Key::Style => "Style",
        Key::HookTail => "Hook tail (↪)",
        Key::TwoHeads => "Two heads (↠)",
        Key::Dashed => "Dashed",
        Key::Dotted => "Dotted",
        Key::ParallelShift => "Parallel shift",
        Key::None => "None",
        Key::Left => "Left",
        Key::Right => "Right",
        Key::Curve => "Curve",
        Key::Straight => "Straight",
        Key::BendLeft => "Bend left",
        Key::BendRight => "Bend right",
        Key::LoopSide => "Loop side",
        Key::Above => "Above",
        Key::Below => "Below",
    }
}
