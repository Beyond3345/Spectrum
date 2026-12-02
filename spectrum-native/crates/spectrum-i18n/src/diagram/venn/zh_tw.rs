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
        Key::VennDiagram => "文氏圖",
        Key::Grey => "灰色",
        Key::Blue => "藍色",
        Key::Red => "紅色",
        Key::Green => "綠色",
        Key::AOnly => "只有 A",
        Key::BOnly => "只有 B",
        Key::COnly => "只有 C",
        Key::AAndBOnly => "只有 A 與 B",
        Key::ABAndC => "A、B 與 C",
        Key::AAndCOnly => "只有 A 與 C",
        Key::BAndCOnly => "只有 B 與 C",
        Key::OutsideEverySet => "所有集合之外",
        Key::Outside => "所有集合之外",
        Key::RegionOnly => "只有 {list}",
        Key::Sets => "集合",
        Key::Two => "兩個",
        Key::Three => "三個",
        Key::FirstSetsNameA => "第一個集合的名稱（A）",
        Key::SecondSetsNameB => "第二個集合的名稱（B）",
        Key::ThirdSetsNameC => "第三個集合的名稱（C）",
        Key::DrawTheUniversalSet => "繪製宇集",
        Key::ItsName => "宇集名稱",
        Key::Shading => "上色",
        Key::Shade => "上色：{name}",
        Key::CountIn => "數量或文字：{name}",
        Key::RegionTwo => "{a} 與 {b}",
        Key::RegionThree => "{a}、{b} 與 {c}",
    })
}
