//! The Jyutping sheet's look: Blueprint 3's flat labelled rows in a sheet, the mode as a filled segmented control,
//! the preview on the code surface, the package's option names in mono after each label.

use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, img, prelude::*, px,
};
use spectrum_convert::jyutping::{JyutpingMode, Lazy, jyutping_engine_line};
use spectrum_i18n::research::Key;
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::{
    PillButton, Segmented, field_box, pick_menu, sheet, sheet_actions, toggle, tr, tr_fill,
};

use super::{JyutpingSheet, PreviewState, TextKey, WrapAsk, bundled, preview_engine};

fn hint(text: impl Into<SharedString>, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(theme.text_tertiary)
        .child(text.into())
}

/// "Size ratio": the friendly name, the package's key after it in mono.
fn named(label: &str, key: &str, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(6.))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text)
        .child(label.to_owned())
        .child(
            div()
                .font_family(editor_font_family())
                .text_size(px(10.5))
                .text_color(theme.text_tertiary)
                .child(key.to_owned()),
        )
}

fn field(input: &gpui_kit::Entity<InputState>, theme: &SpectrumTheme) -> AnyElement {
    field_box(theme, 0.)
        .w_full()
        .child(Input::new(input).appearance(false))
        .into_any_element()
}

impl JyutpingSheet {
    fn input(&self, key: TextKey) -> Option<&gpui_kit::Entity<InputState>> {
        self.fields.iter().find(|(k, _)| *k == key).map(|(_, i)| i)
    }

    fn text_row(
        &self,
        key: TextKey,
        label: Key,
        name: &str,
        help: Key,
        theme: &SpectrumTheme,
        cx: &App,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named(tr(cx, label), name, theme))
            .children(self.input(key).map(|i| field(i, theme)))
            .child(hint(tr(cx, help), theme))
            .into_any_element()
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "one choice row: its words, its choices and what a pick does"
    )]
    fn choice_row(
        id: &'static str,
        label: Key,
        name: &str,
        choices: &[Key],
        selected: usize,
        help: Key,
        theme: &SpectrumTheme,
        on: impl Fn(usize, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let me = cx.entity().downgrade();
        let mut seg = Segmented::new(id).fill().selected(selected);
        for c in choices {
            seg = seg.item(tr(cx, *c));
        }
        let on = std::rc::Rc::new(on);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named(tr(cx, label), name, theme))
            .child(seg.on_select(move |&ix, _, cx: &mut App| {
                let on = on.clone();
                let _ = me.update(cx, |this, cx| on(ix, this, cx));
            }))
            .child(hint(tr(cx, help), theme))
    }

    fn mode_part(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> gpui_kit::Div {
        let me = cx.entity().downgrade();
        let selected = match self.mode {
            JyutpingMode::Off => 0,
            JyutpingMode::Auto => 1,
            JyutpingMode::Manual => 2,
        };
        let modes = Segmented::new("jyut-mode")
            .fill()
            .item(tr(cx, Key::JyutpingModeOff))
            .item(tr(cx, Key::JyutpingModeAuto))
            .item(tr(cx, Key::JyutpingModeManual))
            .selected(selected)
            .on_select(move |&ix, _, cx: &mut App| {
                let mode = [JyutpingMode::Off, JyutpingMode::Auto, JyutpingMode::Manual][ix];
                let _ = me.update(cx, |this, cx| this.set_mode(mode, cx));
            });
        let mut part = div().flex().flex_col().gap(px(8.)).child(modes);
        part = match self.mode {
            JyutpingMode::Off => part.child(hint(tr(cx, Key::JyutpingOffHelp), theme)),
            JyutpingMode::Auto => part.child(hint(tr(cx, Key::JyutpingAutoHelp), theme)),
            JyutpingMode::Manual => {
                let ready = !self.busy && matches!(self.info, Some(Ok(_)));
                let (wrap, sel) = (self.cx_.can_wrap, self.cx_.has_selection);
                let mut buttons = vec![
                    PillButton::secondary(
                        "jyut-add",
                        tr(
                            cx,
                            if self.loaded {
                                Key::JyutpingUpdatePreamble
                            } else {
                                Key::JyutpingAddPreamble
                            },
                        ),
                    )
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, _, cx| this.preamble(false, cx)))
                    .into_any_element(),
                ];
                if self.loaded {
                    buttons.push(
                        PillButton::secondary("jyut-remove", tr(cx, Key::JyutpingRemovePreamble))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.preamble(true, cx)))
                            .into_any_element(),
                    );
                }
                for (id, label, ask, enabled) in [
                    (
                        "jyut-wrap-scope",
                        Key::JyutpingWrapScope,
                        WrapAsk::Scope,
                        wrap && sel,
                    ),
                    (
                        "jyut-wrap-star",
                        Key::JyutpingWrapStar,
                        WrapAsk::Star,
                        wrap && sel,
                    ),
                    (
                        "jyut-insert",
                        Key::JyutpingInsertScope,
                        WrapAsk::Insert,
                        wrap,
                    ),
                ] {
                    buttons.push(
                        PillButton::secondary(id, tr(cx, label))
                            .disabled(!enabled)
                            .on_click(cx.listener(move |this, _, _, cx| this.wrap(ask, cx)))
                            .into_any_element(),
                    );
                }
                part.child(hint(tr(cx, Key::JyutpingManualHelp), theme))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(buttons))
            }
        };
        part
    }

    fn font_part(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> gpui_kit::Div {
        let fonts = match &self.info {
            Some(Ok(info)) => info.fonts.clone(),
            _ => Vec::new(),
        };
        let current = self.font();
        let mut labels: Vec<SharedString> = fonts
            .iter()
            .map(|f| {
                let script = tr(
                    cx,
                    if f.script == "tc" {
                        Key::JyutpingFontTraditional
                    } else {
                        Key::JyutpingFontSimplified
                    },
                );
                format!("{} {} · {script}", f.name, f.name_zh).into()
            })
            .collect();
        labels.push(tr(cx, Key::JyutpingOtherFont).into());
        let selected = if self.other {
            Some(fonts.len())
        } else {
            fonts.iter().position(|f| bundled(f.id) == current)
        };
        let shown = selected.map_or_else(
            || match &self.info {
                Some(Err(_)) => tr(cx, Key::JyutpingFontsFailed).into(),
                Some(Ok(_)) => tr(cx, Key::JyutpingFontNotFound).into(),
                None => tr(cx, Key::JyutpingLoading).into(),
            },
            |ix| labels[ix].clone(),
        );
        let me = cx.entity().downgrade();
        let ids: Vec<&'static str> = fonts.iter().map(|f| f.id).collect();
        let menu = pick_menu(
            "jyut-font",
            theme,
            shown,
            labels,
            selected,
            move |ix, window, cx| {
                let id = ids.get(ix).copied();
                let _ = me.update(cx, |this, cx| this.pick_font(id, window, cx));
            },
        );
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named(tr(cx, Key::JyutpingChineseFont), "", theme))
            .child(field_box(theme, 0.).w_full().child(menu))
            .when(self.other, |d| d.child(field(&self.other_font, theme)))
            .child(hint(tr(cx, Key::JyutpingFontHelp), theme))
    }

    fn preview_part(&self, theme: &SpectrumTheme, cx: &App) -> gpui_kit::Div {
        let surface = div()
            .min_h(px(72.))
            .p(px(10.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(10.))
            .border_1()
            .border_color(theme.bg_code_border)
            .bg(gpui_kit::white())
            .map(|d| match (&self.image, &self.preview) {
                (Some(image), state) => d.child(
                    img(gpui_kit::ImageSource::Image(image.clone()))
                        .max_w_full()
                        .when(*state == PreviewState::Compiling, |i| i.opacity(0.5)),
                ),
                (None, PreviewState::Compiling) => {
                    d.child(hint(tr(cx, Key::JyutpingCompiling), theme))
                }
                (None, _) => d.child(hint(tr(cx, Key::JyutpingPreviewEmpty), theme)),
            });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named(tr(cx, Key::JyutpingPreview), "", theme))
            .child(field(&self.sample, theme))
            .child(surface)
            .when_some(
                match &self.preview {
                    PreviewState::Failed(why) => Some((
                        theme.red_text(),
                        tr_fill(cx, Key::JyutpingPreviewFailed, &[("why", why)]),
                    )),
                    PreviewState::Shown(missing) if !missing.is_empty() => Some((
                        theme.orange,
                        tr_fill(
                            cx,
                            Key::JyutpingMissingCharacters,
                            &[("characters", missing)],
                        ),
                    )),
                    _ => None,
                },
                |d, (colour, words)| {
                    d.child(div().text_size(px(11.5)).text_color(colour).child(words))
                },
            )
    }

    #[allow(
        clippy::too_many_lines,
        reason = "every option of the package, in its order"
    )]
    fn options_part(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> gpui_kit::Div {
        let o = &self.options;
        let grid = div()
            .grid()
            .grid_cols(2)
            .gap(px(10.))
            .child(self.text_row(
                TextKey::Ratio,
                Key::JyutpingSize,
                "ratio",
                Key::JyutpingSizeHelp,
                theme,
                cx,
            ))
            .child(self.text_row(
                TextKey::Vsep,
                Key::JyutpingHeight,
                "vsep",
                Key::JyutpingHeightHelp,
                theme,
                cx,
            ))
            .child(self.text_row(
                TextKey::Hsep,
                Key::JyutpingSpacing,
                "hsep",
                Key::JyutpingSpacingHelp,
                theme,
                cx,
            ))
            .child(self.text_row(
                TextKey::Font,
                Key::JyutpingFont,
                "font",
                Key::JyutpingFontOptionHelp,
                theme,
                cx,
            ))
            .child(self.text_row(
                TextKey::Format,
                Key::JyutpingFormat,
                "format",
                Key::JyutpingFormatHelp,
                theme,
                cx,
            ))
            .child(self.text_row(
                TextKey::Multiple,
                Key::JyutpingGuessed,
                "multiple",
                Key::JyutpingGuessedHelp,
                theme,
                cx,
            ));
        let width = match o.width.as_deref() {
            None | Some("auto") => 0,
            Some("natural") => 1,
            Some(_) => 2,
        };
        let script = match o.script.as_deref() {
            Some("simplified") => 1,
            Some("traditional") => 2,
            _ => 0,
        };
        let lazy = match o.lazy {
            Some(Lazy::On) => 1,
            Some(Lazy::All) => 2,
            _ => 0,
        };
        let align = match o.align.as_deref() {
            Some("left") => 1,
            Some("centre") => 2,
            Some("right") => 3,
            _ => 0,
        };
        let me = cx.entity().downgrade();
        // read before the rows below borrow `cx` mutably
        let [fancy, fancy_help, breaks, breaks_help, debug, debug_help] = [
            Key::JyutpingFancy,
            Key::JyutpingFancyHelp,
            Key::JyutpingLineBreaks,
            Key::JyutpingLineBreaksHelp,
            Key::JyutpingDebug,
            Key::JyutpingDebugHelp,
        ]
        .map(|key| tr(cx, key));
        let switch =
            |id: &'static str,
             label: &str,
             name: &str,
             help: &str,
             on: bool,
             flip: fn(&mut spectrum_convert::jyutping::JyutpingOptions, bool)| {
                let me = me.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(named(label, name, theme))
                            .child(hint(help.to_owned(), theme)),
                    )
                    .child(toggle(id, on, label.to_owned(), move |&now, _, cx| {
                        let _ = me.update(cx, |this, cx| this.set_choice(|o| flip(o, now), cx));
                    }))
            };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_tertiary)
                    .child(tr(cx, Key::JyutpingOptions)),
            )
            .child(grid)
            .child(Self::choice_row(
                "jyut-width",
                Key::JyutpingCellWidth,
                "width",
                &[Key::JyutpingAuto, Key::JyutpingNatural, Key::JyutpingFixed],
                width,
                Key::JyutpingCellWidthHelp,
                theme,
                |ix, this, cx| {
                    this.set_choice(
                        |o| {
                            o.width = Some(match ix {
                                0 => "auto".to_owned(),
                                1 => "natural".to_owned(),
                                _ => o
                                    .width
                                    .clone()
                                    .filter(|w| !matches!(w.as_str(), "auto" | "natural"))
                                    .unwrap_or_else(|| "1.8em".to_owned()),
                            });
                        },
                        cx,
                    );
                },
                cx,
            ))
            .when(width == 2, |d| {
                d.children(self.input(TextKey::Width).map(|i| field(i, theme)))
            })
            .child(Self::choice_row(
                "jyut-script",
                Key::JyutpingScript,
                "script",
                &[
                    Key::JyutpingAuto,
                    Key::JyutpingScriptSimplified,
                    Key::JyutpingScriptTraditional,
                ],
                script,
                Key::JyutpingScriptHelp,
                theme,
                |ix, this, cx| {
                    let v = ["auto", "simplified", "traditional"][ix].to_owned();
                    this.set_choice(|o| o.script = Some(v), cx);
                },
                cx,
            ))
            .child(Self::choice_row(
                "jyut-lazy",
                Key::JyutpingLazy,
                "lazy",
                &[Key::JyutpingOff, Key::JyutpingOn, Key::JyutpingAll],
                lazy,
                Key::JyutpingLazyHelp,
                theme,
                |ix, this, cx| this.set_lazy([Lazy::Off, Lazy::On, Lazy::All][ix], cx),
                cx,
            ))
            .child(Self::choice_row(
                "jyut-align",
                Key::JyutpingAlignment,
                "align",
                &[
                    Key::JyutpingJustify,
                    Key::JyutpingLeft,
                    Key::JyutpingCentre,
                    Key::JyutpingRight,
                ],
                align,
                Key::JyutpingAlignmentHelp,
                theme,
                |ix, this, cx| {
                    let v = ["justify", "left", "centre", "right"][ix].to_owned();
                    this.set_choice(|o| o.align = Some(v), cx);
                },
                cx,
            ))
            .child(switch(
                "jyut-fancy",
                fancy,
                "fancy",
                fancy_help,
                o.fancy == Some(true),
                |o, on| o.fancy = Some(on),
            ))
            .child(switch(
                "jyut-linebreak",
                breaks,
                "linebreak",
                breaks_help,
                o.linebreak == Some(true),
                |o, on| o.linebreak = Some(on),
            ))
            .child(switch(
                "jyut-debug",
                debug,
                "debug",
                debug_help,
                o.debug == Some(true),
                |o, on| o.debug = Some(on),
            ))
    }

    fn info_line(&self, theme: &SpectrumTheme, cx: &App) -> gpui_kit::Div {
        let (latex, _) = preview_engine(self.cx_.engine);
        let engine = jyutping_engine_line(latex.name());
        let (line, problem) = match &self.info {
            Some(Ok(info)) => (
                tr_fill(
                    cx,
                    Key::JyutpingInfo,
                    &[
                        ("version", &info.version.as_deref().unwrap_or("?")),
                        (
                            "source",
                            &tr(
                                cx,
                                if info.from_folder {
                                    Key::JyutpingFromFolder
                                } else {
                                    Key::JyutpingBuiltIn
                                },
                            ),
                        ),
                        ("engine", &engine),
                    ],
                ),
                info.folder_problem.clone(),
            ),
            Some(Err(err)) => (
                format!("{engine}."),
                Some(tr_fill(cx, Key::JyutpingPackageMissing, &[("error", err)])),
            ),
            None => (format!("{engine}."), None),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(hint(line, theme))
            .children(problem.map(|p| {
                div()
                    .text_size(px(11.5))
                    .text_color(theme.red_text())
                    .child(p)
            }))
    }
}

impl Render for JyutpingSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let can_reset = !self.options.is_empty() || self.font_choice.is_some();
        let body = div()
            .id("jyut-body")
            .px(px(20.))
            .pb(px(8.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.mode_part(&theme, cx))
            .child(self.font_part(&theme, cx))
            .child(self.preview_part(&theme, cx))
            .child(self.options_part(&theme, cx))
            .child(self.info_line(&theme, cx));
        let actions = sheet_actions([
            PillButton::secondary("jyut-reset", tr(cx, Key::JyutpingReset))
                .disabled(!can_reset)
                .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx)))
                .into_any_element(),
            div().flex_1().into_any_element(),
            PillButton::primary("jyut-done", tr(cx, Key::JyutpingDone))
                .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                .into_any_element(),
        ]);
        let me = cx.entity().downgrade();
        sheet(
            "jyutping-sheet",
            &theme,
            580.,
            tr(cx, Key::JyutpingTitle),
            move |_, cx| {
                let _ = me.update(cx, Self::close);
            },
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(body)
                .child(actions),
        )
    }
}
