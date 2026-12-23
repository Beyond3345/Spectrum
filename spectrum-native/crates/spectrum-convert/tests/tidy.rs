//! 2.8.1's `convert-tidy.test.js`, the run: the scripted answers of the design's section 9.6 against a
//! stand-in model, each answer compiled with the built-in Typst, the run's limits, and that nothing the model
//! wrote reaches the project before review. Passes with "skipped: <reason>" without the tools.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::type_complexity,
    reason = "test helpers outside #[test] functions, and a table of cases"
)]

#[path = "support.rs"]
mod support;

use std::path::Path;
use std::sync::{Arc, Mutex};

use spectrum_convert::tidy::{
    Ask, AskFuture, TOKEN_LIMIT, Tidy, TidyRequest, TidyResult, TidySkill, region_at, tidy_regions,
};
use spectrum_convert::{Region, Target};

const ORIGINAL: &str = "\\begin{titlepage}\n  \\centering\n  \\vspace*{30mm}\n  {\\LARGE\\bfseries Rooftop solar output across a Melbourne year\\par}\n  \\vspace{12mm}\n  {\\Large Your Name\\par}\n  \\vfill\n  School of Engineering\\par\n  Your University\n\\end{titlepage}";
const CONVERTED: &str = "#page(numbering: none)[\n  #align(center)[\n    #v(30mm) #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year] \\\n    #v(12mm) #text(size: 14pt)[Your Name] \\\n    #v(1fr) School of Engineering \\\n    Your University\n  ]\n]";
const GOOD: &str = "#page(numbering: none)[\n  #align(center)[\n    #v(30mm)\n    #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year]\n    #v(12mm)\n    #text(size: 14pt)[Your Name]\n    #v(1fr)\n    School of Engineering \\\n    Your University\n  ]\n]";

fn main_typ() -> String {
    [
        "#set page(paper: \"a4\", margin: 25mm)",
        "#set text(size: 11pt, lang: \"en\", region: \"AU\")",
        "#set heading(numbering: \"1.1\")",
        "",
        "// spectrum:region r1 start kind=titlepage",
        CONVERTED,
        "// spectrum:region r1 end",
        "",
        "= Introduction <sec:intro>",
        "",
        "The panels lost about four per cent of their output, as @sec:intro says.",
        "",
    ]
    .join("\n")
}

fn block(text: &str, id: &str) -> String {
    format!("<<<REPLACE {id}\n{text}\n>>>")
}

fn skill() -> TidySkill {
    TidySkill::parse(
        &std::fs::read_to_string(support::repo().join("skills/spectrum-convert-tidy/SKILL.md"))
            .unwrap(),
    )
}

/// A converted project holding main.typ, with notes and a record as the converter writes them.
fn project(main: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in [
        ("main.typ", main),
        ("conversion/notes.md", "# Conversion notes\n"),
        (".spectrum/conversion.json", "{ \"version\": 1 }\n"),
    ] {
        let file = dir.path().join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    dir
}

fn title_region() -> Region {
    Region {
        id: "r1".into(),
        kind: "titlepage".into(),
        file: "main.typ".into(),
        from: "main.tex:12".into(),
        original: ORIGINAL.into(),
    }
}

/// The user messages the stand-in model was sent.
type Asked = Arc<Mutex<Vec<(String, String)>>>;

/// A stand-in model: the nth answer from `answers` (the last one again after), every call kept.
fn scripted(answers: Vec<String>, asked: Asked) -> Box<Ask> {
    Box::new(move |system: String, user: String| -> AskFuture {
        let mut log = asked.lock().unwrap();
        log.push((system, user));
        let n = log.len().min(answers.len()) - 1;
        let answer = answers[n].clone();
        Box::pin(async move { Ok(answer) })
    })
}

async fn run(
    root: &Path,
    regions: &[Region],
    tools: &support::Tools,
    ask: &Ask,
    token_limit: usize,
) -> Tidy {
    let skill = skill();
    let request = TidyRequest {
        root,
        main_file: "main.typ",
        regions,
        to: Target::Typst,
        options: &tools.options,
        skill: &skill,
        model: "fake-model",
        token_limit,
        conversion: None,
    };
    tidy_regions(&request, ask, &|_| {}).await.unwrap()
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

#[tokio::test]
async fn the_protocol_with_scripted_answers() {
    let tools = match support::tools() {
        Ok(t) => t,
        Err(why) => return support::skipped(&why),
    };
    // (case, answers, result, answers used, the first fault)
    let cases: Vec<(&str, Vec<String>, TidyResult, usize, Option<&str>)> = vec![
        (
            "a correct layout",
            vec![block(GOOD, "r1")],
            TidyResult::Replaced,
            1,
            None,
        ),
        (
            "correct after chat and a fence",
            vec![
                format!("Sure, here is the improved title page:\n```typst\n{GOOD}\n```"),
                block(GOOD, "r1"),
            ],
            TidyResult::Replaced,
            2,
            Some("You gave 0."),
        ),
        (
            "a line dropped",
            vec![block(
                &GOOD.replace("    School of Engineering \\\n", ""),
                "r1",
            )],
            TidyResult::Kept,
            3,
            Some("The words changed"),
        ),
        (
            "an #import added",
            vec![block(
                &format!("#import \"@preview/showybox:2.0.4\": showybox\n{GOOD}"),
                "r1",
            )],
            TidyResult::Kept,
            3,
            Some("Do not add #import"),
        ),
        (
            "an invalid font weight",
            vec![block(
                &GOOD.replace("weight: \"bold\"", "weight: \"heavyish\""),
                "r1",
            )],
            TidyResult::Kept,
            3,
            Some("It does not compile: "),
        ),
        (
            "the wrong region",
            vec![block(GOOD, "r2")],
            TidyResult::Kept,
            3,
            Some("The block must be for r1, not r2."),
        ),
        ("SKIP", vec!["SKIP r1".into()], TidyResult::Skipped, 1, None),
    ];
    for (name, answers, result, used, first) in cases {
        let main = main_typ();
        let dir = project(&main);
        let asked: Asked = Arc::default();
        let ask = scripted(answers, asked.clone());
        let tidy = run(dir.path(), &[title_region()], &tools, &ask, TOKEN_LIMIT).await;
        assert_eq!(
            tidy.regions[0].result, result,
            "{name}: {:?}",
            tidy.regions[0]
        );
        assert_eq!(tidy.regions[0].answers, used, "{name}");
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), used, "{name}");
        assert!(
            asked
                .iter()
                .all(|(system, user)| system.contains("Start with #page")
                    && user.contains(&format!("ORIGINAL (LaTeX):\n{ORIGINAL}"))
                    && user.contains(CONVERTED))
        );
        if let Some(first) = first {
            assert!(
                asked[1].1.starts_with("Your last answer was not used: "),
                "{name}"
            );
            assert!(
                asked[1].1.lines().next().unwrap().contains(first),
                "{name}: {}",
                asked[1].1
            );
        }
        let now = read(dir.path(), "main.typ");
        if result == TidyResult::Replaced {
            // nothing the model wrote is in the project: it comes back for review
            assert_eq!(now, main, "{name}");
            assert_eq!(tidy.changes.len(), 1);
            let change = &tidy.changes[0];
            assert_eq!(
                (change.file.as_str(), change.original.as_str()),
                ("main.typ", main.as_str())
            );
            assert_eq!(region_at(&change.proposed, "r1").unwrap().text, GOOD);
            assert_eq!(
                change.proposed.replace(GOOD, CONVERTED),
                main,
                "nothing outside the region"
            );
        } else {
            let why = if result == TidyResult::Skipped {
                "the AI model left it as converted."
            } else {
                "the AI model’s answers were not used."
            };
            assert_eq!(
                now,
                main.replace(
                    "// spectrum:region r1 start",
                    &format!("// TODO(spectrum): check this title page by hand; {why}\n// spectrum:region r1 start")
                ),
                "{name}"
            );
            assert_eq!(tidy.changes, Vec::new(), "{name}");
        }
        assert!(read(dir.path(), "conversion/notes.md").contains("## AI tidying"));
        assert!(read(dir.path(), "conversion/notes.md").contains("- r1 (title page, main.typ): "));
        let record: serde_json::Value =
            serde_json::from_str(&read(dir.path(), ".spectrum/conversion.json")).unwrap();
        assert_eq!(
            record["tidy"]["regions"][0]["result"],
            serde_json::to_value(result).unwrap(),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_run_stops_after_20_regions_or_at_its_token_limit_and_the_model_unreachable_stops_it() {
    let tools = match support::tools() {
        Ok(t) => t,
        Err(why) => return support::skipped(&why),
    };
    let ids: Vec<String> = (1..=22).map(|i| format!("r{i}")).collect();
    let main = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            format!(
                "// spectrum:region {id} start kind=unknown-command\nWord number {}.\n// spectrum:region {id} end",
                i + 1
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n";
    let regions: Vec<Region> = ids
        .iter()
        .map(|id| Region {
            id: id.clone(),
            kind: "unknown-command".into(),
            file: "main.typ".into(),
            from: "main.tex:1".into(),
            original: "Word number.".into(),
        })
        .collect();
    let skip: Box<Ask> = Box::new(|_: String, user: String| -> AskFuture {
        let id = user
            .split_once("Region ")
            .and_then(|(_, r)| r.split_once(','))
            .map(|(id, _)| id.to_owned())
            .unwrap_or_default();
        Box::pin(async move { Ok(format!("SKIP {id}")) })
    });
    let dir = project(&main);
    let tidy = run(dir.path(), &regions, &tools, &skip, TOKEN_LIMIT).await;
    assert_eq!((tidy.regions.len(), tidy.left), (20, 2));
    assert!(
        read(dir.path(), "conversion/notes.md")
            .contains("2 flagged regions were left as converted")
    );
    let dir = project(&main);
    let limited = run(dir.path(), &regions, &tools, &skip, 1).await;
    assert_eq!((limited.regions.len(), limited.left), (1, 21));

    let dir = project(&main_typ());
    let down: Box<Ask> = Box::new(|_: String, _: String| -> AskFuture {
        Box::pin(async { Err("Couldn’t reach 127.0.0.1:9.".to_owned()) })
    });
    let tidy = run(dir.path(), &[title_region()], &tools, &down, TOKEN_LIMIT).await;
    assert_eq!(tidy.error.as_deref(), Some("Couldn’t reach 127.0.0.1:9."));
    assert_eq!(tidy.regions[0].answers, 0);
    assert_eq!(tidy.changes, Vec::new());
    assert!(
        read(dir.path(), "main.typ").contains("TODO(spectrum)"),
        "only the TODO comment"
    );
}

#[tokio::test]
async fn text_typed_into_the_new_project_while_the_run_goes_on_is_not_written_over() {
    let tools = match support::tools() {
        Ok(t) => t,
        Err(why) => return support::skipped(&why),
    };
    // an answer that passes (nothing to write), and one that leaves a TODO comment to write
    for (answer, todo) in [(block(GOOD, "r1"), false), ("SKIP r1".to_owned(), true)] {
        let main = main_typ();
        let dir = project(&main);
        let typed = format!("{main}\nA sentence typed while the model was working.\n");
        let (path, text) = (dir.path().join("main.typ"), typed.clone());
        let ask: Box<Ask> = Box::new(move |_: String, _: String| -> AskFuture {
            std::fs::write(&path, &text).unwrap();
            let answer = answer.clone();
            Box::pin(async move { Ok(answer) })
        });
        let tidy = run(dir.path(), &[title_region()], &tools, &ask, TOKEN_LIMIT).await;
        assert_eq!(
            read(dir.path(), "main.typ"),
            typed,
            "{:?}",
            tidy.regions[0].result
        );
        assert_eq!(
            read(dir.path(), "conversion/notes.md")
                .contains("main.typ was changed while the AI model was working"),
            todo,
            "the notes say why there is no TODO comment"
        );
    }
}
