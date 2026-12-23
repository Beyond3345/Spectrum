//! Spectrum palette, light and dark tokens, typography.
//!
//! Colours come from the plan's design (`docs/gpui-rewrite-plan.html`). Read them through
//! `cx.global::<SpectrumTheme>()`; no other crate holds a hex value.

mod accent;
mod editor;
mod kit;
mod palette;
mod tokens;

pub use accent::{ACCENTS, Accent, ink_on};
pub use editor::{
    DEFAULT_FONT_SIZE, EDITOR_FONTS, EDITOR_THEMES, EditorColours, EditorFont, EditorPrefs,
    EditorTheme, cursor_blink_interval, editor_font_family, parse_hex,
};
pub use kit::{first_frame_fonts, init, register_zh_hk_fonts, ui_font_family};

use gpui_kit::{App, Global, Hsla, WindowAppearance, rgb, rgba};
use std::ops::Deref;

pub use palette::{
    AreaColours, AreaHue, COMPILE, COMPILE_LABEL, PRISM, SidebarTab, TODO_HUES, ToolbarSlot,
    ToolsTab,
};
pub use tokens::{
    Colours, RADIUS_CARD, RADIUS_CONTROL, RADIUS_PANEL, SIDEBAR_WIDTH, SYNTAX_COMMENT, Tokens,
};

/// The appearance the user picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

/// Spectrum colours every area; Simple keeps the chrome neutral (scope bars and
/// error/warning colours stay).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColourStyle {
    #[default]
    Spectrum,
    Simple,
}

/// An area's colours for the current theme. Full strength: for brand moments (Home, About, the
/// theme preview), not the workspace chrome, which uses [`Calm`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AreaColour {
    /// Icons and text in this area's hue (neutral in Simple style).
    pub text: Hsla,
    /// The saturated band or chip swatch.
    pub band: Hsla,
    /// The 16% tint behind an active pill.
    pub soft: Hsla,
}

/// A workspace control's calm pastel colours (the plan's writing-first palette): nothing behind it
/// at rest, a faint tint under the pointer, a 12% tint when on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calm {
    /// Icon colour: the plan's pastel (3:1 or better on every surface it sits on).
    pub fg: Hsla,
    /// Label colour: the pastel, deepened a quarter of the way toward `text` in the light theme so
    /// 12 px labels reach 4.5:1 (the plan's light pastels alone give 3.1–4.5).
    pub text: Hsla,
    /// Background under the pointer.
    pub hover: Hsla,
    /// Background of the on or open control (and the open file's row).
    pub active: Hsla,
}

/// The app-wide theme. Derefs to its [`Colours`], so `theme.bg_panel` reads a token.
#[derive(Debug, Clone)]
pub struct SpectrumTheme {
    pub mode: ThemeMode,
    pub style: ColourStyle,
    /// The Compile button's solid fill, Calm Slate Mono.
    pub accent_muted: Hsla,
    /// The label on `accent_muted`: white in light, `#f4f7fb` in dark.
    pub accent_muted_label: Hsla,
    dark: bool,
    reduce_transparency: bool,
    colours: Colours,
    editor_prefs: EditorPrefs,
    accent: Accent,
    /// The kit's UI family, from the locale ([`kit::ui_font_family`]).
    ui_font: &'static str,
}

impl Global for SpectrumTheme {}

impl Deref for SpectrumTheme {
    type Target = Colours;
    fn deref(&self) -> &Colours {
        &self.colours
    }
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn tint(colour: Hsla, alpha: f32) -> Hsla {
    Hsla { a: alpha, ..colour }
}

/// Green, amber and red for words (light, dark), deepened and lightened from the plan's tokens.
const GREEN_TEXT: (u32, u32) = (0x1a_6b2c, 0x58_dc9c);
const AMBER_TEXT: (u32, u32) = (0x7a_5000, 0xef_bd68);
const RED_TEXT: (u32, u32) = (0xa6_1e3b, 0xff_aab2);

/// The plan's "12% tinted background when active"; hover sits a little under it.
const CALM_ACTIVE: f32 = 0.12;
const CALM_HOVER: f32 = 0.07;

impl SpectrumTheme {
    /// A theme for `mode`, resolving System against `appearance`.
    pub fn new(mode: ThemeMode, style: ColourStyle, appearance: WindowAppearance) -> Self {
        let dark = match mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => {
                matches!(
                    appearance,
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                )
            }
        };
        let tokens = if dark { &Tokens::DARK } else { &Tokens::LIGHT };
        Self {
            mode,
            style,
            accent_muted: hex(if dark { COMPILE.1 } else { COMPILE.0 }),
            accent_muted_label: hex(if dark {
                COMPILE_LABEL.1
            } else {
                COMPILE_LABEL.0
            }),
            dark,
            reduce_transparency: false,
            colours: tokens.into(),
            editor_prefs: EditorPrefs::default(),
            accent: Accent::CalmSlate,
            ui_font: kit::FONTS.0,
        }
    }

    /// Installs (or replaces) the global theme and pushes it into the component kit.
    /// Call again when the user changes appearance or the system appearance changes.
    /// The editor's choices ([`EditorPrefs`]) carry over.
    pub fn apply(mode: ThemeMode, style: ColourStyle, cx: &mut App) {
        let mut theme = Self::new(mode, style, cx.window_appearance());
        if let Some(old) = cx.try_global::<Self>() {
            theme.editor_prefs = old.editor_prefs.clone();
            theme.ui_font = old.ui_font;
            theme = theme.with_reduce_transparency(old.reduce_transparency);
            theme.recolour(old.accent);
        }
        kit::sync(&theme, cx);
        cx.set_global(theme);
    }

    /// Draws the UI in `locale`'s family ([`ui_font_family`]) in every window. Appearance changes
    /// keep it.
    pub fn set_locale(locale: spectrum_i18n::Locale, cx: &mut App) {
        let family = ui_font_family(locale);
        let theme = cx.global::<Self>();
        if theme.ui_font != family {
            let mut theme = theme.clone();
            theme.ui_font = family;
            kit::sync(&theme, cx);
            cx.set_global(theme);
            cx.refresh_windows();
        }
    }

    /// The UI's family now (the kit's `font_family`).
    pub fn ui_font(&self) -> &'static str {
        self.ui_font
    }

    /// Resolves translucent chrome against the plan’s opaque backgrounds.
    #[must_use]
    pub fn with_reduce_transparency(mut self, reduce: bool) -> Self {
        if self.reduce_transparency != reduce {
            self.reduce_transparency = reduce;
            let tokens = if self.dark {
                &Tokens::DARK
            } else {
                &Tokens::LIGHT
            };
            self.colours = tokens.into();
            self.recolour(self.accent);
            if reduce {
                self.colours.make_opaque();
            }
        }
        self
    }

    /// Applies the platform preference while keeping the theme, style and editor choices.
    pub fn set_reduce_transparency(reduce: bool, cx: &mut App) {
        let theme = cx.global::<Self>();
        if theme.reduce_transparency != reduce {
            let theme = theme.clone().with_reduce_transparency(reduce);
            kit::sync(&theme, cx);
            cx.set_global(theme);
            cx.refresh_windows();
        }
    }

    fn surface_fill(&self, colour: Hsla) -> Hsla {
        if self.reduce_transparency {
            self.bg_panel.blend(colour)
        } else {
            colour
        }
    }

    pub fn is_dark(&self) -> bool {
        self.dark
    }

    /// Green for words. The `green` token is for icons, dots and fills: as small text on its own soft fill it is
    /// under 4.5:1.
    pub fn green_text(&self) -> Hsla {
        self.pick(GREEN_TEXT)
    }

    /// Amber for words, as [`Self::green_text`].
    pub fn amber_text(&self) -> Hsla {
        self.pick(AMBER_TEXT)
    }

    /// Red for words, as [`Self::green_text`].
    pub fn red_text(&self) -> Hsla {
        self.pick(RED_TEXT)
    }

    fn pick(&self, (light, dark): (u32, u32)) -> Hsla {
        hex(if self.dark { dark } else { light })
    }

    pub fn area(&self, area: AreaHue) -> AreaColour {
        let c = area.colours();
        let hue = self.pick((c.light, c.dark));
        let text = match self.style {
            ColourStyle::Spectrum => hue,
            ColourStyle::Simple => self.text_secondary,
        };
        AreaColour {
            text,
            band: hex(c.band),
            soft: self.surface_fill(tint(hue, 0.16)),
        }
    }

    /// A pastel `(light, dark)` pair as calm colours; plain neutral chrome in Simple style.
    fn calm(&self, colours: (u32, u32)) -> Calm {
        match self.style {
            ColourStyle::Spectrum => {
                let fg = self.pick(colours);
                Calm {
                    fg,
                    text: if self.dark {
                        fg
                    } else {
                        fg.blend(tint(self.text, 0.25))
                    },
                    hover: self.surface_fill(tint(fg, CALM_HOVER)),
                    active: self.surface_fill(tint(fg, CALM_ACTIVE)),
                }
            }
            ColourStyle::Simple => Calm {
                fg: self.text_secondary,
                text: self.text_secondary,
                hover: self.bg_hover,
                active: self.bg_selected,
            },
        }
    }

    /// An editor toolbar button's pastel colours.
    pub fn toolbar(&self, slot: ToolbarSlot) -> Calm {
        self.calm(slot.colours())
    }

    /// A to-do's or group's colour: its place on the wheel in the calm pastels (wraps), the same in both colour
    /// styles because here colour is what ties a highlight to its row.
    pub fn todo_hue(&self, ix: usize) -> Hsla {
        self.pick(palette::TODO_HUES[ix % palette::TODO_HUES.len()])
    }

    /// A to-do's highlight in the editor: its colour over the page, soft enough for any editor theme's text.
    pub fn todo_wash(&self, ix: usize) -> Hsla {
        tint(self.todo_hue(ix), if self.dark { 0.24 } else { 0.26 })
    }

    /// A sidebar tab's pastel colours: its label, and the tint behind the open file's row.
    pub fn sidebar_tab(&self, tab: SidebarTab) -> Calm {
        self.calm(tab.colours())
    }

    /// A Tools panel tab's pastel colours. Error and warning badges stay `red` / `amber`.
    pub fn tools_tab(&self, tab: ToolsTab) -> Calm {
        self.calm(tab.colours())
    }

    /// The scope gutter bar for nesting `level`, from the active editor theme's own syntax colours
    /// (see [`EditorColours::scope_bar`]); bars keep their hue in Simple style too.
    pub fn scope_bar_color(&self, level: usize) -> Hsla {
        self.editor().scope_bar(level)
    }

    /// The six prism stops, left to right. Brand moments only.
    pub fn prism(&self) -> [Hsla; 6] {
        PRISM.map(hex)
    }

    pub fn syntax_comment(&self) -> Hsla {
        let (light, dark) = SYNTAX_COMMENT;
        rgba(if self.dark { dark } else { light }).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accent::contrast;

    #[test]
    fn system_follows_appearance() {
        let theme = |a| SpectrumTheme::new(ThemeMode::System, ColourStyle::Spectrum, a);
        assert!(theme(WindowAppearance::VibrantDark).is_dark());
        assert!(!theme(WindowAppearance::Light).is_dark());
        assert!(
            SpectrumTheme::new(
                ThemeMode::Dark,
                ColourStyle::Spectrum,
                WindowAppearance::Light
            )
            .is_dark()
        );
    }

    #[test]
    fn reduced_transparency_resolves_every_surface_and_calm_state() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            for style in [ColourStyle::Spectrum, ColourStyle::Simple] {
                let original = SpectrumTheme::new(mode, style, WindowAppearance::Light);
                let solid = original.clone().with_reduce_transparency(true);
                for fill in [
                    solid.bg_canvas,
                    solid.bg_app,
                    solid.bg_panel,
                    solid.bg_subtle,
                    solid.bg_code,
                ] {
                    assert_eq!(fill.a, 1.0);
                }
                for (base, tint, fill) in [
                    (original.bg_panel, original.bg_hover, solid.bg_hover),
                    (original.bg_panel, original.bg_selected, solid.bg_selected),
                    (
                        original.bg_panel,
                        original.bg_code_border,
                        solid.bg_code_border,
                    ),
                    (original.bg_app, original.border, solid.border),
                    (original.bg_app, original.border_strong, solid.border_strong),
                    (original.bg_panel, original.accent_soft, solid.accent_soft),
                    (original.bg_panel, original.red_soft, solid.red_soft),
                    (original.bg_panel, original.orange_soft, solid.orange_soft),
                    (original.bg_panel, original.amber_soft, solid.amber_soft),
                    (original.bg_panel, original.green_soft, solid.green_soft),
                    (original.bg_panel, original.teal_soft, solid.teal_soft),
                    (original.bg_panel, original.purple_soft, solid.purple_soft),
                    (original.bg_panel, original.magenta_soft, solid.magenta_soft),
                ] {
                    assert_eq!(fill.a, 1.0);
                    assert_eq!(fill, base.blend(tint));
                    assert!(contrast(base, fill, base) > 1.01);
                }
                assert_ne!(solid.border, solid.border_strong);
                let calms = ToolbarSlot::ALL
                    .map(|slot| solid.toolbar(slot))
                    .into_iter()
                    .chain(SidebarTab::ALL.map(|tab| solid.sidebar_tab(tab)))
                    .chain(ToolsTab::ALL.map(|tab| solid.tools_tab(tab)));
                for calm in calms {
                    for fill in [calm.hover, calm.active] {
                        assert_eq!(fill.a, 1.0);
                        assert!(contrast(solid.bg_panel, fill, solid.bg_panel) > 1.01);
                    }
                    assert_ne!(calm.hover, calm.active);
                }
                assert_eq!(*solid.with_reduce_transparency(false), *original);
            }
        }
    }

    #[test]
    fn changing_accent_keeps_its_soft_fill_opaque() {
        for mut theme in both().map(|theme| theme.with_reduce_transparency(true)) {
            let original = theme.accent_soft;
            let accent = Accent::from_setting("yellow", "");
            theme.recolour(accent);
            assert_eq!(theme.accent_soft.a, 1.0);
            assert_ne!(theme.accent_soft, original);
            theme = theme.with_reduce_transparency(false);
            assert!(theme.accent_soft.a < 1.0);
            assert_eq!(theme.accent_choice(), accent);
        }
    }

    fn both() -> [SpectrumTheme; 2] {
        [ThemeMode::Light, ThemeMode::Dark]
            .map(|m| SpectrumTheme::new(m, ColourStyle::Spectrum, WindowAppearance::Light))
    }

    /// The worst contrast of `calm`'s colour on the pane bar and panel, at rest and when on.
    fn worst(theme: &SpectrumTheme, calm: Calm, fg: Hsla) -> f32 {
        let none = tint(calm.fg, 0.);
        [none, calm.hover, calm.active]
            .into_iter()
            .flat_map(|bg| [theme.bg_subtle, theme.bg_panel].map(|base| contrast(fg, bg, base)))
            .fold(f32::MAX, f32::min)
    }

    /// Toolbar and Tools-tab icons are 3:1 wherever they sit (WCAG 1.4.11).
    #[test]
    fn pastel_icons_meet_3_to_1() {
        for theme in both() {
            for slot in ToolbarSlot::ALL {
                let calm = theme.toolbar(slot);
                let ratio = worst(&theme, calm, calm.fg);
                assert!(ratio >= 3.0, "{slot:?} dark={} {ratio:.2}", theme.dark);
            }
            for tab in ToolsTab::ALL {
                let calm = theme.tools_tab(tab);
                let ratio = worst(&theme, calm, calm.fg);
                assert!(ratio >= 3.0, "{tab:?} dark={} {ratio:.2}", theme.dark);
            }
        }
    }

    /// Status words in green, amber and red: 4.5:1 plain and on their soft fill, over every surface
    /// they sit on, at rest, under the pointer and in a chosen row.
    #[test]
    fn green_amber_and_red_words_meet_4_5_to_1() {
        for theme in both() {
            for (word, hue, soft) in [
                (theme.green_text(), theme.green, theme.green_soft),
                (theme.amber_text(), theme.amber, theme.amber_soft),
                (theme.red_text(), theme.red, theme.red_soft),
            ] {
                for surface in [theme.bg_panel, theme.bg_app, theme.bg_subtle] {
                    for state in [surface, theme.bg_hover, theme.bg_selected] {
                        let base = surface.blend(state);
                        for fill in [base, soft] {
                            let ratio = contrast(word, fill, base);
                            assert!(ratio >= 4.5, "dark={} {fill:?} {ratio:.2}", theme.dark);
                        }
                    }
                    // the table studio's S: a chip on the bar itself, never in a chosen row
                    let ratio = contrast(word, tint(hue, 0.16), surface);
                    assert!(ratio >= 4.5, "dark={} chip {ratio:.2}", theme.dark);
                }
            }
        }
    }

    /// A tag in a colour the user picked (a folder's count, a project's kind): 4.5:1 on its own tint.
    #[test]
    fn words_on_a_tint_of_their_colour_meet_4_5_to_1() {
        for theme in both() {
            for slot in ToolbarSlot::ALL {
                let (light, dark) = slot.colours();
                let hue = hex(if theme.dark { dark } else { light });
                let fill = tint(hue, 0.14);
                let word = theme.words(hue, fill);
                assert!((word.h - hue.h).abs() < 0.001, "{slot:?} keeps its hue");
                for surface in [theme.bg_panel, theme.bg_app, theme.bg_subtle] {
                    let ratio = contrast(word, fill, surface);
                    assert!(ratio >= 4.5, "{slot:?} dark={} {ratio:.2}", theme.dark);
                }
            }
        }
    }

    /// Sidebar and Tools tab labels are text: 4.5:1 on the tab track, the chosen chip and the file tint.
    #[test]
    fn sidebar_tab_labels_meet_4_5_to_1() {
        for theme in both() {
            for tab in SidebarTab::ALL {
                let calm = theme.sidebar_tab(tab);
                let ratio = worst(&theme, calm, calm.text);
                assert!(ratio >= 4.5, "{tab:?} dark={} {ratio:.2}", theme.dark);
            }
            for tab in ToolsTab::ALL {
                let calm = theme.tools_tab(tab);
                let ratio = worst(&theme, calm, calm.text);
                assert!(ratio >= 4.5, "{tab:?} dark={} {ratio:.2}", theme.dark);
            }
        }
    }

    /// Compile's label on Calm Slate. The plan's dark pair (`#f4f7fb` on `#4c7fb5`) gives ~3.9:1, the
    /// one label short of 4.5:1; it stays because the plan names both colours.
    #[test]
    fn compile_label_is_legible() {
        for theme in both() {
            let ratio = contrast(theme.accent_muted_label, theme.accent_muted, theme.bg_app);
            let floor = if theme.dark { 3.8 } else { 4.5 };
            assert!(ratio >= floor, "dark={} {ratio:.2}", theme.dark);
        }
    }

    /// Prints the worst contrasts (run with `--nocapture` when tuning).
    #[test]
    fn contrast_report() {
        for theme in both() {
            let icons = ToolbarSlot::ALL
                .map(|s| worst(&theme, theme.toolbar(s), theme.toolbar(s).fg))
                .into_iter()
                .fold(f32::MAX, f32::min);
            let tabs = SidebarTab::ALL
                .map(|t| worst(&theme, theme.sidebar_tab(t), theme.sidebar_tab(t).text))
                .into_iter()
                .fold(f32::MAX, f32::min);
            let compile = contrast(theme.accent_muted_label, theme.accent_muted, theme.bg_app);
            eprintln!(
                "dark={} icons {icons:.2} tabs {tabs:.2} compile {compile:.2}",
                theme.dark
            );
        }
    }

    #[test]
    fn simple_style_neutralises_chrome_but_not_scope_bars() {
        let spectrum = SpectrumTheme::new(
            ThemeMode::Light,
            ColourStyle::Spectrum,
            WindowAppearance::Light,
        );
        let simple = SpectrumTheme::new(
            ThemeMode::Light,
            ColourStyle::Simple,
            WindowAppearance::Light,
        );
        assert_eq!(simple.area(AreaHue::Flow).text, simple.text_secondary);
        assert_ne!(spectrum.area(AreaHue::Flow).text, spectrum.text_secondary);
        assert_eq!(
            simple.toolbar(ToolbarSlot::Insert).fg,
            simple.text_secondary
        );
        assert_eq!(
            simple.sidebar_tab(SidebarTab::Files).fg,
            simple.text_secondary
        );
        assert_eq!(simple.tools_tab(ToolsTab::Logs).fg, simple.text_secondary);
        assert_eq!(simple.scope_bar_color(2), spectrum.scope_bar_color(2));
        assert_eq!(spectrum.scope_bar_color(6), spectrum.scope_bar_color(0));
        assert_eq!(simple.accent_muted, spectrum.accent_muted);
    }
}
