//! The PDF pane's bar (the blueprint's "Page 1 / 8 • 125% • Fit Width"): the sidebar switch and the
//! page box on the left; on the right a pill with zoom out, the zoom and zoom in, the Fit width /
//! Fit page switch, what the app adds (Download, Live…) and the ··· menu (Find, two-page view,
//! presentation). A narrow pane moves the zoom, then the fit switch, into the menu. Calm workspace
//! chrome: neutral icons, no fills at rest; the blueprint's line icons (`assets/icons/ui`).

use super::{PdfPanel, SidebarTab};
use crate::layout::Zoom;
use gpui_kit::{
    ClickEvent, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*, px, svg,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::pdf::Key as T;
use spectrum_ui::input::Input;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{IconLabel as _, KeyButton as _, Segmented, icon_menu_button, pane_bar, tr};

/// Below these pane widths the zoom pill, then the fit switch, go into the ··· menu.
const ZOOM_FROM: f32 = 360.;
const FIT_FROM: f32 = 520.;

/// A quiet round icon button; `icon` is an asset path (`icons/ui/…` or a Lucide `icons/…`).
/// `label` is the hover tip, which the glyph alone cannot give.
pub(super) fn tool_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    label: impl Into<SharedString>,
    theme: &SpectrumTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .size(px(24.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(|s| s.bg(theme.bg_hover))
        .cursor_pointer()
        .child(
            svg()
                .path(SharedString::from(icon))
                .size(px(15.))
                .text_color(theme.text_secondary),
        )
        .icon_label(label)
        .key_button(theme)
        .on_click(on_click)
}

impl PdfPanel {
    #[allow(clippy::too_many_lines, reason = "the bar's parts in their order")]
    pub(super) fn toolbar(
        &self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let percent = format!("{}%", (self.scale_now() * 100.).round());
        let fit = match self.zoom {
            Zoom::FitWidth => 0,
            Zoom::FitPage => 1,
            Zoom::Scale(_) => usize::MAX,
        };
        let entity = cx.entity().downgrade();
        let on = move |f: fn(&mut PdfPanel, &mut Context<PdfPanel>)| {
            let entity = entity.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                let _ = entity.update(cx, f);
            }
        };
        let width = self.pane_width();
        let (show_zoom, show_fit) = (width >= ZOOM_FROM, width >= FIT_FROM);
        let fit_entity = cx.entity().downgrade();
        let shown = self.shown.is_some();
        let count = self.page().map(|(_, n)| n);
        let extra = self.accessory.clone().map(|f| f(shown, window, cx));
        let sidebar_on = self.sidebar_open;
        let (spread, tab) = (self.spread, self.sidebar_tab);
        let menu_entity = cx.entity().downgrade();
        pane_bar(theme)
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(theme.text_secondary)
            .when(shown, |bar| {
                bar.child(
                    tool_button(
                        "pdf-sidebar",
                        "icons/ui/sidebar.svg",
                        tr(cx, T::ToggleSidebar),
                        theme,
                        on(|p, cx| p.set_sidebar(!p.sidebar_open, p.sidebar_tab, cx)),
                    )
                    .when(sidebar_on, |b| b.bg(theme.bg_selected)),
                )
                .child({
                    // Input::new(...) carries its own horizontal padding (~24 px total), so size
                    // the pill to fit every digit of the document's page count without clipping.
                    let digits = u16::try_from(count.unwrap_or(1).max(1).to_string().len().max(2))
                        .unwrap_or(4);
                    let box_width = 32. + f32::from(digits) * 9.;
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .w(px(box_width))
                                .h(px(22.))
                                .flex()
                                .items_center()
                                .rounded(px(8.))
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.bg_panel)
                                .text_color(theme.text)
                                .child(Input::new(&self.page_input).appearance(false)),
                        )
                        .child(format!("/ {}", count.unwrap_or(0)))
                })
            })
            .when(!shown, |bar| {
                bar.child(
                    div()
                        .pl(px(4.))
                        .whitespace_nowrap()
                        .child(tr(cx, T::NoPdfYet)),
                )
            })
            .child(div().flex_1().min_w(px(4.)))
            .when(shown && show_zoom, |bar| {
                bar.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(2.))
                        .p(px(2.))
                        .rounded_full()
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border)
                        .child(tool_button(
                            "pdf-zoom-out",
                            "icons/ui/pdf-zoom-out.svg",
                            tr(cx, T::ZoomOut),
                            theme,
                            on(|p, cx| p.step(-1, cx)),
                        ))
                        .child(
                            div()
                                .min_w(px(44.))
                                .flex()
                                .justify_center()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(percent),
                        )
                        .child(tool_button(
                            "pdf-zoom-in",
                            "icons/ui/pdf-zoom-in.svg",
                            tr(cx, T::ZoomIn),
                            theme,
                            on(|p, cx| p.step(1, cx)),
                        )),
                )
            })
            .when(shown && show_fit, |bar| {
                bar.child(
                    div()
                        .ml(px(2.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            svg()
                                .path("icons/ui/pdf-fit.svg")
                                .size(px(15.))
                                .text_color(theme.text_tertiary),
                        )
                        .child(
                            Segmented::new("pdf-fit")
                                .item(tr(cx, T::FitWidth))
                                .item(tr(cx, T::FitPage))
                                .selected(fit)
                                .on_select(move |&ix, _, cx| {
                                    let zoom = if ix == 0 {
                                        Zoom::FitWidth
                                    } else {
                                        Zoom::FitPage
                                    };
                                    let _ = fit_entity.update(cx, |p, cx| p.set_zoom(zoom, cx));
                                }),
                        ),
                )
            })
            .when_some(extra, |bar, extra| {
                bar.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .min_w_0()
                        .overflow_hidden()
                        .when(shown, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .w(px(1.))
                                    .h(px(16.))
                                    .mx(px(2.))
                                    .bg(theme.border),
                            )
                        })
                        .child(extra),
                )
            })
            .when(shown, |bar| {
                bar.child(
                    div().flex_none().child(icon_menu_button(
                        "pdf-more",
                        tr(cx, T::MoreActions),
                        svg()
                            .path("icons/ellipsis.svg")
                            .size(px(15.))
                            .text_color(theme.text_secondary),
                        move |menu, _, cx| {
                            let t = |key| tr(cx, key);
                            let w = menu_entity.clone();
                            let act =
                                move |f: fn(&mut PdfPanel, &mut Window, &mut Context<PdfPanel>)| {
                                    let w = w.clone();
                                    move |_: &ClickEvent,
                                      window: &mut Window,
                                      cx: &mut gpui_kit::App| {
                                    let _ = w.update(cx, |p, cx| f(p, window, cx));
                                }
                                };
                            let mut menu = menu
                                .item(PopupMenuItem::new(t(T::FindInPdf)).on_click(act(
                                    |p, w, cx| {
                                        p.open_find(w, cx);
                                    },
                                )))
                                .item(
                                    PopupMenuItem::new(t(T::TwoPageView))
                                        .checked(spread)
                                        .on_click(act(|p, _, cx| p.set_spread(!p.spread, cx))),
                                )
                                .item(
                                    PopupMenuItem::new(t(T::PresentationMode))
                                        .on_click(act(|p, _, cx| p.present(cx))),
                                )
                                .item(
                                    PopupMenuItem::new(t(T::PageThumbnails))
                                        .checked(sidebar_on && tab == SidebarTab::Pages)
                                        .on_click(act(|p, _, cx| {
                                            let on = !(p.sidebar_open
                                                && p.sidebar_tab == SidebarTab::Pages);
                                            p.set_sidebar(on, SidebarTab::Pages, cx);
                                        })),
                                );
                            if !show_zoom {
                                menu = menu
                                    .separator()
                                    .item(
                                        PopupMenuItem::new(t(T::ZoomIn))
                                            .on_click(act(|p, _, cx| p.step(1, cx))),
                                    )
                                    .item(
                                        PopupMenuItem::new(t(T::ZoomOut))
                                            .on_click(act(|p, _, cx| p.step(-1, cx))),
                                    );
                            }
                            if !show_fit {
                                menu = menu
                                    .separator()
                                    .item(
                                        PopupMenuItem::new(t(T::FitWidth))
                                            .checked(fit == 0)
                                            .on_click(act(|p, _, cx| {
                                                p.set_zoom(Zoom::FitWidth, cx);
                                            })),
                                    )
                                    .item(
                                        PopupMenuItem::new(t(T::FitPage))
                                            .checked(fit == 1)
                                            .on_click(act(|p, _, cx| {
                                                p.set_zoom(Zoom::FitPage, cx);
                                            })),
                                    );
                            }
                            menu
                        },
                    )),
                )
            })
    }
}
