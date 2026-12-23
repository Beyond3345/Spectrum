# spectrum-i18n API

The UI's languages; no GPUI. Terms, style and how to add a string: `GLOSSARY.md`.

- `UiLanguage { Auto, EnAu, ZhTw, ZhHk, ZhCn }` (serde `"auto"`, `"en-AU"`, `"zh-TW"`, `"zh-HK"`, `"zh-CN"`; settings'
  `uiLanguage`), `ALL`, `resolve(system: impl FnOnce() -> Vec<String>) -> Locale` (Auto asks
  `system` only then).
- `Locale { EnAu, ZhTw, ZhHk, ZhCn }`: `ALL`, `fallback()` (`ZhHk` → `ZhTw` → `EnAu`, `ZhCn` → `EnAu`; a regional variant
  supplies only its overrides), `tag()`, `native_name()` (the language's own name), `file_suffix()`
  (`""`, `"-zh-tw"`, `"-zh-hk"`, `"-zh-cn"`), `from_tag("zh-Hant-HK")` (`None` for one Spectrum hasn't),
  `from_system(&tags)` (the first tag Spectrum has, else en-AU: `zh-HK` / `zh-MO` / `yue` → `ZhHk`,
  `zh-TW` / `zh-Hant` → `ZhTw`; `zh-Hans`, `zh-CN` and plain `zh` → `ZhCn`).
- `system_languages() -> Vec<String>`: macOS `NSLocale.preferredLanguages`, Windows
  `GetUserPreferredUILanguages`, most preferred first.
- `Message` (an area's key): `ALL`, `entry(locale) -> Option<&str>`, `text(locale) -> &'static str`
  (own table, then fallbacks), `fill(locale, &[("name", &value)]) -> String`. `fill(template, args)`,
  `placeholders(text)`.
- Areas, each `pub mod <area>` with `Key` and its own `en_au.rs` / `zh_tw.rs`: `ui` (spectrum-ui),
  `shell` (menus, Home, title bar, tabs, sidebar, palette, context menus, updates, toasts), `settings`,
  `editor`, `pdf`, `agents`, `research` (Research, References, Insights, To-dos, Checkpoints/Versions,
  Insert, GitHub/Git, Review, Convert, Jyutping), `diagram`, `setup` (spectrum-win-setup), `notices`
  (`UserNotice` words from the libraries). The crate-private `area!` macro declares a `Key`, wires its
  tables and gives it coverage, placeholder and Chinese style tests, and refuses Taiwan words in zh-HK and zh-CN.
- In views use `spectrum_ui::{tr, tr_fill, locale}`; `spectrum_ui::i18n` re-exports this crate.
