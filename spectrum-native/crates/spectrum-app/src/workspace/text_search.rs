//! Search's In text (2.8's `TextSearch.tsx`, F17/F18): under the Files tree, while its box holds text, the lines of
//! the project's text that hold it, by file, the first 100; Aa (match case), ab (whole words) and .* (regular
//! expression). A click opens the file at the line with the match selected. The search reads the disk, so the
//! open files are saved first, at a pause in the typing.

use std::time::Duration;

use gpui_kit::{
    AnyElement, Context, FontWeight, HighlightStyle, IntoElement, ParentElement, SharedString,
    Styled, StyledText, Task, Window, div, prelude::*, px,
};
use spectrum_core::project::search::{SearchOptions, SearchResults, search};
use spectrum_i18n::Message as _;
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{SpectrumIcon, icon};

use super::WorkspaceView;
use super::jump::Jump;

/// Which of the three switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSwitch {
    Case,
    Word,
    Regex,
}

const SWITCHES: [(SearchSwitch, &str, K); 3] = [
    (SearchSwitch::Case, "Aa", K::MatchCase),
    (SearchSwitch::Word, "ab", K::WholeWords),
    (SearchSwitch::Regex, ".*", K::RegularExpression),
];

#[derive(Default)]
pub(super) struct TextSearch {
    options: SearchOptions,
    /// The last search's query and what it found (or why it couldn't).
    found: Option<(String, Result<SearchResults, String>)>,
    task: Option<Task<()>>,
}

/// "In text · 12" or "· 100+" when more lines match than are listed.
pub(super) fn count_line(found: &SearchResults, locale: spectrum_i18n::Locale) -> String {
    let key = if found.truncated {
        K::InTextCountMore
    } else {
        K::InTextCount
    };
    key.fill(locale, &[("count", &found.total_matches)])
}

/// A preview split around its match: before, the match, after.
pub(super) fn split_preview(
    preview: &str,
    range: &std::ops::Range<usize>,
) -> (String, String, String) {
    let (start, end) = (range.start.min(preview.len()), range.end.min(preview.len()));
    match (
        preview.get(..start),
        preview.get(start..end),
        preview.get(end..),
    ) {
        (Some(a), Some(b), Some(c)) => (a.to_owned(), b.to_owned(), c.to_owned()),
        _ => (preview.to_owned(), String::new(), String::new()),
    }
}

impl WorkspaceView {
    pub fn search_options(&self) -> SearchOptions {
        self.text_search.options
    }

    /// Flips Aa, ab or .* and searches again.
    pub fn toggle_search_switch(
        &mut self,
        switch: SearchSwitch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let o = &mut self.text_search.options;
        match switch {
            SearchSwitch::Case => o.case_sensitive = !o.case_sensitive,
            SearchSwitch::Word => o.whole_word = !o.whole_word,
            SearchSwitch::Regex => o.regex = !o.regex,
        }
        self.search_text(Duration::ZERO, window, cx);
    }

    /// Searches the project's text for the Files box's text after `pause` (a pause in the typing), saving
    /// the open files first; an empty box clears the results.
    pub(super) fn search_text(
        &mut self,
        pause: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.filter.read(cx).value().trim().to_owned();
        if query.is_empty() {
            self.text_search.found = None;
            self.text_search.task = None;
            cx.notify();
            return;
        }
        let (root, options) = (self.root.clone(), self.text_search.options);
        self.text_search.task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let Ok(saved) = this.update_in(cx, Self::save_all) else {
                return;
            };
            saved.await;
            let asked = query.clone();
            let found = cx
                .background_executor()
                .spawn(async move { search(&root, &asked, options).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.text_search.found = Some((query, found));
                cx.notify();
            });
        }));
    }

    /// The search's results, once found (tests).
    pub fn text_matches(&self) -> Option<&Result<SearchResults, String>> {
        self.text_search.found.as_ref().map(|(_, f)| f)
    }

    /// Types `text` into the Files box and searches at once (tests and snapshots).
    pub fn set_file_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_owned();
        self.filter
            .update(cx, |i, cx| i.set_value(text, window, cx));
        self.search_text(Duration::ZERO, window, cx);
    }

    /// Opens a match: the file at the line, the match selected.
    pub fn open_text_match(
        &mut self,
        rel: &std::path::Path,
        line: usize,
        range: std::ops::Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let jump = Jump::InLine {
            line: line.saturating_sub(1),
            range,
        };
        self.jump_to(rel, jump, window, cx);
    }

    fn switch_pill(
        &self,
        switch: SearchSwitch,
        label: &'static str,
        name: K,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = spectrum_ui::tr(cx, name);
        let o = self.text_search.options;
        let on = match switch {
            SearchSwitch::Case => o.case_sensitive,
            SearchSwitch::Word => o.whole_word,
            SearchSwitch::Regex => o.regex,
        };
        let hover = theme.bg_hover;
        div()
            .id(name)
            .flex_none()
            .px(px(5.))
            .h(px(18.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .border_1()
            .font_family(editor_font_family())
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .map(|d| {
                if on {
                    d.bg(theme.bg_selected)
                        .border_color(theme.border_strong)
                        .text_color(theme.text)
                } else {
                    d.border_color(gpui_kit::transparent_black())
                        .text_color(theme.text_tertiary)
                }
            })
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_toggled(on.into())
            .aria_label(name)
            .tooltip(spectrum_ui::tip(if on {
                spectrum_ui::tr_fill(cx, K::SwitchOn, &[("name", &name)])
            } else {
                name.to_owned()
            }))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_search_switch(switch, window, cx);
            }))
            .into_any_element()
    }

    /// The In text section under the tree, while the box holds text.
    pub(super) fn text_search_section(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let query = self.filter.read(cx).value().trim().to_owned();
        if query.is_empty() {
            return None;
        }
        let quiet = |text: SharedString| {
            div()
                .px(px(9.))
                .py(px(4.))
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(text)
        };
        let found = self
            .text_search
            .found
            .as_ref()
            .filter(|(q, _)| *q == query)
            .map(|(_, f)| f);
        let title = match found {
            Some(Ok(f)) => count_line(f, spectrum_ui::locale(cx)),
            _ => spectrum_ui::tr(cx, K::InText).to_owned(),
        };
        let switches: Vec<AnyElement> = SWITCHES
            .iter()
            .map(|&(s, label, name)| self.switch_pill(s, label, name, theme, cx))
            .collect();
        let head = div()
            .mt(px(6.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(3.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_tertiary)
                    .child(title),
            )
            .children(switches);
        let mut body: Vec<AnyElement> = Vec::new();
        match found {
            None => body.push(quiet(spectrum_ui::tr(cx, K::Searching).into()).into_any_element()),
            Some(Err(err)) => body.push(quiet(err.clone().into()).into_any_element()),
            Some(Ok(f)) if f.files.is_empty() => {
                body.push(quiet(spectrum_ui::tr(cx, K::NoTextMatches).into()).into_any_element());
            }
            Some(Ok(f)) => {
                for (fx, file) in f.files.iter().enumerate() {
                    body.push(Self::match_file(fx, file, theme, cx));
                }
                if f.truncated {
                    body.push(
                        quiet(spectrum_ui::tr(cx, K::First100Matches).into()).into_any_element(),
                    );
                }
            }
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(head)
                .children(body)
                .into_any_element(),
        )
    }

    fn match_file(
        fx: usize,
        file: &spectrum_core::project::search::FileMatches,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rel = &file.relative_path;
        let name = rel
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let folder = rel
            .parent()
            .map(super::compile::slashed)
            .filter(|p| !p.is_empty());
        let hover = theme.bg_hover;
        let lines = file.matches.iter().enumerate().map(|(lx, m)| {
            let (before, hit, after) = split_preview(&m.preview, &m.preview_range);
            let (rel, line, range) = (rel.clone(), m.line, m.byte_range.clone());
            div()
                .id(SharedString::from(format!("text-match-{fx}-{lx}")))
                .ml(px(16.))
                .mr(px(4.))
                .px(px(5.))
                .py(px(1.))
                .flex()
                .gap(px(6.))
                .rounded(px(6.))
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .text_size(px(11.5))
                .child(
                    div()
                        .flex_none()
                        .min_w(px(18.))
                        .font_family(editor_font_family())
                        .text_size(px(10.5))
                        .text_color(theme.text_tertiary)
                        .child(m.line.to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.text_secondary)
                        .child(
                            StyledText::new(format!("{before}{hit}{after}")).with_highlights([(
                                before.len()..before.len() + hit.len(),
                                HighlightStyle {
                                    background_color: Some(theme.amber_soft),
                                    color: Some(theme.text),
                                    ..HighlightStyle::default()
                                },
                            )]),
                        ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_text_match(&rel, line, range.clone(), window, cx);
                }))
        });
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(9.))
                    .pt(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .child(icon(SpectrumIcon::FileText, 12., theme.text_tertiary))
                    .child(
                        div()
                            .flex_none()
                            .max_w_full()
                            .truncate()
                            .text_color(theme.text)
                            .child(name),
                    )
                    .children(folder.map(|f| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(f)
                    })),
            )
            .children(lines)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_says_when_more_match_and_previews_split_round_the_match() {
        let mut found = SearchResults {
            total_matches: 3,
            ..SearchResults::default()
        };
        let en = spectrum_i18n::Locale::EnAu;
        assert_eq!(count_line(&found, en), "In text · 3");
        found.truncated = true;
        assert_eq!(count_line(&found, en), "In text · 3+");
        assert_eq!(
            split_preview("é Aa Aa", &(3..5)),
            ("é ".into(), "Aa".into(), " Aa".into())
        );
        // a range past the cut-off preview, or inside a character, shows the line whole
        assert_eq!(split_preview("abc", &(5..9)).0, "abc");
        assert_eq!(
            split_preview("é", &(1..2)),
            ("é".into(), String::new(), String::new())
        );
    }
}
