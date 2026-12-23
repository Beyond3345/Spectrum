//! Settings › Spelling & grammar's languages and LanguageTool (session 5d): the list (yours, or this project's
//! own, which travels with the project), Add a language with search over the 90 catalogued, each language's
//! dictionary and grammar checker with Download when its dictionary isn't here, Remove unused dictionaries,
//! and LanguageTool Off / On this computer with its download, removal and status.

use super::SettingsView;
use super::catalogue::Field;
use crate::languages::{self as shared, Languages, progress_text, size_text};
use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use spectrum_checkers::catalogue::{
    Catalogue, DictionaryState, LanguageEntry, MAX_LANGUAGES, dictionary_state, language_name,
};
use spectrum_checkers::install::{LanguageToolPins, installed_java};
use spectrum_core::UserNotice;
use spectrum_core::settings::EnglishGrammar;
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::{Locale, Message as _};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, Segmented, Tone, field_box, setting_row, status_chip, tr, tr_fill};
use std::collections::HashMap;
use std::path::PathBuf;

/// What the pane read from disk (off the UI thread).
#[derive(Default, Clone)]
pub(crate) struct Disk {
    pub states: HashMap<String, DictionaryState>,
    pub languagetool_installed: bool,
    pub languagetool_on: bool,
    /// The project's own list; None when it uses yours.
    pub project: Option<Vec<String>>,
    /// Every language on your list or a project's of Home's.
    keep: Vec<String>,
    /// Downloaded dictionaries no list uses.
    pub unused: Vec<String>,
}

#[derive(Default)]
pub(crate) struct LanguagesState {
    pub disk: Option<Disk>,
    /// The `Languages` generation the disk was read at.
    generation: u64,
    pub project_scope: bool,
    pub adding: bool,
    pub search: Option<Entity<InputState>>,
}

fn read_disk(
    paths: &spectrum_core::AppPaths,
    project: Option<&std::path::Path>,
    yours: &[String],
) -> Disk {
    let data = paths.data_dir.as_path();
    let catalogue = Catalogue::bundled();
    let states = catalogue
        .languages
        .iter()
        .map(|e| (e.tag.clone(), dictionary_state(data, e)))
        .collect::<HashMap<_, _>>();
    let project_list = project.map(crate::workspace::project_languages);
    let registry =
        spectrum_core::project::load_registry(&paths.registry_file()).unwrap_or_default();
    let mut keep: Vec<String> = registry
        .projects
        .iter()
        .filter_map(|p| crate::workspace::project_languages(&p.path))
        .chain(project_list.clone().flatten())
        .flatten()
        .chain(yours.iter().cloned())
        .collect();
    keep.sort_unstable();
    keep.dedup();
    let unused = states
        .iter()
        .filter(|(t, s)| **s == DictionaryState::Downloaded && !keep.contains(t))
        .map(|(t, _)| t.clone())
        .collect();
    Disk {
        states,
        languagetool_installed: installed_java(data, &LanguageToolPins::bundled()).is_some(),
        languagetool_on: spectrum_checkers::languagetool_on(data),
        project: project_list.flatten(),
        keep,
        unused,
    }
}

/// "Spelling: …" for a language's row.
fn spelling_label(
    entry: Option<&LanguageEntry>,
    state: Option<DictionaryState>,
    locale: Locale,
) -> String {
    let key = match (state, entry) {
        (Some(DictionaryState::Bundled), _) => S::SpellBuiltIn,
        (Some(DictionaryState::Downloaded), _) => S::SpellDownloaded,
        (Some(DictionaryState::Available), Some(e)) => {
            return S::SpellDownload.fill(locale, &[("size", &size_text(e.download_bytes()))]);
        }
        (Some(DictionaryState::Available), None) => S::SpellNotDownloaded,
        (Some(DictionaryState::None) | None, _) => S::SpellNone,
    };
    key.text(locale).to_owned()
}

/// "Grammar: …" for a language's row.
fn grammar_label(
    entry: Option<&LanguageEntry>,
    english: EnglishGrammar,
    on: bool,
    locale: Locale,
) -> &'static str {
    let Some(entry) = entry else {
        return S::GrammarNone.text(locale);
    };
    let lt = entry.language_tool.is_some()
        && (entry.harper.is_none() || english == EnglishGrammar::LanguageTool);
    if lt {
        if on {
            S::GrammarLt.text(locale)
        } else {
            S::GrammarLtOff.text(locale)
        }
    } else if entry.harper.is_some() {
        S::GrammarHarper.text(locale)
    } else {
        S::GrammarNone.text(locale)
    }
}

fn hint(text: impl Into<SharedString>, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .text_size(px(11.))
        .text_color(theme.text_tertiary)
        .child(text.into())
}

fn row(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(7.))
        .px(px(8.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(12.))
}

impl SettingsView {
    /// Reads the dictionaries' states, LanguageTool's and the project's list in the background.
    pub(super) fn load_languages(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        let project: Option<PathBuf> = self.project.clone();
        let yours = self.settings.languages.clone();
        let generation = cx.try_global::<Languages>().map_or(0, |l| l.generation);
        self.state.languages.generation = generation;
        cx.spawn(async move |this, cx| {
            let disk = cx
                .background_spawn(async move { read_disk(&paths, project.as_deref(), &yours) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let first = this.state.languages.disk.is_none();
                if first {
                    // a project with its own list shows that one first
                    this.state.languages.project_scope = disk.project.is_some();
                }
                this.state.languages.disk = Some(disk);
                cx.notify();
            });
        })
        .detach();
    }

    /// The list shown: the project's own in its scope, else yours.
    fn shown_list(&self) -> (Vec<String>, bool) {
        let own = self
            .state
            .languages
            .disk
            .as_ref()
            .and_then(|d| d.project.clone());
        match own {
            Some(list) if self.state.languages.project_scope => (list, true),
            _ => (self.settings.languages.clone(), false),
        }
    }

    /// Saves the list shown: the project's (in `.spectrum/settings.json`) or yours.
    fn set_list(&mut self, list: Vec<String>, cx: &mut Context<Self>) {
        let (_, own) = self.shown_list();
        if own {
            self.save_project_list(Some(list), cx);
        } else {
            self.change(move |s| s.languages.clone_from(&list), cx);
            self.load_languages(cx);
        }
    }

    /// Gives the project its own list (Some) or back to yours (None); the workspace reads it again.
    fn save_project_list(&mut self, list: Option<Vec<String>>, cx: &mut Context<Self>) {
        let Some(root) = self.project.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(
                    async move { crate::workspace::set_project_languages(&root, list) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = done {
                    tracing::warn!(%err, "couldn't save the project's language list");
                    let notice = crate::saving::couldnt_save(err.to_string());
                    cx.defer(move |cx| crate::saving::say(&notice, cx));
                }
                this.load_languages(cx);
                cx.emit(super::SettingsEvent::Changed(Box::new(
                    this.settings.clone(),
                )));
            });
        })
        .detach();
    }

    fn search_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = &self.state.languages.search {
            return input.clone();
        }
        let placeholder = tr(cx, S::SearchLanguages);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscription = cx.subscribe_in(&input, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        self.subscriptions.push(subscription);
        self.state.languages.search = Some(input.clone());
        input
    }

    #[allow(clippy::too_many_lines)] // the list, its scope, the picker and the dictionaries, as drawn
    pub(super) fn languages_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let generation = cx.try_global::<Languages>().map_or(0, |l| l.generation);
        if self.state.languages.generation != generation {
            self.load_languages(cx);
        }
        let disk = self.state.languages.disk.clone().unwrap_or_default();
        let (list, own) = self.shown_list();
        let catalogue = Catalogue::bundled();
        let english = self.settings.english_grammar;
        let locale = spectrum_ui::locale(cx);
        let mut out = div().child(setting_row(
            theme,
            field.label,
            tr(cx, S::LanguagesHelp),
            found,
            div(),
        ));
        if self.project.is_some() {
            let project_scope = self.state.languages.project_scope;
            out = out.child(
                row(theme).child(hint(tr(cx, S::ListFor), theme)).child(
                    Segmented::new("languages-scope")
                        .item(tr(cx, S::You))
                        .item(tr(cx, S::ThisProject))
                        .selected(usize::from(project_scope))
                        .on_select(cx.listener(|this, ix: &usize, _, cx| {
                            this.state.languages.project_scope = *ix == 1;
                            cx.notify();
                        })),
                ),
            );
            if project_scope && !own {
                out = out.child(
                    row(theme)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(hint(tr(cx, S::UsesYourList), theme)),
                        )
                        .child(
                            PillButton::secondary("languages-own", tr(cx, S::GiveOwnList))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let list = this.settings.languages.clone();
                                    this.save_project_list(Some(list), cx);
                                })),
                        ),
                );
                return out.into_any_element();
            }
        }
        let downloads = cx.try_global::<Languages>();
        for (ix, tag) in list.iter().enumerate() {
            let entry = catalogue.entry(tag);
            let state = disk.states.get(tag).copied();
            let downloading = downloads
                .and_then(|d| d.dictionaries.get(tag))
                .map(|r| progress_text(&r.progress));
            let failed = downloads
                .and_then(|d| d.dictionary_errors.get(tag))
                .cloned();
            let detail = format!(
                "{} · {}",
                spelling_label(entry, state, locale),
                grammar_label(entry, english, disk.languagetool_on, locale)
            );
            let tag_owned = tag.clone();
            let download = (state == Some(DictionaryState::Available) && downloading.is_none())
                .then(|| {
                    let tag = tag.clone();
                    PillButton::secondary(
                        SharedString::from(format!("language-download-{ix}")),
                        tr(
                            cx,
                            if failed.is_some() {
                                S::TryAgain
                            } else {
                                S::Download
                            },
                        ),
                    )
                    .on_click(move |_, _, cx: &mut App| shared::download_dictionary(&tag, cx))
                });
            out = out.child(
                row(theme)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().truncate().child(language_name(tag)))
                            .child(
                                hint(
                                    downloading.map_or(detail, |p| {
                                        tr_fill(cx, S::DownloadingProgress, &[("progress", &p)])
                                    }),
                                    theme,
                                )
                                .truncate(),
                            )
                            .children(failed.map(|f| hint(f, theme).text_color(theme.red_text()))),
                    )
                    .children(download)
                    .when(ix > 0, |d| {
                        let tag = tag_owned.clone();
                        let list = list.clone();
                        d.child(
                            PillButton::secondary(
                                SharedString::from(format!("language-first-{ix}")),
                                tr(cx, S::MakeFirst),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let mut next = list.clone();
                                    next.retain(|l| *l != tag);
                                    next.insert(0, tag.clone());
                                    this.set_list(next, cx);
                                },
                            )),
                        )
                    })
                    .child({
                        let list = list.clone();
                        PillButton::secondary(
                            SharedString::from(format!("language-remove-{ix}")),
                            tr(cx, S::Remove),
                        )
                        .disabled(list.len() == 1)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut next = list.clone();
                            next.retain(|l| *l != tag_owned);
                            this.set_list(next, cx);
                        }))
                    }),
            );
        }
        // Add a language…, a searchable picker of the catalogue
        let adding = self.state.languages.adding;
        let mut actions = row(theme).child(
            PillButton::secondary("language-add", tr(cx, S::AddLanguage))
                .icon(spectrum_ui::SpectrumIcon::Insert)
                .disabled(list.len() >= MAX_LANGUAGES)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.languages.adding = !this.state.languages.adding;
                    cx.notify();
                })),
        );
        if own {
            actions = actions.child(
                PillButton::secondary("languages-yours", tr(cx, S::UseMyList))
                    .on_click(cx.listener(|this, _, _, cx| this.save_project_list(None, cx))),
            );
        }
        if !disk.unused.is_empty() {
            let bytes: u64 = disk
                .unused
                .iter()
                .filter_map(|t| catalogue.entry(t))
                .map(LanguageEntry::download_bytes)
                .sum();
            let (data, keep) = (self.paths.data_dir.clone(), disk.keep.clone());
            actions = actions.child(div().flex_1()).child(
                PillButton::secondary(
                    "languages-prune",
                    tr_fill(cx, S::RemoveUnused, &[("size", &size_text(bytes))]),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let (data, keep) = (data.clone(), keep.clone());
                    cx.spawn(async move |this, cx| {
                        cx.background_spawn(async move {
                            spectrum_checkers::install::prune_dictionaries(&data, &keep)
                        })
                        .await;
                        let _ = this.update(cx, super::SettingsView::load_languages);
                    })
                    .detach();
                    let _ = this;
                })),
            );
        }
        out = out.child(actions.flex_wrap());
        if adding {
            let input = self.search_input(window, cx);
            let query = input.read(cx).value().to_string().trim().to_lowercase();
            let mut choices: Vec<(String, String)> = catalogue
                .languages
                .iter()
                .filter(|e| !list.contains(&e.tag))
                .map(|e| (e.tag.clone(), language_name(&e.tag)))
                .filter(|(t, n)| {
                    query.is_empty()
                        || n.to_lowercase().contains(&query)
                        || t.to_lowercase().starts_with(&query)
                })
                .collect();
            choices.sort_by(|a, b| a.1.cmp(&b.1));
            let mut picker = div()
                .id("language-choices")
                .max_h(px(240.))
                .overflow_y_scroll()
                .flex()
                .flex_col();
            if choices.is_empty() {
                picker = picker.child(row(theme).child(hint(tr(cx, S::NoLanguageMatches), theme)));
            }
            for (k, (tag, name)) in choices.into_iter().enumerate() {
                let detail = spelling_label(
                    catalogue.entry(&tag),
                    disk.states.get(&tag).copied(),
                    locale,
                );
                let list = list.clone();
                picker = picker.child(
                    row(theme)
                        .id(SharedString::from(format!("language-choice-{k}")))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.bg_hover))
                        .child(div().flex_1().min_w_0().truncate().child(name))
                        .child(hint(detail, theme).flex_none())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut next = list.clone();
                            next.push(tag.clone());
                            this.state.languages.adding = false;
                            this.set_list(next, cx);
                        })),
                );
            }
            out = out
                .child(
                    div()
                        .px(px(8.))
                        .pt(px(6.))
                        .child(field_box(theme, 260.).child(Input::new(&input).appearance(false))),
                )
                .child(picker);
        }
        let note = tr(
            cx,
            if own {
                S::ProjectListNote
            } else {
                S::DictionariesNote
            },
        );
        out.child(div().px(px(8.)).py(px(6.)).child(hint(note, theme)))
            .into_any_element()
    }

    /// LanguageTool: Off or On this computer, its download (only when asked) and removal.
    pub(super) fn languagetool_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let disk = self.state.languages.disk.clone().unwrap_or_default();
        let on = disk.languagetool_on;
        let pins = LanguageToolPins::bundled();
        let mb = |b: u64| format!("{} MB", b.div_ceil(1_000_000));
        let data = self.paths.data_dir.clone();
        let switch = Segmented::new("languagetool-mode")
            .item(tr(cx, S::Off))
            .item(tr(cx, S::OnThisComputer))
            .selected(usize::from(on))
            .on_select(cx.listener(move |this, ix: &usize, window, cx| {
                let (data, turn_on) = (data.clone(), *ix == 1);
                if !turn_on {
                    let server = shared::server(cx);
                    cx.background_spawn(async move {
                        let _ =
                            crate::runtime::spawn_tokio(async move { server.stop().await }).await;
                    })
                    .detach();
                }
                if let Err(err) = spectrum_checkers::set_languagetool_on(&data, turn_on) {
                    let notice = UserNotice::new(tr(cx, S::CantChangeLt), err.to_string());
                    Self::say(window, cx, &notice, Tone::Error);
                }
                this.load_languages(cx);
                cx.emit(super::SettingsEvent::Changed(Box::new(
                    this.settings.clone(),
                )));
            }));
        let help = if on {
            tr_fill(
                cx,
                S::LtOnHelp,
                &[
                    ("version", &pins.version),
                    ("size", &mb(pins.bytes() - pins.java_bytes())),
                    ("java", &mb(pins.java_bytes())),
                ],
            )
        } else {
            tr(cx, S::LtOffHelp).to_owned()
        };
        let mut out = div().child(setting_row(theme, field.label, help, found, switch));
        if !on {
            return out.into_any_element();
        }
        let downloads = cx.try_global::<Languages>();
        let running = downloads
            .and_then(|d| d.languagetool.as_ref())
            .map(|r| progress_text(&r.progress));
        let error = downloads.and_then(|d| d.languagetool_error.clone());
        let server_running = downloads.is_some() && shared::server(cx).is_running();
        let line = row(theme);
        let line = if let Some(progress) = running {
            line.child(div().flex_1().min_w_0().child(hint(
                tr_fill(cx, S::DownloadingLt, &[("progress", &progress)]),
                theme,
            )))
            .child(
                PillButton::secondary("languagetool-cancel", tr(cx, S::Cancel))
                    .on_click(|_, _, cx: &mut App| shared::cancel_languagetool(cx)),
            )
        } else if disk.languagetool_installed {
            let java = pins.java_version().unwrap_or_default();
            let java = java.split('+').next().unwrap_or_default().to_owned();
            line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(status_chip(
                        theme,
                        true,
                        format!("LanguageTool {} · Java {java}", pins.version),
                    ))
                    .child(hint(
                        tr(
                            cx,
                            if server_running {
                                S::Running
                            } else {
                                S::StartsWithFirstCheck
                            },
                        ),
                        theme,
                    )),
            )
            .child(
                PillButton::secondary("languagetool-remove", tr(cx, S::Remove))
                    .on_click(|_, _, cx: &mut App| shared::remove_languagetool(cx)),
            )
        } else {
            line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(hint(tr(cx, S::LtNotDownloaded), theme)),
            )
            .child(
                PillButton::secondary(
                    "languagetool-download",
                    tr_fill(cx, S::DownloadSize, &[("size", &mb(pins.bytes()))]),
                )
                .on_click(|_, _, cx: &mut App| shared::download_languagetool(cx)),
            )
        };
        out = out.child(line);
        if let Some(error) = error {
            out = out.child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .child(hint(error, theme).text_color(theme.red_text())),
            );
        }
        out.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// settings-21: Remove unused keeps what any project on Home checks, not only the open one.
    #[test]
    fn another_projects_languages_are_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = spectrum_core::AppPaths::new(
            tmp.path().join("data"),
            tmp.path().join("logs"),
            tmp.path().join("Spectrum"),
        );
        let other = tmp.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        spectrum_core::project::open_folder(&paths.registry_file(), &other).unwrap();
        crate::workspace::set_project_languages(&other, Some(vec!["de".into()])).unwrap();
        let disk = read_disk(&paths, None, &["en-AU".into()]);
        assert_eq!(disk.keep, ["de", "en-AU"]);
    }

    #[test]
    fn rows_say_what_spells_and_checks_each_language() {
        let c = Catalogue::bundled();
        assert_eq!(
            spelling_label(
                c.entry("en-AU"),
                Some(DictionaryState::Bundled),
                Locale::EnAu
            ),
            "Spelling: built in"
        );
        assert_eq!(
            spelling_label(
                c.entry("af"),
                Some(DictionaryState::Available),
                Locale::EnAu
            ),
            "Spelling: 1.3 MB download"
        );
        assert_eq!(
            spelling_label(c.entry("ja"), Some(DictionaryState::None), Locale::EnAu),
            "No spelling dictionary"
        );
        assert_eq!(
            grammar_label(
                c.entry("en-AU"),
                EnglishGrammar::Harper,
                false,
                Locale::EnAu
            ),
            "Grammar: Harper"
        );
        assert_eq!(
            grammar_label(
                c.entry("en-AU"),
                EnglishGrammar::LanguageTool,
                true,
                Locale::EnAu
            ),
            "Grammar: LanguageTool"
        );
        assert_eq!(
            grammar_label(c.entry("de"), EnglishGrammar::Harper, false, Locale::EnAu),
            "Grammar: LanguageTool (off)"
        );
        assert_eq!(
            grammar_label(c.entry("ko"), EnglishGrammar::Harper, true, Locale::EnAu),
            "No grammar checker"
        );
    }
}
