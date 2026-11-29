# spectrum-theme API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-theme

- `init(cx)` — call instead of `gpui_kit::init`; sets fonts first (skips a 120 ms font scan).
- `SpectrumTheme::apply(ThemeMode, ColourStyle, cx)` — installs the global and syncs the kit theme.
- `SpectrumTheme` derefs to `Colours` (plan tokens: `bg_canvas`, `bg_app`, `bg_panel`, `bg_subtle`,
  `bg_hover`, `bg_selected`, `bg_code`, `bg_code_border`, `text`, `text_secondary`, `text_tertiary`,
  `border`, `border_strong`, `accent`, `accent_soft`, `red/orange/amber/green/teal/purple/magenta`
  + `_soft`, `eff_off..eff_max`). Field `accent_muted` (Compile's Calm Slate fill). Methods:
  `area(AreaHue) -> AreaColour { text, band, soft }` (full strength: brand moments only),
  calm workspace chrome `toolbar(ToolbarSlot)` / `sidebar_tab(SidebarTab)` / `tools_tab(ToolsTab)
  -> Calm { fg (icon), text (label, 4.5:1), hover, active (12% tint) }` (neutral in Simple style),
  `scope_bar_color(level)`, `prism() -> [Hsla; 6]` (brand only), `syntax_comment()`, `is_dark()`.
- Editor themes: `EDITOR_THEMES: &[EditorTheme { id, name, dark, colours: [u32; 12] }]` in 2.8's order (background,
  foreground, gutter, active_line, selection, cursor, command, comment, bracket, math, argument, environment; `ROLES`
  names them), `EditorTheme::get(id)`, `default_for(dark)`, `.colours() -> EditorColours`; `SpectrumTheme::editor()`
  (Spectrum Light / Dark until 2e adds the picker). `editor_font_family()`, `cursor_blink_interval(cx)` (the kit's setting).
- `AreaHue` (12, `ALL`, `colours()`), `ToolbarSlot` (10), `SidebarTab` (3: Files, Research, To-dos),
  `ToolsTab` (4: Logs, Review, Versions, GitHub) — each with `ALL`, `name()`, `colours()` (the
  plan's pastels, tested against the plan HTML), `COMPILE`, `ThemeMode` {Light, Dark, System},
  `ColourStyle` {Spectrum, Simple}, `PRISM`, (scope bars: `EditorColours::scope_bar`), `RADIUS_PANEL/CARD/CONTROL`, `SIDEBAR_WIDTH`.
