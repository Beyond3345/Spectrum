//! The project's data files as the canvas draws them (B-330): the frame reads what a drawing names
//! ([`crate::studio::Studio::data_files`]), and a series is drawn from its file as `TeX` prints it.

use super::import::{Separator, separator_of};
use super::model::{PlotModel, Series, Source};
use super::typst_data::{Sample, inline_points};
use crate::format::js_number;
use crate::i18n::{t, tf};
use spectrum_ui::i18n::diagram::plots::Key;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{PoisonError, RwLock};

/// The most points of a file the canvas draws: more than it has pixels across.
const MOST: usize = 2000;

/// What was read of each file, by its path from the project's root: its text, or why there is none
/// (user copy).
#[derive(Default)]
pub(super) struct Files(RwLock<HashMap<String, Result<String, String>>>);

fn from_file(s: &Series) -> bool {
    s.source == Source::Data && s.inline.is_empty()
}

impl Files {
    /// The files these series and panels are from.
    pub(super) fn wanted(model: &PlotModel) -> Vec<String> {
        let series = model.series.iter().filter(|s| from_file(s));
        let mut files: Vec<String> = series
            .map(|s| s.file.clone())
            .chain(model.panels.iter().flat_map(Self::wanted))
            .filter(|file| !file.is_empty())
            .collect();
        files.sort_unstable();
        files.dedup();
        files
    }

    pub(super) fn read(&self, file: &str, text: Result<String, String>) {
        // pgfplots skips empty lines, and those a # or % starts
        let text = text.map(|text| {
            let lines = text.trim_start_matches('\u{feff}').lines();
            let kept = lines.filter(|l| {
                let line = l.trim_start();
                !line.is_empty() && !line.starts_with(['#', '%'])
            });
            kept.collect::<Vec<_>>().join("\n")
        });
        let mut files = self.0.write().unwrap_or_else(PoisonError::into_inner);
        files.insert(file.to_owned(), text);
    }

    fn points(&self, s: &Series) -> Vec<Sample> {
        let files = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let Some(Ok(text)) = files.get(&s.file) else {
            return Vec::new();
        };
        let mut whole = Series {
            inline: text.clone(),
            ..s.clone()
        };
        if whole.sep.is_empty() && separator_of(&whole.file).is_none() {
            Separator::Space.key().clone_into(&mut whole.sep);
        }
        inline_points(&whole)
    }

    /// The model with the points of its files in it. Only for drawing: it is never saved.
    pub(super) fn drawn(&self, model: &PlotModel) -> PlotModel {
        let mut model = model.clone();
        for s in model.series.iter_mut().filter(|s| from_file(s)) {
            let points = thinned(self.points(s));
            let errors = points.iter().any(|p| p.error.is_some());
            for p in &points {
                let y = p.y.map_or_else(|| "nan".into(), js_number);
                let _ = write!(s.inline, "{} {y}", js_number(p.x));
                if errors {
                    let _ = write!(s.inline, " {}", js_number(p.error.unwrap_or(0.)));
                }
                s.inline.push('\n');
            }
            Separator::Space.key().clone_into(&mut s.sep);
            "0".clone_into(&mut s.x);
            "1".clone_into(&mut s.y);
            s.yerr = if errors { "2".into() } else { String::new() };
        }
        model.panels = model.panels.iter().map(|p| self.drawn(p)).collect();
        model
    }

    /// Why a series of the model [`Self::drawn`] gave has no points; nothing while its file is
    /// still being read.
    pub(super) fn note(&self, s: &Series) -> Option<String> {
        if !from_file(s) {
            return None;
        }
        if s.file.is_empty() {
            return Some(t(Key::NoFileChosen).into());
        }
        let files = self.0.read().unwrap_or_else(PoisonError::into_inner);
        Some(match files.get(&s.file)? {
            Err(why) => why.clone(),
            Ok(_) => tf(Key::NoNumbersInFile, &[("file", &s.file)]),
        })
    }
}

/// The points, or of a very long file the first, lowest, highest and last of each stretch.
/// ponytail: by place in the file, so a scatter of more than `MOST` points loses some inside its
/// cloud; bucket by pixel if anyone misses them.
fn thinned(points: Vec<Sample>) -> Vec<Sample> {
    if points.len() <= MOST {
        return points;
    }
    let mut kept = Vec::with_capacity(MOST + 4);
    for stretch in points.chunks(points.len().div_ceil(MOST / 4)) {
        let by_height = |a: &&Sample, b: &&Sample| a.y.partial_cmp(&b.y);
        let height = |a: &(usize, &Sample), b: &(usize, &Sample)| {
            by_height(&a.1, &b.1).unwrap_or(std::cmp::Ordering::Equal)
        };
        let all = || stretch.iter().enumerate();
        let mut picked = vec![0, stretch.len() - 1];
        picked.extend(all().min_by(height).map(|(i, _)| i));
        picked.extend(all().max_by(height).map(|(i, _)| i));
        picked.sort_unstable();
        picked.dedup();
        kept.extend(picked.into_iter().map(|i| stretch[i].clone()));
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(file: &str, x: &str, y: &str) -> PlotModel {
        PlotModel {
            series: vec![Series {
                source: Source::Data,
                file: file.into(),
                x: x.into(),
                y: y.into(),
                expr: String::new(),
                ..Series::new("s1")
            }],
            ..PlotModel::default()
        }
    }

    fn drawn(files: &Files, model: &PlotModel) -> Vec<(f64, f64)> {
        let model = files.drawn(model);
        let points = super::super::typst_data::sample_series(&model.series[0], &model);
        points.into_iter().map(|p| (p.x, p.y.unwrap())).collect()
    }

    #[test]
    fn a_series_is_drawn_from_its_file_or_says_why_not() {
        let files = Files::default();
        let csv = series("data/load.csv", "time", "load");
        assert_eq!(Files::wanted(&csv), ["data/load.csv"]);
        // still being read
        assert_eq!(files.note(&csv.series[0]), None);
        files.read(
            "data/load.csv",
            Ok("\u{feff}# from the rig\ntime,load\n\n0,5\n1,6.5\n".into()),
        );
        assert_eq!(drawn(&files, &csv), [(0., 5.), (1., 6.5)]);
        assert_eq!(files.note(&files.drawn(&csv).series[0]), None);

        let gone = series("data/load.csv", "time", "stress");
        assert_eq!(drawn(&files, &gone), []);
        assert!(files.note(&files.drawn(&gone).series[0]).is_some());
        files.read("data/load.csv", Err("why".into()));
        assert_eq!(files.note(&csv.series[0]).as_deref(), Some("why"));
        assert!(files.note(&series("", "", "").series[0]).is_some());

        // TeX splits a file it doesn't know by spaces, whatever its first line looks like
        files.read("rig.dat", Ok("x y\n1 2\n3 4\n".into()));
        assert_eq!(
            drawn(&files, &series("rig.dat", "x", "y")),
            [(1., 2.), (3., 4.)]
        );
    }

    #[test]
    fn a_long_file_keeps_its_peaks() {
        let files = Files::default();
        let mut text = String::from("t,v\n");
        for i in 0..50_000 {
            let _ = writeln!(text, "{i},{}", if i == 31_337 { 9 } else { i % 2 });
        }
        files.read("long.csv", Ok(text));
        let points = drawn(&files, &series("long.csv", "t", "v"));
        assert!(points.len() <= MOST + 4, "{}", points.len());
        assert!(points.contains(&(31_337., 9.)));
        assert_eq!(points.first(), Some(&(0., 0.)));
        assert_eq!(points.last(), Some(&(49_999., 1.)));
    }
}
