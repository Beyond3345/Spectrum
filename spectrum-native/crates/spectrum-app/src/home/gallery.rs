//! The template gallery (2.8's "Choose a template"): Write in LaTeX | Typst | Markdown, the sections
//! as chips with Featured, search, Upload template… and Typst Universe…, then the templates as paper
//! cards (Yours and Edited marked). Each card's menu edits the template in a working copy, restores an
//! edited built-in, or deletes one of the user's own.

use super::sheets::{Sheet, shared, templates};
use super::{HomeEvent, HomeView, Kind};
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, WeakEntity, Window, div, prelude::*, px,
};
use spectrum_core::template::{Category, Template, TemplateList};
use spectrum_core::{AppPaths, project};
use spectrum_theme::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    PillButton, Segmented, SpectrumIcon, Tone, confirm, icon, icon_menu_button, more_dots, sheet,
    show_notice,
};

pub(crate) struct GalleryView {
    home: WeakEntity<HomeView>,
    paths: AppPaths,
    list: TemplateList,
    /// Templates with a working copy open (Continue editing).
    drafts: Vec<String>,
    kind: Kind,
    category: String,
    featured: bool,
    search: Entity<InputState>,
    _search_sub: gpui_kit::Subscription,
}

/// The seeded list and the templates being edited. Blocking.
fn load(paths: &AppPaths) -> (TemplateList, Vec<String>) {
    let shipped = templates(paths);
    if let Err(err) = shipped.seed() {
        tracing::warn!(%err, "couldn't bring the bundled templates up to date");
    }
    let drafts = project::load_registry(&paths.registry_file())
        .map(|r| {
            r.projects
                .iter()
                .filter_map(|e| project::read_meta(&e.path).ok().flatten()?.template_draft)
                .collect()
        })
        .unwrap_or_default();
    (shipped.list(), drafts)
}

/// The templates written in the UI's language first (their id holds its tag: `zh-tw-document` under
/// zh-TW), each group otherwise in the order it came.
fn in_language_first(templates: &mut [Template], locale: spectrum_i18n::Locale) {
    let tag = locale.tag().to_lowercase();
    templates.sort_by_key(|t| !t.id.contains(&tag));
}

impl HomeView {
    pub(super) fn open_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kind = match &self.sheet {
            Some(Sheet::New(new)) => new.kind,
            _ => Kind::Latex,
        };
        let (home, paths) = (cx.entity().downgrade(), self.paths.clone());
        let view = cx.new(|cx| GalleryView::new(home, paths, kind, window, cx));
        self.sheet = Some(Sheet::Gallery(view));
        cx.notify();
    }
}

impl GalleryView {
    fn new(
        home: WeakEntity<HomeView>,
        paths: AppPaths,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search templates"));
        let sub = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        let this = Self {
            home,
            paths,
            list: TemplateList::default(),
            drafts: Vec::new(),
            kind,
            category: "all".into(),
            featured: false,
            search,
            _search_sub: sub,
        };
        this.reload(cx);
        this
    }

    fn reload(&self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move { load(&paths) })
                .await;
            let _ = this.update(cx, |this, cx| {
                (this.list, this.drafts) = loaded;
                cx.notify();
            });
        })
        .detach();
    }

    fn home(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut HomeView, &mut Context<HomeView>)) {
        if let Some(home) = self.home.upgrade() {
            home.update(cx, f);
        }
    }

    fn in_kind(&self) -> Vec<&Template> {
        self.list
            .templates
            .iter()
            .filter(|t| Kind::of(Some(&t.main_file)) == self.kind)
            .collect()
    }

    fn shown(&self, cx: &Context<Self>) -> Vec<Template> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut shown: Vec<Template> = self
            .in_kind()
            .into_iter()
            .filter(|t| self.category == "all" || t.category == self.category)
            .filter(|t| !self.featured || t.featured)
            .filter(|t| query.is_empty() || t.matches(&query))
            .cloned()
            .collect();
        in_language_first(&mut shown, spectrum_ui::locale(cx));
        shown
    }

    fn pick(&self, t: &Template, window: &mut Window, cx: &mut Context<Self>) {
        let pick = (t.id.clone(), t.label.clone());
        if let Some(home) = self.home.upgrade() {
            home.update(cx, |home, cx| {
                let kind = Kind::of(Some(&t.main_file));
                home.begin_new(Some(pick), None, window, cx);
                if let Some(Sheet::New(new)) = &mut home.sheet {
                    new.kind = kind;
                }
            });
        }
    }

    fn run<T: Send + 'static>(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        job: impl FnOnce(&AppPaths) -> Result<T, spectrum_core::CoreError> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { job(&paths) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(v) => done(this, v, window, cx),
                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
            });
        })
        .detach();
    }

    fn edit(&self, t: &Template, window: &mut Window, cx: &mut Context<Self>) {
        let id = t.id.clone();
        self.run(
            window,
            cx,
            move |paths| templates(paths).edit(&id),
            |this, draft, window, cx| {
                this.home(cx, |home, cx| {
                    home.sheet = None;
                    cx.emit(HomeEvent::Open(draft.root));
                });
                let _ = window;
            },
        );
    }

    fn restore(&self, t: &Template, window: &mut Window, cx: &mut Context<Self>) {
        let (id, label, entity) = (t.id.clone(), t.label.clone(), cx.entity());
        confirm(
            window,
            cx,
            format!("Restore the original “{label}” template?"),
            "Your changes to it are replaced by the template as it comes with Spectrum. Projects already made from it don’t change.".into(),
            "Restore".into(),
            move |window, cx| {
                let id = id.clone();
                entity.update(cx, |this, cx| {
                    this.run(window, cx, move |p| shared(p, templates(p).restore(&id)), |this, t, window, cx| {
                        let line = format!("Restored the original “{}” template.", t.label);
                        show_notice(window, cx, &spectrum_core::UserNotice::new(line, ""), Tone::Success);
                        this.reload(cx);
                    });
                });
            },
        );
    }

    fn delete(&self, t: &Template, window: &mut Window, cx: &mut Context<Self>) {
        let (id, label, entity) = (t.id.clone(), t.label.clone(), cx.entity());
        confirm(
            window,
            cx,
            format!("Delete the “{label}” template?"),
            "This can’t be undone. Projects already made from it don’t change.".into(),
            "Delete".into(),
            move |window, cx| {
                let id = id.clone();
                entity.update(cx, |this, cx| {
                    this.run(
                        window,
                        cx,
                        move |p| shared(p, templates(p).delete(&id)),
                        |this, (), _, cx| {
                            this.reload(cx);
                        },
                    );
                });
            },
        );
    }

    fn upload(&self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut picked))) = answer.await else {
                return;
            };
            let Some(zip) = picked.pop() else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                this.run(
                    window,
                    cx,
                    move |p| shared(p, templates(p).upload(&zip)),
                    |this, t, window, cx| {
                        let line = format!("Added the “{}” template.", t.label);
                        show_notice(
                            window,
                            cx,
                            &spectrum_core::UserNotice::new(line, ""),
                            Tone::Success,
                        );
                        this.reload(cx);
                    },
                );
            });
        })
        .detach();
    }

    fn card(
        &self,
        ix: usize,
        t: &Template,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let strong = theme.border_strong;
        let picked = t.clone();
        let title: String = t.label.split(" (").next().unwrap_or(&t.label).to_owned();
        let lines = [0.92, 0.78, 0.86, 0.6, 0.9, 0.7, 0.5];
        let paper = div()
            .h(px(118.))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .rounded(px(6.))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_secondary)
                    .truncate()
                    .child(title),
            )
            .children(lines.into_iter().map(|w| {
                div()
                    .h(px(3.))
                    .w(gpui_kit::relative(w))
                    .rounded_full()
                    .bg(theme.border)
            }));
        let badge = if t.is_users() {
            Some(("Yours", theme.accent))
        } else if t.edited {
            Some(("Edited", theme.text_tertiary))
        } else {
            None
        };
        let entity = cx.entity();
        let menu_t = t.clone();
        let editing = self.drafts.contains(&t.id);
        let more = icon_menu_button(
            SharedString::from(format!("template-more-{}", t.id)),
            "Template actions",
            div()
                .px(px(4.))
                .py(px(6.))
                .child(more_dots(theme.text_tertiary)),
            move |menu, _, _| {
                let (a, b, c) = (menu_t.clone(), menu_t.clone(), menu_t.clone());
                let (e1, e2, e3) = (entity.clone(), entity.clone(), entity.clone());
                menu.min_w(px(190.))
                    .item(
                        PopupMenuItem::new(if editing {
                            "Continue editing"
                        } else {
                            "Edit template"
                        })
                        .on_click(move |_, w, cx| e1.update(cx, |this, cx| this.edit(&a, w, cx))),
                    )
                    .when(menu_t.edited, |m| {
                        m.item(
                            PopupMenuItem::new("Restore original…").on_click(move |_, w, cx| {
                                e2.update(cx, |this, cx| this.restore(&b, w, cx));
                            }),
                        )
                    })
                    .when(menu_t.is_users(), |m| {
                        m.separator().item(PopupMenuItem::new("Delete…").on_click(
                            move |_, w, cx| e3.update(cx, |this, cx| this.delete(&c, w, cx)),
                        ))
                    })
            },
        );
        div()
            .id(("template", ix))
            .w(px(196.))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(RADIUS_CARD))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .hover(move |s| s.border_color(strong))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| this.pick(&picked, window, cx)))
            .child(paper)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t.label.clone()),
                    )
                    .when_some(badge, |d, (text, colour)| {
                        d.child(
                            div()
                                .px(px(5.))
                                .rounded(px(5.))
                                .bg(colour.opacity(0.12))
                                .text_color(colour)
                                .text_size(px(10.))
                                .child(text),
                        )
                    })
                    .child(more),
            )
            .child(
                div()
                    .h(px(32.))
                    .overflow_hidden()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(t.description.clone()),
            )
            .into_any_element()
    }
}

impl Render for GalleryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let kinds = Segmented::new("gallery-kind")
            .item("LaTeX")
            .item("Typst")
            .item("Markdown")
            .selected(match self.kind {
                Kind::Latex => 0,
                Kind::Typst => 1,
                Kind::Markdown => 2,
            })
            .on_select(cx.listener(|this, ix: &usize, _, cx| {
                this.kind = [Kind::Latex, Kind::Typst, Kind::Markdown][(*ix).min(2)];
                this.category = "all".into();
                cx.notify();
            }));
        let in_kind = self.in_kind();
        let chips: Vec<Category> = std::iter::once(Category {
            id: "all".into(),
            label: "All".into(),
        })
        .chain(
            self.list
                .categories
                .iter()
                .filter(|c| c.id != "all" && in_kind.iter().any(|t| t.category == c.id))
                .cloned(),
        )
        .collect();
        let chip = |id: SharedString, label: SharedString, on: bool| {
            let hover = theme.bg_hover;
            div()
                .id(id)
                .h(px(24.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded_full()
                .text_size(px(12.))
                .cursor_pointer()
                .map(|d| {
                    if on {
                        d.bg(theme.accent_soft).text_color(theme.accent)
                    } else {
                        d.border_1()
                            .border_color(theme.border)
                            .text_color(theme.text_secondary)
                            .hover(move |s| s.bg(hover))
                    }
                })
                .child(label)
        };
        let chip_row = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(chips.into_iter().map(|c| {
                let id = c.id.clone();
                chip(
                    format!("chip-{}", c.id).into(),
                    c.label.into(),
                    self.category == c.id,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.category.clone_from(&id);
                    cx.notify();
                }))
            }))
            .child(
                chip("chip-featured".into(), "Featured".into(), self.featured).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.featured = !this.featured;
                        cx.notify();
                    }),
                ),
            );
        let search = div()
            .flex_1()
            .h(px(30.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(RADIUS_CONTROL))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .child(icon(SpectrumIcon::Search, 13., theme.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .child(Input::new(&self.search).appearance(false)),
            );
        let shown = self.shown(cx);
        let cards: Vec<AnyElement> = shown
            .iter()
            .enumerate()
            .map(|(ix, t)| self.card(ix, t, &theme, cx))
            .collect();
        let grid = if cards.is_empty() {
            div()
                .h(px(200.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("No matching templates"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child("Try another search or section, or upload a template."),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .children(cards)
                .into_any_element()
        };
        let home = self.home.clone();
        let dismiss = move |window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(home) = home.upgrade() {
                home.update(cx, |home, cx| home.close_sheet(window, cx));
            }
        };
        sheet(
            "gallery-sheet",
            &theme,
            880.,
            "Choose a template",
            dismiss,
            div()
                .px(px(20.))
                .pb(px(18.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(kinds)
                        .child(search)
                        .child(
                            PillButton::secondary("gallery-upload", "Upload template…")
                                .on_click(cx.listener(|this, _, w, cx| this.upload(w, cx))),
                        )
                        .when(self.kind == Kind::Typst, |d| {
                            d.child(
                                PillButton::secondary("gallery-universe", "Typst Universe…")
                                    .icon(SpectrumIcon::EngineTypst)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(home) = this.home.upgrade() {
                                            home.update(cx, |home, cx| {
                                                home.open_universe(window, cx);
                                            });
                                        }
                                    })),
                            )
                        }),
                )
                .child(chip_row)
                .child(
                    div()
                        .id("gallery-grid")
                        .h(px(440.))
                        .overflow_y_scroll()
                        .child(grid),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_i18n::Locale;

    #[test]
    fn the_templates_in_the_ui_s_language_come_first() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(
            dir.path().join("d"),
            dir.path().join("l"),
            dir.path().join("S"),
        );
        let shipped = templates(&paths);
        shipped.seed().unwrap();
        let list = shipped.list().templates;
        for kind in [Kind::Latex, Kind::Typst] {
            // All, then the Featured section
            for featured in [false, true] {
                let listed: Vec<Template> = list
                    .iter()
                    .filter(|t| Kind::of(Some(&t.main_file)) == kind && (!featured || t.featured))
                    .cloned()
                    .collect();
                let mut zh = listed.clone();
                in_language_first(&mut zh, Locale::ZhTw);
                let ids: Vec<&str> = zh.iter().map(|t| t.id.as_str()).collect();
                let count = ids.iter().filter(|id| id.contains("zh-tw")).count();
                assert!(count >= 2, "{ids:?}");
                assert!(
                    ids[..count].iter().all(|id| id.contains("zh-tw")),
                    "{ids:?}"
                );

                let mut en = listed.clone();
                in_language_first(&mut en, Locale::EnAu);
                assert_eq!(en, listed, "en-AU keeps the list's order");
                assert!(!en[0].id.contains("zh-tw"));
            }
        }
    }
}
