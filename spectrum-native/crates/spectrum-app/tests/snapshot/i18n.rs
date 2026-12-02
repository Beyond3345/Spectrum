// Session i18n-core: spectrum-ui's primitives with translated words in three column widths (a pane,
// the sidebar's default 268 px and its 200 px minimum), and Settings › Appearance with its Language
// row at the default window and the smallest, light and dark. Run with SPECTRUM_SNAPSHOT_LOCALE=zh-TW
// to see them in Traditional Chinese (files end in -zh-tw).

use super::{
    ColourStyle, Path, Root, ThemeMode, VisualTestAppContext, app_paths, open_shell_sized, px,
    save, set_theme, settle, size,
};
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
};
use spectrum_i18n::{research, settings, shell, ui};
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::{
    FileRow, IconButton, PalettePill, PillButton, Segmented, SpectrumIcon, SplitButton,
    choice_menu, field_box, key_tag, setting_heading, setting_row, sheet, sheet_actions,
    status_chip, toggle, tr,
};

/// Every shared primitive, three times: at a pane's width and at the sidebar's default and minimum.
struct Gallery {
    input: gpui_kit::Entity<InputState>,
}

impl Gallery {
    fn column(&self, ix: usize, width: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.global::<SpectrumTheme>().clone();
        let id = |name: &str| gpui_kit::SharedString::from(format!("{name}-{ix}"));
        div()
            .w(px(width))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(PillButton::primary(id("save"), tr(cx, shell::Key::Save)))
                    .child(PillButton::secondary(id("cancel"), tr(cx, ui::Key::Cancel)))
                    .child(
                        PillButton::danger(id("undo"), tr(cx, ui::Key::Undo))
                            .icon(SpectrumIcon::Checkpoint),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(SplitButton::primary(
                        id("split"),
                        tr(cx, research::Key::Versions),
                        &theme,
                    ))
                    .child(
                        IconButton::pastel(id("icon"), SpectrumIcon::Search, ToolbarSlot::Insert, &theme)
                            .tooltip(tr(cx, ui::Key::Choose)),
                    )
                    .child(key_tag(&theme, "⇧⌘P")),
            )
            .child(
                Segmented::new(id("seg"))
                    .item(tr(cx, settings::Key::ThemeSystem))
                    .item(tr(cx, settings::Key::ThemeLight))
                    .item(tr(cx, settings::Key::ThemeDark))
                    .selected(1),
            )
            .child(
                Segmented::new(id("seg-fill"))
                    .fill()
                    .item(tr(cx, research::Key::Research))
                    .item(tr(cx, research::Key::References))
                    .item(tr(cx, research::Key::Todos))
                    .count(2, 3)
                    .selected(0),
            )
            .child(
                PalettePill::new(id("pill"), tr(cx, shell::Key::CommandPalette)).keys(Some("⇧⌘P")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        FileRow::new(id("folder"), tr(cx, research::Key::References), SpectrumIcon::Folder, theme.text_tertiary)
                            .folder(true)
                            .count(12),
                    )
                    .child(
                        FileRow::new(id("file"), "第一章：導論與研究背景.tex", SpectrumIcon::File, theme.text_tertiary)
                            .depth(1)
                            .badge("Main")
                            .active(true),
                    ),
            )
            .child(setting_heading(&theme, tr(cx, settings::Key::PaneAppearance)))
            .child(setting_row(
                &theme,
                tr(cx, settings::Key::UiLanguage),
                tr(cx, settings::Key::UiLanguageHelp),
                false,
                choice_menu(id("lang"), &theme, vec!["自動".into(), "English (Australia)".into()], None, |_, _, _| {}),
            ))
            .child(setting_row(
                &theme,
                tr(cx, settings::Key::Vibrancy),
                tr(cx, settings::Key::VibrancyHelp),
                true,
                toggle(id("toggle"), true, tr(cx, settings::Key::Vibrancy), |_, _, _| {}),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(field_box(&theme, (width - 120.).max(80.)).child(Input::new(&self.input).appearance(false)))
                    .child(status_chip(&theme, true, tr(cx, settings::Key::MarksFull))),
            )
            .child(
                div().relative().h(px(230.)).overflow_hidden().rounded(px(12.)).child(sheet(
                    id("sheet"),
                    &theme,
                    (width - 24.).min(360.),
                    tr(cx, settings::Key::CustomAccent),
                    |_, _| {},
                    div()
                        .flex()
                        .flex_col()
                        .child(div().px(px(20.)).text_size(px(12.)).child(tr(cx, settings::Key::CustomAccentHelp)))
                        .child(sheet_actions([
                            PillButton::secondary(id("sheet-cancel"), tr(cx, ui::Key::Cancel)).into_any_element(),
                            PillButton::primary(id("sheet-ok"), tr(cx, settings::Key::Done)).into_any_element(),
                        ])),
                )),
            )
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        div()
            .size_full()
            .p(px(12.))
            .flex()
            .items_start()
            .gap(px(12.))
            .bg(theme.bg_app)
            .text_color(theme.text)
            .child(self.column(0, 420., cx))
            .child(self.column(1, 268., cx))
            .child(self.column(2, 200., cx))
    }
}

/// The gallery and Settings › Appearance, light and dark.
pub(super) fn screens(cx: &mut VisualTestAppContext, dir: &Path) {
    let paths = app_paths(&dir.join("i18n"));
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        let window = cx
            .open_offscreen_window(size(px(960.), px(900.)), |window, cx| {
                let input = cx.new(|cx| {
                    InputState::new(window, cx).placeholder(tr(cx, settings::Key::CustomAccentHelp))
                });
                let view = cx.new(|_| Gallery { input });
                cx.new(|cx| Root::new(view, window, cx))
            })
            .unwrap();
        save(cx, window, &format!("i18n-primitives-{suffix}"));
        for (name, width, height) in [("default", 1280., 800.), ("narrow", 860., 520.)] {
            let (window, _) = open_shell_sized(cx, paths.clone(), width, height);
            cx.simulate_keystrokes(window.into(), "cmd-,");
            settle(cx);
            save(cx, window, &format!("i18n-settings-appearance-{name}-{suffix}"));
            cx.simulate_keystrokes(window.into(), "escape cmd-shift-p");
            settle(cx);
            save(cx, window, &format!("i18n-palette-{name}-{suffix}"));
        }
    }
}
