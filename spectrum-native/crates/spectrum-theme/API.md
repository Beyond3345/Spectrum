# spectrum-theme API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-theme

- `init(cx)` — call instead of `gpui_kit::init`; sets fonts first (skips a 120 ms font scan).
- `first_frame_fonts()` — Projects Home's UI and mono families, for `TextSystem::prewarm_fonts` on a spare thread.
- `SpectrumTheme::apply(ThemeMode, ColourStyle, cx)` — installs the global and syncs the kit theme.
- `SpectrumTheme::with_reduce_transparency(bool)` resolves translucent chrome against the theme backgrounds.
  `SpectrumTheme::set_reduce_transparency(bool, cx)` updates the global and kit. Appearance changes carry it over.
- `SpectrumTheme` derefs to `Colours` (plan tokens: `bg_canvas`, `bg_app`, `bg_panel`, `bg_subtle`,
  `bg_hover`, `bg_selected`, `bg_code`, `bg_code_border`, `text`, `text_secondary`, `text_tertiary`,
  `border`, `border_strong`, `accent`, `accent_soft`, `red/orange/amber/green/teal/purple/magenta`
  + `_soft`, `eff_off..eff_max`). Field `accent_muted` (Compile's Calm Slate fill). Methods:
  `area(AreaHue) -> AreaColour { text, band, soft }` (full strength: brand moments only),
  calm workspace chrome `toolbar(ToolbarSlot)` / `sidebar_tab(SidebarTab)` / `tools_tab(ToolsTab)
  -> Calm { fg (icon), text (label, 4.5:1), hover, active (12% tint) }` (neutral in Simple style),
  `scope_bar_color(level)`, `prism() -> [Hsla; 6]` (brand only), `syntax_comment()`, `is_dark()`,
  `green_text()` / `amber_text()` / `red_text()` (status words; the tokens `green` / `amber` / `red` are for icons, dots and fills, too faint for small text in light).
  `words(colour, soft)`: `colour` made dark (or light) enough for words on a tint `soft` of it, 4.5:1.
- Editor themes: `EDITOR_THEMES: &[EditorTheme { id, name, dark, colours: [u32; 12] }]`: the new Spectrum Light / Dark
  (defaults), 2.8's Spectrum pair as `spectrum-light-classic` / `spectrum-dark-classic`, then 2.8.1's other 26 in its order
  (30 in all). `EditorTheme::ROLES` = `(2.8 key, label)` in table order (bg, fg, gutter, activeLine, selection, cursor,
  command, comment, bracket, math, arg, env); `EditorTheme::get(id)`, `default_for(dark)`, `for_mode(id, dark)` (2.8's
  `themeFor`: unknown or other-mode id → the mode's default), `.colours() -> EditorColours` (`scope_bar(level)`).
- Picker: `EditorPrefs { light, dark, overrides: [[Option<u32>; 12]; 2], font: EditorFont }` (2.8's `editorThemeLight`,
  `editorThemeDark`, `editorColours`); `set_override(dark, key, "#rrggbb[aa]")` drops bad keys/colours, `theme(dark)`,
  `colours(dark)` (2.8's `chosenColours`). `parse_hex`. `SpectrumTheme::editor() -> EditorColours` (the chosen theme for
  this appearance with overrides), `editor_theme()`, `editor_prefs()`, `SpectrumTheme::set_editor_prefs(prefs, cx)`
  (redraws windows; `apply` keeps the prefs across appearance changes).
- Fonts: `EditorFont { id, custom_name, size }` (`editorFont`, `editorFontCustom`, `editorFontSize`): `family()` (2.8's
  `editorFontFamily`), `font()` (falls back to the plan's mono), `size()` (clamped 8–32). `EDITOR_FONTS` `(id, label,
  family)` per platform; the four bundled (JetBrains Mono, Fira Code, IBM Plex Mono, Source Code Pro; `assets/fonts/`, OFL)
  are registered by `init`. `editor_font_family()` is the plan's mono for code outside the editor (logs).
  `cursor_blink_interval(cx)` (the kit's setting).
- `AreaHue` (12, `ALL`, `colours()`), `ToolbarSlot` (10), `SidebarTab` (3: Files, Research, To-dos),
  `ToolsTab` (4: Logs, Review, Versions, GitHub) — each with `ALL`, `name()`, `colours()` (the
  plan's pastels, tested against the plan HTML), `COMPILE`, `ThemeMode` {Light, Dark, System},
  `ColourStyle` {Spectrum, Simple}, `PRISM`, (scope bars: `EditorColours::scope_bar`), `RADIUS_PANEL/CARD/CONTROL`, `SIDEBAR_WIDTH`.
- Accent (11a): `Accent::{CalmSlate, Colour(rgb)}` (`from_setting(value, custom)`), `ACCENTS` (2.8's values and colours; "system" is
  Calm Slate, the plan's own tokens, since GPUI can't read the system accent), `SpectrumTheme::set_accent(accent, cx)` (Compile's fill and
  label, focus ring, selection; `apply` keeps it), `accent_choice()`. `accent` is made darker or lighter until it reads as words at 4.5:1;
  `accent_muted` is the colour as chosen. `ink_on(fill)`: white or near-black, whichever reads better on `fill`.
- To-dos (11c): `TODO_HUES` (11 calm `(light, dark)` pairs in 2.8's wheel order, Red … Purple), `SpectrumTheme::todo_hue(ix)`
  (the dot and group colour, the same in both colour styles), `todo_wash(ix)` (the editor's highlight).
- i18n-core: `ui_font_family(Locale) -> &'static str`, the one place a locale picks the UI face (en-AU: the plan's
  `--font-ui`; zh-TW: PingFang TC on macOS, Microsoft JhengHei UI on Windows). `SpectrumTheme::set_locale(locale, cx)`
  puts it on the kit's `font_family` and redraws (appearance changes keep it); `ui_font()`. `first_frame_fonts(locale)`.
