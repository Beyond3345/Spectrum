//! The merge engine on fixtures (session 8b): every kind of file changed on both computers, deletions
//! against edits, renames, a pull cut short between its writes and the branch move, clocks that disagree
//! and 1.10.4's mirror record as Link's base. "GitHub" is a bare repository in a temp folder; nothing here
//! touches the network. The rule under test throughout: nothing either computer wrote is ever lost.

use super::*;

fn doc(change: &[(usize, &str)]) -> String {
    (0..12)
        .map(|i| {
            change
                .iter()
                .find(|(at, _)| *at == i)
                .map_or_else(|| format!("line {i}"), |(_, text)| (*text).to_owned())
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn json_of(root: &Path, rel: &str) -> Value {
    serde_json::from_str(&read(root, rel).unwrap_or_else(|| panic!("{rel} is there"))).unwrap()
}

/// Results joined by id, ours first: what spectrum-references' `merge_results` does for the app.
fn by_id(ours: &[Value], theirs: &[Value]) -> Vec<Value> {
    let mut out = ours.to_vec();
    out.extend(
        theirs
            .iter()
            .filter(|t| !ours.iter().any(|o| o["id"] == t["id"]))
            .cloned(),
    );
    out
}

fn merge_with_research(root: &Path) -> Result<PullResult> {
    merge_origin(
        root,
        &MergeOptions {
            author: &author(),
            allow_deletions: false,
            dry_run: false,
            base: None,
            side: &|_| None,
            message: "Pull from GitHub",
            checkpoint: true,
            research: Some(&by_id),
        },
    )
}

fn all_files(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel == ".git" || rel.starts_with(".spectrum/history") {
                continue;
            }
            if e.file_type().unwrap().is_dir() {
                walk(root, &p, out);
            } else {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// Both computers hold the same files with the same bytes.
fn assert_same(p: &Pair) {
    let (a, b) = (all_files(&p.a), all_files(&p.b));
    assert_eq!(a, b, "the same files on both computers");
    for rel in a {
        assert_eq!(
            fs::read(p.a.join(&rel)).unwrap(),
            fs::read(p.b.join(&rel)).unwrap(),
            "{rel} is the same on both"
        );
    }
    for root in [&p.a, &p.b] {
        assert!(!commit(root).committed, "nothing left to commit");
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn every_kind_of_file_changed_on_both_computers_loses_nothing() {
    let bib = |more: &str| {
        format!(
            "@article{{one,\n  title = {{One}}\n}}\n\n@book{{two,\n  title = {{Two}}\n}}\n{more}"
        )
    };
    let chat = |messages: Value| {
        json!({ "id": "c1", "messages": messages, "updatedAt": "2026-10-25T00:00:00.000Z" })
            .to_string()
    };
    let said = |c: &str, at: &str| json!({ "role": "user", "content": c, "createdAt": at });
    let session = |results: Value, runs: Value, at: &str| {
        json!({ "id": "s1", "question": "prisms", "results": results, "runs": runs, "updatedAt": at })
            .to_string()
    };
    let p = pair(&[
        ("main.tex", doc(&[]).as_bytes()),
        ("refs.bib", bib("").as_bytes()),
        ("notes.md", doc(&[]).as_bytes()),
        ("paper.typ", doc(&[]).as_bytes()),
        (
            "thesis.tex",
            b"\\documentclass{book}\n\\begin{document}\nHello\n\\end{document}\n",
        ),
        ("data.csv", b"x,y\n1,2\n"),
        ("fig.png", b"PNG\0base"),
        ("figures/plot.pdf", b"%PDF\0base"),
        ("run.sh", b"#!/bin/sh\necho one\n"),
        (
            ".spectrum/project.json",
            br#"{"id":"p1","name":"Paper","tags":["a"]}"#,
        ),
        (
            ".spectrum/settings.json",
            br#"{"compile":{"engine":"xelatex","draft":false},"mainFile":"main.tex"}"#,
        ),
        (
            ".spectrum/chats/c1.json",
            chat(json!([said("hello", "1")])).as_bytes(),
        ),
        (
            ".spectrum/research/s1.json",
            session(
                json!([{ "id": "r1", "title": "Optics" }]),
                json!([{ "at": "2026-10-01" }]),
                "2026-10-01",
            )
            .as_bytes(),
        ),
        (
            ".spectrum/todos/t1.json",
            br#"{"id":"t1","text":"Fix intro","done":false}"#,
        ),
        (
            ".spectrum/notes/n1.json",
            br#"{"id":"n1","page":2,"text":"Check this","colour":"yellow"}"#,
        ),
    ]);

    // computer A
    write(&p.a, "main.tex", doc(&[(1, "A’s line")]).as_bytes());
    write(
        &p.a,
        "refs.bib",
        bib("\n@misc{fromA,\n  title = {A}\n}\n").as_bytes(),
    );
    write(&p.a, "notes.md", doc(&[(2, "A’s note")]).as_bytes());
    write(&p.a, "paper.typ", doc(&[(5, "A’s clash")]).as_bytes());
    write(&p.a, "data.csv", b"x,y\n1,A\n");
    write(&p.a, "fig.png", b"PNG\0from A");
    write(&p.a, "figures/plot.pdf", b"%PDF\0from A");
    write(&p.a, "thesis.pdf", b"%PDF\0compiled on A");
    write(&p.a, "run.sh", b"#!/bin/sh\necho A\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(p.a.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("main.tex", p.a.join("latest.tex")).unwrap();
    }
    write(
        &p.a,
        ".spectrum/project.json",
        br#"{"id":"p1","name":"Paper (A)","tags":["a"]}"#,
    );
    write(
        &p.a,
        ".spectrum/settings.json",
        br#"{"compile":{"engine":"lualatex","draft":false},"mainFile":"main.tex"}"#,
    );
    write(
        &p.a,
        ".spectrum/chats/c1.json",
        chat(json!([said("hello", "1"), said("from A", "2")])).as_bytes(),
    );
    write(
        &p.a,
        ".spectrum/research/s1.json",
        session(
            json!([{ "id": "r1", "title": "Optics" }, { "id": "rA", "title": "Found on A" }]),
            json!([{ "at": "2026-10-01" }, { "at": "2026-10-03" }]),
            "2026-10-03",
        )
        .as_bytes(),
    );
    write(
        &p.a,
        ".spectrum/todos/t1.json",
        br#"{"id":"t1","text":"Fix intro","done":true}"#,
    );
    write(
        &p.a,
        ".spectrum/notes/n1.json",
        br#"{"id":"n1","page":2,"text":"Check this","colour":"green"}"#,
    );
    sync(&p.a);

    // computer B, without having seen any of that
    write(&p.b, "main.tex", doc(&[(10, "B’s line")]).as_bytes());
    write(
        &p.b,
        "refs.bib",
        bib("\n@misc{fromB,\n  title = {B}\n}\n").as_bytes(),
    );
    write(&p.b, "notes.md", doc(&[(9, "B’s note")]).as_bytes());
    write(&p.b, "paper.typ", doc(&[(5, "B’s clash")]).as_bytes());
    write(&p.b, "data.csv", b"x,y\n1,B\n");
    write(&p.b, "fig.png", b"PNG\0from B");
    write(&p.b, "figures/plot.pdf", b"%PDF\0from B");
    write(&p.b, "thesis.pdf", b"%PDF\0compiled on B");
    write(
        &p.b,
        ".spectrum/project.json",
        br#"{"id":"p1","name":"Paper","tags":["a","b"]}"#,
    );
    write(
        &p.b,
        ".spectrum/settings.json",
        br#"{"compile":{"engine":"xelatex","draft":true},"mainFile":"main.tex"}"#,
    );
    write(
        &p.b,
        ".spectrum/chats/c1.json",
        chat(json!([said("hello", "1"), said("from B", "3")])).as_bytes(),
    );
    write(
        &p.b,
        ".spectrum/research/s1.json",
        session(
            json!([{ "id": "r1", "title": "Optics", "decision": "keep" }, { "id": "rB", "title": "Found on B" }]),
            json!([{ "at": "2026-10-01" }, { "at": "2026-10-02" }]),
            "2026-10-02",
        )
        .as_bytes(),
    );
    write(
        &p.b,
        ".spectrum/todos/t1.json",
        br#"{"id":"t1","text":"Fix the intro","done":false}"#,
    );
    write(
        &p.b,
        ".spectrum/notes/n1.json",
        br#"{"id":"n1","page":2,"text":"Check this again","colour":"yellow"}"#,
    );
    commit(&p.b);
    fetch_origin(&p.b, None).unwrap();
    let result = merge_with_research(&p.b).unwrap();
    assert!(push_origin(&p.b, None).unwrap());
    assert_eq!(result.state, PullState::Merged);
    assert!(result.changed_app);
    assert_eq!(result.problems, [] as [String; 0]);

    // text by lines
    assert_eq!(
        read(&p.b, "main.tex").unwrap(),
        doc(&[(1, "A’s line"), (10, "B’s line")])
    );
    assert_eq!(
        read(&p.b, "notes.md").unwrap(),
        doc(&[(2, "A’s note"), (9, "B’s note")])
    );
    // a .bib both added to keeps both entries
    let merged_bib = read(&p.b, "refs.bib").unwrap();
    for key in ["{one,", "{two,", "{fromA,", "{fromB,"] {
        assert_eq!(merged_bib.matches(key).count(), 1, "{key} once in refs.bib");
    }
    // the same line changed on both: this computer's stays, GitHub's goes beside it
    let beside = |dir: &str, stem: &str| -> String {
        let found: Vec<String> = copies(&p.b, dir)
            .into_iter()
            .filter(|n| n.starts_with(&format!("{stem} (")))
            .collect();
        assert_eq!(found.len(), 1, "one conflicted copy of {stem}: {found:?}");
        if dir.is_empty() {
            found[0].clone()
        } else {
            format!("{dir}/{}", found[0])
        }
    };
    assert_eq!(read(&p.b, "paper.typ").unwrap(), doc(&[(5, "B’s clash")]));
    assert_eq!(
        read(&p.b, &beside("", "paper")).unwrap(),
        doc(&[(5, "A’s clash")])
    );
    assert_eq!(read(&p.b, "data.csv").unwrap(), "x,y\n1,B\n");
    assert_eq!(read(&p.b, &beside("", "data")).unwrap(), "x,y\n1,A\n");
    // binary files never merge
    assert_eq!(read(&p.b, "fig.png").unwrap(), "PNG\0from B");
    assert_eq!(read(&p.b, &beside("", "fig")).unwrap(), "PNG\0from A");
    assert_eq!(read(&p.b, "figures/plot.pdf").unwrap(), "%PDF\0from B");
    assert_eq!(
        read(&p.b, &beside("figures", "plot")).unwrap(),
        "%PDF\0from A"
    );
    assert_eq!(result.conflicts, 4);
    // a compiled PDF is each computer's own
    assert_eq!(read(&p.b, "thesis.pdf").unwrap(), "%PDF\0compiled on B");
    assert!(!remote_files(&p).iter().any(|f| f == "thesis.pdf"));
    // a file only A changed arrives as A has it
    assert_eq!(read(&p.b, "run.sh").unwrap(), "#!/bin/sh\necho A\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(p.b.join("run.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "still runnable");
        assert_eq!(
            fs::read_link(p.b.join("latest.tex")).unwrap(),
            Path::new("main.tex")
        );
    }
    // project.json and settings.json by key, one level deep
    assert_eq!(
        json_of(&p.b, ".spectrum/project.json"),
        json!({ "id": "p1", "name": "Paper (A)", "tags": ["a", "b"] })
    );
    assert_eq!(
        json_of(&p.b, ".spectrum/settings.json"),
        json!({ "compile": { "engine": "lualatex", "draft": true }, "mainFile": "main.tex" })
    );
    // chats by message
    let chat = json_of(&p.b, ".spectrum/chats/c1.json");
    let messages: Vec<&str> = chat["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["content"].as_str().unwrap())
        .collect();
    assert_eq!(messages, ["hello", "from A", "from B"]);
    // research by search: this computer's choice, both computers' finds, every run in order
    let research = json_of(&p.b, ".spectrum/research/s1.json");
    assert_eq!(
        research["results"],
        json!([
            { "id": "r1", "title": "Optics", "decision": "keep" },
            { "id": "rB", "title": "Found on B" },
            { "id": "rA", "title": "Found on A" }
        ])
    );
    assert_eq!(
        research["runs"],
        json!([{ "at": "2026-10-01" }, { "at": "2026-10-02" }, { "at": "2026-10-03" }])
    );
    assert_eq!(research["updatedAt"], "2026-10-03");
    // to-dos and notes by field
    assert_eq!(
        json_of(&p.b, ".spectrum/todos/t1.json"),
        json!({ "id": "t1", "text": "Fix the intro", "done": true })
    );
    assert_eq!(
        json_of(&p.b, ".spectrum/notes/n1.json"),
        json!({ "id": "n1", "page": 2, "text": "Check this again", "colour": "green" })
    );
    // never a conflicted copy inside .spectrum
    for dir in ["chats", "research", "todos", "notes"] {
        assert_eq!(copies(&p.b, &format!(".spectrum/{dir}")), [] as [String; 0]);
    }
    // what B had before the pull is in a checkpoint
    let list = crate::history::list(&p.b).unwrap();
    assert_eq!(list[0].label, "Before pull from GitHub");
    assert_eq!(
        crate::history::read_file(&p.b, list[0].id, "main.tex").unwrap(),
        doc(&[(10, "B’s line")]).into_bytes()
    );

    // A takes it all in, and the two computers hold the same project (but for each one's own PDF)
    sync(&p.a);
    fs::remove_file(p.a.join("thesis.pdf")).unwrap();
    fs::remove_file(p.b.join("thesis.pdf")).unwrap();
    assert_same(&p);
}

#[test]
fn a_research_session_without_the_apps_matcher_keeps_this_computers() {
    let session = |title: &str| {
        json!({ "id": "s1", "results": [{ "id": "r1", "title": title }], "runs": [] }).to_string()
    };
    let p = pair(&[(".spectrum/research/s1.json", session("base").as_bytes())]);
    write(&p.a, ".spectrum/research/s1.json", session("A").as_bytes());
    sync(&p.a);
    write(&p.b, ".spectrum/research/s1.json", session("B").as_bytes());
    let result = sync(&p.b);
    assert_eq!(result.conflicts, 0);
    assert_eq!(
        json_of(&p.b, ".spectrum/research/s1.json")["results"][0]["title"],
        "B"
    );
}

#[test]
fn a_deletion_never_takes_an_edit_with_it() {
    let p = pair(&[
        ("a-deletes-b-edits.tex", b"old\n"),
        ("a-edits-b-deletes.tex", b"old\n"),
        ("both-delete.tex", b"old\n"),
        ("a-deletes.tex", b"old\n"),
        ("b-deletes.tex", b"old\n"),
        ("stays.tex", b"old\n"),
    ]);
    fs::remove_file(p.a.join("a-deletes-b-edits.tex")).unwrap();
    write(&p.a, "a-edits-b-deletes.tex", b"A's edit\n");
    fs::remove_file(p.a.join("both-delete.tex")).unwrap();
    fs::remove_file(p.a.join("a-deletes.tex")).unwrap();
    sync(&p.a);

    write(&p.b, "a-deletes-b-edits.tex", b"B's edit\n");
    fs::remove_file(p.b.join("a-edits-b-deletes.tex")).unwrap();
    fs::remove_file(p.b.join("both-delete.tex")).unwrap();
    fs::remove_file(p.b.join("b-deletes.tex")).unwrap();
    let result = sync(&p.b);
    assert_eq!(result.state, PullState::Merged);
    assert_eq!(result.conflicts, 0);
    assert_eq!(result.deleting, 1, "only the file B never touched goes");
    assert_eq!(
        read(&p.b, "a-deletes-b-edits.tex").unwrap(),
        "B's edit\n",
        "an edit here outlives a deletion there"
    );
    assert_eq!(
        read(&p.b, "a-edits-b-deletes.tex").unwrap(),
        "A's edit\n",
        "an edit there outlives a deletion here"
    );
    assert!(!p.b.join("both-delete.tex").exists());
    assert!(!p.b.join("a-deletes.tex").exists());
    assert!(!p.b.join("b-deletes.tex").exists());
    // the deleted file is still in the checkpoint taken first
    let list = crate::history::list(&p.b).unwrap();
    assert_eq!(list[0].label, "Before pull from GitHub");
    assert_eq!(
        crate::history::read_file(&p.b, list[0].id, "a-deletes.tex").unwrap(),
        b"old\n"
    );

    sync(&p.a);
    assert_eq!(read(&p.a, "a-deletes-b-edits.tex").unwrap(), "B's edit\n");
    assert!(!p.a.join("b-deletes.tex").exists());
    assert_same(&p);
}

#[test]
fn a_file_edited_after_the_commit_stops_the_pull_and_everything_goes_back() {
    let p = pair(&[
        ("aaa.tex", b"old\n"),
        ("gone.tex", b"old\n"),
        ("zzz.tex", b"old\n"),
    ]);
    write(&p.a, "aaa.tex", b"A's\n");
    fs::remove_file(p.a.join("gone.tex")).unwrap();
    write(&p.a, "zzz.tex", b"A's\n");
    sync(&p.a);

    commit(&p.b);
    fetch_origin(&p.b, None).unwrap();
    let before = head_oid(&open(&p.b).unwrap());
    // typed between the commit and the merge's write
    write(&p.b, "zzz.tex", b"typed just now\n");
    assert!(matches!(merge(&p.b, false), Err(GitError::Changed)));
    assert_eq!(read(&p.b, "zzz.tex").unwrap(), "typed just now\n");
    assert_eq!(read(&p.b, "aaa.tex").unwrap(), "old\n", "put back");
    assert_eq!(read(&p.b, "gone.tex").unwrap(), "old\n", "put back");
    assert_eq!(
        head_oid(&open(&p.b).unwrap()),
        before,
        "the branch didn’t move"
    );

    // the next sync commits what was typed and merges: GitHub's beside it
    let result = sync(&p.b);
    assert_eq!(result.conflicts, 1);
    assert_eq!(read(&p.b, "zzz.tex").unwrap(), "typed just now\n");
    assert_eq!(read(&p.b, "aaa.tex").unwrap(), "A's\n");
    assert!(!p.b.join("gone.tex").exists());
}

#[test]
fn renames_keep_both_names_content() {
    let p = pair(&[
        ("intro.tex", doc(&[]).as_bytes()),
        ("old.tex", b"moved as it is\n"),
        ("draft.tex", b"draft\n"),
        ("x.tex", doc(&[]).as_bytes()),
        ("Figure.PNG", b"PNG\0picture"),
    ]);
    // A moves intro.tex into a folder, renames old.tex, draft.tex and (with an edit) x.tex, and respells one
    fs::create_dir_all(p.a.join("chapters")).unwrap();
    fs::rename(p.a.join("intro.tex"), p.a.join("chapters/intro.tex")).unwrap();
    fs::rename(p.a.join("old.tex"), p.a.join("new.tex")).unwrap();
    fs::rename(p.a.join("draft.tex"), p.a.join("final.tex")).unwrap();
    fs::remove_file(p.a.join("x.tex")).unwrap();
    write(&p.a, "y.tex", doc(&[(1, "A’s line")]).as_bytes());
    fs::rename(p.a.join("Figure.PNG"), p.a.join("figure.tmp")).unwrap();
    fs::rename(p.a.join("figure.tmp"), p.a.join("figure.png")).unwrap();
    sync(&p.a);

    // B meanwhile edits intro.tex and x.tex under their old names, and renames draft.tex differently
    write(&p.b, "intro.tex", doc(&[(3, "B’s line")]).as_bytes());
    write(&p.b, "x.tex", doc(&[(8, "B’s line")]).as_bytes());
    fs::rename(p.b.join("draft.tex"), p.b.join("paper.tex")).unwrap();
    let result = sync(&p.b);
    assert_eq!(result.state, PullState::Merged);
    assert_eq!(result.problems, [] as [String; 0]);

    // an edit under the old name stays there; the moved file arrives under the new one
    assert_eq!(read(&p.b, "intro.tex").unwrap(), doc(&[(3, "B’s line")]));
    assert_eq!(read(&p.b, "chapters/intro.tex").unwrap(), doc(&[]));
    assert_eq!(read(&p.b, "x.tex").unwrap(), doc(&[(8, "B’s line")]));
    assert_eq!(read(&p.b, "y.tex").unwrap(), doc(&[(1, "A’s line")]));
    // a plain rename is followed
    assert!(!p.b.join("old.tex").exists());
    assert_eq!(read(&p.b, "new.tex").unwrap(), "moved as it is\n");
    // renamed apart: both new names, the old one gone
    assert!(!p.b.join("draft.tex").exists());
    assert_eq!(read(&p.b, "final.tex").unwrap(), "draft\n");
    assert_eq!(read(&p.b, "paper.tex").unwrap(), "draft\n");
    // a new spelling is one file under the new spelling, never two
    let names: Vec<String> = all_files(&p.b)
        .into_iter()
        .filter(|f| f.eq_ignore_ascii_case("figure.png"))
        .collect();
    assert_eq!(names, ["figure.png"]);
    assert_eq!(read(&p.b, "figure.png").unwrap(), "PNG\0picture");

    sync(&p.a);
    assert_same(&p);
}

/// A pull writes its files, then makes the commit, then moves the branch. Cut between the last two (a
/// crash, a power cut; here the branch's lock is held), the files are merged but the branch never moved:
/// the next pull starts again from the same three sides and must end the same, nothing lost or doubled.
#[test]
fn a_pull_cut_short_before_the_branch_moves_finishes_next_time_without_doubling_anything() {
    let p = pair(&[
        ("main.tex", doc(&[]).as_bytes()),
        ("clash.tex", doc(&[]).as_bytes()),
        ("fig.png", b"PNG\0base"),
        ("gone.tex", b"old\n"),
    ]);
    write(&p.a, "main.tex", doc(&[(1, "A’s line")]).as_bytes());
    write(&p.a, "clash.tex", doc(&[(5, "A’s clash")]).as_bytes());
    write(&p.a, "fig.png", b"PNG\0from A");
    write(&p.a, "new.tex", b"new on A\n");
    fs::remove_file(p.a.join("gone.tex")).unwrap();
    sync(&p.a);

    write(&p.b, "main.tex", doc(&[(10, "B’s line")]).as_bytes());
    write(&p.b, "clash.tex", doc(&[(5, "B’s clash")]).as_bytes());
    write(&p.b, "fig.png", b"PNG\0from B");
    commit(&p.b);
    fetch_origin(&p.b, None).unwrap();
    let before = head_oid(&open(&p.b).unwrap());
    let lock = p.b.join(".git/refs/heads/main.lock");
    fs::write(&lock, b"").unwrap();
    assert!(merge(&p.b, false).is_err(), "the branch can’t move");
    fs::remove_file(&lock).unwrap();
    assert_eq!(
        head_oid(&open(&p.b).unwrap()),
        before,
        "the branch didn’t move"
    );
    // the files were written all the same
    assert_eq!(
        read(&p.b, "main.tex").unwrap(),
        doc(&[(1, "A’s line"), (10, "B’s line")])
    );
    assert_eq!(read(&p.b, "new.tex").unwrap(), "new on A\n");
    assert_eq!(copies(&p.b, "").len(), 2);

    // next start
    let result = sync(&p.b);
    assert_eq!(result.state, PullState::Merged);
    assert_eq!(
        read(&p.b, "main.tex").unwrap(),
        doc(&[(1, "A’s line"), (10, "B’s line")])
    );
    assert_eq!(read(&p.b, "clash.tex").unwrap(), doc(&[(5, "B’s clash")]));
    assert_eq!(read(&p.b, "fig.png").unwrap(), "PNG\0from B");
    assert_eq!(read(&p.b, "new.tex").unwrap(), "new on A\n");
    assert!(!p.b.join("gone.tex").exists());
    let found = copies(&p.b, "");
    assert_eq!(found.len(), 2, "one copy of each, not two: {found:?}");
    for (stem, text) in [
        ("clash", doc(&[(5, "A’s clash")])),
        ("fig", "PNG\0from A".into()),
    ] {
        let copy = found.iter().find(|n| n.starts_with(stem)).unwrap();
        assert_eq!(read(&p.b, copy).unwrap(), text);
    }
    assert_eq!(result.conflicts, 0, "the copies were there already");

    sync(&p.a);
    assert_same(&p);
}

/// The same cut, earlier: only some of GitHub's files had been written when Spectrum stopped.
#[test]
fn a_pull_stopped_halfway_through_its_writes_finishes_next_time() {
    let p = pair(&[("one.tex", b"old\n"), ("two.tex", b"old\n")]);
    write(&p.a, "one.tex", b"A's one\n");
    write(&p.a, "two.tex", b"A's two\n");
    write(&p.a, "three.tex", b"A's three\n");
    sync(&p.a);
    // B got as far as one.tex and three.tex
    write(&p.b, "one.tex", b"A's one\n");
    write(&p.b, "three.tex", b"A's three\n");
    let result = sync(&p.b);
    assert_eq!(result.conflicts, 0);
    assert_eq!(read(&p.b, "two.tex").unwrap(), "A's two\n");
    assert_eq!(copies(&p.b, ""), [] as [String; 0]);
    sync(&p.a);
    assert_same(&p);
}

/// The commit as if made when that computer's clock said `secs` (seconds since 1970).
fn redate(root: &Path, secs: i64) {
    let repo = open(root).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let sig = git2::Signature::new(
        "Octo Cat",
        "7+octo@users.noreply.github.com",
        &git2::Time::new(secs, 0),
    )
    .unwrap();
    head.amend(Some("HEAD"), Some(&sig), Some(&sig), None, None, None)
        .unwrap();
}

/// One computer's clock is decades ahead and the other's decades behind: which side a file takes comes
/// from what changed since the common commit, never from a time.
#[test]
fn clocks_that_disagree_change_nothing() {
    const Y2001: i64 = 978_307_200;
    const Y2040: i64 = 2_208_988_800;
    for (a_clock, b_clock) in [(Y2040, Y2001), (Y2001, Y2040)] {
        let chat = |messages: Value, at: &str| {
            json!({ "id": "c1", "messages": messages, "updatedAt": at }).to_string()
        };
        let said = |c: &str, at: &str| json!({ "role": "user", "content": c, "createdAt": at });
        let p = pair(&[
            ("main.tex", doc(&[]).as_bytes()),
            ("a-only.tex", b"old\n"),
            ("b-only.tex", b"old\n"),
            ("gone.tex", b"old\n"),
            (
                ".spectrum/chats/c1.json",
                chat(json!([said("hello", "1")]), "2026-10-25T00:00:00.000Z").as_bytes(),
            ),
        ]);
        write(&p.a, "main.tex", doc(&[(1, "A’s line")]).as_bytes());
        write(&p.a, "a-only.tex", b"A's\n");
        fs::remove_file(p.a.join("gone.tex")).unwrap();
        write(
            &p.a,
            ".spectrum/chats/c1.json",
            chat(
                json!([
                    said("hello", "1"),
                    said("from A", "2040-01-01T00:00:00.000Z")
                ]),
                "2040-01-01T00:00:00.000Z",
            )
            .as_bytes(),
        );
        commit(&p.a);
        redate(&p.a, a_clock);
        assert!(push_origin(&p.a, None).unwrap());

        write(&p.b, "main.tex", doc(&[(10, "B’s line")]).as_bytes());
        write(&p.b, "b-only.tex", b"B's\n");
        write(
            &p.b,
            ".spectrum/chats/c1.json",
            chat(
                json!([
                    said("hello", "1"),
                    said("from B", "2001-01-01T00:00:00.000Z")
                ]),
                "2001-01-01T00:00:00.000Z",
            )
            .as_bytes(),
        );
        commit(&p.b);
        redate(&p.b, b_clock);
        fetch_origin(&p.b, None).unwrap();
        let result = merge(&p.b, false).unwrap();
        assert!(push_origin(&p.b, None).unwrap());
        assert_eq!(result.state, PullState::Merged);
        assert_eq!(result.conflicts, 0);
        assert_eq!(
            read(&p.b, "main.tex").unwrap(),
            doc(&[(1, "A’s line"), (10, "B’s line")])
        );
        assert_eq!(read(&p.b, "a-only.tex").unwrap(), "A's\n");
        assert_eq!(read(&p.b, "b-only.tex").unwrap(), "B's\n");
        assert!(!p.b.join("gone.tex").exists());
        let merged = json_of(&p.b, ".spectrum/chats/c1.json");
        let messages: Vec<&str> = merged["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["content"].as_str().unwrap())
            .collect();
        assert_eq!(messages, ["hello", "from A", "from B"]);
        sync(&p.a);
        assert_same(&p);
    }
}

/// 1.10.4 mirrored the project through a cloud folder; 2.x links the two computers' copies through
/// GitHub, with no commit in common. The mirror's record of the last sync is the merge's base, so a file
/// deleted here since stays deleted and one edited here since isn't a conflict; where GitHub's copy isn't
/// what the record agreed on, there is no base and both copies stay.
#[test]
fn a_1_10_4_mirror_record_is_the_base_when_the_histories_share_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b, remote, data) = (
        dir.path().join("A"),
        dir.path().join("B"),
        dir.path().join("remote.git"),
        dir.path().join("data"),
    );
    Repository::init_bare(&remote).unwrap();
    let project: &[u8] = br#"{"id":"p1","name":"Paper"}"#;
    let agreed: &[(&str, &[u8])] = &[
        ("same.tex", b"as synced\n"),
        ("edited-here.tex", b"as synced\n"),
        ("deleted-here.tex", b"as synced\n"),
        ("github-changed.tex", b"as synced\n"),
    ];
    // A: the last sync's files, one changed since, backed up to GitHub
    write(&a, ".spectrum/project.json", project);
    for (rel, bytes) in agreed {
        write(&a, rel, bytes);
    }
    write(&a, "github-changed.tex", b"changed on A since\n");
    let repo = init_repo(&a, "main", true).unwrap();
    set_remote(&repo, remote.to_str().unwrap()).unwrap();
    commit(&a);
    assert!(push_origin(&a, None).unwrap());

    // B: the same sync, then an edit and a deletion; a repository of its own with nothing in common
    write(&b, ".spectrum/project.json", project);
    for (rel, bytes) in agreed {
        write(&b, rel, bytes);
    }
    write(&b, "edited-here.tex", b"edited on B since\n");
    fs::remove_file(b.join("deleted-here.tex")).unwrap();
    let repo = init_repo(&b, "main", false).unwrap();
    set_remote(&repo, remote.to_str().unwrap()).unwrap();
    commit(&b);
    fetch_origin(&b, None).unwrap();

    let mut files = serde_json::Map::new();
    for (rel, bytes) in agreed {
        files.insert(
            (*rel).to_owned(),
            json!({ "hash": crate::util::sha256_hex(bytes), "rel": rel }),
        );
    }
    write(
        &data,
        "mirror/p1.json",
        json!({ "location": dir.path().join("cloud"), "rel": "Paper", "files": files })
            .to_string()
            .as_bytes(),
    );
    let base = crate::mirror::mirror_base(&data, "p1", &b)
        .unwrap()
        .unwrap();
    assert_eq!(
        base.keys().map(String::as_str).collect::<Vec<_>>(),
        ["deleted-here.tex", "edited-here.tex", "same.tex"],
        "only where GitHub still has what was agreed"
    );
    let result = merge_origin(
        &b,
        &MergeOptions {
            author: &author(),
            allow_deletions: false,
            dry_run: false,
            base: Some(base),
            side: &|_| None,
            message: "Link with GitHub",
            checkpoint: true,
            research: None,
        },
    )
    .unwrap();
    assert_eq!(result.state, PullState::Merged);
    assert!(
        !b.join("deleted-here.tex").exists(),
        "the deletion here stands"
    );
    assert_eq!(read(&b, "edited-here.tex").unwrap(), "edited on B since\n");
    assert_eq!(read(&b, "same.tex").unwrap(), "as synced\n");
    // no base for this one: this computer's stays, GitHub's goes beside it
    assert_eq!(read(&b, "github-changed.tex").unwrap(), "as synced\n");
    let copy = copies(&b, "").pop().expect("GitHub’s beside it");
    assert!(copy.starts_with("github-changed ("));
    assert_eq!(read(&b, &copy).unwrap(), "changed on A since\n");
    assert_eq!(result.conflicts, 1);

    // a project with no record merges with no base, and one cloned from GitHub has its record put aside
    assert!(
        crate::mirror::mirror_base(&data, "p2", &b)
            .unwrap()
            .is_none()
    );
    crate::mirror::set_mirror_aside(&data, "p1").unwrap();
    assert!(!data.join("mirror/p1.json").exists());
    assert!(data.join("mirror-aside/p1.json").exists());
    assert!(
        crate::mirror::mirror_base(&data, "p1", &b)
            .unwrap()
            .is_none()
    );
}
