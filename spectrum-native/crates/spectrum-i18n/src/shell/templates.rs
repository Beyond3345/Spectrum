//! The bundled templates' words in the UI's language. `templates/manifest.json` stays the en-AU
//! source: each lookup takes the manifest's text and gives it back unchanged in en-AU, for a
//! template the user made, an unknown id, or a bundled template whose text the user changed.

use crate::Locale;

/// One text: en-AU, zh-TW, zh-CN.
type Text = (&'static str, &'static str, &'static str);

/// A bundled template: id, label, description.
type Words = (&'static str, Text, Text);

const TEMPLATES: &[Words] = &[
    (
        "simple-document",
        ("Simple document", "簡單文件", "简单文档"),
        (
            "An 11 pt A4 article with 25 mm margins, single spacing and APA 7 references",
            "11 pt A4 文章，25 mm 邊界、單行間距與 APA 7 參考文獻",
            "11 pt A4 文章，25 mm 页边距、单倍行距与 APA 7 参考文献",
        ),
    ),
    (
        "maths-notes",
        ("Maths notes", "數學筆記", "数学笔记"),
        (
            "Lecture notes or an assignment with theorems, proofs, worked solutions and plots",
            "含定理、證明、詳解與圖表的課堂筆記或作業",
            "含定理、证明、详细解答与图表的课堂笔记或作业",
        ),
    ),
    (
        "electronics-notes",
        ("Electronics notes", "電子學筆記", "电子学笔记"),
        (
            "Notes or a lab report with circuit diagrams, units and frequency-response plots",
            "含電路圖、單位與頻率響應圖的筆記或實驗報告",
            "含电路图、单位与频率响应图的笔记或实验报告",
        ),
    ),
    (
        "coding-report",
        ("Coding report", "程式報告", "编程报告"),
        (
            "A programming assignment or technical report with highlighted code and pseudocode",
            "含語法標示程式碼與虛擬碼的程式作業或技術報告",
            "含语法高亮代码与伪代码的编程作业或技术报告",
        ),
    ),
    (
        "report-thesis",
        ("Report or thesis", "報告或學位論文", "报告或学位论文"),
        (
            "Thesis or long report with a title page, abstract, contents, chapters and a bibliography",
            "含封面、摘要、目錄、章節與參考文獻的學位論文或長篇報告",
            "含封面、摘要、目录、章节与参考文献的学位论文或长篇报告",
        ),
    ),
    (
        "letter",
        ("Formal letter", "正式信函", "正式信函"),
        (
            "A formal letter in Australian block layout: sender, date, recipient, body and sign-off",
            "澳洲齊頭式排版的正式信函：寄件人、日期、收件人、內文與結尾敬辭",
            "澳大利亚齐头式排版的正式信函：寄件人、日期、收件人、正文与结尾敬语",
        ),
    ),
    (
        "slides",
        ("Slides (Beamer)", "投影片（Beamer）", "幻灯片（Beamer）"),
        (
            "16:9 Beamer talk with maths, a chart and code listings",
            "16:9 Beamer 簡報，含數學式、圖表與程式碼列表",
            "16:9 Beamer 演示文稿，含数学公式、图表与代码列表",
        ),
    ),
    (
        "cv",
        ("Academic CV", "學術履歷", "学术简历"),
        (
            "One-page academic CV with education, appointments, publications and links",
            "一頁的學術履歷，含學歷、任職經歷、著作與連結",
            "一页的学术简历，含学历、任职经历、论著与链接",
        ),
    ),
    (
        "typst-document",
        ("Typst document", "Typst 文件", "Typst 文档"),
        (
            "An 11 pt A4 Typst article with a figure, a reference and APA 7 references",
            "11 pt A4 Typst 文章，含一張圖、一則交互參照與 APA 7 參考文獻",
            "11 pt A4 Typst 文章，含一张图、一处交叉引用与 APA 7 参考文献",
        ),
    ),
    (
        "typst-report",
        ("Typst report", "Typst 報告", "Typst 报告"),
        (
            "Thesis or long report in Typst with a title page, abstract, contents, chapters, a chart drawn in Typst, tables, an appendix and APA 7 references",
            "以 Typst 撰寫的學位論文或長篇報告，含封面、摘要、目錄、章節、以 Typst 繪製的圖表、表格、附錄與 APA 7 參考文獻",
            "用 Typst 编写的学位论文或长篇报告，含封面、摘要、目录、章节、用 Typst 绘制的图表、表格、附录与 APA 7 参考文献",
        ),
    ),
    (
        "typst-maths-notes",
        ("Typst maths notes", "Typst 數學筆記", "Typst 数学笔记"),
        (
            "Lecture notes or an assignment in Typst with theorems, proofs, worked solutions and a plot",
            "以 Typst 撰寫的課堂筆記或作業，含定理、證明、詳解與一張圖表",
            "用 Typst 编写的课堂笔记或作业，含定理、证明、详细解答与一张图表",
        ),
    ),
    (
        "typst-electronics-notes",
        (
            "Typst electronics notes",
            "Typst 電子學筆記",
            "Typst 电子学笔记",
        ),
        (
            "Notes or a lab report in Typst with a circuit diagram, units and a frequency-response plot",
            "以 Typst 撰寫的筆記或實驗報告，含電路圖、單位與頻率響應圖",
            "用 Typst 编写的笔记或实验报告，含电路图、单位与频率响应图",
        ),
    ),
    (
        "typst-coding-report",
        ("Typst coding report", "Typst 程式報告", "Typst 编程报告"),
        (
            "A programming assignment or technical report in Typst with highlighted code and pseudocode",
            "以 Typst 撰寫的程式作業或技術報告，含語法標示程式碼與虛擬碼",
            "用 Typst 编写的编程作业或技术报告，含语法高亮代码与伪代码",
        ),
    ),
    (
        "typst-letter",
        ("Typst letter", "Typst 信函", "Typst 信函"),
        (
            "A formal letter in Typst: sender, date, recipient, body and sign-off",
            "以 Typst 撰寫的正式信函：寄件人、日期、收件人、內文與結尾敬辭",
            "用 Typst 编写的正式信函：寄件人、日期、收件人、正文与结尾敬语",
        ),
    ),
    (
        "typst-cv",
        ("Typst CV", "Typst 履歷", "Typst 简历"),
        (
            "A one-page Typst CV with dated education, experience and skills",
            "一頁的 Typst 履歷，含註明日期的學歷、經歷與技能",
            "一页的 Typst 简历，含注明日期的学历、经历与技能",
        ),
    ),
    (
        "markdown-article",
        ("Markdown article", "Markdown 文章", "Markdown 文章"),
        (
            "A Markdown article for pandoc with a YAML title, a figure, a pipe table and citations",
            "供 pandoc 使用的 Markdown 文章，含 YAML 標題、一張圖、一個管線表格與引用",
            "供 pandoc 使用的 Markdown 文章，含 YAML 标题、一张图、一个管道表格与引用",
        ),
    ),
    (
        "markdown-report",
        ("Markdown report", "Markdown 報告", "Markdown 报告"),
        (
            "A Markdown report with an abstract, contents, numbered sections, cross-references and a Mermaid diagram",
            "Markdown 報告，含摘要、目錄、編號章節、交互參照與 Mermaid 圖表",
            "Markdown 报告，含摘要、目录、编号章节、交叉引用与 Mermaid 图表",
        ),
    ),
    (
        "markdown-maths-notes",
        (
            "Markdown maths notes",
            "Markdown 數學筆記",
            "Markdown 数学笔记",
        ),
        (
            "Lecture notes or an assignment in Markdown with numbered equations, a worked solution and exercises",
            "以 Markdown 撰寫的課堂筆記或作業，含編號方程式、一則詳解與習題",
            "用 Markdown 编写的课堂笔记或作业，含编号方程、一道详细解答与习题",
        ),
    ),
    (
        "markdown-slides",
        ("Markdown slides", "Markdown 投影片", "Markdown 幻灯片"),
        (
            "A 16:9 talk written in Markdown and made into Beamer slides, with maths, code, a table and a Mermaid diagram",
            "以 Markdown 撰寫並轉成 Beamer 投影片的 16:9 簡報，含數學式、程式碼、表格與 Mermaid 圖表",
            "用 Markdown 编写并转成 Beamer 幻灯片的 16:9 演示文稿，含数学公式、代码、表格与 Mermaid 图表",
        ),
    ),
    (
        "acl",
        ("ACL", "ACL", "ACL"),
        (
            "ACL conference paper template for NLP research; APA 7 adaptation, not the official submission bibliography",
            "自然語言處理研究的 ACL 會議論文範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
            "自然语言处理研究的 ACL 会议论文模板；APA 7 改编版，并非官方投稿用的参考文献格式",
        ),
    ),
    (
        "cvpr",
        ("CVPR (skeleton)", "CVPR（骨架）", "CVPR（框架）"),
        (
            "CVPR conference paper skeleton template for computer vision; APA 7 adaptation, not the official submission bibliography",
            "電腦視覺的 CVPR 會議論文骨架範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
            "计算机视觉的 CVPR 会议论文框架模板；APA 7 改编版，并非官方投稿用的参考文献格式",
        ),
    ),
    (
        "neurips",
        ("NeurIPS (skeleton)", "NeurIPS（骨架）", "NeurIPS（框架）"),
        (
            "NeurIPS conference paper skeleton template for machine learning; APA 7 adaptation, not the official submission bibliography",
            "機器學習的 NeurIPS 會議論文骨架範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
            "机器学习的 NeurIPS 会议论文框架模板；APA 7 改编版，并非官方投稿用的参考文献格式",
        ),
    ),
    (
        "icml",
        ("ICML (skeleton)", "ICML（骨架）", "ICML（框架）"),
        (
            "ICML conference paper skeleton template for machine learning; APA 7 adaptation, not the official submission bibliography",
            "機器學習的 ICML 會議論文骨架範本；APA 7 改編版，並非官方投稿用的參考文獻格式",
            "机器学习的 ICML 会议论文框架模板；APA 7 改编版，并非官方投稿用的参考文献格式",
        ),
    ),
    (
        "arxiv",
        ("arXiv preprint", "arXiv 預印本", "arXiv 预印本"),
        (
            "Clean arXiv preprint style (arxiv.sty), handy for posting before submission",
            "簡潔的 arXiv 預印本樣式（arxiv.sty），方便在投稿前公開發布",
            "简洁的 arXiv 预印本样式（arxiv.sty），方便在投稿前公开发布",
        ),
    ),
    (
        "zh-tw-document",
        (
            "Chinese document (Traditional)",
            "中文文件",
            "中文文档（繁体）",
        ),
        (
            "An 11 pt A4 article in Traditional Chinese with Taiwan punctuation, Chinese fonts set up and APA 7 references",
            "繁體中文 A4 文章，台灣標點、中文字型、APA 7 參考文獻",
            "繁体中文 A4 文章，台湾标点、中文字体、APA 7 参考文献",
        ),
    ),
    (
        "zh-tw-report-thesis",
        (
            "Chinese report or thesis (Traditional)",
            "中文報告／論文",
            "中文报告／论文（繁体）",
        ),
        (
            "Thesis or long report in Traditional Chinese with a title page, abstract, contents, chapters and a bibliography",
            "繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
            "繁体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
    (
        "zh-tw-slides",
        (
            "Chinese slides (Traditional)",
            "中文簡報",
            "中文演示文稿（繁体）",
        ),
        (
            "16:9 Beamer talk in Traditional Chinese with maths, a table and references",
            "繁體中文 16:9 Beamer 簡報，含數學式、表格與參考文獻",
            "繁体中文 16:9 Beamer 演示文稿，含数学公式、表格与参考文献",
        ),
    ),
    (
        "typst-zh-tw-document",
        (
            "Chinese Typst document (Traditional)",
            "Typst 中文文件",
            "Typst 中文文档（繁体）",
        ),
        (
            "An 11 pt A4 Typst article in Traditional Chinese with Taiwan punctuation, a table and APA 7 references",
            "繁體中文 Typst A4 文章，台灣標點、表格、APA 7 參考文獻",
            "繁体中文 Typst A4 文章，台湾标点、表格、APA 7 参考文献",
        ),
    ),
    (
        "typst-zh-tw-report",
        (
            "Chinese Typst report (Traditional)",
            "Typst 中文報告／論文",
            "Typst 中文报告／论文（繁体）",
        ),
        (
            "Thesis or long report in Typst and Traditional Chinese with a title page, abstract, contents, chapters and APA 7 references",
            "Typst 繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
            "Typst 繁体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
    (
        "zh-hk-document",
        (
            "Chinese document (Hong Kong)",
            "中文文件（香港）",
            "中文文档（香港）",
        ),
        (
            "An 11 pt A4 article in Hong Kong Traditional Chinese with Chinese fonts set up and APA 7 references",
            "香港繁體中文 A4 文章，已設定中文字體與 APA 7 參考文獻",
            "香港繁体中文 A4 文章，已设置中文字体与 APA 7 参考文献",
        ),
    ),
    (
        "zh-hk-report-thesis",
        (
            "Chinese report or thesis (Hong Kong)",
            "中文報告／論文（香港）",
            "中文报告／论文（香港）",
        ),
        (
            "Thesis or long report in Hong Kong Traditional Chinese with a title page, abstract, contents, chapters and a bibliography",
            "香港繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
            "香港繁体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
    (
        "zh-hk-slides",
        (
            "Chinese slides (Hong Kong)",
            "中文簡報（香港）",
            "中文演示文稿（香港）",
        ),
        (
            "16:9 Beamer talk in Hong Kong Traditional Chinese with maths, a table and references",
            "香港繁體中文 16:9 Beamer 簡報，含數學式、表格與參考文獻",
            "香港繁体中文 16:9 Beamer 演示文稿，含数学公式、表格与参考文献",
        ),
    ),
    (
        "typst-zh-hk-document",
        (
            "Chinese Typst document (Hong Kong)",
            "Typst 中文文件（香港）",
            "Typst 中文文档（香港）",
        ),
        (
            "An 11 pt A4 Typst article in Hong Kong Traditional Chinese with a table and APA 7 references",
            "香港繁體中文 Typst A4 文章，含表格與 APA 7 參考文獻",
            "香港繁体中文 Typst A4 文章，含表格与 APA 7 参考文献",
        ),
    ),
    (
        "typst-zh-hk-report",
        (
            "Chinese Typst report (Hong Kong)",
            "Typst 中文報告／論文（香港）",
            "Typst 中文报告／论文（香港）",
        ),
        (
            "Thesis or long report in Typst and Hong Kong Traditional Chinese with a title page, abstract, contents, chapters and APA 7 references",
            "Typst 香港繁體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
            "Typst 香港繁体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
    (
        "zh-cn-document",
        (
            "Simple document (Simplified Chinese)",
            "中文文件（簡體）",
            "中文文档（简体）",
        ),
        (
            "An 11 pt A4 Simplified Chinese article (xeCJK, Noto Serif CJK SC) with 25 mm margins and APA 7 references",
            "簡體中文 A4 文章，已設定中文字型與 APA 7 參考文獻",
            "简体中文 A4 文章，已配置中文字体与 APA 7 参考文献",
        ),
    ),
    (
        "zh-cn-report-thesis",
        (
            "Report or thesis (Simplified Chinese)",
            "中文報告／論文（簡體）",
            "中文报告／论文（简体）",
        ),
        (
            "Simplified Chinese thesis or long report with a title page, abstract, contents, chapters and a bibliography",
            "簡體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
            "简体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
    (
        "zh-cn-slides",
        (
            "Slides (Beamer, Simplified Chinese)",
            "中文簡報（簡體）",
            "中文演示文稿（简体）",
        ),
        (
            "16:9 Beamer talk in Simplified Chinese with maths, a chart and code listings",
            "簡體中文 16:9 Beamer 簡報，含數學式、表格與參考文獻",
            "简体中文 16:9 Beamer 演示文稿，含数学公式、表格与参考文献",
        ),
    ),
    (
        "typst-zh-cn-document",
        (
            "Typst document (Simplified Chinese)",
            "Typst 中文文件（簡體）",
            "Typst 中文文档（简体）",
        ),
        (
            "An 11 pt A4 Simplified Chinese Typst article (Noto Serif SC) with a figure, maths and APA 7 references",
            "簡體中文 Typst A4 文章，含表格與 APA 7 參考文獻",
            "简体中文 Typst A4 文章，含表格与 APA 7 参考文献",
        ),
    ),
    (
        "typst-zh-cn-report",
        (
            "Typst report (Simplified Chinese)",
            "Typst 中文報告／論文（簡體）",
            "Typst 中文报告／论文（简体）",
        ),
        (
            "Simplified Chinese Typst thesis or long report with a title page, abstract, contents and bibliography",
            "Typst 簡體中文論文或報告，含封面、摘要、目錄、章節與參考文獻",
            "Typst 简体中文论文或报告，含封面、摘要、目录、章节与参考文献",
        ),
    ),
];

/// The gallery's sections: id, then the name.
const CATEGORIES: &[(&str, Text)] = &[
    ("all", ("All", "全部", "全部")),
    ("notes", ("Notes", "筆記", "笔记")),
    ("reports", ("Reports", "報告", "报告")),
    ("letters", ("Letters", "信函", "信函")),
    ("slides", ("Slides", "投影片", "幻灯片")),
    ("cv", ("CV", "履歷", "简历")),
    ("academic", ("Academic", "學術", "学术")),
];

/// The bundled templates' tags. Names (Typst, Beamer, ACL, APA 7…) have none.
const TAGS: &[Text] = &[
    ("Article", "文章", "文章"),
    ("Simple", "簡單", "简单"),
    ("Maths", "數學", "数学"),
    ("Notes", "筆記", "笔记"),
    ("Assignment", "作業", "作业"),
    ("Electronics", "電子學", "电子学"),
    ("Circuits", "電路", "电路"),
    ("Lab report", "實驗報告", "实验报告"),
    ("Programming", "程式設計", "编程"),
    ("Code", "程式碼", "代码"),
    ("Algorithms", "演算法", "算法"),
    ("Thesis", "學位論文", "学位论文"),
    ("Report", "報告", "报告"),
    ("Chapters", "章節", "章节"),
    ("Bibliography", "參考文獻", "参考文献"),
    ("Letter", "信函", "信函"),
    ("Cover letter", "求職信", "求职信"),
    ("Presentation", "簡報", "演示文稿"),
    ("Lecture", "講課", "讲课"),
    ("CV", "履歷", "简历"),
    ("Resume", "簡歷", "简历"),
    ("Academic", "學術", "学术"),
    ("Contents", "目錄", "目录"),
    ("Citations", "引用", "引用"),
    ("Slides", "投影片", "幻灯片"),
    ("NLP", "自然語言處理", "自然语言处理"),
    ("Computer Vision", "電腦視覺", "计算机视觉"),
    ("Machine Learning", "機器學習", "机器学习"),
    ("Preprint", "預印本", "预印本"),
    ("Chinese", "中文", "中文"),
];

/// The zh-TW words that Hong Kong writes another way, and its own; the rest are the same in both.
const HONG_KONG: &[(&str, &str)] = &[
    (
        "繁體中文 A4 文章，台灣標點、中文字型、APA 7 參考文獻",
        "繁體中文 A4 文章，台灣標點、中文字體、APA 7 參考文獻",
    ),
    (
        "簡體中文 A4 文章，已設定中文字型與 APA 7 參考文獻",
        "簡體中文 A4 文章，已設定中文字體與 APA 7 參考文獻",
    ),
];

/// The text's words in `locale` when `given` is still its en-AU ones; otherwise `given`.
fn pick<'a>(locale: Locale, (en, tw, cn): Text, given: &'a str) -> &'a str {
    if given != en {
        return given;
    }
    match locale {
        Locale::EnAu => given,
        Locale::ZhTw => tw,
        Locale::ZhHk => HONG_KONG.iter().find(|(t, _)| *t == tw).map_or(tw, |w| w.1),
        Locale::ZhCn => cn,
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
        .find(|(c, _)| *c == id)
        .map_or(label, |&(_, words)| pick(locale, words, label))
}

/// A template tag in `locale` (a name, or a tag the user added, stays as it is).
pub fn tag_label(locale: Locale, tag: &str) -> &str {
    TAGS.iter()
        .find(|(en, _, _)| *en == tag)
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

    /// content-10, from the 3.1 audit: each region's gallery in its own characters and words.
    #[test]
    fn the_gallery_uses_each_regions_words() {
        use crate::checks::{taiwan_word_in_hong_kong, taiwan_word_in_mainland};
        const TRADITIONAL: &str = "簡單檔數學筆電與圖獻報論覽長編號習題構應範講課體設計視覺機語處後並個頁間邊證詳實驗標輯執張則寫繪製錄聯經歷註參現環節區塊";
        const SIMPLIFIED: &str = "简单档数学笔电与图献报论览长编号习题构应范讲课体设计视觉机语处后并个页间边证详实验标辑执张则写绘制录联经历注参现环节区块";
        let only = |set: &str, other: &str| -> Vec<char> {
            set.chars().filter(|c| !other.contains(*c)).collect()
        };
        let traditional = only(TRADITIONAL, SIMPLIFIED);
        let simplified = only(SIMPLIFIED, TRADITIONAL);
        let m = manifest();
        let mut english: Vec<(String, [String; 3])> = Vec::new();
        let mut add = |en: &str, words: &dyn Fn(Locale) -> String| {
            let zh = [Locale::ZhTw, Locale::ZhHk, Locale::ZhCn].map(words);
            english.push((en.to_owned(), zh));
        };
        for t in m["templates"].as_array().into_iter().flatten() {
            let (id, label, description) =
                (text(t, "id"), text(t, "label"), text(t, "description"));
            add(label, &|l| template_label(l, id, label).to_owned());
            add(description, &|l| {
                template_description(l, id, description).to_owned()
            });
            for tag in t["tags"].as_array().into_iter().flatten() {
                let tag = tag.as_str().unwrap_or_default();
                add(tag, &|l| tag_label(l, tag).to_owned());
            }
        }
        for c in m["categories"].as_array().into_iter().flatten() {
            let (id, label) = (text(c, "id"), text(c, "label"));
            add(label, &|l| category_label(l, id, label).to_owned());
        }
        assert!(english.len() > 100, "the manifest's words");
        let mut wrong = Vec::new();
        for (en, [tw, hk, cn]) in &english {
            for zh in [tw, hk] {
                if zh.contains(&simplified[..]) {
                    wrong.push(format!("{en}: Simplified characters in {zh}"));
                }
            }
            if cn.contains(&traditional[..]) {
                wrong.push(format!("{en}: Traditional characters in {cn}"));
            }
            if let Some(word) = taiwan_word_in_hong_kong(hk) {
                wrong.push(format!("{en}: Taiwan's {word} in Hong Kong's {hk}"));
            }
            if let Some(word) = taiwan_word_in_mainland(cn) {
                wrong.push(format!("{en}: Taiwan's {word} in {cn}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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
