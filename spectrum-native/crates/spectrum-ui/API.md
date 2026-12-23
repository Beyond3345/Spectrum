# spectrum-ui API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-ui (the only crate besides theme that imports `gpui_kit::component`)

- Icons: `SpectrumIcon` (one variant per file of the 92 in `assets/icons/{ui,brands}`, `ALL`, `file()`, `path()`;
  a test checks it against the folder), `Icon::{Line, Lucide}` (`From` both; Lucide only where none of the 92 fits),
  `icon(impl Into<Icon>, size, colour)`. `Assets` serves the line icons at `icons/ui/<name>.svg` and
  `icons/brands/<name>.svg` (rust-embed; read from disk in debug) and every Lucide icon at `icons/<name>.svg`.
- `IconButton::pastel(id, impl Into<Icon>, ToolbarSlot, theme)` / `::plain(id, icon, theme)`; `.active .size .tooltip .on_click` (the tooltip is also its screen-reader name: always give one; xtask's `icon_only_controls_are_named` checks).
- `SplitButton::primary(id, label, theme)` (solid Calm Slate pill, white semibold label; `.compiling(bool)`
  turns a ring in place of play, `.on_click`, `.on_menu`); `prism_bar(theme)` for brand moments.
- `Segmented::new(id).item(label).icon_item(icon, name).selected(ix).on_select(|&ix, w, cx|)`; `sidebar_tabs(id, SidebarTab, theme, cx)` (names in the UI language; `sidebar_tab_name(tab, cx)`).
- `FileRow::new(id, name, glyph, tint).depth(n).folder(open).count(n).badge(label).active().selected().on_click()` (tree row with
  chevron; `badge`: a mono tag after the name, Blueprint 1's "Main"); `PalettePill::new(id, label).keys(Option<label>).on_click()` (header pill, 300 px giving way to 120); `key_tag(theme, keys)`; `panel(theme)` (16 px), `card(theme)` (12 px), `pane_bar(theme)`; `corners(radius, outside)`: the last child of a rounded box whose content can't round its own corners (a diff).
- `show_notice(window, cx, &UserNotice, Tone)` toast (also kept as the global `LastNotice`, for tests of what was said); `confirm(window, cx, title, message, ok, on_ok)` (red OK);
  `ask(..)` the same with the plain primary OK, for what loses nothing; `question(.., ok, danger, on_answer)` either, for a caller
  that waits: `on_answer(bool, window, cx)` hears Cancel and Escape too.
- `PaletteView::new(Vec<PaletteItem { label, detail, shortcut, icon: Option<(Icon, Hsla)> }>, PaletteText, window, cx)` → `PaletteEvent::{Confirmed(ix), Command(ix), Dismissed}`; `.listed()`; `.with_commands(items, text)` lets text starting
  with `>` find one of those instead (`Command(ix)`), as Quick Open does. `resizable::ResizablePanelEvent` (a split dragged).
  `fuzzy::rank(query, items, paths) -> Vec<FuzzyMatch { index, score, ranges }>` (nucleo, byte ranges).
- `shortcut_label(action, contexts, window)`, `IconName` (Lucide),
  `TitleBar`, `titlebar_options(title)`, `TITLE_BAR_HEIGHT`, `title_bar_row()` (a TitleBar's one child: its parts give way in a
  narrow window instead of clipping; the kit's bar never shrinks); re-exports `input::{Input, InputState, InputEvent}`, `color_picker::{ColorPicker, ColorPickerState, ColorPickerEvent}`,
  `menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem, menu_icon(SpectrumIcon)}`, `slider::{Slider, SliderState,
  SliderEvent, SliderValue}`, `resizable::{h_resizable (no resting hairline), resizable_panel, ResizableState}`.
- Session 11e, menus without a mouse: `menu::MenuButton::new(id, trigger).label(name).anchor(Anchor).max_height(h)` with
  `.item(MenuItem::new(label).checked(on).disabled(bool).icon(Icon).swatch(Hsla).destructive().key(char).on_click(|window, cx|))` (`key`: typed while open, chooses it; shown at the right),
  `.items(…).separator().heading(text)` (`MenuEntry`). Up/Down move the highlight over the selectable rows (wrapping,
  separators, headings and disabled items skipped), Home/End jump to the ends, Enter/Space chooses, Escape closes and
  restores focus. `MenuNav`/`MenuKey`/`MenuRow`/`MenuStep` are the tested keyboard model behind it. `pick_menu` and
  `choice_menu` use it; `menu_button`/`icon_menu_button` keep the kit's `PopupMenu` for submenus and element items.
- Keyboard (B-200): `KeyButton::key_button(theme)` on a box with `on_click` makes it a Tab stop that Enter and Space press, with a ring
  only while the keys are in use; a click leaves the focus where it was. `PillButton`, `IconButton`, `SplitButton`, `Segmented` and
  `PalettePill` have it. An open `sheet` takes the focus, keeps Tab inside and gives the focus back when it closes.
- Session 1d: `sheet(id, theme, width, title, on_dismiss, body)` (dimmed backdrop + 16 px panel) with `sheet_actions(buttons)`;
  `PillButton::{primary (Calm Slate), secondary, danger}(id, label).icon().disabled().on_click()`; `menu_button(id, trigger,
  |menu, window, cx| menu)` (a quiet button opening a menu); `spectrum_mark(theme, size)` (the header mark: the user's
  squircle and page, pastel bars; mono in Simple); `pastel(theme, ToolbarSlot)` (full hue in both styles, for what the user
  picked); `folder_symbol(name, size, colour)` (`icons/symbols/<name>.svg`, Fluent UI, MIT); `dot`, `more_dots`, `tip(text)`;
  `IconLabel` (on any `StatefulInteractiveElement`): `.icon_label(label)` names an icon-only control for screen readers
  (role Button + `aria_label`) and shows `label` as its tooltip; `.aria_button(label)` names it when it has its own tooltip.
- Session 11a, Settings' rows: `setting_row(theme, label, help, found, control)` (label over help, control right, hairline; `found`
  tints it for a search), `setting_heading`, `toggle(id, on, label, f)` (the kit's switch), `choice_menu(id, theme, options, selected, f)`,
  `pick_menu(id, theme, label, options, selected, f)`, `field_box(theme, width)`, `fit_hint(&state, hint)` (the `on_prepaint` of a field's box: its placeholder ends in an ellipsis when it doesn't fit), `status_chip(theme, ok, text)`.
- Session 11c: `show_undo(window, cx, message, on_undo)` (a toast with Undo; hides itself), 11g-3 `show_action(window, cx, message, label, f)` (any one action, e.g. Name it); `Segmented::fill()`, `.count(ix, n)`
  (a number after a choice's label: the To-dos tab's badge, Open/Done/All, the PDF's Notes).
- fin-d: `popover_button(id, label, trigger, open, focus, on_open_change, content)`: a quiet button opening a card of
  any content below it, right-aligned (the kit's `Popover`, controlled; `focus` takes focus as it opens): History's search.
- i18n-core, the UI's language: `locale(cx) -> Locale` (a GPUI global; en-AU until set), `tr(cx, key) -> &'static str`,
  `tr_fill(cx, key, &[("name", &value)]) -> String`, `set_locale(locale, cx) -> bool` (the global, the kit's own words, the UI
  font through spectrum-theme, every window redrawn; false when unchanged). Re-exports `i18n` (spectrum-i18n), `Locale`,
  `Message`. The widgets' own words are `i18n::ui` (Cancel, Undo, Esc to close, Choose…, "{name} options"); `choice_menu`
  draws its "Choose…" when rendered. One-line controls (`PillButton`, `SplitButton`, `Segmented`'s choices, `key_tag`,
  `status_chip`) never wrap (Chinese breaks between any two characters); `PalettePill` never outgrows its parent.
- `PANEL_CORNER`: the radius for what fills a `panel`'s top or bottom. GPUI's `overflow_hidden` cuts to a square, so a filled child rounds its own corners; `pane_bar` does at the top.
