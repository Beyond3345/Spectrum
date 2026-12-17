//! Traditional and Simplified Chinese from `OpenCC` 1.1.9's character tables, with what 1.4.2 adds (Apache-2.0, `assets/opencc/LICENSE`),
//! as 2.8's `detect.js`.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

fn table(text: &str) -> Vec<(char, Vec<String>)> {
    text.lines()
        .filter_map(|line| {
            let (from, to) = line.split_once('\t')?;
            let mut chars = from.chars();
            let c = chars.next()?;
            (chars.next().is_none() && !to.trim().is_empty())
                .then(|| (c, to.split_whitespace().map(str::to_owned).collect()))
        })
        .collect()
}

struct Tables {
    st: HashMap<char, Vec<String>>,
    simplified_only: HashSet<char>,
    traditional_only: HashSet<char>,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let st: HashMap<char, Vec<String>> =
        table(include_str!("../../assets/opencc/STCharacters.txt"))
            .into_iter()
            .collect();
    // the forms Hong Kong and Taiwan write as standard (温, 税, 户) are never stray Simplified characters
    let local: HashSet<String> = table(include_str!("../../assets/opencc/HKVariants.txt"))
        .into_iter()
        .chain(table(include_str!("../../assets/opencc/TWVariants.txt")))
        .flat_map(|(_, to)| to)
        .collect();
    let simplified_only = st
        .iter()
        .filter(|(from, to)| {
            let own = from.to_string();
            !to.contains(&own) && !local.contains(&own)
        })
        .map(|(from, _)| *from)
        .collect();
    let traditional_only = table(include_str!("../../assets/opencc/TSCharacters.txt"))
        .into_iter()
        .filter(|(from, to)| !to.contains(&from.to_string()))
        .map(|(from, _)| from)
        .collect();
    Tables {
        st,
        simplified_only,
        traditional_only,
    }
});

/// How many characters of the text are Simplified only, and Traditional only.
pub fn chinese_forms(text: &str) -> (usize, usize) {
    let t = &*TABLES;
    text.chars().fold((0, 0), |(s, tr), c| {
        if t.simplified_only.contains(&c) {
            (s + 1, tr)
        } else if t.traditional_only.contains(&c) {
            (s, tr + 1)
        } else {
            (s, tr)
        }
    })
}

/// Stray Simplified characters in mostly Traditional text, as byte ranges; none in mostly Simplified text.
pub fn stray_simplified(text: &str) -> Vec<Range<usize>> {
    let (simplified, traditional) = chinese_forms(text);
    if simplified == 0 || traditional <= simplified {
        return Vec::new();
    }
    text.char_indices()
        .filter(|(_, c)| TABLES.simplified_only.contains(c))
        .map(|(i, c)| i..i + c.len_utf8())
        .collect()
}

/// The Traditional forms of a Simplified-only character (发 gives 發 and 髮); none for any other.
pub fn traditional_of(word: &str) -> Vec<String> {
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if TABLES.simplified_only.contains(&c) => {
            TABLES.st.get(&c).cloned().unwrap_or_default()
        }
        _ => Vec::new(),
    }
}
