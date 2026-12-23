//! The bundled font for a .md's Chinese, Japanese or Korean text, as 2.8's `cjkFont` and `typstCjkFont` chose it.
//! Traditional and Simplified characters come from `OpenCC` 1.1.9's tables with what 1.4.2 adds (Apache 2.0), as 2.8's `language/detect.js`
//! read them: `chinese_forms.txt` holds the characters that are Simplified in every standard (not a Hong Kong or
//! Taiwan form either) on its first line, and those that are Traditional only on its second.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::LazyLock;

use super::Field;

static FORMS: LazyLock<(HashSet<char>, HashSet<char>)> = LazyLock::new(|| {
    let mut lines = include_str!("chinese_forms.txt").lines();
    let mut set = || lines.next().unwrap_or_default().chars().collect();
    (set(), set())
});

/// One of the bundled CJK fonts: its family name and files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CjkFont {
    pub(super) name: &'static str,
    pub(super) regular: &'static str,
    pub(super) bold: &'static str,
}

const NOTO_SERIF_TC: CjkFont = CjkFont {
    name: "Noto Serif TC",
    regular: "NotoSerifTC-Regular.otf",
    bold: "NotoSerifTC-Bold.otf",
};
const NOTO_SERIF_SC: CjkFont = CjkFont {
    name: "Noto Serif SC",
    regular: "NotoSerifSC-Regular.otf",
    bold: "NotoSerifSC-Bold.otf",
};

pub(super) fn has_cjk(text: &str) -> bool {
    crate::regex(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}]").is_match(text)
}

fn named(meta: &BTreeMap<String, Field>, key: &str) -> bool {
    meta.get(key).is_some_and(Field::named)
}

/// How many characters of the text are Simplified only and Traditional only.
fn chinese_forms(text: &str) -> (usize, usize) {
    let (simplified, traditional) = &*FORMS;
    text.chars().fold((0, 0), |(s, t), c| {
        if simplified.contains(&c) {
            (s + 1, t)
        } else if traditional.contains(&c) {
            (s, t + 1)
        } else {
            (s, t)
        }
    })
}

/// Chinese in Traditional characters: some that are Traditional only, none that are Simplified only, and no kana.
pub fn traditional_chinese(text: &str) -> bool {
    let (simplified, traditional) = chinese_forms(text);
    simplified == 0
        && traditional > 0
        && !crate::regex(r"[\p{Hiragana}\p{Katakana}]").is_match(text)
}

/// The bundled font for the .md's CJK text, or `None` when it has none, its front matter names a font
/// (`CJKmainfont`, or `mainfont` for all of it) or the font isn't in `dirs`: Noto Serif TC for Traditional Chinese
/// with no Simplified-only character or kana (or `lang: zh-Hant`, `zh-TW`, `zh-HK`), else Noto Serif SC, which has
/// the Traditional characters and kana too. Neither has Korean letters, which the missing glyphs warning names.
pub(super) fn cjk_font(
    source: &str,
    meta: &BTreeMap<String, Field>,
    dirs: &[PathBuf],
) -> Option<CjkFont> {
    if named(meta, "CJKmainfont") || named(meta, "mainfont") || !has_cjk(source) {
        return None;
    }
    let (simplified, traditional) = chinese_forms(source);
    let lang = meta
        .get("lang")
        .and_then(|f| f.values().first().map(|v| (*v).to_owned()))
        .unwrap_or_default();
    // Japanese (any kana) takes SC, which has more of its kanji
    let tc = simplified == 0
        && !crate::regex(r"[\p{Hiragana}\p{Katakana}]").is_match(source)
        && (traditional > 0 || crate::regex(r"(?i)^zh-(?:Hant|TW|HK|MO)\b").is_match(&lang));
    let font = if tc { NOTO_SERIF_TC } else { NOTO_SERIF_SC };
    dirs.iter()
        .any(|d| d.join(font.regular).is_file())
        .then_some(font)
}

/// pandoc's variables for the font under `XeLaTeX` (xeCJK) and `LuaLaTeX` (luatexja-fontspec), by file name, which
/// every LaTeX compile finds in the font folders.
pub(super) fn latex_args(font: CjkFont) -> [String; 4] {
    [
        "-V".to_owned(),
        format!("CJKmainfont={}", font.regular),
        "-V".to_owned(),
        format!("CJKoptions=BoldFont={}", font.bold),
    ]
}

/// The same for pandoc's Typst (whose template has no `CJKmainfont`), as a first line: Chinese and kana runs set
/// in the front matter's `CJKmainfont`, else the bundled font by its family name. Korean is left to Typst's
/// fallback, which finds the system's Korean font. Empty when none applies.
pub(super) fn typst_line(source: &str, meta: &BTreeMap<String, Field>, dirs: &[PathBuf]) -> String {
    if !has_cjk(source) {
        return String::new();
    }
    let family = match meta.get("CJKmainfont").filter(|f| f.named()) {
        Some(field) => field.values().first().map(|v| (*v).to_owned()),
        None => cjk_font(source, meta, dirs).map(|f| f.name.to_owned()),
    };
    let Some(family) = family.and_then(|f| serde_json::to_string(&f).ok()) else {
        return String::new();
    };
    format!(
        "#show regex(\"[\\p{{Han}}\\p{{Hiragana}}\\p{{Katakana}}]+\"): set text(font: {family})\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::markdown::front_matter;

    fn fonts() -> (tempfile::TempDir, Vec<PathBuf>) {
        let dir = tempfile::tempdir().unwrap();
        for f in [NOTO_SERIF_SC, NOTO_SERIF_TC] {
            std::fs::write(dir.path().join(f.regular), "").unwrap();
        }
        let dirs = vec![dir.path().to_path_buf()];
        (dir, dirs)
    }

    fn font(text: &str, meta: &str) -> Option<&'static str> {
        let (_dir, dirs) = fonts();
        cjk_font(text, &front_matter(meta), &dirs).map(|f| f.name)
    }

    #[test]
    fn simplified_or_mixed_takes_sc_traditional_tc_and_the_front_matter_wins() {
        assert_eq!(
            font("本報告比較三棟建築。这份报告比较了。", ""),
            Some("Noto Serif SC")
        );
        assert_eq!(
            font("本報告比較三棟建築的用水量。", ""),
            Some("Noto Serif TC")
        );
        assert_eq!(
            font("三人水木", "---\nlang: zh-Hant\n---\n"),
            Some("Noto Serif TC")
        );
        assert_eq!(font("日本語の文章です。", ""), Some("Noto Serif SC"));
        assert_eq!(font("本報告", "---\nCJKmainfont: Songti TC\n---\n"), None);
        assert_eq!(
            font("本報告", "---\nmainfont: Hiragino Mincho ProN\n---\n"),
            None
        );
        assert_eq!(font("Only English here.", ""), None);
        // not bundled on this computer
        assert_eq!(cjk_font("本報告", &BTreeMap::new(), &[]), None);
    }

    #[test]
    fn typst_gets_a_show_rule_for_the_font() {
        let (_dir, dirs) = fonts();
        let none = BTreeMap::new();
        assert_eq!(typst_line("Only English here.", &none, &dirs), "");
        assert_eq!(
            typst_line("本報告", &none, &dirs),
            "#show regex(\"[\\p{Han}\\p{Hiragana}\\p{Katakana}]+\"): set text(font: \"Noto Serif TC\")\n"
        );
        let own = front_matter("---\nCJKmainfont: Songti TC\n---\n");
        assert!(typst_line("本報告", &own, &[]).contains("font: \"Songti TC\""));
        assert_eq!(
            latex_args(NOTO_SERIF_SC),
            [
                "-V",
                "CJKmainfont=NotoSerifSC-Regular.otf",
                "-V",
                "CJKoptions=BoldFont=NotoSerifSC-Bold.otf"
            ]
        );
    }
}
