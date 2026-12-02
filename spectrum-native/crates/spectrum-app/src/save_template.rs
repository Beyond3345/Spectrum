//! The Save as template sheet (2.8's `SaveTemplateSheet`): a name, a section and a line of description,
//! then a template of the user's own from the project's files. One sheet for Home's project menu, the
//! editor's project menu (P30) and a template's working copy (Save as new template…, T4, which starts
//! from that template's section and description).

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FontWeight, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, px,
};
use spectrum_core::template::{Category, Template};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, Segmented, Tone, sheet, sheet_actions, show_notice};
use spectrum_ui::{tr, tr_fill};
use std::path::PathBuf;

pub enum SaveTemplateEvent {
    Saved(Template),
    Closed,
}

pub struct SaveTemplateView {
    paths: AppPaths,
    root: PathBuf,
    /// A working copy's template: "Save as new template".
    as_new: bool,
    name: Entity<InputState>,
    description: Entity<InputState>,
    categories: Vec<Category>,
    category: usize,
    saving: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SaveTemplateEvent> for SaveTemplateView {}

impl SaveTemplateView {
    /// The sheet for the project at `root`, its name field holding `name`. `from`: the template a
    /// working copy is of, whose section and description start the form.
    pub fn new(
        paths: AppPaths,
        root: PathBuf,
        name: &str,
        from: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (name_hint, line_hint) = (tr(cx, K::TemplateName), tr(cx, K::TemplateLine));
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(name_hint)
                .default_value(name.to_owned())
        });
        name.update(cx, |i, cx| i.focus(window, cx));
        let description = cx.new(|cx| InputState::new(window, cx).placeholder(line_hint));
        let on_enter = |this: &mut Self,
                        _: &Entity<InputState>,
                        e: &InputEvent,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                this.save(window, cx);
            }
        };
        let subs = vec![
            cx.subscribe_in(&name, window, on_enter),
            cx.subscribe_in(&description, window, on_enter),
        ];
        // the sections are the store's, brought up to date first (as the gallery does)
        let (job_paths, from_id) = (paths.clone(), from.map(str::to_owned));
        cx.spawn_in(window, async move |this, cx| {
            let list = cx
                .background_executor()
                .spawn(async move {
                    let store = crate::home::templates(&job_paths);
                    if let Err(err) = store.seed() {
                        tracing::warn!(%err, "couldn't bring the bundled templates up to date");
                    }
                    store.list()
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.categories = list
                    .categories
                    .into_iter()
                    .filter(|c| c.id != "all")
                    .collect();
                let template =
                    from_id.and_then(|id| list.templates.into_iter().find(|t| t.id == id));
                if let Some(t) = template {
                    this.category = this
                        .categories
                        .iter()
                        .position(|c| c.id == t.category)
                        .unwrap_or(0);
                    this.description
                        .update(cx, |i, cx| i.set_value(t.description, window, cx));
                }
                cx.notify();
            });
        })
        .detach();
        Self {
            paths,
            root,
            as_new: from.is_some(),
            name,
            description,
            categories: Vec::new(),
            category: 0,
            saving: false,
            _subscriptions: subs,
        }
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(SaveTemplateEvent::Closed);
    }

    /// Picks the section (0 is the first).
    pub fn set_category(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.category = ix;
        cx.notify();
    }

    /// Save template: an empty name or no section leaves the sheet open; an error says why there.
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let label = self.name.read(cx).value().trim().to_owned();
        let Some(category) = self.categories.get(self.category).map(|c| c.id.clone()) else {
            return;
        };
        if label.is_empty() || self.saving {
            return;
        }
        let description = self.description.read(cx).value().trim().to_owned();
        let (paths, root) = (self.paths.clone(), self.root.clone());
        self.saving = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move {
                    let saved = crate::home::templates(&paths).save_as(
                        &root,
                        &label,
                        &category,
                        &description,
                    );
                    crate::home::shared(&paths, saved)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match saved {
                Ok(t) => {
                    let line = tr_fill(cx, K::SavedTemplate, &[("name", &t.label)]);
                    show_notice(window, cx, &UserNotice::new(line, ""), Tone::Success);
                    cx.emit(SaveTemplateEvent::Saved(t));
                }
                Err(err) => {
                    this.saving = false;
                    let notice =
                        UserNotice::new(tr(cx, K::CouldntSaveTemplate), err.notice().detail);
                    show_notice(window, cx, &notice, Tone::Error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn field(theme: &SpectrumTheme, input: &Entity<InputState>) -> AnyElement {
        div()
            .h(px(32.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(RADIUS_CONTROL))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .text_size(px(13.))
            .child(Input::new(input).appearance(false))
            .into_any_element()
    }

    fn label(theme: &SpectrumTheme, text: &'static str) -> AnyElement {
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text_secondary)
            .child(text)
            .into_any_element()
    }
}

impl Render for SaveTemplateView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let mut sections = Segmented::new("save-section")
            .selected(self.category)
            .on_select(cx.listener(|this, ix: &usize, _, cx| this.set_category(*ix, cx)));
        for c in &self.categories {
            sections = sections.item(
                spectrum_i18n::shell::category_label(spectrum_ui::locale(cx), &c.id, &c.label)
                    .to_owned(),
            );
        }
        let entity = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = entity.update(cx, Self::close);
        };
        let title = tr(
            cx,
            if self.as_new {
                K::SaveAsNewTemplateTitle
            } else {
                K::SaveAsTemplateTitle
            },
        );
        sheet(
            "save-sheet",
            &theme,
            520.,
            title,
            dismiss,
            div()
                .child(
                    div()
                        .px(px(20.))
                        .pb(px(4.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(Self::label(&theme, tr(cx, K::FieldName)))
                        .child(Self::field(&theme, &self.name))
                        .child(Self::label(&theme, tr(cx, K::FieldSection)))
                        .child(if self.categories.is_empty() {
                            div()
                                .text_size(px(12.))
                                .text_color(theme.text_tertiary)
                                .child(tr(cx, K::ReadingSections))
                                .into_any_element()
                        } else {
                            sections.into_any_element()
                        })
                        .child(Self::label(&theme, tr(cx, K::FieldDescription)))
                        .child(Self::field(&theme, &self.description)),
                )
                .child(sheet_actions([
                    PillButton::secondary("save-cancel", tr(cx, spectrum_i18n::ui::Key::Cancel))
                        .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                        .into_any_element(),
                    PillButton::primary(
                        "save-ok",
                        tr(
                            cx,
                            if self.saving {
                                K::Saving
                            } else {
                                K::SaveTemplate
                            },
                        ),
                    )
                    .disabled(self.saving)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .into_any_element(),
                ])),
        )
    }
}
