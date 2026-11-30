//! Drawing the workspace: title bar (view switcher, Compile and its engine menu), the sidebar,
//! the editor pane with its toolbar and tabs, the PDF pane and the Tools panel (Snippet B).

use super::documents::Preview;
use super::tools::TOOLS_HEIGHT;
use super::{ViewMode, WorkspaceEvent, WorkspaceView};
use crate::actions::{
    CloseTab, CompileOpenDocument, CompileProject, RecompileAll, RecompileFromScratch,
    SaveCheckpoint, SaveFile, ShowCommandPalette, ShowEditorAndPdf, ShowEditorOnly, ShowPdfOnly,
    StopCompile, ToggleAssistant, ToggleSidebar, ToggleTools,
};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, Image, ImageFormat, IntoElement, MouseButton,
    MouseDownEvent, ObjectFit, ParentElement, Render, Styled, StyledImage, Window, div, img,
    prelude::*, px,
};
use spectrum_core::UserNotice;
use spectrum_theme::{ColourStyle, SIDEBAR_WIDTH, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::menu::ContextMenuExt;
use spectrum_ui::resizable::{h_resizable, resizable_panel};
use spectrum_ui::{
    IconButton, PalettePill, PillButton, Segmented, SpectrumIcon, SplitButton, TITLE_BAR_HEIGHT,
    TitleBar, Tone, icon, pane_bar, panel, sheet, sheet_actions, shortcut_label, show_notice,
};
use std::sync::Arc;

/// The editor toolbar, left to right along the calm pastel spectrum: warm authoring, then cool
/// inspection and AI (plan Section 3).
const TOOLBAR: [(ToolbarSlot, SpectrumIcon, &str, &str); 10] = [
    (
        ToolbarSlot::Insert,
        SpectrumIcon::Insert,
        "Insert",
        "the editor",
    ),
    (
        ToolbarSlot::Figure,
        SpectrumIcon::Figure,
        "Figure",
        "the editor",
    ),
    (
        ToolbarSlot::Table,
        SpectrumIcon::Table,
        "Table",
        "the editor",
    ),
    (
        ToolbarSlot::Diagram,
        SpectrumIcon::Diagram,
        "Diagram",
        "the diagram composer",
    ),
    (
        ToolbarSlot::Jyutping,
        SpectrumIcon::Jyutping,
        "Jyutping",
        "the converters",
    ),
    (
        ToolbarSlot::Insights,
        SpectrumIcon::Insights,
        "Insights",
        "the editor",
    ),
    (
        ToolbarSlot::Grammar,
        SpectrumIcon::Grammar,
        "Grammar",
        "the checkers' editor wiring",
    ),
    (
        ToolbarSlot::Tools,
        SpectrumIcon::Tools,
        "Tools",
        "the compile and version panels",
    ),
    (
        ToolbarSlot::Assistant,
        SpectrumIcon::Assistant,
        "Assistant",
        "the assistant",
    ),
    (
        ToolbarSlot::Agent,
        SpectrumIcon::Agent,
        "Agent",
        "the agent",
    ),
];

/// Says plainly that a control's feature isn't in this build yet.
pub(super) fn not_built(window: &mut Window, cx: &mut App, name: &str, comes_with: &str) {
    let notice = UserNotice::new(
        format!("{name} isn't in this build yet"),
        format!("It arrives with {comes_with}."),
    );
    show_notice(window, cx, &notice, Tone::Info);
}

/// A clearly labelled empty slot that another part of the rewrite fills.
fn slot(
    theme: &SpectrumTheme,
    glyph: SpectrumIcon,
    title: String,
    line: &'static str,
) -> gpui_kit::Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(icon(glyph, 28., theme.text_tertiary))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_secondary)
                .child(title),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(line),
        )
}

/// The Spectrum mark's SVG with its frame in `ink`, so its own pastel bars show on either theme
/// (GPUI draws an icon in one colour, and an image's `currentColor` as black).
fn mark_image(ink: gpui_kit::Hsla, cx: &App) -> Option<Arc<Image>> {
    let svg = cx
        .asset_source()
        .load(&SpectrumIcon::SpectrumMark.path())
        .ok()??;
    let rgb = gpui_kit::Rgba::from(ink);
    // channels are 0..=1
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = |channel: f32| (channel * 255.).round() as u8;
    let ink = format!("#{:02x}{:02x}{:02x}", byte(rgb.r), byte(rgb.g), byte(rgb.b));
    let svg = String::from_utf8_lossy(&svg).replace("currentColor", &ink);
    Some(Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        svg.into_bytes(),
    )))
}

impl WorkspaceView {
    /// The mark beside "Spectrum": pastel bars in Spectrum style, one colour in Simple.
    fn mark(&self, theme: &SpectrumTheme) -> AnyElement {
        match &self.mark {
            Some((_, image)) if theme.style == ColourStyle::Spectrum => img(image.clone())
                .size(px(19.))
                .flex_none()
                .into_any_element(),
            _ => icon(SpectrumIcon::SpectrumMark, 19., theme.text_secondary).into_any_element(),
        }
    }

    fn title_bar(
        &self,
        theme: &SpectrumTheme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let file = self
            .open_file
            .as_ref()
            .map(|f| format!("/ {}", f.to_string_lossy().replace('\\', "/")))
            .unwrap_or_default();
        // the left gives way first (the file name, then the project's), so Compile never clips
        let left = div()
            .flex_shrink(1.)
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(theme.text_secondary)
            .child(
                IconButton::plain("projects", SpectrumIcon::Home, theme)
                    .tooltip("Projects")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(WorkspaceEvent::ShowProjects))),
            )
            .child(
                IconButton::plain("sidebar", SpectrumIcon::Sidebar, theme)
                    .active(self.sidebar_open)
                    .tooltip("Show or hide the sidebar")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx)),
            )
            // no version here: it is in the sidebar's Settings row
            .child(div().ml(px(4.)).child(self.mark(theme)))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text)
                    .child("Spectrum"),
            )
            .child("—")
            .child(self.switcher_button(theme, cx))
            .child(div().min_w_0().truncate().child(file));
        let pill = PalettePill::new("palette-pill", "Search commands & files…")
            .keys(shortcut_label(
                &ShowCommandPalette,
                &["Spectrum Workspace"],
                window,
            ))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowCommandPalette), cx));
        let views = Segmented::new("view-mode")
            .icon_item(SpectrumIcon::LayoutEditor)
            .icon_item(SpectrumIcon::LayoutSplit)
            .icon_item(SpectrumIcon::LayoutPdf)
            .selected(match self.view {
                ViewMode::Editor => 0,
                ViewMode::Split => 1,
                ViewMode::Pdf => 2,
            })
            .on_select(|&ix, window, cx| {
                let action: Box<dyn gpui_kit::Action> = match ix {
                    0 => Box::new(ShowEditorOnly),
                    1 => Box::new(ShowEditorAndPdf),
                    _ => Box::new(ShowPdfOnly),
                };
                window.dispatch_action(action, cx);
            });
        // a newer Spectrum: the pill before Compile (session 10a)
        let update_pill = crate::update::pill(theme, cx);
        let checkpoint_tip = shortcut_label(&SaveCheckpoint, &["Workspace"], window).map_or_else(
            || "Save checkpoint".to_owned(),
            |keys| format!("Save checkpoint ({keys})"),
        );
        let right = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(8.))
            .pr(px(10.))
            .child(views)
            .children(update_pill)
            .child(
                IconButton::plain("save-checkpoint", SpectrumIcon::Checkpoint, theme)
                    .tooltip(checkpoint_tip)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(SaveCheckpoint), cx);
                    }),
            )
            .child(
                // while it runs, Compile is Stop
                SplitButton::primary(
                    "compile",
                    if self.compiling { "Stop" } else { "Compile" },
                    theme,
                )
                .compiling(self.compiling)
                .on_click({
                    let compiling = self.compiling;
                    move |_, window, cx| {
                        if compiling {
                            window.dispatch_action(Box::new(StopCompile), cx);
                        } else {
                            window.dispatch_action(Box::new(CompileProject), cx);
                        }
                    }
                })
                .on_menu(cx.listener(|this, _, _, cx| this.toggle_compile_menu(cx))),
            );
        TitleBar::new()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(theme.bg_app)
            .border_color(theme.border)
            .child(
                crate::window_state::title_row(window)
                    .child(left)
                    .child(pill)
                    .child(right),
            )
    }

    /// A template's working copy (2.8's bar): Save template keeps the changes in the template, Done
    /// closes the copy (asking first when changes aren't saved).
    fn template_bar(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let id = self.template_draft.clone()?;
        let paths = cx.try_global::<crate::shell::Paths>()?.0.clone();
        let (root, save_paths) = (self.root.clone(), paths.clone());
        let save = spectrum_ui::PillButton::secondary("template-save", "Save template").on_click(
            move |_, window, cx| {
                let (root, paths) = (root.clone(), save_paths.clone());
                let task = cx
                    .background_executor()
                    .spawn(async move { crate::home::templates(&paths).save_draft(&root) });
                window
                    .spawn(cx, async move |cx| {
                        let saved = task.await;
                        let _ = cx.update(|window, cx| match saved {
                            Ok(t) => {
                                let n = UserNotice::new(
                                    format!("Saved the “{}” template.", t.label),
                                    "",
                                );
                                show_notice(window, cx, &n, Tone::Success);
                            }
                            Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
                        });
                    })
                    .detach();
            },
        );
        let as_new = PillButton::secondary("template-save-as", "Save as new template…")
            .on_click(cx.listener(|this, _, window, cx| this.begin_save_as_template(window, cx)));
        let root = self.root.clone();
        let entity = cx.entity().downgrade();
        let done = spectrum_ui::PillButton::primary("template-done", "Done").on_click(
            move |_, window, cx| {
                let close = |discard: bool, window: &mut Window, cx: &mut App| {
                    let (root, paths, entity) = (root.clone(), paths.clone(), entity.clone());
                    let (job_root, job_paths) = (root.clone(), paths.clone());
                    let task = cx.background_executor().spawn(async move {
                        crate::home::templates(&job_paths).close_draft(&job_root, discard)
                    });
                    window
                        .spawn(cx, async move |cx| {
                            let closed = task.await;
                            let _ = cx.update(|window, cx| match closed {
                                Ok(()) => {
                                    let _ = entity
                                        .update(cx, |_, cx| cx.emit(WorkspaceEvent::ShowProjects));
                                }
                                Err(spectrum_core::CoreError::UnsavedTemplate) => {
                                    let (root, paths, entity) =
                                        (root.clone(), paths.clone(), entity.clone());
                                    spectrum_ui::confirm(
                                        window,
                                        cx,
                                        "Close without saving the template?".into(),
                                        "Your changes since the last Save template are lost."
                                            .into(),
                                        "Close".into(),
                                        move |_, cx| {
                                            let (root, paths, entity) =
                                                (root.clone(), paths.clone(), entity.clone());
                                            cx.background_executor()
                                                .spawn(async move {
                                                    crate::home::templates(&paths)
                                                        .close_draft(&root, true)
                                                })
                                                .detach();
                                            let _ = entity.update(cx, |_, cx| {
                                                cx.emit(WorkspaceEvent::ShowProjects);
                                            });
                                        },
                                    );
                                }
                                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
                            });
                        })
                        .detach();
                };
                close(false, window, cx);
            },
        );
        Some(
            div()
                .flex_none()
                .h(px(40.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .bg(theme.accent_soft)
                .border_b_1()
                .border_color(theme.border)
                .text_size(px(13.))
                .child(icon(SpectrumIcon::Editor, 15., theme.accent))
                .child(
                    div().flex_1().min_w_0().truncate().child(format!(
                        "You’re editing a copy of the “{id}” template. Save template keeps your changes in it."
                    )),
                )
                .child(save)
                .child(as_new)
                .child(done),
        )
    }

    /// The "Save as new template" name sheet over the workspace: a name, prefilled with this
    /// working copy's own plus " copy".
    fn template_name_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.template_prompt.as_ref()?;
        let entity = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = entity.update(cx, Self::cancel_save_as_template);
        };
        let body = div()
            .child(
                div()
                    .px(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(
                                "A template of your own, from this working copy. The template you are editing stays as it is.",
                            ),
                    )
                    .child(Input::new(&prompt.input)),
            )
            .child(sheet_actions([
                PillButton::secondary("template-name-cancel", "Cancel")
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_save_as_template(cx)))
                    .into_any_element(),
                PillButton::primary("template-name-ok", "Save as new template")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.finish_save_as_template(window, cx)),
                    )
                    .into_any_element(),
            ]));
        Some(
            sheet(
                "template-name-sheet",
                theme,
                420.,
                "Save as new template",
                dismiss,
                body,
            )
            .into_any_element(),
        )
    }

    /// The project's name, opening the project switcher (Home's folders and projects).
    fn switcher_button(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // a long project name ends in an ellipsis (the switcher shows it whole)
        let label = div()
            .max_w(px(160.))
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(theme.text_secondary)
            .child(div().min_w_0().truncate().child(self.name.clone()))
            .child(icon(SpectrumIcon::ChevronDown, 11., theme.text_tertiary));
        let data = self.switcher.clone();
        let entity = cx.entity().downgrade();
        let pick: crate::switcher::OnPick = std::rc::Rc::new(move |to, _, cx| {
            let _ = entity.update(cx, |_, cx| cx.emit(WorkspaceEvent::Switch(to)));
        });
        spectrum_ui::menu_button(
            "project-switcher",
            label,
            move |menu, window, cx| match &data {
                Some(data) => crate::switcher::menu(
                    data,
                    crate::switcher::start(data).as_deref(),
                    &pick,
                    menu,
                    window,
                    cx,
                ),
                None => menu.item(
                    spectrum_ui::menu::PopupMenuItem::new("Reading the projects…").disabled(true),
                ),
            },
        )
    }

    /// The open files as tabs: a dot for unsaved changes, "deleted" for a file that went.
    fn tab_strip(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hover = theme.bg_hover;
        let tabs = self.docs.iter().enumerate().map(|(ix, doc)| {
            let name = doc
                .rel
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let active = self.open_file.as_ref() == Some(&doc.rel);
            let dirty = doc.document.read(cx).document().is_dirty();
            let (open, close) = (doc.rel.clone(), doc.rel.clone());
            div()
                .id(("tab", ix))
                .h(px(24.))
                .pl(px(9.))
                .pr(px(3.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.))
                .rounded(px(8.))
                .text_size(px(12.))
                .text_color(if active {
                    theme.text
                } else {
                    theme.text_secondary
                })
                .when(active, |d| {
                    d.bg(theme.bg_selected).font_weight(FontWeight::MEDIUM)
                })
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .when(doc.deleted, Styled::line_through)
                .child(name)
                .when(doc.deleted, |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child("deleted"),
                    )
                })
                .when(dirty, |d| {
                    d.child(div().size(px(6.)).rounded_full().bg(theme.text_tertiary))
                })
                .child(
                    div()
                        .id(("tab-close", ix))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .text_size(px(14.))
                        .text_color(theme.text_tertiary)
                        .hover(move |s| s.bg(hover))
                        .child("×")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_tab(&close, window, cx);
                        })),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.open(&open, window, cx)))
        });
        div()
            .id("tabs")
            .flex_none()
            .h(px(30.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(2.))
            .overflow_x_scroll()
            .border_b_1()
            .border_color(theme.border)
            .children(tabs)
    }

    /// An image, or a card for a file that isn't text, in the editor's place.
    fn preview_pane(&self, preview: &Preview, theme: &SpectrumTheme) -> AnyElement {
        let name = self
            .open_file
            .as_ref()
            .map(|f| f.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        match preview {
            Preview::Image(path) => div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .p(px(24.))
                .child(
                    img(path.clone())
                        .max_w_full()
                        .max_h(gpui_kit::relative(0.85))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child(name),
                )
                .into_any_element(),
            Preview::Binary(size) => {
                let size = if *size >= 1 << 20 {
                    format!("{}.{} MB", size >> 20, ((size % (1 << 20)) * 10) >> 20)
                } else {
                    format!("{} kB", size.div_ceil(1024))
                };
                slot(
                    theme,
                    SpectrumIcon::FileImage,
                    name,
                    "This file isn’t text, so there’s nothing to edit.",
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child(size),
                )
                .into_any_element()
            }
        }
    }

    /// The editor's right-click menu: 2.8's items for the file's kind, the selection and Tinymist.
    fn editor_menu(
        &self,
        doc: &super::documents::OpenDoc,
        cx: &App,
    ) -> impl Fn(
        spectrum_ui::menu::PopupMenu,
        &mut Window,
        &mut Context<spectrum_ui::menu::PopupMenu>,
    ) -> spectrum_ui::menu::PopupMenu
    + 'static {
        let language = spectrum_editor::Language::from_path(&doc.rel);
        let latex = language == Some(spectrum_editor::Language::Latex);
        let typst = language == Some(spectrum_editor::Language::Typst);
        let formats = typst && self.server(spectrum_lsp::ServerKind::Tinymist).is_some();
        let selected = !doc
            .editor
            .read(cx)
            .selections()
            .primary()
            .range()
            .is_empty();
        move |menu, _, cx| {
            // the editor's own actions, by name: it keeps the types to itself
            let editor = |menu: spectrum_ui::menu::PopupMenu, label, name| match cx
                .build_action(name, None)
            {
                Ok(action) => menu.menu(label, action),
                Err(_) => menu,
            };
            let mut menu = editor(menu, "Cut", "editor::Cut");
            menu = editor(menu, "Copy", "editor::Copy");
            menu = editor(menu, "Paste", "editor::Paste").separator();
            if latex {
                menu = menu
                    .menu_with_disabled(
                        "Wrap in Jyutping scope",
                        Box::new(crate::actions::WrapInJyutpingScope),
                        !selected,
                    )
                    .menu_with_disabled(
                        "Add Jyutping to selection (\\xjyutping*)",
                        Box::new(crate::actions::AddJyutpingToSelection),
                        !selected,
                    )
                    .separator();
                menu = editor(menu, "Preview this figure", "editor::PreviewFigure");
            }
            menu = menu.menu(
                "Cite from Zotero…",
                Box::new(crate::actions::CiteFromZotero),
            );
            if formats {
                menu = editor(menu, "Format document", "editor::FormatDocument");
            }
            menu.menu("Add to-do here", Box::new(crate::actions::AddTodoHere))
        }
    }

    pub(super) fn editor_pane(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tools_open = self.tools_open;
        let assistant_open = self.assistant_open();
        let insights_open = self.insights_open();
        let grammar_open = self.grammar_open();
        let agent_open = self.agent_open();
        let agent_dot = self.agent_dot_colour(theme, cx);
        let insert = self.insert_button(theme, cx);
        let button = |(slot, glyph, name, comes_with): (
            ToolbarSlot,
            SpectrumIcon,
            &'static str,
            &'static str,
        )| {
            let button = IconButton::pastel(name, glyph, slot, theme).tooltip(name);
            let button = if slot == ToolbarSlot::Agent {
                button.active(agent_open).on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::actions::ToggleAgent), cx);
                })
            } else if slot == ToolbarSlot::Tools {
                button
                    .active(tools_open)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleTools), cx))
            } else if slot == ToolbarSlot::Insights {
                button.active(insights_open).on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::actions::ToggleInsights), cx);
                })
            } else if slot == ToolbarSlot::Grammar {
                button.active(grammar_open).on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::actions::CheckGrammar), cx);
                })
            } else if slot == ToolbarSlot::Assistant {
                button.active(assistant_open).on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(ToggleAssistant), cx);
                })
            } else if slot == ToolbarSlot::Figure || slot == ToolbarSlot::Table {
                let tab = if slot == ToolbarSlot::Figure {
                    crate::insert::FloatsTab::Figure
                } else {
                    crate::insert::FloatsTab::Table
                };
                button.on_click(
                    cx.listener(move |this, _, window, cx| this.open_floats(tab, window, cx)),
                )
            } else if slot == ToolbarSlot::Diagram {
                button.on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::actions::DrawDiagram), cx);
                })
            } else {
                button.on_click(move |_, window, cx| not_built(window, cx, name, comes_with))
            };
            super::agent::with_dot(
                button,
                (slot == ToolbarSlot::Agent).then_some(agent_dot).flatten(),
                theme,
            )
        };
        let (warm, cool) = TOOLBAR.split_at(5);
        let body = if let Some(preview) = &self.preview {
            self.preview_pane(preview, theme)
        } else if let Some(doc) = self.active() {
            div()
                .id("editor-area")
                .size_full()
                // a double-click (2.8) or Cmd/Ctrl-click shows the line in the PDF; the editor
                // has moved the cursor there by the time this runs
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, event: &MouseDownEvent, window, cx| {
                        if event.click_count == 2 || event.modifiers.secondary(cx) {
                            cx.defer_in(window, Self::show_in_pdf);
                        }
                    }),
                )
                .child(doc.editor.clone())
                .context_menu(self.editor_menu(doc, cx))
                .into_any_element()
        } else {
            let title = self.open_file.as_ref().map_or_else(
                || "No file open".to_owned(),
                |f| f.to_string_lossy().replace('\\', "/"),
            );
            let line = if self.open_file.is_some() {
                "Opening…"
            } else {
                "Choose a file in the sidebar, or press Cmd/Ctrl+P."
            };
            slot(theme, SpectrumIcon::FileText, title, line).into_any_element()
        };
        panel(theme)
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                pane_bar(theme)
                    .child(insert)
                    .children(warm[1..].iter().copied().map(button))
                    .child(div().flex_1())
                    .children(cool.iter().copied().map(button)),
            )
            .when(!self.docs.is_empty(), |d| {
                d.child(self.tab_strip(theme, cx))
            })
            .child(div().flex_1().min_h_0().bg(theme.bg_code).child(body))
            .children(self.usages_panel(theme, cx))
            .children(self.figure_panel(theme, cx))
    }

    fn pdf_pane(&mut self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        // session 4c: the layout kept, the Outline in the PDF's Contents, Live and the preview
        self.remember_view(cx);
        self.sync_source_contents(cx);
        self.sync_pdf_notes(cx);
        let live_bar = self.live_bar(theme, cx);
        let body = match self.live_output() {
            // Check grammar in the PDF's place (session 5d)
            _ if self.grammar_open() => match self.grammar() {
                Some(panel) => return div().size_full().child(panel.clone()).into_any_element(),
                None => self.pdf.clone().into_any_element(),
            },
            // Document insights in the PDF's place (session 11d)
            _ if self.insights_open() => match self.insights() {
                Some(panel) => return div().size_full().child(panel.clone()).into_any_element(),
                None => self.pdf.clone().into_any_element(),
            },
            // the agent workspace in the PDF's place (session 6e)
            _ if self.agent_open() => match self.agent() {
                Some(panel) => return div().size_full().child(panel).into_any_element(),
                None => self.pdf.clone().into_any_element(),
            },
            Some(lines) => {
                Self::live_pane(lines, self.compile_status_line(), theme).into_any_element()
            }
            None => self
                .preview_body()
                .unwrap_or_else(|| self.pdf.clone().into_any_element()),
        };
        // a chapter typeset alone is named, with the way back to the whole document (PDF23)
        let only = self
            .last_compile
            .as_ref()
            .and_then(|l| l.only.clone())
            .filter(|_| self.live_output().is_none());
        let hover = theme.bg_hover;
        let bar = only.map(|chapter| {
            pane_bar(theme)
                .gap(px(8.))
                .text_size(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.text_secondary)
                        .child(format!("Only {chapter}")),
                )
                .child(
                    div()
                        .id("whole-document")
                        .h(px(22.))
                        .px(px(9.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(theme.border)
                        .text_color(theme.text)
                        .hover(move |s| s.bg(hover))
                        .cursor_pointer()
                        .child("Whole document")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.compile_with(
                                super::CompileAsk {
                                    whole: true,
                                    ..Default::default()
                                },
                                window,
                                cx,
                            );
                        })),
                )
        });
        panel(theme)
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(bar)
            .children(live_bar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    // Biber couldn't be fetched: the way to get it, over the PDF (2.8's notice)
                    .children(
                        self.biber_card("pdf-download-biber", theme, cx)
                            .filter(|_| self.live_output().is_none())
                            .map(|card| {
                                div()
                                    .absolute()
                                    .top(px(8.))
                                    .left(px(8.))
                                    .right(px(8.))
                                    .shadow_md()
                                    .child(card)
                            }),
                    ),
            )
            .into_any_element()
    }
}

/// A pane inside the resizable group: half the 8 px gap on each side, so neighbours sit 8 px apart
/// with the drag handle in between.
fn gap(child: impl IntoElement) -> AnyElement {
    div().size_full().p(px(4.)).child(child).into_any_element()
}

impl Render for WorkspaceView {
    #[allow(
        clippy::too_many_lines,
        reason = "the window's actions and layout in one place"
    )]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        // drawn once a theme: the same image is the same texture every frame
        if self.mark.as_ref().is_none_or(|(ink, _)| *ink != theme.text) {
            self.mark = mark_image(theme.text, cx).map(|image| (theme.text, image));
        }
        let sidebar = self.sidebar(&theme, cx);
        self.restore_split(window, cx);
        let panes = h_resizable("editor-pdf")
            .with_state(&self.split)
            .child(
                resizable_panel()
                    .size(px(560.))
                    .size_range(px(280.)..px(10_000.))
                    .visible(self.view != ViewMode::Pdf)
                    .child(gap(self.editor_column(&theme, cx))),
            )
            .child(
                resizable_panel()
                    .size(px(430.))
                    .size_range(px(240.)..px(10_000.))
                    .visible(self.view != ViewMode::Editor)
                    .child(gap(self.pdf_pane(&theme, cx))),
            );
        let main = div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().child(panes))
            .when(self.tools_open, |d| {
                d.child(
                    div()
                        .flex_none()
                        .h(px(TOOLS_HEIGHT))
                        .p(px(4.))
                        .child(self.tools_panel(&theme, cx)),
                )
            });
        div()
            .id("workspace")
            .track_focus(&self.focus_handle)
            .key_context("Workspace")
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_new_file))
            .on_action(cx.listener(Self::on_new_folder))
            .on_action(cx.listener(Self::on_rename))
            .on_action(
                cx.listener(|this, _: &crate::actions::EditDiagram, window, cx| {
                    this.edit_selected_diagram(window, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::actions::DrawDiagram, window, cx| {
                    this.open_composer(None, window, cx);
                }),
            )
            .on_action(cx.listener(Self::on_bin))
            .on_action(cx.listener(Self::on_refresh))
            .on_action(cx.listener(|this, _: &CompileProject, window, cx| {
                this.show_pdf_pane(cx);
                this.compile(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &StopCompile, _, cx| this.stop_compile(cx)))
            .on_action(cx.listener(|this, _: &CompileOpenDocument, window, cx| {
                this.show_pdf_pane(cx);
                let doc = this
                    .open_file
                    .clone()
                    .filter(|f| super::compile::is_document(f));
                this.compile_with(
                    super::CompileAsk {
                        doc,
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &RecompileFromScratch, window, cx| {
                this.show_pdf_pane(cx);
                this.compile_with(
                    super::CompileAsk {
                        fresh: true,
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &RecompileAll, window, cx| {
                this.show_pdf_pane(cx);
                // the documents are read when the menu opens; without them, the compile target alone
                if this.menu_info.docs.is_empty() {
                    this.compile(false, window, cx);
                } else {
                    this.recompile_all(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SaveFile, window, cx| this.save_active(window, cx)))
            .on_action(cx.listener(|this, _: &SaveCheckpoint, window, cx| {
                this.save_checkpoint(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(rel) = this.open_file.clone() {
                    this.close_tab(&rel, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowEditorOnly, window, cx| {
                this.set_view_mode(ViewMode::Editor, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowEditorAndPdf, window, cx| {
                this.set_view_mode(ViewMode::Split, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowPdfOnly, window, cx| {
                this.set_view_mode(ViewMode::Pdf, window, cx);
            }))
            .on_action(cx.listener(Self::on_toggle_assistant))
            .on_action(cx.listener(Self::on_toggle_agent))
            .on_action(cx.listener(Self::on_toggle_references))
            .on_action(cx.listener(Self::on_toggle_insights))
            .on_action(
                cx.listener(|this, _: &crate::actions::SyncWithGitHub, window, cx| {
                    this.sync_from_palette(window, cx);
                }),
            )
            .on_action(cx.listener(Self::on_check_grammar))
            .on_action(cx.listener(Self::on_add_todo_here))
            .on_action(
                cx.listener(|this, _: &crate::actions::WrapInJyutpingScope, _, cx| {
                    this.jyutping_wrap(spectrum_convert::jyutping::WrapKind::Scope, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::actions::AddJyutpingToSelection, _, cx| {
                    this.jyutping_wrap(spectrum_convert::jyutping::WrapKind::Star, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::actions::CiteFromZotero, window, cx| {
                    let research = this.research(window, cx);
                    research.update(cx, crate::research::ResearchPanel::zotero_pick);
                }),
            )
            .on_action(cx.listener(Self::on_suggest))
            .on_action(
                cx.listener(|this, _: &crate::actions::InsertFigure, window, cx| {
                    this.open_floats(crate::insert::FloatsTab::Figure, window, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::actions::InsertTable, window, cx| {
                    this.open_floats(crate::insert::FloatsTab::Table, window, cx);
                }),
            )
            .on_action(cx.listener(|this, _: &ToggleTools, _, cx| {
                this.set_tools_open(!this.tools_open, cx);
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg_app)
            .text_color(theme.text)
            .child(self.title_bar(&theme, window, cx))
            .children(self.template_bar(&theme, cx))
            .children(self.copy_banner(&theme, cx))
            .child(
                div().flex_1().min_h_0().p(px(4.)).child(
                    h_resizable("workspace-panes")
                        .with_state(&self.panes)
                        .child(
                            resizable_panel()
                                .size(px(SIDEBAR_WIDTH))
                                .size_range(px(200.)..px(440.))
                                .fixed()
                                .visible(self.sidebar_open)
                                .child(gap(sidebar)),
                        )
                        .child(resizable_panel().child(main)),
                ),
            )
            .children(self.rename_sheet(&theme, cx))
            .children(self.github_sheet(&theme, cx))
            .children(self.disk_sheet(&theme, cx))
            .children(self.todo_prompt(&theme, cx))
            .children(self.template_name_sheet(&theme, cx))
            .children(self.floats().cloned())
            .children(self.review_reader(cx))
            .children(self.instructions_sheet.as_ref().map(|(s, _)| s.clone()))
            .when(self.compile_menu, |d| {
                // a click anywhere else (the chevron too) closes the menu
                d.child(div().absolute().inset_0().occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.compile_menu = false;
                        cx.notify();
                    }),
                ))
                .child(self.compile_menu_card(&theme, window, cx))
            })
    }
}
