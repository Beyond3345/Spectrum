//! The document's language in the preamble: babel's name for it, and ctex with a font for Chinese,
//! Japanese or Korean text, which the LaTeX engines have none for by themselves.

use std::sync::LazyLock;

use regex::Regex;

use super::super::jsre::re;
use super::commented;

/// babel's name for a language and region, where every engine can write it with the house fonts.
pub(super) fn babel(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "en-AU" => "australian",
        "en-GB" => "british",
        "en-US" => "american",
        "en-CA" => "canadian",
        "en-NZ" => "newzealand",
        "en" => "english",
        "fr" => "french",
        "de" => "ngerman",
        "de-AT" => "naustrian",
        "es" => "spanish",
        "it" => "italian",
        "pt" => "portuguese",
        "pt-BR" => "brazilian",
        "nl" => "dutch",
        "ca" => "catalan",
        "cs" => "czech",
        "da" => "danish",
        "et" => "estonian",
        "fi" => "finnish",
        "hr" => "croatian",
        "hu" => "magyar",
        "id" => "indonesian",
        "nb" | "no" => "norsk",
        "nn" => "nynorsk",
        "pl" => "polish",
        "ro" => "romanian",
        "sk" => "slovak",
        "sl" => "slovene",
        "sv" => "swedish",
        "tr" => "turkish",
        _ => return None,
    })
}

/// Text only a CJK font can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cjk {
    /// The words LaTeX writes are in Traditional characters.
    pub traditional: bool,
    /// So is all of the text. The Traditional font has no Simplified characters; the other has both.
    pub traditional_font: bool,
    pub korean: bool,
}

/// What a CJK font has to write in the text: `None` when nothing. `lang`: the document's, as `zh-HK`.
pub(crate) fn cjk_in(text: &str, lang: &str) -> Option<Cjk> {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)(^|[^\\])%.*$"));
    static LETTERS: LazyLock<Regex> = LazyLock::new(|| {
        re(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}\u{3001}-\u{303F}\u{FF01}-\u{FFEE}]")
    });
    static KOREAN: LazyLock<Regex> = LazyLock::new(|| re(r"\p{Hangul}"));
    let text = COMMENT.replace_all(text, "$1");
    if !LETTERS.is_match(&text) {
        return None;
    }
    let all_traditional = spectrum_compile::traditional_chinese(&text);
    Some(Cjk {
        traditional: all_traditional || matches!(lang, "zh-TW" | "zh-HK" | "zh-MO"),
        traditional_font: all_traditional,
        korean: KOREAN.is_match(&text),
    })
}

/// ctex, with the font Spectrum brings to every compile, else TeX's own.
pub(super) fn cjk_lines(cjk: Cjk) -> Vec<String> {
    let font = if cjk.traditional_font {
        "NotoSerifTC"
    } else {
        "NotoSerifSC"
    };
    vec![
        commented(
            "\\usepackage[scheme=plain,fontset=fandol]{ctex}",
            "Chinese and Japanese text; needs XeLaTeX or LuaLaTeX",
        ),
        format!("\\IfFontExistsTF{{{font}-Regular.otf}}"),
        format!("  {{\\setCJKmainfont{{{font}-Regular.otf}}[BoldFont={font}-Bold.otf]}}"),
        commented("  {}", "without Spectrum's fonts, TeX's own"),
    ]
}

/// The words LaTeX writes itself, in Chinese as Typst writes them.
pub(super) fn chinese_words(traditional: bool, bibliography: bool) -> Vec<String> {
    let pick = |simplified: &'static str, other: &'static str| {
        if traditional { other } else { simplified }
    };
    let (figure, code) = (pick("图", "圖"), pick("代码", "程式"));
    let (section, algorithm) = (pick("小节", "小節"), pick("算法", "演算法"));
    let (sources, contents) = (pick("参考文献", "參考文獻"), pick("目录", "目錄"));
    let mut lines = vec![
        "% The words LaTeX writes itself, in Chinese".to_owned(),
        "\\addto\\captionsenglish{%".to_owned(),
        format!("  \\renewcommand\\contentsname{{{contents}}}%"),
        format!("  \\renewcommand\\figurename{{{figure}}}%"),
        "  \\renewcommand\\tablename{表}%".to_owned(),
        "  \\renewcommand\\abstractname{摘要}%".to_owned(),
        "}".to_owned(),
        format!("\\providecommand\\lstlistingname{{}}\\renewcommand\\lstlistingname{{{code}}}"),
    ];
    if bibliography {
        lines.push(format!(
            "\\DefineBibliographyStrings{{english}}{{bibliography={{{sources}}},references={{{sources}}}}}"
        ));
    }
    for (kind, word) in [
        ("figure", figure),
        ("subfigure", figure),
        ("table", "表"),
        ("equation", "式"),
        ("listing", code),
        ("algorithm", algorithm),
        ("chapter", section),
        ("section", section),
        ("subsection", section),
        ("subsubsection", section),
    ] {
        lines.push(format!("\\crefname{{{kind}}}{{{word}}}{{{word}}}"));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    // convert-b-03
    #[test]
    fn text_only_a_cjk_font_can_write_is_seen() {
        assert_eq!(cjk_in("Plain text % 中文\n50\\% of it", "en"), None);
        let simplified = cjk_in("这是中文", "zh").unwrap();
        assert!(!simplified.traditional && !simplified.korean);
        assert!(cjk_in("這是中文", "zh").unwrap().traditional);
        let mixed = cjk_in("这中文", "zh-HK").unwrap();
        assert!(mixed.traditional && !mixed.traditional_font);
        assert!(cjk_in("한국어", "ko").unwrap().korean);
        assert!(cjk_in("at 50\\% 中", "en").is_some());
    }
}
