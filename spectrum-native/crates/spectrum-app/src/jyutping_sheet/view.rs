//! The Jyutping sheet's look: Blueprint 3's flat labelled rows in a sheet, the mode as a filled segmented control,
//! the preview on the code surface, the package's option names in mono after each label.

use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, img, prelude::*, px,
};
use spectrum_convert::jyutping::{JyutpingMode, Lazy, jyutping_engine_line};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::{PillButton, Segmented, field_box, pick_menu, sheet, sheet_actions, toggle};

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
        label: &str,
        name: &str,
        help: &str,
        theme: &SpectrumTheme,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named(label, name, theme))
            .children(self.input(key).map(|i| field(i, theme)))
            .child(hint(help.to_owned(), theme))
            .into_any_element()
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "one choice row: its words, its choices and what a pick does"
    )]
    fn choice_row(
        id: &'static str,
        label: &str,
        name: &str,
        choices: &[&'static str],
        selected: usize,
        help: &str,
        theme: &SpectrumTheme,
        on: impl Fn(usize, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let me = cx.entity().downgrade();
        let mut seg = Segmented::new(id).fill().selected(selected);
        for c in choices {
            seg = seg.item(*c);
        }
        let on = std::rc::Rc::new(on);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named(label, name, theme))
            .child(seg.on_select(move |&ix, _, cx: &mut App| {
                let on = on.clone();
                let _ = me.update(cx, |this, cx| on(ix, this, cx));
            }))
            .child(hint(help.to_owned(), theme))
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
            .item("Off")
            .item("Apply when compiling")
            .item("In the .tex file")
            .selected(selected)
            .on_select(move |&ix, _, cx: &mut App| {
                let mode = [JyutpingMode::Off, JyutpingMode::Auto, JyutpingMode::Manual][ix];
                let _ = me.update(cx, |this, cx| this.set_mode(mode, cx));
            });
        let mut part = div().flex().flex_col().gap(px(8.)).child(modes);
        part = match self.mode {
            JyutpingMode::Off => part.child(hint("Spectrum doesn’t add Jyutping to this project.", theme)),
            JyutpingMode::Auto => part.child(hint(
                "Spectrum adds Jyutping to the Chinese text each time it compiles. Your .tex files don’t change.",
                theme,
            )),
            JyutpingMode::Manual => {
                let ready = !self.busy && matches!(self.info, Some(Ok(_)));
                let (wrap, sel) = (self.cx_.can_wrap, self.cx_.has_selection);
                let mut buttons = vec![
                    PillButton::secondary(
                        "jyut-add",
                        if self.loaded {
                            "Update preamble"
                        } else {
                            "Add to preamble"
                        },
                    )
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, _, cx| this.preamble(false, cx)))
                    .into_any_element(),
                ];
                if self.loaded {
                    buttons.push(
                        PillButton::secondary("jyut-remove", "Remove from preamble")
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.preamble(true, cx)))
                            .into_any_element(),
                    );
                }
                for (id, label, ask, enabled) in [
                    ("jyut-wrap-scope", "Wrap selection in scope", WrapAsk::Scope, wrap && sel),
                    ("jyut-wrap-star", "Wrap selection in \\xjyutping*", WrapAsk::Star, wrap && sel),
                    ("jyut-insert", "Insert scope at cursor", WrapAsk::Insert, wrap),
                ] {
                    buttons.push(
                        PillButton::secondary(id, label)
                            .disabled(!enabled)
                            .on_click(cx.listener(move |this, _, _, cx| this.wrap(ask, cx)))
                            .into_any_element(),
                    );
                }
                part.child(hint(
                    "The package goes in your preamble with these options and font. Put the Chinese text in a jyutpingscope or \\xjyutping*{…}.",
                    theme,
                ))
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
                let script = if f.script == "tc" {
                    "Traditional"
                } else {
                    "Simplified"
                };
                format!("{} {} · {script}", f.name, f.name_zh).into()
            })
            .collect();
        labels.push("Other font installed on this computer…".into());
        let selected = if self.other {
            Some(fonts.len())
        } else {
            fonts.iter().position(|f| bundled(f.id) == current)
        };
        let shown = selected.map_or_else(
            || match &self.info {
                Some(Err(_)) => "Couldn’t list the fonts".into(),
                _ => "Loading…".into(),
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
            .child(named("Chinese font", "", theme))
            .child(field_box(theme, 0.).w_full().child(menu))
            .when(self.other, |d| d.child(field(&self.other_font, theme)))
            .child(hint(
                "Spectrum’s fonts are open source and load by themselves. CJK support turns on as the document needs it.",
                theme,
            ))
    }

    fn preview_part(&self, theme: &SpectrumTheme) -> gpui_kit::Div {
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
                (None, PreviewState::Compiling) => d.child(hint("Compiling…", theme)),
                (None, _) => d.child(hint("The line shows here with its Jyutping.", theme)),
            });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(named("Preview", "", theme))
            .child(field(&self.sample, theme))
            .child(surface)
            .when_some(
                match &self.preview {
                    PreviewState::Failed(why) => Some(why.clone()),
                    _ => None,
                },
                |d, why| {
                    d.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.red)
                            .child(format!("Couldn’t compile the preview: {why}")),
                    )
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
                "Size",
                "ratio",
                "Size of the Jyutping next to the text.",
                theme,
            ))
            .child(self.text_row(
                TextKey::Vsep,
                "Height",
                "vsep",
                "Height of the Jyutping above the character.",
                theme,
            ))
            .child(self.text_row(
                TextKey::Hsep,
                "Spacing",
                "hsep",
                "Space between characters. The stretch lets lines justify.",
                theme,
            ))
            .child(self.text_row(
                TextKey::Font,
                "Jyutping font",
                "font",
                "Font of the Jyutping.",
                theme,
            ))
            .child(self.text_row(
                TextKey::Format,
                "Format",
                "format",
                "Extra formatting, such as \\color{gray}.",
                theme,
            ))
            .child(self.text_row(
                TextKey::Multiple,
                "Guessed readings",
                "multiple",
                "Formatting for guessed readings, to proofread them.",
                theme,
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
                    .child("OPTIONS"),
            )
            .child(grid)
            .child(Self::choice_row(
                "jyut-width",
                "Cell width",
                "width",
                &["Auto", "Natural", "Fixed"],
                width,
                "Auto fits the longest Jyutping in the block, Natural makes each cell as wide as it needs and Fixed gives a grid.",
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
                "Script",
                "script",
                &["Auto", "Simplified", "Traditional"],
                script,
                "Auto judges each paragraph. Simplified suits a document in simplified characters throughout.",
                theme,
                |ix, this, cx| {
                    let v = ["auto", "simplified", "traditional"][ix].to_owned();
                    this.set_choice(|o| o.script = Some(v), cx);
                },
                cx,
            ))
            .child(Self::choice_row(
                "jyut-lazy",
                "Lazy sounds (懶音)",
                "lazy",
                &["Off", "On", "All"],
                lazy,
                "On turns n- into l- and drops ng- (你 lei5, 我 o5). All also turns -ng into -n and -k into -t.",
                theme,
                |ix, this, cx| this.set_lazy([Lazy::Off, Lazy::On, Lazy::All][ix], cx),
                cx,
            ))
            .child(Self::choice_row(
                "jyut-align",
                "Alignment",
                "align",
                &["Justify", "Left", "Centre", "Right"],
                align,
                "How the lines of a scope are set.",
                theme,
                |ix, this, cx| {
                    let v = ["justify", "left", "centre", "right"][ix].to_owned();
                    this.set_choice(|o| o.align = Some(v), cx);
                },
                cx,
            ))
            .child(switch("jyut-fancy", "Fancy tones", "fancy", "Tones drawn as pitch strokes, as in Visual Jyutping.", o.fancy == Some(true), |o, on| o.fancy = Some(on)))
            .child(switch("jyut-linebreak", "Keep line breaks", "linebreak", "Keeps the lines of the source, for verse and lyrics.", o.linebreak == Some(true), |o, on| o.linebreak = Some(on)))
            .child(switch("jyut-debug", "Debug", "debug", "Logs how each run of text was read.", o.debug == Some(true), |o, on| o.debug = Some(on)))
    }

    fn info_line(&self, theme: &SpectrumTheme) -> gpui_kit::Div {
        let (latex, _) = preview_engine(self.cx_.engine);
        let engine = jyutping_engine_line(latex.name());
        let (line, problem) = match &self.info {
            Some(Ok(info)) => (
                format!(
                    "xjyutping {}, {}. {engine}.",
                    info.version.as_deref().unwrap_or("?"),
                    if info.from_folder {
                        "from your folder"
                    } else {
                        "built in"
                    }
                ),
                info.folder_problem.clone(),
            ),
            Some(Err(err)) => (
                format!("{engine}."),
                Some(format!("Couldn’t find the xjyutping package: {err}")),
            ),
            None => (format!("{engine}."), None),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(hint(line, theme))
            .children(problem.map(|p| div().text_size(px(11.5)).text_color(theme.red).child(p)))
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
            .child(self.preview_part(&theme))
            .child(self.options_part(&theme, cx))
            .child(self.info_line(&theme));
        let actions = sheet_actions([
            PillButton::secondary("jyut-reset", "Reset to defaults")
                .disabled(!can_reset)
                .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx)))
                .into_any_element(),
            div().flex_1().into_any_element(),
            PillButton::primary("jyut-done", "Done")
                .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                .into_any_element(),
        ]);
        let me = cx.entity().downgrade();
        sheet(
            "jyutping-sheet",
            &theme,
            580.,
            "Jyutping",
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
