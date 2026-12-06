//! The bundled templates' words in the UI's language. `templates/manifest.json` stays the en-AU
//! source: each lookup takes the manifest's text and gives it back unchanged in en-AU, for a
//! template the user made, an unknown id, or a bundled template whose text the user changed.

use crate::Locale;

/// A bundled template: id, then (en-AU, zh-TW) for its label and its description.
type Words = (
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str),
);

const TEMPLATES: &[Words] = &[
    (
        "simple-document",
        ("Simple document", "簡單文件"),
        (
            "An 11 pt A4 article with 25 mm margins, single spacing and APA 7 references",
            "11 pt A4 文章，25 mm 邊界、單行間距與 APA 7 參考文獻",
        ),
    ),
    (
        "maths-notes",
        ("Maths notes", "數學筆記"),
        (
            "Lecture notes or an assignment with theorems, proofs, worked solutions and plots",
            "含定理、證明、詳解與圖表的課堂筆記或作業",
        ),
    ),
    (
        "electronics-notes",
        ("Electronics notes", "電子學筆記"),
        (
            "Notes or a lab report with circuit diagrams, units and frequency-response plots",
            "含電路圖、單位與頻率響應圖的筆記或實驗報告",
        ),
    ),
    (
        "coding-report",
        ("Coding report", "程式報告"),
        (
            "A programming assignment or technical report with highlighted code and pseudocode",
            "含語法標示程式碼與虛擬碼的程式作業或技術報告",
        ),
    ),
    (
        "report-thesis",
        ("Report or thesis", "報告或學位論文"),
        (
            "Thesis or long report with a title page, abstract, contents, chapters and a bibliography",
            "含封面、摘要、目錄、章節與參考文獻的學位論文或長篇報告",
        ),
    ),
    (
        "letter",
        ("Formal letter", "正式信函"),
        (
            "A formal letter in Australian block layout: sender, date, recipient, body and sign-off",
            "澳洲齊頭式排版的正式信函：寄件人、日期、收件人、內文與結尾敬辭",
        ),
    ),
    (
        "slides",
        ("Slides (Beamer)", "投影片（Beamer）"),
        (
            "16:9 Beamer talk with maths, a chart and code listings",
            "16:9 Beamer 簡報，含數學式、圖表與程式碼列表",
        ),
    ),
    (
        "cv",
        ("Academic CV", "學術履歷"),
        (
            "One-page academic CV with education, appointments, publications and links",
            "一頁的學術履歷，含學歷、任職經歷、著作與連結",
        ),
    ),
    (
        "typst-document",
        ("Typst document", "Typst 文件"),
        (
            "An 11 pt A4 Typst article with a figure, a reference and APA 7 references",
            "11 pt A4 Typst 文章，含一張圖、一則交互參照與 APA 7 參考文獻",
        ),
    ),
    (
        "typst-report",
        ("Typst report", "Typst 報告"),
        (
            "Thesis or long report in Typst with a title page, abstract, contents, chapters, a chart drawn in Typst, tables, an appendix and APA 7 references",
            "以 Typst 撰寫的學位論文或長篇報告，含封面、摘要、目錄、章節、以 Typst 繪製的圖表、表格、附錄與 APA 7 參考文獻",
        ),
    ),
    (
        "typst-maths-notes",
        ("Typst maths notes", "Typst 數學筆記"),
        (
            "Lecture notes or an assignment in Typst with theorems, proofs, worked solutions and a plot",
            "以 Typst 撰寫的課堂筆記或作業，含定理、證明、詳解與一張圖表",
        ),
    ),
    (
        "typst-electronics-notes",
        ("Typst electronics notes", "Typst 電子學筆記"),
        (
            "Notes or a lab report in Typst with a circuit diagram, units and a frequency-response plot",
            "以 Typst 撰寫的筆記或實驗報告，含電路圖、單位與頻率響應圖",
        ),
    ),
    (
        "typst-coding-report",
        ("Typst coding report", "Typst 程式報告"),
        (
            "A programming assignment or technical report in Typst with highlighted code and pseudocode",
            "以 Typst 撰寫的程式作業或技術報告，含語法標示程式碼與虛擬碼",
        ),
    ),
    (
        "typst-letter",
        ("Typst letter", "Typst 信函"),
        (
            "A formal letter in Typst: sender, date, recipient, body and sign-off",
            "以 Typst 撰寫的正式信函：寄件人、日期、收件人、內文與結尾敬辭",
        ),
    ),
    (
        "typst-cv",
        ("Typst CV", "Typst 履歷"),
        (
            "A one-page Typst CV with dated education, experience and skills",
            "一頁的 Typst 履歷，含註明日期的學歷、經歷與技能",
        ),
    ),
    (
        "markdown-article",
        ("Markdown article", "Markdown 文章"),
        (
            "A Markdown article for pandoc with a YAML title, a figure, a pipe table and citations",
            "供 pandoc 使用的 Markdown 文章，含 YAML 標題、一張圖、一個管線表格與引用",
        ),
    ),
    (
        "markdown-report",
        ("Markdown report", "Markdown 報告"),
        (
            "A Markdown report with an abstract, contents, numbered sections, cross-references and a Mermaid diagram",
            "Markdown 報告，含摘要、目錄、編號章節、交互參照與 Mermaid 圖表",
        ),
    ),
    (
        "markdown-maths-notes",
        ("Markdown maths notes", "Markdown 數學筆記"),
        (
            "Lecture notes or an assignment in Markdown with numbered equations, a worked solution and exercises",
            "以 Markdown 撰寫的課堂筆記或作業，含編號方程式、一則詳解與習題",
        ),
    ),
    (
        "markdown-slides",
        ("Markdown slides", "Markdown 投影片"),
        (
            "A 16:9 talk written in Markdown and made into Beamer slides, with maths, code, a table and a Mermaid diagram",
            "以 Markdown 撰寫並轉成 Beamer 投影片的 16:9 簡報，含數學式、程式碼、表格與 Mermaid 圖表",
        ),
    ),
    (
        "acl",
        ("ACL", "ACL"),
        (
            "ACL conference paper template for NLP research; APA 7 adaptation, not the official submission bibliography",
            "自然語言處理研究的 ACL 會議論文範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
        ),
    ),
    (
        "cvpr",
        ("CVPR (skeleton)", "CVPR（骨架）"),
        (
            "CVPR conference paper skeleton template for computer vision; APA 7 adaptation, not the official submission bibliography",
            "電腦視覺的 CVPR 會議論文骨架範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
        ),
    ),
    (
        "neurips",
        ("NeurIPS (skeleton)", "NeurIPS（骨架）"),
        (
            "NeurIPS conference paper skeleton template for machine learning; APA 7 adaptation, not the official submission bibliography",
            "機器學習的 NeurIPS 會議論文骨架範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
        ),
    ),
    (
        "icml",
        ("ICML (skeleton)", "ICML（骨架）"),
        (
            "ICML conference paper skeleton template for machine learning; APA 7 adaptation, not the official submission bibliography",
            "機器學習的 ICML 會議論文骨架範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
        ),
    ),
    (
        "arxiv",
        ("arXiv preprint", "arXiv 預印本"),
        (
            "Clean arXiv preprint style (arxiv.sty), handy for posting before submission",
            "簡潔的 arXiv 預印本樣式（arxiv.sty），方便在投稿前公開發布",
        ),
    ),
    (
        "zh-tw-document",
        ("Chinese document (Traditional)", "中文文件"),
        (
            "An 11 pt A4 article in Traditional Chinese with Taiwan punctuation, Chinese fonts set up and APA 7 references",
            "繁體中文 A4 文章，台灣標點、中文字型、APA 7 參考文獻",
        ),
    ),
    (
        "zh-tw-report-thesis",
        ("Chinese report or thesis (Traditional)", "中文報告／論文"),
        (
            "Thesis or long report in Traditional Chinese with a title page, abstract, contents, chapters and a bibliography",
            "繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
        ),
    ),
    (
        "zh-tw-slides",
        ("Chinese slides (Traditional)", "中文簡報"),
        (
            "16:9 Beamer talk in Traditional Chinese with maths, a table and references",
            "繁體中文 16:9 Beamer 簡報，含數學式、表格與參考文獻",
        ),
    ),
    (
        "typst-zh-tw-document",
        ("Chinese Typst document (Traditional)", "Typst 中文文件"),
        (
            "An 11 pt A4 Typst article in Traditional Chinese with Taiwan punctuation, a table and APA 7 references",
            "繁體中文 Typst A4 文章，台灣標點、表格、APA 7 參考文獻",
        ),
    ),
    (
        "typst-zh-tw-report",
        ("Chinese Typst report (Traditional)", "Typst 中文報告／論文"),
        (
            "Thesis or long report in Typst and Traditional Chinese with a title page, abstract, contents, chapters and APA 7 references",
            "Typst 繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
        ),
    ),
    (
        "zh-hk-document",
        ("Chinese document (Hong Kong)", "中文文件（香港）"),
        (
            "An 11 pt A4 article in Hong Kong Traditional Chinese with Chinese fonts set up and APA 7 references",
            "香港繁體中文 A4 文章，已設定中文字體與 APA 7 參考文獻",
        ),
    ),
    (
        "zh-hk-report-thesis",
        (
            "Chinese report or thesis (Hong Kong)",
            "中文報告／論文（香港）",
        ),
        (
            "Thesis or long report in Hong Kong Traditional Chinese with a title page, abstract, contents, chapters and a bibliography",
            "香港繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
        ),
    ),
    (
        "zh-hk-slides",
        ("Chinese slides (Hong Kong)", "中文簡報（香港）"),
        (
            "16:9 Beamer talk in Hong Kong Traditional Chinese with maths, a table and references",
            "香港繁體中文 16:9 Beamer 簡報，含數學式、表格與參考文獻",
        ),
    ),
    (
        "typst-zh-hk-document",
        (
            "Chinese Typst document (Hong Kong)",
            "Typst 中文文件（香港）",
        ),
        (
            "An 11 pt A4 Typst article in Hong Kong Traditional Chinese with a table and APA 7 references",
            "香港繁體中文 Typst A4 文章，含表格與 APA 7 參考文獻",
        ),
    ),
    (
        "typst-zh-hk-report",
        (
            "Chinese Typst report (Hong Kong)",
            "Typst 中文報告／論文（香港）",
        ),
        (
            "Thesis or long report in Typst and Hong Kong Traditional Chinese with a title page, abstract, contents, chapters and APA 7 references",
            "Typst 香港繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
        ),
    ),
    (
        "zh-cn-document",
        ("Simple document (Simplified Chinese)", "中文文档（简体）"),
        (
            "An 11 pt A4 Simplified Chinese article (xeCJK, Noto Serif CJK SC) with 25 mm margins and APA 7 references",
            "简体中文 A4 文章，已配置中文字体与 APA 7 参考文献",
        ),
    ),
    (
        "zh-cn-report-thesis",
        (
            "Report or thesis (Simplified Chinese)",
            "中文报告／论文（简体）",
        ),
        (
            "Simplified Chinese thesis or long report with a title page, abstract, contents, chapters and a bibliography",
            "简体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
    (
        "zh-cn-slides",
        (
            "Slides (Beamer, Simplified Chinese)",
            "中文演示文稿（简体）",
        ),
        (
            "16:9 Beamer talk in Simplified Chinese with maths, a chart and code listings",
            "简体中文 16:9 Beamer 演示文稿，含数学公式、表格与参考文献",
        ),
    ),
    (
        "typst-zh-cn-document",
        (
            "Typst document (Simplified Chinese)",
            "Typst 中文文档（简体）",
        ),
        (
            "An 11 pt A4 Simplified Chinese Typst article (Noto Serif SC) with a figure, maths and APA 7 references",
            "简体中文 Typst A4 文章，含表格与 APA 7 参考文献",
        ),
    ),
    (
        "typst-zh-cn-report",
        (
            "Typst report (Simplified Chinese)",
            "Typst 中文报告／论文（简体）",
        ),
        (
            "Simplified Chinese Typst thesis or long report with a title page, abstract, contents and bibliography",
            "Typst 简体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
];

/// The gallery's sections: id, en-AU, zh-TW.
const CATEGORIES: &[(&str, &str, &str)] = &[
    ("all", "All", "全部"),
    ("notes", "Notes", "筆記"),
    ("reports", "Reports", "報告"),
    ("letters", "Letters", "信函"),
    ("slides", "Slides", "投影片"),
    ("cv", "CV", "履歷"),
    ("academic", "Academic", "學術"),
];

/// The bundled templates' tags: en-AU, zh-TW. Names (Typst, Beamer, ACL, APA 7…) have none.
const TAGS: &[(&str, &str)] = &[
    ("Article", "文章"),
    ("Simple", "簡單"),
    ("Maths", "數學"),
    ("Notes", "筆記"),
    ("Assignment", "作業"),
    ("Electronics", "電子學"),
    ("Circuits", "電路"),
    ("Lab report", "實驗報告"),
    ("Programming", "程式設計"),
    ("Code", "程式碼"),
    ("Algorithms", "演算法"),
    ("Thesis", "學位論文"),
    ("Report", "報告"),
    ("Chapters", "章節"),
    ("Bibliography", "參考文獻"),
    ("Letter", "信函"),
    ("Cover letter", "求職信"),
    ("Presentation", "簡報"),
    ("Lecture", "講課"),
    ("CV", "履歷"),
    ("Resume", "簡歷"),
    ("Academic", "學術"),
    ("Contents", "目錄"),
    ("Citations", "引用"),
    ("Slides", "投影片"),
    ("NLP", "自然語言處理"),
    ("Computer Vision", "電腦視覺"),
    ("Machine Learning", "機器學習"),
    ("Preprint", "預印本"),
    ("Chinese", "中文"),
];

/// `(en, zh)`'s words in `locale` when `given` is still `en`; otherwise `given`.
fn pick<'a>(locale: Locale, (en, zh): (&'static str, &'static str), given: &'a str) -> &'a str {
    match locale {
        Locale::ZhTw | Locale::ZhHk | Locale::ZhCn if given == en => zh,
        _ => given,
    }
}

fn template(id: &str) -> Option<&'static Words> {
    TEMPLATES.iter().find(|(t, _, _)| *t == id)
}

/// A template's label in `locale`; `label` is the manifest's (or the user's) own.
pub fn template_label<'a>(locale: Locale, id: &str, label: &'a str) -> &'a str {
    template(id).map_or(label, |(_, words, _)| pick(locale, *words, label))
}

/// A template's description in `locale`; `description` is the manifest's (or the user's) own.
pub fn template_description<'a>(locale: Locale, id: &str, description: &'a str) -> &'a str {
    template(id).map_or(description, |(_, _, words)| {
        pick(locale, *words, description)
    })
}

/// A gallery section's name in `locale`; `label` is the manifest's own.
pub fn category_label<'a>(locale: Locale, id: &str, label: &'a str) -> &'a str {
    CATEGORIES
        .iter()
        .find(|(c, _, _)| *c == id)
        .map_or(label, |&(_, en, zh)| pick(locale, (en, zh), label))
}

/// A template tag in `locale` (a name, or a tag the user added, stays as it is).
pub fn tag_label(locale: Locale, tag: &str) -> &str {
    TAGS.iter()
        .find(|(en, _)| *en == tag)
        .map_or(tag, |&words| pick(locale, words, tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> serde_json::Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../templates/manifest.json"
        );
        let text = std::fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn text<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
        v[key].as_str().unwrap_or_default()
    }

    #[test]
    fn every_bundled_template_category_and_tag_has_zh_tw_words() {
        let m = manifest();
        let templates = m["templates"].as_array().cloned().unwrap_or_default();
        assert!(templates.len() >= 24, "the manifest's templates");
        let zh = Locale::ZhTw;
        for t in &templates {
            let (id, label, description) =
                (text(t, "id"), text(t, "label"), text(t, "description"));
            let words = template(id).unwrap_or_else(|| panic!("{id} has no zh-TW words"));
            assert_eq!(words.1.0, label, "{id}'s label changed in the manifest");
            assert_eq!(
                words.2.0, description,
                "{id}'s description changed in the manifest"
            );
            assert_eq!(template_label(Locale::EnAu, id, label), label);
            assert_eq!(template_label(zh, id, label), words.1.1);
            assert_ne!(
                template_description(zh, id, description),
                description,
                "{id}"
            );
            for tag in t["tags"].as_array().into_iter().flatten() {
                let tag = tag.as_str().unwrap_or_default();
                let named = tag.chars().all(|c| !c.is_ascii_lowercase() || c == ' ')
                    || ["Typst", "Markdown", "Beamer", "arXiv", "NeurIPS"].contains(&tag);
                assert!(
                    named || tag_label(zh, tag) != tag,
                    "the tag {tag} has no zh-TW words"
                );
            }
        }
        for c in m["categories"].as_array().into_iter().flatten() {
            let (id, label) = (text(c, "id"), text(c, "label"));
            assert_ne!(category_label(zh, id, label), label, "the section {id}");
        }
    }

    #[test]
    fn the_users_own_words_stay() {
        let zh = Locale::ZhTw;
        assert_eq!(template_label(zh, "maths-notes", "My notes"), "My notes");
        assert_eq!(template_label(zh, "my-own", "Lab book"), "Lab book");
        assert_eq!(category_label(zh, "mine", "Mine"), "Mine");
        assert_eq!(tag_label(zh, "Typst"), "Typst");
    }
}
