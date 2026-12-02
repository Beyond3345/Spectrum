//! "What these options mean": 2.8.1's `FigureHelp` and `TableHelp`, as a key under the source.

use super::FloatsTab;
use super::model::PLACEMENT_LETTERS;
use gpui_kit::{FontWeight, IntoElement, ParentElement, Styled, div, px};
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_theme::SpectrumTheme;

const FIGURE: [(R, R); 9] = [
    (R::InsertKeyFiles, R::InsertKeyFilesText),
    (R::InsertKeyLayouts, R::InsertKeyLayoutsText),
    (R::InsertKeyLetters, R::InsertKeyLettersText),
    (R::InsertKeySeparate, R::InsertKeySeparateText),
    (R::InsertKeyTops, R::InsertKeyTopsText),
    (R::InsertKeySize, R::InsertKeySizeText),
    (R::InsertKeyCrop, R::InsertKeyCropText),
    (R::InsertKeyAlt, R::InsertKeyAltText),
    (R::InsertKeyGraphicx, R::InsertKeyGraphicxText),
];

const TABLE: [(R, R); 11] = [
    (R::InsertKeyGrid, R::InsertKeyGridText),
    (R::InsertKeyTabular, R::InsertKeyTabularText),
    (R::InsertKeyTabularx, R::InsertKeyTabularxText),
    (R::InsertKeyXltabular, R::InsertKeyXltabularText),
    (R::InsertKeyAlign, R::InsertKeyAlignText),
    (R::InsertKeySiunitx, R::InsertKeySiunitxText),
    (R::InsertKeyLines, R::InsertKeyLinesText),
    (R::InsertKeyMerged, R::InsertKeyMergedText),
    (R::InsertKeyShortRule, R::InsertKeyShortRuleText),
    (R::InsertKeyBreaks, R::InsertKeyBreaksText),
    (R::InsertKeyEscape, R::InsertKeyEscapeText),
];

/// The key for the tool showing.
pub(super) fn key(
    tab: FloatsTab,
    theme: &SpectrumTheme,
    locale: Locale,
) -> impl IntoElement + use<> {
    let rows = match tab {
        FloatsTab::Figure => &FIGURE[..],
        FloatsTab::Table => &TABLE[..],
    };
    let letters = PLACEMENT_LETTERS
        .iter()
        .map(|(l, m)| {
            R::InsertKeyPlacementItem.fill(locale, &[("letter", l), ("meaning", &m.text(locale))])
        })
        .collect::<Vec<_>>()
        .join(R::InsertKeyPlacementSeparator.text(locale));
    let placement = R::InsertKeyPlacementText.fill(locale, &[("letters", &letters)]);
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .px(px(9.))
        .py(px(7.))
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .children(
            rows.iter()
                .map(|(term, text)| (term.text(locale).to_owned(), text.text(locale).to_owned()))
                .chain([(R::InsertKeyPlacement.text(locale).to_owned(), placement)])
                .map(|(term, text)| {
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(term),
                        )
                        .child(div().text_color(theme.text_secondary).child(text))
                }),
        )
}
