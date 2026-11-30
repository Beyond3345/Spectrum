//! Read the supported plot primitives and retain other source as anchored raw blocks.

use crate::studio::{Anchor, ParseError, RawBlock};
use crate::studios::kit::handwork;

use super::code::{to_pgfplots, to_typst};
use super::model::{PlotModel, Series};
use super::{parse_tex, parse_typst};

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedPlot {
    pub model: PlotModel,
    pub raw: Vec<RawBlock>,
    pub si_units: bool,
}

pub fn pgfplots(text: &str, current: Option<&PlotModel>) -> Result<ParsedPlot, ParseError> {
    let si_units = text.contains(r"\unit{") || text.contains(r"\si{");
    read(text, current, si_units, parse_tex::read, |m| {
        Ok(to_pgfplots(m, si_units, &[]).body)
    })
}

pub fn typst(text: &str, current: Option<&PlotModel>) -> Result<ParsedPlot, ParseError> {
    read(text, current, false, parse_typst::read, |m| {
        to_typst(m, &[])
            .map(|code| code.body)
            .map_err(|e| ParseError::new(e.to_string()))
    })
}

fn read(
    text: &str,
    current: Option<&PlotModel>,
    si_units: bool,
    parse: impl Fn(&str) -> Result<PlotModel, ParseError>,
    write: impl Fn(&PlotModel) -> Result<String, ParseError>,
) -> Result<ParsedPlot, ParseError> {
    let read = parse(text)?;
    let model = if let Some(current) = current {
        write(current)
            .and_then(|own| parse(&own))
            .map_or(read.clone(), |before| reconcile(current, &before, &read))
    } else {
        read
    };
    let own = write(&model)?;
    // The shared diff is quadratic in line count. Keep exceptionally large pasted sources as a
    // single replacement instead of allocating an unbounded LCS matrix.
    let raw = if own.lines().count().saturating_mul(text.lines().count()) <= 2_000_000 {
        handwork::hand_edits(&own, text)
    } else {
        vec![RawBlock {
            anchor: Anchor::In("plots:source".into()),
            text: text.into(),
        }]
    };
    Ok(ParsedPlot {
        model,
        raw,
        si_units,
    })
}

pub(crate) fn with_raw(own: &str, raw: &[RawBlock]) -> String {
    if let Some(source) = raw
        .iter()
        .find(|block| block.anchor == Anchor::In("plots:source".into()))
    {
        return source.text.clone();
    }
    handwork::with_hand_edits(own, raw)
}

/// The drawing already holds details that cannot be recovered from displayed code, such as an
/// analytic formula behind sampled points. Keep them when the corresponding code is unchanged.
fn reconcile(current: &PlotModel, before: &PlotModel, after: &PlotModel) -> PlotModel {
    let mut merged = overlay(current, before, after);
    merged.series = reconcile_series(&current.series, &before.series, &after.series);
    if current.panels.len() == before.panels.len() && before.panels.len() == after.panels.len() {
        merged.panels = current
            .panels
            .iter()
            .zip(&before.panels)
            .zip(&after.panels)
            .map(|((current, before), after)| reconcile(current, before, after))
            .collect();
    }
    merged
}

fn same_series(a: &Series, b: &Series) -> bool {
    let mut a = a.clone();
    a.id.clone_from(&b.id);
    a == *b
}

fn reconcile_series(current: &[Series], before: &[Series], after: &[Series]) -> Vec<Series> {
    if before == after {
        return current.to_vec();
    }
    if current.len() != before.len() {
        // A complex series may be rendered as several primitives. Retain the original when
        // there is no one-to-one correspondence, and let the raw diff retain the code edit.
        return current.to_vec();
    }
    let mut taken = vec![false; before.len()];
    let matching: Vec<_> = after
        .iter()
        .map(|series| {
            let index = before
                .iter()
                .enumerate()
                .position(|(i, old)| !taken[i] && same_series(old, series));
            if let Some(i) = index {
                taken[i] = true;
            }
            index
        })
        .collect();
    let mut next = 1;
    after
        .iter()
        .zip(matching)
        .enumerate()
        .map(|(i, (series, matching))| {
            if let Some(j) = matching {
                return current[j].clone();
            }
            if before.len() == after.len() && !taken[i] {
                let mut changed = overlay(&current[i], &before[i], series);
                changed.id.clone_from(&current[i].id);
                return changed;
            }
            let mut series = series.clone();
            loop {
                series.id = format!("s{next}");
                next += 1;
                if !current.iter().any(|old| old.id == series.id) {
                    break;
                }
            }
            series
        })
        .collect()
}

fn overlay<T>(current: &T, before: &T, after: &T) -> T
where
    T: Clone + serde::Serialize + serde::de::DeserializeOwned,
{
    let (Ok(mut current_value), Ok(before), Ok(after)) = (
        serde_json::to_value(current),
        serde_json::to_value(before),
        serde_json::to_value(after),
    ) else {
        return after.clone();
    };
    if let (Some(values), Some(before), Some(after)) = (
        current_value.as_object_mut(),
        before.as_object(),
        after.as_object(),
    ) {
        for key in before.keys().chain(after.keys()) {
            if before.get(key) != after.get(key) {
                if let Some(value) = after.get(key) {
                    values.insert(key.clone(), value.clone());
                } else {
                    values.remove(key);
                }
            }
        }
    }
    serde_json::from_value(current_value).unwrap_or_else(|_| current.clone())
}
