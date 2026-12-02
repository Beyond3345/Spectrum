//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // strings that read the same; one table
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::VennDiagram => "Venn diagram",
        Key::Grey => "Grey",
        Key::Blue => "Blue",
        Key::Red => "Red",
        Key::Green => "Green",
        Key::AOnly => "A only",
        Key::BOnly => "B only",
        Key::COnly => "C only",
        Key::AAndBOnly => "A and B only",
        Key::ABAndC => "A, B and C",
        Key::AAndCOnly => "A and C only",
        Key::BAndCOnly => "B and C only",
        Key::OutsideEverySet => "outside every set",
        Key::Outside => "Outside every set",
        Key::RegionOnly => "{list} only",
        Key::Sets => "Sets",
        Key::Two => "Two",
        Key::Three => "Three",
        Key::FirstSetsNameA => "First set’s name (A)",
        Key::SecondSetsNameB => "Second set’s name (B)",
        Key::ThirdSetsNameC => "Third set’s name (C)",
        Key::DrawTheUniversalSet => "Draw the universal set",
        Key::ItsName => "Its name",
        Key::Shading => "Shading",
        Key::Shade => "Shade {name}",
        Key::CountIn => "Count or text in {name}",
        Key::RegionTwo => "{a} and {b}",
        Key::RegionThree => "{a}, {b} and {c}",
    }
}
