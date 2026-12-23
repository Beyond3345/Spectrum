//! The gallery's starters (2.8's `starters.ts`): a card each, naming the 2.8 mode it opens in,
//! what it starts with and where it's listed. The categories classify starters, not studios: a
//! starter sits under its home group and is cross-listed under others.
//!
//! The data is 2.8.1's own, dumped by `tools/composer_dump` into `assets/diagram/`: the cards
//! (`catalogue.json`), their line drawings (`thumbs.json`) and each starter's file exactly as 2.8
//! writes it with Settings' defaults (`starters.json`), drawing and all, but for the Typst state
//! machine's labels, which are on their arrows as the canvas has them.

use crate::format::{
    DIAGRAM_FOLDER, DiagramLanguage, Drawing, diagram_file_text, drawn_text, read_diagram_file,
};
use crate::i18n;
use crate::studio::{CodeContext, ComposerDefaults, StudioId, Studios, frame_version};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization as _;

#[derive(Clone, Debug, Deserialize)]
pub struct Category {
    pub id: String,
    pub label: String,
    /// `(id, label)` in the gallery's order; a group's full id is `<category>/<group>`.
    pub groups: Vec<(String, String)>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Starter {
    pub id: String,
    /// The 2.8 mode it opens in: `circuitikz`, `pgfplots`, `tikz`, `tikz-cd`, `mermaid`,
    /// `fletcher`, `form`, `structures` or `vectors`.
    pub mode: String,
    pub title: String,
    /// One line on the card.
    pub blurb: String,
    /// `<category>/<group>`: where it's listed in All.
    pub home: String,
    /// The other groups it's listed under in a category's view.
    #[serde(default)]
    pub also: Vec<String>,
    /// What search finds it by, besides its title, groups and packages: FBD, Bode, DFA, MOSFET.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// The start of a new file's name: `circuit` gives `diagrams/circuit-1.tex`.
    pub file: String,
    /// The symbol sets its drawings record.
    #[serde(default)]
    pub sets: Vec<String>,
    /// 2.8's development-only starter, never listed.
    #[serde(default)]
    dev: bool,
    /// Which card drawing it wears.
    pub thumb: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ModeFacts {
    language: String,
    packages: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SetSymbol {
    /// The circuit catalogue's id, which the canvas's tool names as `part:<id>`.
    pub id: String,
    pub label: String,
    pub group: String,
    /// The university style it belongs to, whose switch hides it from the search.
    pub style: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SymbolSet {
    pub id: String,
    pub label: String,
    pub categories: Vec<String>,
    pub packages: Vec<String>,
    pub libraries: Vec<String>,
    pub symbols: Vec<SetSymbol>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    categories: Vec<Category>,
    modes: BTreeMap<String, ModeFacts>,
    standard: Vec<String>,
    starters: Vec<Starter>,
    /// The flowchart canvas's shapes: `(tool, label, aliases)`.
    flow_shapes: Vec<(String, String, Vec<String>)>,
    fletcher_shapes: Vec<String>,
    sets: Vec<SymbolSet>,
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    let mut data: Data =
        serde_json::from_str(include_str!("../../../assets/diagram/catalogue.json"))
            .unwrap_or_else(|error| {
                tracing::error!(%error, "the composer's catalogue can't be read");
                Data {
                    categories: Vec::new(),
                    modes: BTreeMap::new(),
                    standard: Vec::new(),
                    starters: Vec::new(),
                    flow_shapes: Vec::new(),
                    fletcher_shapes: Vec::new(),
                    sets: Vec::new(),
                }
            });
    data.starters.retain(|s| !s.dev);
    data
});

static THUMBS: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/diagram/thumbs.json")).unwrap_or_default()
});

static FILES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/diagram/starters.json")).unwrap_or_default()
});

/// The five categories and their groups, in the gallery's order.
pub fn categories() -> &'static [Category] {
    &DATA.categories
}

/// Every starter this build lists, in 2.8's order.
pub fn starters() -> &'static [Starter] {
    &DATA.starters
}

pub fn starter(id: &str) -> Option<&'static Starter> {
    starters().iter().find(|s| s.id == id)
}

/// The symbol sets (2.8's `sets.ts`), circuitikz's first; the Circuits studio's dialog and the
/// gallery's symbol search read them.
pub fn symbol_sets() -> &'static [SymbolSet] {
    &DATA.sets
}

/// The Standard view's starters: one per kind of drawing.
pub fn standard() -> Vec<&'static Starter> {
    DATA.standard.iter().filter_map(|id| starter(id)).collect()
}

impl Starter {
    pub fn language(&self) -> DiagramLanguage {
        DATA.modes
            .get(&self.mode)
            .and_then(|m| DiagramLanguage::from_id(&m.language))
            .unwrap_or(DiagramLanguage::Tikz)
    }

    /// The packages the card names and search finds it by.
    pub fn packages(&self) -> &'static [String] {
        DATA.modes
            .get(&self.mode)
            .map_or(&[], |m| m.packages.as_slice())
    }

    /// The studio its drawings open in.
    pub fn studio(&self) -> Option<StudioId> {
        let model = self
            .drawing()
            .map(|d| d.model().clone())
            .unwrap_or_default();
        StudioId::for_mode(&self.mode, &model)
    }

    /// Its file as 2.8 writes it with Settings' defaults, last line and all.
    pub fn file_text(&self) -> Option<&'static str> {
        FILES.get(&self.id).map(String::as_str)
    }

    /// The drawing it starts with.
    pub fn drawing(&self) -> Option<Drawing> {
        read_diagram_file(self.file_text()?).drawing
    }

    /// Its card drawing: the inside of a 64 × 40 SVG of strokes, and `class="fill"` on solid dots.
    pub fn thumb(&self) -> &'static str {
        THUMBS.get(&self.thumb).map_or("", String::as_str)
    }
}

/// A gallery section: a heading and its cards.
#[derive(Clone, Debug)]
pub struct Section {
    pub id: String,
    pub label: String,
    pub starters: Vec<&'static Starter>,
}

/// What a view lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View<'a> {
    All,
    Category(&'a str),
}

/// The sections of All or of one category (2.8's `sectionsFor`): in All, each starter once under
/// its home group (headed with its category); in a category, under every group of it the starter
/// is in.
pub fn sections_for(view: View) -> Vec<Section> {
    let mut out = Vec::new();
    for category in categories() {
        if matches!(view, View::Category(id) if id != category.id) {
            continue;
        }
        for (id, label) in &category.groups {
            let group = format!("{}/{id}", category.id);
            let shown: Vec<&Starter> = starters()
                .iter()
                .filter(|s| s.home == group || (view != View::All && s.also.contains(&group)))
                .collect();
            if !shown.is_empty() {
                out.push(Section {
                    label: if view == View::All {
                        format!(
                            "{} › {}",
                            i18n::catalogue(&category.label),
                            i18n::catalogue(label)
                        )
                    } else {
                        i18n::catalogue(label).to_owned()
                    },
                    id: group,
                    starters: shown,
                });
            }
        }
    }
    out
}

/// Lower case, without accents, for matching typed text.
fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .to_lowercase()
}

/// Every word typed is in the text: a short one (up to three letters) at the start of a word, so
/// "op amp" doesn't find a ramp or a damped curve, and a longer one anywhere, so "mosfet" still
/// finds nMOSFET.
fn matches<S: AsRef<str>>(query: &str, haystack: &[S]) -> bool {
    let text = fold(
        &haystack
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(" "),
    );
    let folded = fold(query);
    let mut words = folded.split_whitespace().peekable();
    if words.peek().is_none() {
        return false;
    }
    // three letters is the line between a stray fragment and a word worth finding inside another
    let at_start = |word: &str| {
        text.match_indices(word).any(|(at, _)| {
            text[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric())
        })
    };
    words.all(|word| {
        // Chinese has no spaces between words, so any of it matches anywhere
        if word.chars().count() > 3 || !word.is_ascii() {
            text.contains(word)
        } else {
            at_start(word)
        }
    })
}

fn group_label(group: &str) -> &str {
    let (category, id) = group.split_once('/').unwrap_or((group, ""));
    categories()
        .iter()
        .find(|c| c.id == category)
        .and_then(|c| c.groups.iter().find(|(g, _)| g == id))
        .map_or(group, |(_, label)| label.as_str())
}

fn category_label(group: &str) -> &str {
    let category = group.split('/').next().unwrap_or("");
    categories()
        .iter()
        .find(|c| c.id == category)
        .map_or("", |c| c.label.as_str())
}

/// A symbol search found, listed with the starter it opens in ("Resistor, in Circuit").
#[derive(Clone, Debug)]
pub struct FoundSymbol {
    pub starter: &'static Starter,
    pub label: String,
    /// The tool the new drawing opens with: `part:<id>` on the circuit canvas, a flowchart shape.
    pub tool: String,
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    pub starters: Vec<&'static Starter>,
    pub symbols: Vec<FoundSymbol>,
}

/// The starters and symbols matching a search (2.8's `search`): a starter by its title, aliases,
/// groups, categories and packages; a symbol by its label or aliases, unless its university style
/// is switched off (`styles_off`).
pub fn search(query: &str, styles_off: &[String]) -> Found {
    // by relevance: a match in the title, then in the blurb or aliases, then the rest
    let rank = |s: &Starter| {
        let mut words = vec![s.title.as_str(), i18n::catalogue(&s.title)];
        if matches(query, &words) {
            return 0;
        }
        words.push(&s.blurb);
        words.push(i18n::catalogue(&s.blurb));
        words.extend(s.aliases.iter().map(String::as_str));
        if matches(query, &words) { 1 } else { 2 }
    };
    let mut found: Vec<&Starter> = starters()
        .iter()
        .filter(|s| {
            // the words in the UI's language too, so a search in Chinese finds them
            let mut words = vec![s.title.as_str(), s.blurb.as_str(), s.mode.as_str()];
            words.extend([i18n::catalogue(&s.title), i18n::catalogue(&s.blurb)]);
            words.extend(s.aliases.iter().map(String::as_str));
            for group in std::iter::once(&s.home).chain(&s.also) {
                words.push(group_label(group));
                words.push(category_label(group));
                words.push(i18n::catalogue(group_label(group)));
                words.push(i18n::catalogue(category_label(group)));
            }
            words.extend(s.packages().iter().map(String::as_str));
            matches(query, &words)
        })
        .collect();
    found.sort_by_key(|s| rank(s));
    // the Flowchart's shapes first, so "decision" opens the Flowchart before General drawing's shape
    let mut symbols = Vec::new();
    for (tool, label, aliases) in &DATA.flow_shapes {
        let mut words = vec![label.as_str(), i18n::catalogue(label), "flowchart shape"];
        words.extend(aliases.iter().map(String::as_str));
        if !matches(query, &words) {
            continue;
        }
        for id in ["flowchart", "flowchart-typst"] {
            if let Some(starter) =
                starter(id).filter(|s| s.mode == "tikz" || DATA.fletcher_shapes.contains(tool))
            {
                symbols.push(FoundSymbol {
                    starter,
                    label: label.clone(),
                    tool: tool.clone(),
                });
            }
        }
    }
    // a set's symbol opens in the first starter that has the set, and in General drawing, which has them all
    let holds = |s: &Starter, set: &str| s.mode == "circuitikz" && s.sets.iter().any(|x| x == set);
    for set in symbol_sets() {
        let first = starters()
            .iter()
            .find(|s| s.id != "general-drawing" && holds(s, &set.id));
        let general = starter("general-drawing").filter(|s| holds(s, &set.id));
        for symbol in &set.symbols {
            if symbol
                .style
                .as_ref()
                .is_some_and(|style| styles_off.contains(style))
            {
                continue;
            }
            let mut words = vec![symbol.label.as_str()];
            words.extend(symbol.aliases.iter().map(String::as_str));
            if !matches(query, &words) {
                continue;
            }
            for starter in first.into_iter().chain(general) {
                symbols.push(FoundSymbol {
                    starter,
                    label: symbol.label.clone(),
                    tool: format!("part:{}", symbol.id),
                });
            }
        }
    }
    Found {
        starters: found,
        symbols,
    }
}

/// Recently used after creating from a starter: it first, at most eight.
pub fn used_now(recent: &[String], id: &str) -> Vec<String> {
    std::iter::once(id.to_owned())
        .chain(recent.iter().filter(|r| *r != id).cloned())
        .take(8)
        .collect()
}

/// Whether a diagram's name is one a document can find the file by: letters, digits, `-` and `_`,
/// starting with a letter or digit.
pub fn name_ok(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// A free name to start with: `<base>-1`, `-2`… past the stems already in the diagrams folder
/// (`taken`, lower case).
pub fn free_name<S: std::hash::BuildHasher>(base: &str, taken: &HashSet<String, S>) -> String {
    (1..=taken.len() + 1)
        .map(|n| format!("{base}-{n}"))
        .find(|name| !taken.contains(&name.to_lowercase()))
        .unwrap_or_else(|| format!("{base}-1"))
}

/// Where a new diagram of this starter goes: `diagrams/<name>.<ext>`.
pub fn path_for(starter: &Starter, name: &str) -> String {
    format!("{DIAGRAM_FOLDER}/{name}.{}", starter.language().extension())
}

/// A new diagram's file. With its studio built, the drawing is written by the studio in the style
/// Settings › Diagram composer has now (so changing a default there never redraws it); without,
/// it is the file 2.8 writes for the starter, which opens as code until its studio is here.
pub fn new_file_text(
    starter: &Starter,
    defaults: &ComposerDefaults,
    studios: &Studios,
    context: &CodeContext,
) -> Option<String> {
    let text = starter.file_text()?;
    let Some(mut drawing) = starter.drawing() else {
        return Some(text.to_owned());
    };
    let Some(studio) = studios.for_drawing(&drawing) else {
        return Some(text.to_owned());
    };
    drawing.set_style(studio.new_style(defaults, &starter.mode, drawing.model()));
    let Ok(code) = studio.to_code(&drawing, &[], context) else {
        return Some(text.to_owned());
    };
    let drawn = drawn_text(drawing.language(), &code);
    let version = frame_version(&drawing).max(studio.version(&drawing));
    Some(diagram_file_text(&drawing.kept(version), &drawn, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(found: &[&Starter]) -> Vec<&'static str> {
        found
            .iter()
            .map(|s| starter(&s.id).map_or("", |s| s.id.as_str()))
            .collect()
    }

    #[test]
    fn the_catalogue_is_2_8s() {
        assert_eq!(
            starters().len(),
            92,
            "93 with the development-only Form test"
        );
        assert_eq!(
            categories()
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            [
                "Engineering",
                "Physics",
                "Mathematics",
                "Computing",
                "Others"
            ]
        );
        assert_eq!(
            ids(&standard()),
            [
                "circuit",
                "logic",
                "general-drawing",
                "structure",
                "vectors",
                "plot",
                "flowchart",
                "flowchart-typst",
                "commutative",
                "mermaid"
            ]
        );
        for s in starters() {
            assert!(s.studio().is_some(), "{} has a parent studio", s.id);
            assert!(!s.thumb().is_empty(), "{} has a card drawing", s.id);
            let drawing = s
                .drawing()
                .unwrap_or_else(|| panic!("{} has a drawing", s.id));
            assert_eq!(drawing.language(), s.language(), "{}", s.id);
            let read = read_diagram_file(s.file_text().unwrap());
            assert!(!read.edited, "{} is as 2.8 drew it", s.id);
        }
    }

    #[test]
    fn all_lists_each_starter_once_and_a_category_cross_lists() {
        let all = sections_for(View::All);
        assert_eq!(
            all.iter().map(|s| s.starters.len()).sum::<usize>(),
            starters().len()
        );
        assert_eq!(all[0].label, "Engineering › Electrical and electronics");
        let physics = sections_for(View::Category("physics"));
        assert_eq!(physics[0].label, "Mechanics and fluids");
        assert!(
            physics
                .iter()
                .any(|s| s.starters.iter().any(|s| s.id == "circuit")),
            "Circuit is also under Electromagnetism"
        );
    }

    #[test]
    fn search_finds_by_name_alias_group_package_and_symbol() {
        assert_eq!(
            ids(&search("flowchart", &[]).starters)[..2],
            ["flowchart", "flowchart-typst"]
        );
        assert!(ids(&search("pgfplots", &[]).starters).contains(&"plot"));
        assert!(
            ids(&search("Bode", &[]).starters)
                .iter()
                .any(|id| id.contains("bode"))
        );
        assert!(ids(&search("category theory", &[]).starters).contains(&"commutative"));
        // a short word only at the start of a word: "op amp" doesn't find a damped curve
        let op_amp = ids(&search("op amp", &[]).starters);
        assert!(op_amp.contains(&"inverting-amplifier") && !op_amp.contains(&"damped-oscillation"));
        assert!(
            ids(&search("mosfet", &[]).starters).contains(&"circuit"),
            "a longer word anywhere"
        );
        assert_eq!(ids(&search("resume", &[]).starters), [] as [&str; 0]);
        let resistor = search("resistor", &[]);
        assert!(resistor.symbols.iter().any(|s| s.label == "Resistor"
            && s.starter.id == "circuit"
            && s.tool == "part:resistor"));
        assert!(
            resistor
                .symbols
                .iter()
                .any(|s| s.starter.id == "general-drawing")
        );
        let decision = search("decision", &[]);
        assert_eq!(
            (
                decision.symbols[0].starter.id.as_str(),
                decision.symbols[0].tool.as_str()
            ),
            ("flowchart", "diamond")
        );
        assert!(search("   ", &[]).starters.is_empty());
        // a university style switched off hides its symbols
        let styled = symbol_sets()
            .iter()
            .flat_map(|s| &s.symbols)
            .find(|s| s.style.is_some())
            .unwrap();
        let style = styled.style.clone().unwrap();
        assert!(
            search(&styled.label, &[])
                .symbols
                .iter()
                .any(|s| s.tool == format!("part:{}", styled.id))
        );
        assert!(
            !search(&styled.label, &[style])
                .symbols
                .iter()
                .any(|s| s.tool == format!("part:{}", styled.id))
        );
    }

    #[test]
    fn names_and_recents() {
        assert!(
            name_ok("circuit-1")
                && name_ok("2_b")
                && !name_ok("-a")
                && !name_ok("a b")
                && !name_ok("")
                && !name_ok("é")
        );
        let taken: HashSet<String> = ["circuit-1".to_owned(), "circuit-2".to_owned()].into();
        assert_eq!(free_name("circuit", &taken), "circuit-3");
        assert_eq!(free_name("plot", &taken), "plot-1");
        let recent: Vec<String> = (0..8).map(|n| format!("s{n}")).collect();
        let used = used_now(&recent, "s3");
        assert_eq!(used.len(), 8);
        assert_eq!(
            (used[0].as_str(), used[1].as_str(), used[4].as_str()),
            ("s3", "s0", "s4")
        );
        assert_eq!(used_now(&recent, "new").len(), 8);
        assert_eq!(
            path_for(starter("flowchart-typst").unwrap(), "flow-1"),
            "diagrams/flow-1.typ"
        );
    }
}
