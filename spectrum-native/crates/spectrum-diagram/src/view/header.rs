//! The composer's header (Blueprint 9's toolbar: the file's name, the studio's chip, Saved,
//! Draw | Code, then Style, Compile, Save and Insert), the banners under it, and the frame the
//! palette, the canvas or the code, the preview and the inspector sit in.

use super::canvas::{CanvasColours, CanvasPaint, Overlay, paint_canvas};
use super::widgets::{banner, chip, studio_icon, tag_button};
use super::{CANVAS_CONTEXT, ComposerEvent, ComposerView, Disk, Drag, Editor, Screen};
use crate::files::name_of;
use crate::format::DiagramLanguage;
use crate::i18n::{t, tf};
use crate::scene::Rect;
use crate::session::{Opened, Tab};
use crate::studio::StudioId;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, MouseButton, ParentElement, Styled, Window,
    canvas, div, prelude::*, px,
};
use spectrum_core::settings::ComposerGrid;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::diagram::Key;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    IconButton, IconLabel as _, IconName, PillButton, SpectrumIcon, TITLE_BAR_HEIGHT, TitleBar,
    icon, tip, title_bar_row,
};

/// Below this the header's quieter buttons fold into its More menu, so nothing clips.
const ROOMY: f32 = 1060.;

impl Editor {
    /// The studio this drawing belongs to, built or not.
    fn parent_studio(&self) -> Option<StudioId> {
        if let Some(studio) = self.session.studio() {
            return Some(studio.id());
        }
        let drawing = crate::format::read_diagram_file(&self.on_disk).drawing?;
        StudioId::for_mode(drawing.mode(), drawing.model())
    }

    fn status(&self) -> &'static str {
        if self.disk != Disk::InStep {
            t(Key::NotSaved)
        } else if self.session.is_changed() || self.saving.is_some() {
            t(Key::Saving)
        } else {
            t(Key::Saved)
        }
    }

    /// Whether the drawing has conventions of its own: the inspector shows them when nothing is
    /// selected.
    fn styled(&self) -> bool {
        self.session.can_draw()
            && self
                .session
                .studio()
                .zip(self.session.drawing())
                .is_some_and(|(s, d)| !s.style_fields(d).is_empty())
    }
}

impl ComposerView {
    pub(super) fn header(
        &self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bar = TitleBar::new()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(theme.bg_subtle)
            .border_color(theme.border);
        let Screen::Editor(editor) = &self.screen else {
            let title = div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_secondary)
                .child(self.title());
            return bar.child(title_bar_row().child(title));
        };
        let roomy = f32::from(window.viewport_size().width) >= ROOMY;
        let studio = editor.parent_studio();
        let hue = studio.map_or(theme.text_secondary, |s| theme.toolbar(s.slot()).text);
        let label = match (editor.session.studio(), editor.session.drawing(), studio) {
            (Some(s), Some(drawing), _) if roomy => {
                format!("{} · {}", s.id().name(), s.output(drawing))
            }
            (_, _, Some(studio)) => studio.name().to_owned(),
            _ => editor.session.language().badge().to_owned(),
        };
        let glyph = studio.map_or(SpectrumIcon::FileDiagram, studio_icon);
        let mut left = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .min_w(px(40.))
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::BOLD)
                    .child(name_of(&editor.rel).to_owned()),
            )
            .child(chip(theme, glyph, hue, label))
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(editor.status()),
            );
        // the studio's own sub-tabs, when it has more than one kind of drawing
        let tabs = editor.session.studio().map_or_else(Vec::new, |s| s.tabs());
        if tabs.len() > 1 && editor.tab == Tab::Draw {
            for (ix, name) in tabs.iter().enumerate() {
                left = left.child(tag_button(
                    theme,
                    ("studio-tab", ix),
                    *name,
                    ix == editor.studio_tab,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(editor) = this.editor_mut() {
                            editor.studio_tab = ix;
                        }
                        cx.notify();
                    }),
                ));
            }
        }
        if editor.session.drawable() {
            for (tab, id, name) in [
                (Tab::Draw, "draw", t(Key::Draw)),
                (Tab::Code, "code", t(Key::Code)),
            ] {
                left = left.child(tag_button(
                    theme,
                    id,
                    name,
                    editor.tab == tab,
                    cx.listener(move |this, _, window, cx| this.set_tab(tab, window, cx)),
                ));
            }
        }

        let right = Self::header_right(editor, roomy, theme, cx);
        bar.child(title_bar_row().gap(px(8.)).child(left).child(right))
    }

    /// The header's right: Undo and Redo, Style, Compile, Save, Insert and the More menu.
    fn header_right(
        editor: &Editor,
        roomy: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let mut right = div().flex().flex_none().items_center().gap(px(5.));
        if editor.session.drawable() {
            let dim = |on: bool| if on { 1. } else { 0.35 };
            right = right
                .child(
                    div().opacity(dim(editor.session.can_undo())).child(
                        IconButton::plain("undo", IconName::Undo2, theme)
                            .size(24.)
                            .tooltip(t(Key::Undo))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.step(true, window, cx)),
                            ),
                    ),
                )
                .child(
                    div().opacity(dim(editor.session.can_redo())).child(
                        IconButton::plain("redo", IconName::Redo2, theme)
                            .size(24.)
                            .tooltip(t(Key::Redo))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.step(false, window, cx)),
                            ),
                    ),
                );
        }
        // Every diagram language (TikZ, Typst, Mermaid) compiles a preview now (9e DC48).
        let compiles = true;
        if roomy && editor.styled() {
            right = right.child(tag_button(
                theme,
                "style",
                t(Key::Style),
                false,
                cx.listener(|this, _, window, cx| this.show_style(window, cx)),
            ));
        }
        if roomy {
            if compiles {
                right = right.child(
                    tag_button(
                        theme,
                        "compile",
                        t(Key::CompileNow),
                        false,
                        cx.listener(|this, _, window, cx| this.compile(window, cx)),
                    )
                    .tooltip(tip(t(Key::CompileTip))),
                );
            }
            right = right.child(tag_button(
                theme,
                "save",
                t(Key::Save),
                false,
                cx.listener(|this, _, window, cx| this.refresh(window, cx)),
            ));
        }
        right
            .child(
                PillButton::primary("insert", t(Key::Insert))
                    .on_click(cx.listener(|this, _, window, cx| this.insert(window, cx))),
            )
            .child(Self::more_menu(editor, roomy, compiles, theme, cx))
    }

    fn show_style(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.selection.clear();
            editor.fields_for.clear();
        }
        self.set_tab(Tab::Draw, window, cx);
    }

    /// Everything else the header does: the selection's edits, Export, Settings and Delete, and
    /// in a narrow window Style, Compile and Save too.
    fn more_menu(
        editor: &Editor,
        roomy: bool,
        compiles: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        let selected =
            !editor.selection.is_empty() && editor.session.can_draw() && editor.tab == Tab::Draw;
        let can_paste =
            editor.clipboard.is_some() && editor.session.can_draw() && editor.tab == Tab::Draw;
        let exportable = editor.preview.exportable(&editor.on_disk) && !editor.session.is_changed();
        // a plot's data can come from a table in the project's documents (DC43)
        let plots = editor
            .session
            .studio()
            .is_some_and(|s| s.id() == StudioId::Plots);
        let styled = editor.styled();
        let importable = plots && editor.session.can_draw();
        spectrum_ui::icon_menu_button(
            "composer-more",
            t(Key::MoreActions),
            icon(IconName::Ellipsis, 15., theme.text_secondary),
            move |mut menu, _, _| {
                let item =
                    |label: &'static str,
                     enabled: bool,
                     f: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                        let view = view.clone();
                        PopupMenuItem::new(label).disabled(!enabled).on_click(
                            move |_, window, cx| {
                                let _ = view.update(cx, |this, cx| f(this, window, cx));
                            },
                        )
                    };
                if !roomy {
                    if styled {
                        menu = menu.item(item(t(Key::Style), true, Self::show_style));
                    }
                    if compiles {
                        menu = menu.item(item(t(Key::Compile), true, super::ComposerView::compile));
                    }
                    menu = menu
                        .item(item(t(Key::Save), true, super::ComposerView::refresh))
                        .separator();
                }
                if plots {
                    menu = menu
                        .item(item(t(Key::ImportTable), importable, |t, _, cx| {
                            t.open_import_table(cx);
                        }))
                        .separator();
                }
                menu.item(item(t(Key::Copy), selected, |t, _, cx| {
                    t.copy(cx);
                }))
                .item(item(t(Key::Paste), can_paste, |t, w, cx| {
                    let clip = t.editor().and_then(|e| e.clipboard.clone());
                    t.paste(clip, w, cx);
                }))
                .item(item(t(Key::Duplicate), selected, |t, w, cx| {
                    let clip = t.editor().and_then(|e| e.session.copy(&e.selection));
                    t.paste(clip, w, cx);
                }))
                .item(item(t(Key::DeleteSelection), selected, |t, w, cx| {
                    t.remove(w, cx);
                }))
                .separator()
                .item(item(t(Key::ExportPdf), exportable, |t, w, cx| {
                    t.export(false, w, cx);
                }))
                .item(item(t(Key::ExportPng), exportable, |t, w, cx| {
                    t.export(true, w, cx);
                }))
                .separator()
                .item(item(t(Key::ComposerSettings), true, |_, _, cx| {
                    cx.emit(ComposerEvent::OpenSettings);
                }))
                .item(item(t(Key::NewDiagram), true, |t, w, cx| {
                    t.flush();
                    t.show_gallery(w, cx);
                }))
                .separator()
                .item(item(t(Key::DeleteDiagram), true, |t, w, cx| {
                    t.delete(w, cx);
                }))
            },
        )
    }

    fn banners(
        &self,
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out: Vec<gpui_kit::Div> = Vec::new();
        let name = name_of(&editor.rel);
        let button = |id: &'static str,
                      label: &'static str,
                      f: fn(&mut Self, &mut Window, &mut Context<Self>),
                      cx: &mut Context<Self>| {
            tag_button(
                theme,
                id,
                label,
                false,
                cx.listener(move |this, _, window, cx| f(this, window, cx)),
            )
            .into_any_element()
        };
        match editor.disk {
            Disk::InStep => {}
            Disk::DeletedOutside => out.push(banner(
                theme,
                true,
                tf(Key::DeletedOutside, &[("name", &name)]),
                vec![button("keep", t(Key::SaveAgain), Self::keep_mine, cx)],
            )),
            Disk::ChangedOutside => out.push(banner(
                theme,
                true,
                tf(Key::ChangedOutside, &[("name", &name)]),
                vec![
                    button("keep", t(Key::KeepThisVersion), Self::keep_mine, cx),
                    button("reload", t(Key::OpenChanged), Self::reload, cx),
                ],
            )),
        }
        let session = &editor.session;
        let redraw = |cx: &mut Context<Self>| button("redraw", t(Key::Redraw), Self::redraw, cx);
        if let Some(error) = session.paused() {
            let message = &error.message;
            let waiting = match error.line {
                Some(line) => tf(Key::PausedAtLine, &[("message", message), ("line", &line)]),
                None => tf(Key::Paused, &[("message", message)]),
            };
            out.push(banner(theme, false, waiting, vec![redraw(cx)]));
        } else if session.drawable() && session.edited_by_hand() && editor.edited_note {
            let kept = match session.raw_lines() {
                0 => t(Key::EditedByHand).to_owned(),
                1 => t(Key::EditedOneRawLine).to_owned(),
                n => tf(Key::EditedRawLines, &[("n", &n)]),
            };
            out.push(banner(
                theme,
                false,
                kept,
                vec![
                    redraw(cx),
                    button(
                        "keep-code",
                        t(Key::KeepAsCode),
                        |this, _, cx| {
                            if let Some(editor) = this.editor_mut() {
                                editor.edited_note = false;
                            }
                            cx.notify();
                        },
                        cx,
                    ),
                ],
            ));
        }
        let shown = session.studio().zip(session.drawing());
        if let Some(why) = shown.and_then(|(studio, drawing)| studio.sheets_failed(drawing)) {
            out.push(banner(
                theme,
                true,
                tf(Key::SymbolsNotDrawn, &[("why", &why)]),
                vec![button(
                    "retry-symbols",
                    t(Key::TryAgain),
                    |this, _, cx| {
                        if let Some(studio) = this.editor().and_then(|e| e.session.studio()) {
                            studio.retry_sheets();
                        }
                        this.ask_sheets(cx);
                        cx.notify();
                    },
                    cx,
                )],
            ));
        }
        if !session.drawable() {
            let why = match (session.opened(), editor.parent_studio(), session.language()) {
                (_, _, DiagramLanguage::Mermaid) => t(Key::MermaidAsText).to_owned(),
                (Opened::NoStudio, Some(studio), _)
                    if self.options.studios.get(studio).is_some() =>
                {
                    tf(Key::StudioPartial, &[("studio", &studio.name())])
                }
                (Opened::NoStudio, Some(studio), _) => {
                    tf(Key::StudioMissing, &[("studio", &studio.name())])
                }
                _ => t(Key::NoDrawing).to_owned(),
            };
            out.push(banner(theme, false, why, Vec::new()));
        }
        out.into_iter().map(IntoElement::into_any_element).collect()
    }

    /// The drawing surface: the canvas with its floating controls, answering the mouse and keys.
    fn stage(
        &self,
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let slot = editor
            .parent_studio()
            .map_or(StudioId::Graphs.slot(), StudioId::slot);
        let colours = CanvasColours::new(theme, self.prefs.dark, slot, cx);
        let grid = editor.grid();
        let overlay = Overlay {
            selection: editor.selection.clone(),
            marquee: match &editor.drag {
                Some(Drag::Marquee { from, to, .. }) => Some(Rect::spanning(*from, *to)),
                _ => None,
            },
            connecting: match &editor.drag {
                Some(Drag::Draw { from, to }) => Some((*from, *to)),
                Some(Drag::Connect { start, to, .. }) => Some((*start, *to)),
                _ => None,
            },
            tracing: if editor.trace.is_empty() {
                Vec::new()
            } else {
                let mut points = editor.trace.clone();
                points.push(editor.trace_to);
                points
            },
            minimap: self.prefs.minimap,
        };
        let paint = CanvasPaint {
            scene: editor.scene.clone(),
            grid,
            view: editor.view,
            kind: self.prefs.grid,
            every: self.prefs.every,
            colours,
            overlay,
        };
        let focus = theme.accent;
        let weak = cx.entity().downgrade();
        let surface = canvas(
            move |bounds, _, cx| {
                let _ = weak.update(cx, |this, cx| {
                    let Some(editor) = this.editor_mut() else {
                        return;
                    };
                    if editor.pane == bounds {
                        return;
                    }
                    editor.pane = bounds;
                    // a drawing opened is fitted to the window once its size is known
                    if !editor.fitted && bounds.size.width > px(0.) {
                        editor.fitted = true;
                        editor.fit();
                        let me = cx.entity().downgrade();
                        cx.defer(move |cx| {
                            let _ = me.update(cx, |_, cx| cx.notify());
                        });
                    }
                });
            },
            move |bounds, (), window, cx| paint_canvas(bounds, &paint, window, cx),
        )
        .absolute()
        .size_full();
        div()
            .id("composer-stage")
            .key_context(CANVAS_CONTEXT)
            .track_focus(&editor.canvas_focus)
            .relative()
            .flex_1()
            .min_h(px(120.))
            .overflow_hidden()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible(move |s| s.border_color(focus))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_redo))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_cut))
            .on_action(cx.listener(Self::on_paste))
            .on_action(cx.listener(Self::on_duplicate))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_cancel))
            .on_action(cx.listener(Self::on_next_item))
            .on_action(cx.listener(Self::on_previous_item))
            .on_key_down(cx.listener(Self::canvas_key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::canvas_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::canvas_down))
            .on_mouse_move(cx.listener(Self::canvas_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::canvas_up))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::canvas_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::canvas_up))
            .on_scroll(cx.listener(|this, event, _, cx| this.canvas_scroll(event, cx)))
            .child(surface)
            .child(self.canvas_controls(editor, theme, cx))
    }

    /// The floating pill at the canvas's corner: − 100% + Fit Grid.
    fn canvas_controls(
        &self,
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover = theme.bg_hover;
        let step = |id: &'static str, label: String, hint: &'static str| {
            div()
                .id(id)
                .px(px(4.))
                .rounded(px(5.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .icon_label(hint)
                .child(label)
        };
        #[allow(clippy::cast_possible_truncation, reason = "a zoom of 20 to 400")]
        let zoom = format!("{}%", (editor.view.zoom * 100.).round() as i32);
        let view = cx.entity().downgrade();
        let prefs = self.prefs.clone();
        let grid_menu = spectrum_ui::menu_button(
            "canvas-grid",
            div()
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(t(Key::Grid)),
            move |menu, _, _| {
                let kinds = [
                    (ComposerGrid::MajorDots, t(Key::GridMajorDots)),
                    (ComposerGrid::MajorLines, t(Key::GridMajorLines)),
                    (ComposerGrid::Lines, t(Key::GridLines)),
                    (ComposerGrid::Dots, t(Key::GridDots)),
                ];
                let mut menu = menu;
                for (kind, label) in kinds {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(prefs.grid == kind)
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    this.change_prefs(|p| p.grid = kind, cx);
                                });
                            }),
                    );
                }
                let (minimap, dark) = (view.clone(), view.clone());
                menu.separator()
                    .item(
                        PopupMenuItem::new(t(Key::Minimap))
                            .checked(prefs.minimap)
                            .on_click(move |_, _, cx| {
                                let _ = minimap.update(cx, |this, cx| {
                                    this.change_prefs(|p| p.minimap = !p.minimap, cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(t(Key::DarkCanvas))
                            .checked(prefs.dark)
                            .on_click(move |_, _, cx| {
                                let _ = dark.update(cx, |this, cx| {
                                    this.change_prefs(|p| p.dark = !p.dark, cx);
                                });
                            }),
                    )
            },
        );
        div()
            .absolute()
            .right(px(10.))
            .bottom(px(8.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(8.))
            .py(px(2.))
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .shadow_sm()
            .text_size(px(11.))
            .text_color(theme.text_secondary)
            .child(
                step("zoom-out", "−".into(), t(Key::ZoomOut))
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1. / 1.2, cx))),
            )
            .child(div().min_w(px(34.)).text_center().child(zoom))
            .child(
                step("zoom-in", "+".into(), t(Key::ZoomIn))
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.2, cx))),
            )
            .child(
                step("zoom-fit", t(Key::Fit).into(), t(Key::FitHint))
                    .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
            )
            .child(grid_menu)
    }

    /// One open diagram: banners, then the palette, the canvas or the code over the preview, and
    /// the inspector.
    pub(super) fn editing(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.sync_fields(window, cx);
        let Screen::Editor(editor) = &self.screen else {
            return div();
        };
        let drawing = editor.tab == Tab::Draw && editor.session.drawable();
        let centre = if drawing {
            self.stage(editor, theme, cx).into_any_element()
        } else {
            div()
                .flex_1()
                .min_h(px(120.))
                .bg(theme.bg_panel)
                .child(editor.code_view.clone())
                .into_any_element()
        };
        let mut row = div().flex_1().min_h_0().flex();
        if drawing {
            row = row.children(self.palette(editor, theme, cx));
        }
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(centre)
                .children(Self::preview_pane(editor, theme, cx)),
        );
        if drawing {
            row = row.child(Self::inspector(
                editor,
                self.project_loads.as_ref(),
                theme,
                cx,
            ));
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(self.banners(editor, theme, cx))
            .child(row)
    }

    pub(super) fn failed(
        theme: &SpectrumTheme,
        rel: &str,
        why: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tf(Key::CouldntOpen, &[("rel", &rel)])),
            )
            .child(div().text_color(theme.text_secondary).child(why.to_owned()))
            .child(
                PillButton::primary("new-diagram", t(Key::DrawNewDiagram))
                    .on_click(cx.listener(|this, _, window, cx| this.show_gallery(window, cx))),
            )
    }
}
