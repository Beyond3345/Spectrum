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
        Key::VennDiagram => "文氏图",
        Key::Grey => "灰色",
        Key::Blue => "蓝色",
        Key::Red => "红色",
        Key::Green => "绿色",
        Key::AOnly => "只有 A",
        Key::BOnly => "只有 B",
        Key::COnly => "只有 C",
        Key::AAndBOnly => "只有 A 与 B",
        Key::ABAndC => "A、B 与 C",
        Key::AAndCOnly => "只有 A 与 C",
        Key::BAndCOnly => "只有 B 与 C",
        Key::OutsideEverySet => "所有集合之外",
        Key::Outside => "所有集合之外",
        Key::RegionOnly => "只有 {list}",
        Key::Sets => "集合",
        Key::Two => "两个",
        Key::Three => "三个",
        Key::FirstSetsNameA => "第一个集合的名称（A）",
        Key::SecondSetsNameB => "第二个集合的名称（B）",
        Key::ThirdSetsNameC => "第三个集合的名称（C）",
        Key::DrawTheUniversalSet => "绘制宇集",
        Key::ItsName => "宇集名称",
        Key::Shading => "上色",
        Key::Shade => "上色：{name}",
        Key::CountIn => "数量或文字：{name}",
        Key::RegionTwo => "{a} 与 {b}",
        Key::RegionThree => "{a}、{b} 与 {c}",
    })
}
