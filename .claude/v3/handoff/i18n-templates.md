# i18n-templates handoff

Branch `worktree-agent-a5537f16a6405fd61` (from main 5a4deb65).

Done:
- Five Traditional Chinese starters in `templates/`: `zh-tw-document`, `zh-tw-report-thesis`, `zh-tw-slides`
  (XeLaTeX + xeCJK, `\IfFontExistsTF` PingFang TC → Microsoft JhengHei → Noto Serif CJK TC → Noto Sans CJK TC,
  `\RequireXeTeX`, 第一章 chapters via titlesec/titletoc, 目錄／圖目錄／表目錄／摘要／參考文獻, cleveref names 圖／表／式),
  `typst-zh-tw-document`, `typst-zh-tw-report` (lang zh, region TW, font Libertinus Serif + bundled Noto Serif TC).
  Each .bib has 教育部 (2008) as the Chinese-language entry. Manifest entries featured, before the venues; one new tag, Chinese.
- Gallery: `in_language_first` in `spectrum-app/src/home/gallery.rs` sorts ids holding the locale's tag first (stable).
- Tests: `tests/templates.rs` covers the new ones (zh house-style branch, display-width comment columns, tofu check on
  `Missing character`, bundled CJK fonts on Typst's font path); gallery unit test for the order.

Decision to report: Typst lists only the bundled Noto Serif TC, not PingFang/JhengHei: Typst warns on every compile for
each listed family the computer lacks. Typst's zh-TW CSL renders "2nd edition" as "2nd 本", so the Typst report cites Knuth.

Left: merge main, add zh-TW entries in `spectrum-i18n/src/shell/templates.rs`, gallery snapshots in zh-TW, report.
