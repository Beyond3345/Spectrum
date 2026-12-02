//! Each catalogued language's name in Australian English, as 2.8 took them from the system's
//! `Intl.DisplayNames('en-AU')` (Chinese by script, as the check means it), in the UI's language.

use spectrum_core::notices::checkers::Key as K;
use spectrum_core::{notice_fill, notice_text};

const NAMES: &[(&str, K)] = &[
    ("af", K::LangAf),
    ("an", K::LangAn),
    ("ar", K::LangAr),
    ("as", K::LangAs),
    ("ast", K::LangAst),
    ("be", K::LangBe),
    ("bg", K::LangBg),
    ("bn", K::LangBn),
    ("br", K::LangBr),
    ("ca", K::LangCa),
    ("ckb", K::LangCkb),
    ("crh", K::LangCrh),
    ("cs", K::LangCs),
    ("cy", K::LangCy),
    ("da", K::LangDa),
    ("de", K::LangDe),
    ("el", K::LangEl),
    ("en-AU", K::LangEnAu),
    ("en-CA", K::LangEnCa),
    ("en-GB", K::LangEnGb),
    ("en-IN", K::LangEnIn),
    ("en-US", K::LangEnUs),
    ("eo", K::LangEo),
    ("es", K::LangEs),
    ("et", K::LangEt),
    ("eu", K::LangEu),
    ("fa", K::LangFa),
    ("fo", K::LangFo),
    ("fr", K::LangFr),
    ("fur", K::LangFur),
    ("fy", K::LangFy),
    ("ga", K::LangGa),
    ("gd", K::LangGd),
    ("gl", K::LangGl),
    ("gu", K::LangGu),
    ("he", K::LangHe),
    ("hi", K::LangHi),
    ("hr", K::LangHr),
    ("hu", K::LangHu),
    ("hy", K::LangHy),
    ("hyw", K::LangHyw),
    ("ia", K::LangIa),
    ("id", K::LangId),
    ("ie", K::LangIe),
    ("is", K::LangIs),
    ("it", K::LangIt),
    ("ja", K::LangJa),
    ("ka", K::LangKa),
    ("km", K::LangKm),
    ("kmr", K::LangKmr),
    ("kn", K::LangKn),
    ("ko", K::LangKo),
    ("la", K::LangLa),
    ("lb", K::LangLb),
    ("lij", K::LangLij),
    ("lt", K::LangLt),
    ("ltg", K::LangLtg),
    ("lv", K::LangLv),
    ("mk", K::LangMk),
    ("mn", K::LangMn),
    ("mr", K::LangMr),
    ("nb", K::LangNb),
    ("nds", K::LangNds),
    ("ne", K::LangNe),
    ("nl", K::LangNl),
    ("nn", K::LangNn),
    ("oc", K::LangOc),
    ("pl", K::LangPl),
    ("pt-BR", K::LangPtBr),
    ("pt-PT", K::LangPtPt),
    ("ro", K::LangRo),
    ("ru", K::LangRu),
    ("si", K::LangSi),
    ("sk", K::LangSk),
    ("sl", K::LangSl),
    ("sq", K::LangSq),
    ("sr-Cyrl", K::LangSrCyrl),
    ("sr-Latn", K::LangSrLatn),
    ("sv", K::LangSv),
    ("sw", K::LangSw),
    ("ta", K::LangTa),
    ("te", K::LangTe),
    ("th", K::LangTh),
    ("tk", K::LangTk),
    ("tl", K::LangTl),
    ("tr", K::LangTr),
    ("uk", K::LangUk),
    ("vi", K::LangVi),
    ("zh-CN", K::LangZhCn),
    ("zh-TW", K::LangZhTw),
];

/// A language's name (`Australian English`, `Traditional Chinese`); the tag itself when unknown.
pub fn language_name(tag: &str) -> String {
    NAMES
        .iter()
        .find(|(t, _)| *t == tag)
        .map_or_else(|| tag.to_owned(), |(_, k)| notice_text(*k).to_owned())
}

/// `Australian English and Traditional Chinese`; `A, B and C`.
pub fn names_list(tags: &[String]) -> String {
    let mut names: Vec<String> = Vec::new();
    for tag in tags {
        let name = language_name(tag);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => notice_fill(
            K::NameListAnd,
            &[
                ("rest", &rest.join(notice_text(K::NameSeparator))),
                ("last", last),
            ],
        ),
    }
}
