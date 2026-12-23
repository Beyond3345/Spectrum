//! Lints over every crate's `src/` for the 11e accessibility and copy pass.
//!
//! AX1: Spectrum's copy is Australian English. Fails when a string literal uses one of the US
//! spellings below. Lower-case `color`, `center`, `gray` and `license` aren't listed:
//! they are LaTeX, Typst and JSON keywords far more often than copy. The spell checker's dialect
//! word lists (`spectrum-checkers/src/spelling.rs`) and this file hold US spellings on purpose.
//!
//! AX2: every icon-only control is named for screen readers. An `IconButton` takes its name from
//! its `.tooltip`, so each one needs a tooltip; a `menu_button` whose trigger is a glyph must be an
//! `icon_menu_button`, which names it. (`Segmented::icon_item` and the `IconLabel` helpers take the
//! name in their signatures.)

use std::path::Path;

const US: &[(&str, &str)] = &[
    ("Color", "Colour"),
    ("Colors", "Colours"),
    ("Colored", "Coloured"),
    ("Center", "Centre"),
    ("Centered", "Centred"),
    ("License", "Licence"),
    ("Licenses", "Licences"),
    ("Gray", "Grey"),
    ("Trash", "Bin"),
    ("Behavior", "Behaviour"),
    ("behavior", "behaviour"),
    ("Favorite", "Favourite"),
    ("Favorites", "Favourites"),
    ("favorite", "favourite"),
    ("favorites", "favourites"),
    ("Canceled", "Cancelled"),
    ("canceled", "cancelled"),
    ("Canceling", "Cancelling"),
    ("canceling", "cancelling"),
    ("Customize", "Customise"),
    ("customize", "customise"),
    ("customized", "customised"),
    ("Organize", "Organise"),
    ("organize", "organise"),
    ("organized", "organised"),
    ("Synchronize", "Synchronise"),
    ("synchronize", "synchronise"),
    ("Initialize", "Initialise"),
    ("Analyze", "Analyse"),
    ("analyze", "analyse"),
    ("Recognize", "Recognise"),
    ("recognized", "recognised"),
    ("Summarize", "Summarise"),
    ("summarize", "summarise"),
    ("Labeled", "Labelled"),
    ("labeled", "labelled"),
];

/// `"…"` segments on a line, ignoring a trailing `//` comment and escaped quotes.
fn literals(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match (start, c) {
            (None, '/') if line[i..].starts_with("//") => break,
            (None, '\'') if line[i..].starts_with("'\"'") => {}
            (None, '"') if !line[..i].ends_with('\'') => start = Some(i + 1),
            (Some(_), '\\') if !escaped => {
                escaped = true;
                continue;
            }
            (Some(s), '"') if !escaped => {
                out.push(&line[s..i]);
                start = None;
            }
            _ => {}
        }
        escaped = false;
    }
    out
}

type Check = fn(&Path, &str, &mut Vec<String>);

/// Runs `check` over every `.rs` file under `dir`, except the files that hold US spellings on purpose.
fn scan(dir: &Path, check: Check, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.ends_with("spectrum-xtask/src/ui_lint.rs")
            || path.ends_with("spectrum-checkers/src/spelling.rs")
        {
            continue;
        }
        if path.is_dir() {
            scan(&path, check, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            check(
                &path,
                &std::fs::read_to_string(&path).unwrap_or_default(),
                found,
            );
        }
    }
}

fn us_spellings(path: &Path, text: &str, found: &mut Vec<String>) {
    for (n, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("//") || line.ends_with("// LaTeX's own name") {
            continue;
        }
        for lit in literals(line) {
            for word in lit.split(|c: char| !c.is_ascii_alphabetic()) {
                if let Some((us, au)) = US.iter().find(|(us, _)| *us == word) {
                    found.push(format!("{}:{}: “{us}” → “{au}”", path.display(), n + 1));
                }
            }
        }
    }
}

fn unnamed_icons(path: &Path, text: &str, found: &mut Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    for (n, line) in lines.iter().enumerate() {
        let next = |k: usize| lines[n..lines.len().min(n + k)].join("\n");
        let unnamed = if line.contains("IconButton::plain(") || line.contains("IconButton::pastel(")
        {
            // the builder chain, up to its click handler or its end (a tooltip comes before both)
            let end = lines[n..]
                .iter()
                .take(12)
                .position(|l| l.contains(".on_click(") || l.trim_end().ends_with(';'))
                .map_or(lines.len().min(n + 12), |k| n + k + 1);
            !lines[n..end].join("\n").contains(".tooltip(")
        } else if line.contains("menu_button(")
            && !line.contains("icon_menu_button(")
            && !line.contains("fn menu_button")
        {
            let trigger = next(4);
            ["icon(", "more_dots(", "svg()"]
                .iter()
                .any(|g| trigger.contains(g))
        } else {
            false
        };
        if unnamed && !line.trim_start().starts_with("//") {
            found.push(format!(
                "{}:{}: name this icon-only control",
                path.display(),
                n + 1
            ));
        }
    }
}

fn lint(check: Check) -> Vec<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap().flatten() {
        scan(&entry.path().join("src"), check, &mut found);
    }
    found
}

#[test]
fn copy_is_australian_english() {
    let found = lint(us_spellings);
    assert!(
        found.is_empty(),
        "US spellings in copy:\n{}",
        found.join("\n")
    );
}

#[test]
fn icon_only_controls_are_named() {
    let found = lint(unnamed_icons);
    assert!(
        found.is_empty(),
        "icon-only controls without a name:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_lints_find_what_they_look_for() {
    assert_eq!(
        literals(r#"x("a \"Color\" b", '"', "c") // "Gray""#),
        [r#"a \"Color\" b"#, "c"]
    );
    let dir = std::env::temp_dir().join("spectrum-ui-lint-test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.rs"),
        "let a = \"Move to Trash\";\n// \"Color\"\n\
         let b = IconButton::plain(\"x\", X, theme)\n    .on_click(f);\n\
         let c = IconButton::plain(\"y\", Y, theme)\n    .tooltip(\"Why\");\n\
         menu_button(\"m\",\n    more_dots(c),\n    f);\n\
         icon_menu_button(\"n\", \"N\",\n    more_dots(c),\n    f);\n",
    )
    .unwrap();
    let (mut words, mut icons) = (Vec::new(), Vec::new());
    scan(&dir, us_spellings, &mut words);
    scan(&dir, unnamed_icons, &mut icons);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(words.len(), 1, "{words:?}");
    assert!(words[0].ends_with("a.rs:1: “Trash” → “Bin”"));
    let lines: Vec<_> = icons
        .iter()
        .map(|f| f.rsplit_once(".rs:").unwrap().1)
        .collect();
    assert_eq!(
        lines,
        [
            "3: name this icon-only control",
            "7: name this icon-only control"
        ]
    );
}
