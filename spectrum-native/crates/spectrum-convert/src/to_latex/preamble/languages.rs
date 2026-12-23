//! The document's language in the preamble: babel's name for it, and ctex with a font for Chinese,
//! Japanese or Korean text, which the LaTeX engines have none for by themselves.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use super::super::jsre::re;
use super::commented;
use crate::latex_read::literals;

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
        // with the fonts of `font_lines`
        "be" => "belarusian",
        "bg" => "bulgarian",
        "el" => "greek",
        "ru" => "russian",
        "uk" => "ukrainian",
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

/// The words biblatex-apa has to be given for a babel language it stops at.
pub(super) fn apa_words(babel: &str) -> Option<&'static str> {
    match babel {
        "australian" => Some("british"),
        "magyar" => Some("hungarian"),
        "belarusian" | "bulgarian" | "croatian" | "indonesian" | "polish" | "slovak"
        | "ukrainian" => Some("english"),
        _ => None,
    }
}

/// The alphabets the house fonts have no letters for, and the letters in the document's code.
#[derive(Debug, Clone, Default)]
pub(crate) struct Letters {
    pub cyrillic: bool,
    pub greek: bool,
    pub in_code: BTreeSet<char>,
}

/// Which of them the LaTeX has.
pub(crate) fn letters_in(text: &str) -> Letters {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)(^|[^\\])%.*$"));
    static CYRILLIC: LazyLock<Regex> = LazyLock::new(|| re(r"\p{Cyrillic}"));
    static GREEK: LazyLock<Regex> = LazyLock::new(|| re(r"\p{Greek}"));
    let in_code: BTreeSet<char> = literals(text)
        .into_iter()
        .map(|(start, end)| &text[start..end])
        .filter(|code| code.starts_with("\\lstinline") || code.starts_with("\\begin{lstlisting}"))
        .flat_map(str::chars)
        .filter(|c| !c.is_ascii())
        .collect();
    let of = |script: &Regex| {
        script.is_match(&COMMENT.replace_all(text, "$1"))
            || in_code
                .iter()
                .any(|c| script.is_match(c.encode_utf8(&mut [0; 4])))
    };
    Letters {
        cyrillic: of(&CYRILLIC),
        greek: of(&GREEK),
        in_code,
    }
}

/// The fonts for pdfLaTeX, and for the Unicode engines where Latin Modern has not the letters.
pub(super) fn font_lines(letters: &Letters, lang: &str) -> Vec<String> {
    let Letters {
        cyrillic, greek, ..
    } = *letters;
    let encodings = match (cyrillic, greek) {
        (false, false) => "T1",
        (true, false) => "T1,T2A",
        (false, true) => "LGR,T1",
        (true, true) => "LGR,T1,T2A",
    };
    let mut lines = vec![
        commented("\\usepackage{iftex}", "tells which TeX engine is running"),
        commented("\\ifPDFTeX", "for pdfLaTeX only:"),
        commented(
            &format!("  \\usepackage[{encodings}]{{fontenc}}"),
            "proper accented letters, and text that copies cleanly from the PDF",
        ),
    ];
    if greek {
        lines.push(commented(
            "  \\usepackage{textalpha}",
            "Greek letters among others",
        ));
        if lang == "greek" {
            lines.push(commented(
                "  \\AtBeginDocument{\\addto\\extrasgreek{\\latintext}\\latintext}",
                "babel's Greek would turn Latin letters Greek",
            ));
        }
    }
    if !cyrillic {
        // which has no Cyrillic: the default font does
        lines.push(commented(
            "  \\usepackage{lmodern}",
            "Latin Modern, a crisp scalable version of the default font",
        ));
    }
    if cyrillic || greek {
        lines.push(commented(
            "\\else",
            "XeLaTeX, LuaLaTeX and Tectonic: a font with these letters",
        ));
        lines.push("  \\usepackage{fontspec}".to_owned());
        for (family, [upright, bold, italic, both]) in [
            ("main", ["rm", "bx", "ti", "bi"]),
            ("sans", ["ss", "sx", "si", "so"]),
            ("mono", ["tt", "tb", "it", "tx"]),
        ] {
            lines.push(format!(
                "  \\set{family}font{{cmun}}[Extension=.otf,UprightFont=*{upright},BoldFont=*{bold},ItalicFont=*{italic},BoldItalicFont=*{both}]"
            ));
        }
        lines.push("\\fi".to_owned());
    } else {
        lines.push(commented(
            "\\fi",
            "XeLaTeX, LuaLaTeX and Tectonic already use Unicode fonts",
        ));
    }
    lines
}

/// Signs of code that a typewriter font lacks, printed in maths.
const SIGNS: [(char, &str); 20] = [
    ('≤', "\\leq"),
    ('≥', "\\geq"),
    ('≠', "\\neq"),
    ('≈', "\\approx"),
    ('≡', "\\equiv"),
    ('−', "-"),
    ('∞', "\\infty"),
    ('∈', "\\in"),
    ('∉', "\\notin"),
    ('∀', "\\forall"),
    ('∃', "\\exists"),
    ('∧', "\\wedge"),
    ('∨', "\\vee"),
    ('∪', "\\cup"),
    ('∩', "\\cap"),
    ('⇒', "\\Rightarrow"),
    ('⇐', "\\Leftarrow"),
    ('↔', "\\leftrightarrow"),
    ('∑', "\\sum"),
    ('✓', "\\checkmark"),
];

/// listings reads bytes under pdfLaTeX and mixes letters up elsewhere, so each letter of the code
/// beyond ASCII is named to it.
pub(super) fn code_letters(letters: &Letters) -> Vec<String> {
    if letters.in_code.is_empty() {
        return Vec::new();
    }
    let named: String = letters
        .in_code
        .iter()
        .map(|c| match SIGNS.iter().find(|(sign, _)| sign == c) {
            Some((_, latex)) => format!("{{{c}}}{{{{${latex}$}}}}1"),
            None => format!("{{{c}}}{{{{\\codeletter{{{c}}}}}}}1"),
        })
        .collect();
    let wide: String = letters.in_code.iter().filter(|c| **c > 'ÿ').collect();
    vec![
        "% The letters in the code that aren't plain ASCII, which listings has to be told of".to_owned(),
        "\\ifPDFTeX".to_owned(),
        "  \\newcommand{\\codeletter}[1]{\\ifcsname u8:\\detokenize{#1}\\endcsname\\csname u8:\\detokenize{#1}\\endcsname\\else?\\fi}".to_owned(),
        "\\else".to_owned(),
        "  \\newcommand{\\codeletter}[1]{#1}".to_owned(),
        // listings only knows its own list of letters, up to ÿ
        format!("  \\makeatletter\\def\\codeletters#1#2#3\\codeletters{{\\def\\lst@DefEC{{#1#2{wide}#3}}}}\\expandafter\\codeletters\\lst@DefEC\\codeletters\\makeatother"),
        "\\fi".to_owned(),
        format!("\\lstset{{literate={named}}}"),
    ]
}

/// The letters of the code pdfLaTeX has nothing for, which it prints as `?`.
pub(crate) fn no_code_letter(letters: &Letters) -> String {
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"^[\u{A0}-\u{17F}\u{218}-\u{21B}\u{400}-\u{45F}\u{490}\u{491}\p{Greek}–—‘’‚“”„†‡•…‰‹›€№™←↑→↓√]$",
        )
    });
    letters
        .in_code
        .iter()
        .filter(|c| {
            !KNOWN.is_match(c.encode_utf8(&mut [0; 4])) && SIGNS.iter().all(|(sign, _)| sign != *c)
        })
        .collect()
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
    lines.extend(joined_with("和"));
    lines
}

/// cleveref's own option for a babel language: its words for \cref in that language, plurals and all.
pub(super) fn cleveref_option(babel: &str) -> Option<&'static str> {
    Some(match babel {
        "ngerman" | "naustrian" => "ngerman",
        "french" => "french",
        "spanish" => "spanish",
        "italian" => "italian",
        "dutch" => "dutch",
        "norsk" => "norsk",
        "danish" => "danish",
        "swedish" => "swedish",
        "brazilian" => "brazilian",
        "russian" => "russian",
        "ukrainian" => "ukrainian",
        _ => return None,
    })
}

/// Typst's words for a listing, an equation and a section in a babel language.
fn typst_words(babel: &str) -> Option<[&'static str; 3]> {
    Some(match babel {
        "french" => ["Liste", "Équation", "Section"],
        "ngerman" | "naustrian" => ["Listing", "Gleichung", "Abschnitt"],
        "spanish" => ["Listado", "Ecuación", "Sección"],
        "italian" => ["Codice", "Equazione", "Sezione"],
        "portuguese" => ["Listagem", "Equação", "Secção"],
        "brazilian" => ["Listagem", "Equação", "Seção"],
        "dutch" => ["Listing", "Vergelijking", "Hoofdstuk"],
        "catalan" => ["Llistat", "Equació", "Secció"],
        "czech" => ["Výpis", "Rovnice", "Kapitola"],
        "danish" => ["Liste", "Ligning", "Afsnit"],
        "estonian" => ["List", "Valem", "Peatükk"],
        "finnish" => ["Listaus", "Yhtälö", "Osio"],
        "croatian" => ["Kôd", "Jednadžba", "Odjeljak"],
        "magyar" => ["Listing", "Egyenlet", "Fejezet"],
        "indonesian" => ["Kode", "Persamaan", "Bagian"],
        "norsk" => ["Utskrift", "Ligning", "Kapittel"],
        "nynorsk" => ["Utskrift", "Likning", "Kapittel"],
        "polish" => ["Listing", "Równanie", "Rozdział"],
        "romanian" => ["Listă", "Ecuația", "Secțiunea"],
        "slovak" => ["Výpis", "Rovnica", "Kapitola"],
        "slovene" => ["Program", "Enačba", "Poglavje"],
        "swedish" => ["Kodlistning", "Ekvation", "Avsnitt"],
        "turkish" => ["Liste", "Denklem", "Bölüm"],
        // which Typst has no words for but the figure's and the table's
        "belarusian" => ["Лістынг", "Ураўненне", "Раздзел"],
        "bulgarian" => ["Приложение", "Уравнение", "Раздел"],
        "greek" => ["Παράθεση", "Εξίσωση", "Κεφάλαιο"],
        "russian" => ["Листинг", "Уравнение", "Раздел"],
        "ukrainian" => ["Лістинг", "Рівняння", "Розділ"],
        _ => return None,
    })
}

/// The words of references that neither babel nor cleveref writes in the document's language, as Typst does.
pub(super) fn reference_words(babel: &str, code: bool) -> Vec<String> {
    let Some([listing, equation, section]) = typst_words(babel) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    let mut named = |kind: &str, word: &str| {
        lines.push(format!("\\crefname{{{kind}}}{{{word}}}{{{word}}}"));
    };
    if cleveref_option(babel).is_none() {
        named("figure", "\\figurename");
        named("subfigure", "\\figurename");
        named("table", "\\tablename");
        named("equation", equation);
        named("chapter", "\\chaptername");
        named("section", section);
        named("subsection", section);
        named("subsubsection", section);
        lines.extend(joined_with(", "));
    }
    if code {
        lines.push(format!("\\renewcommand\\lstlistingname{{{listing}}}"));
        lines.push("\\crefname{listing}{\\lstlistingname}{\\lstlistingname}".to_owned());
    }
    if !lines.is_empty() {
        lines.insert(
            0,
            "% The words of references, in the document's language".to_owned(),
        );
    }
    lines
}

/// What stands between the numbers of one \cref to several labels, in place of "and" and "to".
fn joined_with(between: &str) -> [String; 3] {
    [
        format!("\\newcommand\\crefpairconjunction{{{between}}}"),
        format!("\\newcommand\\creflastconjunction{{{between}}}"),
        "\\newcommand\\crefrangeconjunction{--}".to_owned(),
    ]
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
