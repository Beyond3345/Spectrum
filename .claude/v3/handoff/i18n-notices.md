# i18n-notices handoff

Branch `i18n-notices`. Brief: `.claude/v3/briefs/brief_i18n-notices.md` (main checkout).

## How it works
- Libraries word notices through `spectrum_core::{notice_text, notice_fill}` in the UI's locale, which
  `spectrum_ui::set_locale` passes on with `set_notice_locale` (eb5f344e). Display impls stay English
  for the logs; user copy comes from `notice()` or a `words()` method beside Display.
- Keys: spectrum-core's in `spectrum-i18n/src/notices.rs`; one module per other library
  (`notices::{compile, checkers, references, git, keymap, ai}`).
- Tables are generated from a spec (`Key | doc | en | zh`) by a throwaway script; edit the .rs files
  directly from now on.

## Done
- spectrum-core: `CoreError::notice()` + `words()`, every `Refused` (projects, open file, refs, to-dos,
  cloud copy), keychain errors, update errors (`UpdateError`/`DownloadError`/`ManifestError`/
  `InstallError::words()`), `SearchError::words()`, `NameProblem::message()`, `universe::licence_note()`
  (was `LICENCE_NOTE`). App call sites switched: update.rs, update/flow.rs, workspace/text_search.rs,
  home/universe.rs.
- spectrum-compile: `CompileError::notice()`, engine `DownloadError::notice()/words()`, runner failures
  (main file, build folder, Typst, pandoc, no engine, stopped/timed out), the live status line, system
  check rows, the sandbox/shell-escape notes and other `[spectrum]` log notes, Markdown diagnostics.
  Left English: the Markdown missing-glyph diagnostic (built from pieces), sandbox-apply and PDF-copy
  warnings, engine output itself.

## To do (in order)
checkers (+ language names), references (Zotero status, Test connection), GitError +
GitHub sync note, keymap clash messages, spectrum-ai errors (not `agents::words`), provider preset
notes and regions. Then merge main, scoped checks, report.

## Terms chosen beyond the glossary
壓縮檔 (archive), 鑰匙圈 (keychain), 代理伺服器 (proxy), 範本 (template), 參照 (file references),
總和檢查碼 (checksum), 發行頁面 (release page), 沙盒 (sandbox), 建置資料夾 (build folder),
前置資料 (front matter), 第 N 遍 (TeX pass); language names as macOS zh-TW (英文（澳洲）…);
文獻庫 (Zotero library), 收藏集 (collection), 引用選擇器 (citation picker); 存放庫 (repository, as the research area), 拉取/推送/提交,
子模組 (submodule), 符號連結 (symbolic link).
