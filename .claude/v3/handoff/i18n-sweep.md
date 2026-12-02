# i18n final sweep (zh-TW)

Branch worktree-agent-a05a9aa667d87bf48, from main 51764104.

Done:
- Syntax-check sheet (shell `Syntax*`) and its messages (editor `Syntax*`; `latex_problems` and
  `document_problems` take a `Locale`).
- Compile menu, Trust sheet, compile/export/Biber notices, the chapter bar (shell `Cm*`).
- Home's convert item uses `convert::target_label`; `target_for` returns only the `Target`.
- Settings › GitHub sync note: `Followed.shared: Option<bool>`, words in settings `SyncedUpToDate`/`SyncNotShared`.
- Insert menu items: `InsertItem.label` is a `research::Key` (`Insert*`).
- Outline floats: `Figure: x` / `Figure 1: x` worded in the sidebar (shell `Outline*`); the data stays English for Insights.
- Gallery card descriptions: line clamp 2 with ellipsis, 16 px lines.
- Markdown preview empty/Mermaid words (editor `Md*`), PDF jump miss (pdf `LineNotInPdf`), Zotero add notice.
- Item 2 (PDF note / to-do prompts) was already done.

Listed, not fixed: see the report.
