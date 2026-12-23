use super::*;
use serde_json::json;
use std::path::Path;

/// The repository's bundled pack (2.8's `skills/`), as the app ships it.
fn seed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills")
}

fn store(dir: &Path) -> SkillStore {
    SkillStore::new(&dir.join("data"), seed(), "3.0.0").with_home(dir.join("home"))
}

#[test]
fn ids_are_agent_skills_names_every_computer_can_make() {
    for ok in ["a", "lab-style", "x1-2", &"a".repeat(64)] {
        assert!(is_skill_id(ok), "{ok}");
    }
    for bad in [
        "",
        "-a",
        "a-",
        "a--b",
        "Ab",
        "a_b",
        &"a".repeat(65),
        "con",
        "aux",
        "nul",
        "com1",
    ] {
        assert!(!is_skill_id(bad), "{bad}");
    }
    assert_eq!(skill_id("  Lab Style — guide!  "), "lab-style-guide");
    assert_eq!(skill_id("x".repeat(80).as_str()).len(), 64);
}

#[test]
fn seeds_the_20_bundled_skills_with_their_licences() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let skills = store.list(None).expect("list");
    assert_eq!(skills.len(), 20);
    let bundled = dir.path().join("data/skills/bundled");
    for licence in [
        "Apache-2.0.txt",
        "K-Dense-LICENSE.md",
        "manifest.json",
        ".version",
    ] {
        assert!(bundled.join(licence).is_file(), "{licence}");
    }
    let writing = skills
        .iter()
        .find(|s| s.id == "scientific-writing")
        .expect("bundled");
    assert_eq!(writing.author, "K-Dense Inc.");
    assert_eq!(writing.licence, "MIT");
    assert_eq!(writing.version, "2.3");
    assert!(writing.files > 1 && writing.enabled && writing.active);
    assert_ne!(writing.compatibility, "");
    let mermaid = skills
        .iter()
        .find(|s| s.id == "markdown-mermaid-writing")
        .expect("bundled");
    assert_eq!(mermaid.licence, "Apache-2.0");
    // the K-Dense skills and Spectrum's own, in Settings' groups
    let groups: Vec<&str> = group_skills(&skills, "").iter().map(|(g, _)| *g).collect();
    assert_eq!(groups, ["Research", "Writing", "Review", "Submission"]);
    assert_eq!(group_skills(&skills, "verify CLAIMS").len(), 1);
    // seeding again with the same version and manifest copies nothing
    std::fs::write(bundled.join("marker"), "x").expect("write");
    store.seed().expect("seed");
    assert!(bundled.join("marker").exists());
    SkillStore::new(&dir.path().join("data"), seed(), "3.0.1")
        .seed()
        .expect("seed");
    assert!(
        !bundled.join("marker").exists(),
        "a new version copies afresh"
    );
}

#[test]
fn switches_for_every_project_and_one_project() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let root = dir.path().join("project");
    std::fs::create_dir_all(&root).expect("root");
    store.set_enabled("peer-review", false).expect("off");
    // 2.8's state.json
    let state: Value = serde_json::from_slice(
        &std::fs::read(dir.path().join("data/skills/state.json")).expect("state"),
    )
    .expect("json");
    assert_eq!(state, json!({ "off": ["peer-review"], "share": false }));
    set_project_skill(&root, "peer-review", Some(true)).expect("on here");
    set_project_skill(&root, "paper-lookup", Some(false)).expect("off here");
    let here = store.list(Some(&root)).expect("list");
    let peer = here.iter().find(|s| s.id == "peer-review").expect("peer");
    assert!(!peer.enabled && peer.project == Some(true) && peer.active);
    let lookup = here
        .iter()
        .find(|s| s.id == "paper-lookup")
        .expect("lookup");
    assert!(lookup.enabled && !lookup.active);
    assert!(
        store
            .active(Some(&root))
            .expect("active")
            .iter()
            .any(|s| s.id == "peer-review")
    );
    assert!(
        store.picked("paper-lookup", Some(&root)).is_err(),
        "off here"
    );
    assert!(store.picked("peer-review", Some(&root)).is_ok());
    // 2.8's project settings shape
    let settings = spectrum_core::settings::read_project_settings(&root).expect("read");
    assert_eq!(
        settings.skills,
        Some(json!({ "on": ["peer-review"], "off": ["paper-lookup"] }))
    );
    set_project_skill(&root, "peer-review", None).expect("follow");
    assert_eq!(
        project_skills(&json!({ "on": ["a"], "off": ["b"] }), "a", Some(false)),
        json!({ "on": [], "off": ["b", "a"] })
    );
}

/// content-06 to content-08, from the 3.1 audit. A record of what was once deleted may name it.
#[test]
fn bundled_skills_name_only_what_ships() {
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(&path, out);
            } else if path.extension().is_some_and(|e| e == "md" || e == "py") {
                out.push(path);
            }
        }
    }
    let named = regex::Regex::new(
        r"(?:^|[^\w./-])((?:skills/[\w-]+/)?(?:scripts|references|assets)/[\w./-]*\w\.\w+)",
    )
    .expect("pattern");
    let not_ours = regex::Regex::new(
        r"(?i)generate_schematic|generate_slide_image|scientific-schematics|research-lookup|parallel-web skill|openrouter_api|Template transfer ›|Spectrum does not compile with it",
    )
    .expect("pattern");
    let (mut wrong, mut checked) = (Vec::new(), 0);
    for skill in std::fs::read_dir(seed()).expect("skills").flatten() {
        if !skill.path().is_dir() {
            continue;
        }
        let mut list = Vec::new();
        files(&skill.path(), &mut list);
        for file in list {
            if file.ends_with("references/security_validation.md") {
                continue;
            }
            let text = std::fs::read_to_string(&file).expect("text");
            for m in not_ours.find_iter(&text) {
                wrong.push(format!("{}: {}", file.display(), m.as_str()));
            }
            for path in named.captures_iter(&text).map(|c| c[1].to_owned()) {
                checked += 1;
                let beside = file.parent().expect("folder").join(&path);
                if !skill.path().join(&path).exists() && !beside.exists() {
                    wrong.push(format!("{}: {path}", file.display()));
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn own_skills_create_duplicate_edit_delete() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let made = store
        .create(&NewSkill {
            id: "lab-style".into(),
            name: "Lab style".into(),
            description: "House style \"quoted\".".into(),
            body: "Use SI units.".into(),
        })
        .expect("create");
    assert_eq!(
        (made.name.as_str(), made.source, made.group()),
        ("Lab style", SkillSource::Own, "Your skills")
    );
    let text = store.read_file("lab-style", "SKILL.md").expect("read");
    assert!(text.starts_with("---\nname: lab-style\ndescription: \"House style \\\"quoted\\\".\"\nmetadata:\n  title: \"Lab style\"\n---\n\nUse SI units.\n"));
    assert_eq!(
        read_front_matter(&text).text("description"),
        "House style \"quoted\"."
    );
    assert!(
        store
            .create(&NewSkill {
                id: "lab-style".into(),
                description: "x".into(),
                ..NewSkill::default()
            })
            .is_err()
    );
    assert!(
        store
            .create(&NewSkill {
                id: "aux".into(),
                description: "x".into(),
                ..NewSkill::default()
            })
            .is_err()
    );

    store
        .write_file("lab-style", "notes/extra.md", "More")
        .expect("write");
    assert!(store.write_file("lab-style", "../escape.md", "x").is_err());
    assert!(
        store.write_file("lab-style", "con.md", "x").is_err(),
        "sync-safe names"
    );
    assert!(
        store
            .write_file("scientific-writing", "SKILL.md", "x")
            .is_err(),
        "built in"
    );
    assert_eq!(store.files("lab-style").expect("files").len(), 2);

    let copy = store.duplicate("spectrum-latex").expect("duplicate");
    assert_eq!(copy.id, "spectrum-latex-copy");
    assert_eq!(copy.licence, "MIT");
    assert_eq!(
        store.duplicate("spectrum-latex").expect("again").id,
        "spectrum-latex-copy-2"
    );
    let own_copy = store.duplicate("lab-style").expect("own");
    assert_eq!(own_copy.name, "Lab style (copy)");
    let copied = store.read_file("lab-style-copy", "SKILL.md").expect("read");
    assert!(copied.starts_with("---\nname: lab-style-copy\n"));

    assert!(store.delete("scientific-writing").is_err());
    store.delete("lab-style").expect("delete");
    assert!(
        store
            .list(None)
            .expect("list")
            .iter()
            .all(|s| s.id != "lab-style")
    );
    assert!(
        store
            .load("spectrum-latex")
            .expect("load")
            .body
            .starts_with("# Working on a LaTeX project")
    );
}

#[test]
fn imports_regular_files_only() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let folder = dir.path().join("Picked Folder");
    std::fs::create_dir_all(folder.join("refs")).expect("dir");
    std::fs::write(
        folder.join("SKILL.md"),
        "---\nname: picked\ndescription: d\n---\nBody",
    )
    .expect("w");
    std::fs::write(folder.join("refs/a.md"), "a").expect("w");
    std::fs::write(folder.join(".env"), "SECRET=1").expect("w");
    let skill = store.import(&folder).expect("import");
    assert_eq!(skill.id, "picked");
    assert_eq!(skill.files, 2, ".env stays behind");
    assert!(store.import(&folder).is_err(), "already there");
    #[cfg(unix)]
    {
        let linked = dir.path().join("linked");
        std::fs::create_dir_all(&linked).expect("dir");
        std::fs::write(
            linked.join("SKILL.md"),
            "---\nname: linked\ndescription: d\n---\n",
        )
        .expect("w");
        std::os::unix::fs::symlink("/etc/hosts", linked.join("hosts")).expect("link");
        let err = store.import(&linked).expect_err("a link");
        assert!(err.to_string().contains("is a link"));
        assert!(!dir.path().join("data/skills/own/linked").exists());
    }
    assert!(store.import(Path::new("relative")).is_err());
}

/// patterns-02: a folder Spectrum can't read as a skill (no SKILL.md) is not in the list, and is still there.
#[test]
fn a_folder_that_is_no_skill_is_never_written_over() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let own = dir.path().join("data/skills/own");
    let hidden = ["picked", "made", "lab-style-copy"];
    for name in hidden {
        std::fs::create_dir_all(own.join(name)).expect("dir");
        std::fs::write(own.join(name).join("notes.md"), "mine").expect("w");
    }
    let new = |id: &str| NewSkill {
        id: id.into(),
        name: id.into(),
        description: "d".into(),
        body: "b".into(),
    };
    let folder = dir.path().join("picked");
    std::fs::create_dir_all(&folder).expect("dir");
    std::fs::write(
        folder.join("SKILL.md"),
        "---\nname: picked\ndescription: d\n---\nBody",
    )
    .expect("w");
    assert!(store.import(&folder).is_err(), "import");
    assert!(store.create(&new("made")).is_err(), "create");
    store.create(&new("lab-style")).expect("create");
    let copy = store.duplicate("lab-style").expect("duplicate");
    assert_eq!(copy.id, "lab-style-copy-2");
    for name in hidden {
        assert_eq!(
            std::fs::read_to_string(own.join(name).join("notes.md"))
                .ok()
                .as_deref(),
            Some("mine"),
            "{name}"
        );
        assert!(!own.join(name).join("SKILL.md").exists(), "{name}");
    }
}

/// patterns-07: a file in another text encoding was shown with replacement marks, and Save wrote the marks.
#[test]
fn a_file_that_is_not_utf8_is_not_handed_out_as_text_to_save() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    store
        .create(&NewSkill {
            id: "lab-style".into(),
            name: "Lab style".into(),
            description: "d".into(),
            body: "b".into(),
        })
        .expect("create");
    let file = dir.path().join("data/skills/own/lab-style/notes.txt");
    std::fs::write(&file, b"caf\xe9 au lait\n").expect("w");
    // what Settings does: read, show, Save
    if let Ok(shown) = store.read_file("lab-style", "notes.txt") {
        store
            .write_file("lab-style", "notes.txt", &shown)
            .expect("save");
    }
    assert_eq!(std::fs::read(&file).expect("read"), b"caf\xe9 au lait\n");
}

#[cfg(unix)]
#[test]
fn shares_only_where_the_agents_folder_exists() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".claude/skills/mine")).expect("claude");
    store
        .create(&NewSkill {
            id: "mine".into(),
            description: "d".into(),
            ..NewSkill::default()
        })
        .expect("create");
    store
        .create(&NewSkill {
            id: "ours".into(),
            description: "d".into(),
            ..NewSkill::default()
        })
        .expect("create");
    let status = store.set_sharing(true).expect("share");
    assert!(status.enabled);
    assert!(
        !home.join(".agents").exists(),
        "no ~/.agents: nothing made there"
    );
    assert!(
        std::fs::symlink_metadata(home.join(".claude/skills/ours"))
            .expect("link")
            .file_type()
            .is_symlink()
    );
    assert!(
        home.join(".claude/skills/mine").is_dir(),
        "the user's own folder is left alone"
    );
    assert!(
        !std::fs::symlink_metadata(home.join(".claude/skills/mine"))
            .expect("dir")
            .file_type()
            .is_symlink()
    );
    let claude = status
        .targets
        .iter()
        .find(|(t, _, _)| t.agent == "claude")
        .expect("claude");
    assert!(claude.1 && claude.2);
    let agents = status
        .targets
        .iter()
        .find(|(t, _, _)| t.agent == "agents")
        .expect("agents");
    assert!(!agents.1 && !agents.2);
    // switched off: its link goes; sharing off: every link of ours goes
    store.set_enabled("ours", false).expect("off");
    assert!(!home.join(".claude/skills/ours").exists());
    store.set_enabled("ours", true).expect("on");
    assert!(home.join(".claude/skills/ours").exists());
    store.set_sharing(false).expect("unshare");
    assert!(!home.join(".claude/skills/ours").exists());
    assert!(home.join(".claude/skills/mine").is_dir());
}

#[test]
fn copies_skills_into_an_agents_home_marked_as_spectrums() {
    let dir = tempfile::tempdir().expect("temp");
    let store = store(dir.path());
    let home = dir.path().join("agent-home");
    std::fs::create_dir_all(home.join(".agents/skills/agent-own")).expect("own");
    std::fs::create_dir_all(home.join(".agents/skills/peer-review")).expect("same name, agent's");
    let active = store.active(None).expect("active");
    sync_agent_skills(&home, &active, &[".agents/skills"], false).expect("sync");
    let skills = home.join(".agents/skills");
    assert!(skills.join("spectrum-latex/SKILL.md").is_file());
    assert!(skills.join("spectrum-latex").join(SKILL_MARK).is_file());
    assert!(
        !skills.join("peer-review").join(SKILL_MARK).exists(),
        "the agent's own wins"
    );
    assert!(skills.join("agent-own").is_dir());
    // a skill switched off goes; with only_add it stays
    store.set_enabled("spectrum-latex", false).expect("off");
    let fewer = store.active(None).expect("active");
    sync_agent_skills(&home, &fewer, &[".agents/skills"], true).expect("only add");
    assert!(skills.join("spectrum-latex").exists());
    sync_agent_skills(&home, &fewer, &[".agents/skills"], false).expect("sync");
    assert!(!skills.join("spectrum-latex").exists());
    assert!(skills.join("agent-own").is_dir());
    #[cfg(unix)]
    {
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).expect("dir");
        let trap = dir.path().join("trap-home");
        std::fs::create_dir_all(&trap).expect("dir");
        std::os::unix::fs::symlink(&elsewhere, trap.join(".claude")).expect("link");
        assert!(sync_agent_skills(&trap, &fewer, &[".claude/skills"], false).is_err());
        assert!(
            std::fs::read_dir(&elsewhere)
                .expect("read")
                .next()
                .is_none()
        );
    }
    assert!(agent_skill_folders("antigravity").contains(&".gemini/config/skills"));
}
