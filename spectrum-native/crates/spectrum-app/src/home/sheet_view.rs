//! How Home's sheets look: each `Sheet` drawn over Home (the views of their own draw themselves).

use super::sheets::{PromptFor, Sheet, caption, field};
use super::{HomeView, Kind, tilde};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled, Window, div, prelude::*,
    px,
};
use spectrum_core::folders::Item;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, Segmented, SpectrumIcon, dot, icon, sheet, sheet_actions};

impl HomeView {
    fn move_rows(
        &self,
        items: &[Item],
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        let mut stack: Vec<(Option<String>, usize)> = vec![(None, 0)];
        let moving: Vec<&str> = items
            .iter()
            .filter_map(|i| match i {
                Item::Folder(f) => Some(f.as_str()),
                Item::Project(_) => None,
            })
            .collect();
        let mut order: Vec<(Option<String>, String, usize)> = vec![(None, "Home".into(), 0)];
        while let Some((parent, depth)) = stack.pop() {
            for f in self.tree.children(parent.as_deref()).into_iter().rev() {
                if moving.iter().any(|m| self.tree.is_within(&f.id, m)) {
                    continue;
                }
                stack.push((Some(f.id.clone()), depth + 1));
            }
            if let Some(id) = parent {
                let name = self
                    .tree
                    .folder(&id)
                    .map(|f| f.name.clone())
                    .unwrap_or_default();
                order.push((Some(id), name, depth));
            }
        }
        for (ix, (id, name, depth)) in order.into_iter().enumerate() {
            let items = items.to_vec();
            let hover = theme.bg_hover;
            #[allow(clippy::cast_precision_loss)]
            let indent = depth as f32 * 16.;
            let glyph = match id.as_deref().and_then(|i| self.tree.folder(i)) {
                Some(f) => super::sidebar::folder_glyph(theme, f, 15.),
                None => icon(SpectrumIcon::Home, 15., theme.text_secondary).into_any_element(),
            };
            rows.push(
                div()
                    .id(("move-to", ix))
                    .h(px(30.))
                    .pl(px(10. + indent))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .text_size(px(13.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(glyph)
                    .child(name)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_sheet(window, cx);
                        this.move_items(items.clone(), id.clone(), window, cx);
                    }))
                    .into_any_element(),
            );
        }
        rows
    }

    pub(super) fn render_sheet(
        &self,
        theme: &SpectrumTheme,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet_ref = self.sheet.as_ref()?;
        let dismiss = {
            let entity = cx.entity();
            move |window: &mut Window, cx: &mut gpui_kit::App| {
                entity.update(cx, |this, cx| this.close_sheet(window, cx));
            }
        };
        let cancel = cx.listener(|this, _, window, cx| this.close_sheet(window, cx));
        let body = |content: Vec<AnyElement>| {
            div()
                .px(px(20.))
                .pb(px(4.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(content)
        };
        Some(match sheet_ref {
            Sheet::Customise(v) => v.clone().into_any_element(),
            Sheet::Gallery(v) => v.clone().into_any_element(),
            Sheet::Universe(v) => v.clone().into_any_element(),
            Sheet::Convert { view, .. } => view.clone().into_any_element(),
            Sheet::Prompt(what, input) => {
                let (title, ok) = match what {
                    PromptFor::NewFolder(_) => ("New folder", "Create"),
                    PromptFor::RenameFolder(_) => ("Rename folder", "Rename"),
                    PromptFor::RenameProject(_) => ("Rename project", "Rename"),
                    PromptFor::RenameTag(_) => ("Rename tag", "Rename"),
                };
                sheet(
                    "prompt-sheet",
                    theme,
                    400.,
                    title,
                    dismiss,
                    div()
                        .child(body(vec![field(theme, input).into_any_element()]))
                        .child(sheet_actions([
                            PillButton::secondary("prompt-cancel", "Cancel")
                                .on_click(cancel)
                                .into_any_element(),
                            PillButton::primary("prompt-ok", ok)
                                .on_click(cx.listener(|this, _, w, cx| this.finish_prompt(w, cx)))
                                .into_any_element(),
                        ])),
                )
                .into_any_element()
            }
            Sheet::Tags(p, input) => {
                let mut all: Vec<String> = self
                    .projects
                    .iter()
                    .flat_map(|q| q.tags.iter().cloned())
                    .collect();
                all.sort_by(|a, b| spectrum_core::folders::by_name(a, b));
                all.dedup();
                let rows: Vec<AnyElement> = all
                    .into_iter()
                    .enumerate()
                    .map(|(ix, tag)| {
                        let on = p.tags.contains(&tag);
                        let colour = super::sidebar::tag_tint(
                            theme,
                            spectrum_core::folders::tag_colour(&tag, &self.tag_colours),
                        );
                        let p = p.clone();
                        let hover = theme.bg_hover;
                        div()
                            .id(("tag-choice", ix))
                            .h(px(30.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .text_size(px(13.))
                            .child(div().w(px(14.)).when(on, |d| {
                                d.child(icon(SpectrumIcon::Check, 14., theme.accent))
                            }))
                            .child(dot(colour, 8.))
                            .child(tag.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let mut tags = p.tags.clone();
                                if let Some(ix) = tags.iter().position(|t| *t == tag) {
                                    tags.remove(ix);
                                } else {
                                    tags.push(tag.clone());
                                }
                                this.set_project_tags(&p, tags, window, cx);
                            }))
                            .into_any_element()
                    })
                    .collect();
                sheet(
                    "tags-sheet",
                    theme,
                    380.,
                    format!("Tags for “{}”", p.name),
                    dismiss,
                    div()
                        .child(body(vec![
                            div().flex().flex_col().children(rows).into_any_element(),
                            field(theme, input).into_any_element(),
                            caption(theme, "Type a new tag and press Return.").into_any_element(),
                        ]))
                        .child(sheet_actions([PillButton::primary("tags-done", "Done")
                            .on_click(cancel)
                            .into_any_element()])),
                )
                .into_any_element()
            }
            Sheet::Move(items) => sheet(
                "move-sheet",
                theme,
                380.,
                "Move to folder",
                dismiss,
                div()
                    .child(
                        div()
                            .id("move-list")
                            .px(px(12.))
                            .max_h(px(380.))
                            .overflow_y_scroll()
                            .children(self.move_rows(items, theme, cx)),
                    )
                    .child(sheet_actions([PillButton::secondary(
                        "move-cancel",
                        "Cancel",
                    )
                    .on_click(cancel)
                    .into_any_element()])),
            )
            .into_any_element(),
            Sheet::New(new) => {
                let kinds = Segmented::new("new-kind")
                    .item("LaTeX")
                    .item("Typst")
                    .item("Markdown")
                    .selected(match new.kind {
                        Kind::Latex => 0,
                        Kind::Typst => 1,
                        Kind::Markdown => 2,
                    })
                    .on_select(cx.listener(|this, ix: &usize, _, cx| {
                        if let Some(Sheet::New(new)) = &mut this.sheet {
                            new.kind = [Kind::Latex, Kind::Typst, Kind::Markdown][(*ix).min(2)];
                            new.template = None;
                            new.universe = None;
                            cx.notify();
                        }
                    }));
                let template = new
                    .template
                    .as_ref()
                    .map(|(_, l)| l.clone())
                    .or_else(|| {
                        new.universe
                            .as_ref()
                            .map(|u| format!("{} (Typst Universe)", u.name))
                    })
                    .unwrap_or_else(|| "Blank project".into());
                let row = |label: &'static str, value: String, button: AnyElement| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(13.))
                        .child(
                            div()
                                .w(px(76.))
                                .text_color(theme.text_tertiary)
                                .child(label),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(value))
                        .child(button)
                        .into_any_element()
                };
                sheet(
                    "new-sheet",
                    theme,
                    480.,
                    "New project",
                    dismiss,
                    div()
                        .child(body(vec![
                            field(theme, &new.name).into_any_element(),
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .text_size(px(13.))
                                .child(
                                    div()
                                        .w(px(76.))
                                        .text_color(theme.text_tertiary)
                                        .child("Write in"),
                                )
                                .child(kinds)
                                .into_any_element(),
                            row(
                                "Template",
                                template,
                                PillButton::secondary("new-choose", "Choose…")
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.open_gallery(w, cx)),
                                    )
                                    .into_any_element(),
                            ),
                            row(
                                "Where",
                                tilde(&new.parent),
                                PillButton::secondary("new-where", "Change…")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.pick_folder(window, cx, |this, folder, _, cx| {
                                            if let Some(Sheet::New(new)) = &mut this.sheet {
                                                new.parent = folder;
                                                cx.notify();
                                            }
                                        });
                                    }))
                                    .into_any_element(),
                            ),
                        ]))
                        .child(sheet_actions([
                            PillButton::secondary("new-cancel", "Cancel")
                                .on_click(cancel)
                                .into_any_element(),
                            PillButton::primary("new-create", "Create")
                                .on_click(cx.listener(|this, _, w, cx| this.create_new(w, cx)))
                                .into_any_element(),
                        ])),
                )
                .into_any_element()
            }
            Sheet::Arxiv(input, status, task) => sheet(
                "arxiv-sheet",
                theme,
                440.,
                "From arXiv",
                dismiss,
                div()
                    .child(body(vec![
                        field(theme, input).into_any_element(),
                        caption(
                            theme,
                            status.clone().unwrap_or_else(|| {
                                "An ID such as 2401.01234, or the paper’s arXiv link.".into()
                            }),
                        )
                        .into_any_element(),
                    ]))
                    .child(sheet_actions([
                        PillButton::secondary("arxiv-cancel", "Cancel")
                            .on_click(cancel)
                            .into_any_element(),
                        PillButton::primary("arxiv-ok", "Import")
                            .disabled(task.is_some())
                            .on_click(cx.listener(|this, _, w, cx| this.start_arxiv(w, cx)))
                            .into_any_element(),
                    ])),
            )
            .into_any_element(),
            Sheet::Save(s) => {
                let mut sections = Segmented::new("save-section")
                    .selected(s.category)
                    .on_select(cx.listener(|this, ix: &usize, _, cx| {
                        if let Some(Sheet::Save(s)) = &mut this.sheet {
                            s.category = *ix;
                            cx.notify();
                        }
                    }));
                for c in &s.categories {
                    sections = sections.item(c.label.clone());
                }
                sheet(
                    "save-sheet",
                    theme,
                    520.,
                    "Save as template",
                    dismiss,
                    div()
                        .child(body(vec![
                            field(theme, &s.name).into_any_element(),
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child("Section")
                                .into_any_element(),
                            sections.into_any_element(),
                            field(theme, &s.description).into_any_element(),
                        ]))
                        .child(sheet_actions([
                            PillButton::secondary("save-cancel", "Cancel")
                                .on_click(cancel)
                                .into_any_element(),
                            PillButton::primary("save-ok", "Save template")
                                .on_click(cx.listener(|this, _, w, cx| this.finish_save(w, cx)))
                                .into_any_element(),
                        ])),
                )
                .into_any_element()
            }
        })
    }
}
