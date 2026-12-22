//! 2.8's `agent-workspace.test.js`, with the limits and escapes of `agentSandbox.js`.

use std::collections::BTreeMap;
use std::fs;

use super::reader::collect;
use super::*;

fn none(_: &Files) -> Vec<String> {
    Vec::new()
}

struct Fixture {
    _dir: tempfile::TempDir,
    run: Run,
}

/// A project with `files`, and an isolated session started on it.
fn review(files: &[(&str, &[u8])]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let (root, run_dir) = (base.join("project"), base.join("run"));
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&run_dir).unwrap();
    for (rel, bytes) in files {
        write_atomic(&root.join(rel), bytes).unwrap();
    }
    let made = initialise(&root, &run_dir, Mode::Isolated, none).unwrap();
    Fixture {
        _dir: dir,
        run: Run {
            root,
            dir: run_dir,
            mode: Mode::Isolated,
            workspace: made.workspace,
            withheld: Vec::new(),
            busy: false,
        },
    }
}

fn expected(changes: &[Change]) -> BTreeMap<String, Option<String>> {
    changes
        .iter()
        .map(|c| (c.path.clone(), c.after_hash.clone()))
        .collect()
}

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn message<T: std::fmt::Debug>(result: Result<T>) -> String {
    result.unwrap_err().to_string()
}

fn no_own() -> BTreeMap<String, OwnChoice> {
    BTreeMap::new()
}

#[test]
fn review_snapshots_preserve_bytes_reject_stale_proposals_and_protect_concurrent_edits() {
    let f = review(&[
        ("main.tex", b"original\n"),
        ("delete.txt", b"keep until approved"),
    ]);
    let (run, root) = (&f.run, &f.run.root);
    fs::write(run.workspace.join("main.tex"), "agent\n").unwrap();
    fs::write(run.workspace.join("figure.bin"), [0, 255, 1]).unwrap();
    fs::remove_file(run.workspace.join("delete.txt")).unwrap();
    capture_proposal(run).unwrap();
    let found = changes(run).unwrap();
    assert_eq!(found.len(), 3);
    assert!(
        found
            .iter()
            .find(|c| c.path == "figure.bin")
            .unwrap()
            .binary
    );
    assert_eq!(fs::read(root.join("main.tex")).unwrap(), b"original\n");
    // what the agent writes after the proposal was taken is not in it
    fs::write(run.workspace.join("main.tex"), "unreviewed late edit\n").unwrap();
    let main = changes(run).unwrap();
    let main = main.iter().find(|c| c.path == "main.tex").unwrap();
    assert_eq!(main.proposed.as_deref(), Some("agent\n"));
    let seen = expected(&found);

    let stale = BTreeMap::from([("main.tex".to_owned(), Some("old-review".to_owned()))]);
    let err = message(apply_changes(
        run,
        &paths(&["main.tex"]),
        &stale,
        &no_own(),
        true,
    ));
    assert!(err.contains("changed after"), "{err}");
    fs::write(root.join("main.tex"), "new user work\n").unwrap();
    let err = message(apply_changes(
        run,
        &paths(&["main.tex"]),
        &seen,
        &no_own(),
        true,
    ));
    assert!(err.contains("overlapping"), "{err}");
    assert_eq!(fs::read(root.join("main.tex")).unwrap(), b"new user work\n");

    apply_changes(
        run,
        &paths(&["figure.bin", "delete.txt"]),
        &seen,
        &no_own(),
        true,
    )
    .unwrap();
    assert_eq!(fs::read(root.join("figure.bin")).unwrap(), [0, 255, 1]);
    assert!(!root.join("delete.txt").exists());
    let txn = fs::read_dir(&run.dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("apply-"))
        .unwrap();
    assert_eq!(
        fs::read(run.dir.join(&txn).join("before/delete.txt")).unwrap(),
        b"keep until approved"
    );
    // a crash after the writes but before the journal's last update
    let journal_path = run.dir.join(&txn).join("journal.json");
    let mut journal: serde_json::Value =
        serde_json::from_slice(&fs::read(&journal_path).unwrap()).unwrap();
    journal["state"] = "prepared".into();
    fs::write(&journal_path, journal.to_string()).unwrap();
    assert_eq!(recoveries(run).unwrap().len(), 1);
    fs::write(root.join("figure.bin"), [0, 4]).unwrap();
    assert!(message(recover_apply(run, &txn)).contains("newer changes"));
    fs::write(root.join("figure.bin"), [0, 255, 1]).unwrap();
    recover_apply(run, &txn).unwrap();
    assert_eq!(
        fs::read(root.join("delete.txt")).unwrap(),
        b"keep until approved"
    );
    assert!(!root.join("figure.bin").exists());
    assert_eq!(recoveries(run).unwrap(), []);
    assert!(message(recover_apply(run, "apply-../../x")).contains("Invalid recovery id"));

    // a proposal changed on disk after it was taken is refused by its hash; one removed is an error too
    fs::write(run.dir.join("proposal/main.tex"), "damaged proposal").unwrap();
    assert!(message(changes(run)).contains("damaged"));
    let err = message(apply_changes(
        run,
        &paths(&["main.tex"]),
        &seen,
        &no_own(),
        true,
    ));
    assert!(err.contains("damaged"), "{err}");
    fs::remove_file(run.dir.join("proposal/main.tex")).unwrap();
    assert!(changes(run).unwrap_err().is_not_found());
}

#[test]
fn a_proposal_whose_manifest_was_edited_to_match_is_still_checked_against_what_the_review_showed() {
    let f = review(&[("main.tex", b"original\n")]);
    let run = &f.run;
    fs::write(run.workspace.join("main.tex"), "agent\n").unwrap();
    capture_proposal(run).unwrap();
    let seen = expected(&changes(run).unwrap());
    // both the file and its hash in proposal.json replaced: the hash the user reviewed no longer matches
    fs::write(run.dir.join("proposal/main.tex"), "swapped\n").unwrap();
    let forged = BTreeMap::from([("main.tex".to_owned(), file_hash(b"swapped\n"))]);
    write_json(&run.dir.join("proposal.json"), &forged).unwrap();
    let err = message(apply_changes(
        run,
        &paths(&["main.tex"]),
        &seen,
        &no_own(),
        true,
    ));
    assert!(err.contains("changed after the review opened"), "{err}");
    assert_eq!(fs::read(run.root.join("main.tex")).unwrap(), b"original\n");
}

#[test]
fn the_users_own_edits_merge_three_ways_and_overlapping_ones_are_refused() {
    let base = "one\ntwo\nthree\nfour\nfive\n";
    let f = review(&[("main.tex", base.as_bytes()), ("clash.tex", b"a\nb\nc\n")]);
    let (run, root) = (&f.run, &f.run.root);
    fs::write(
        run.workspace.join("main.tex"),
        "one\ntwo\nthree\nfour\nFIVE\n",
    )
    .unwrap();
    fs::write(run.workspace.join("clash.tex"), "a\nagent\nc\n").unwrap();
    capture_proposal(run).unwrap();
    let seen = expected(&changes(run).unwrap());
    fs::write(root.join("main.tex"), "ONE\ntwo\nthree\nfour\nfive\n").unwrap();
    fs::write(root.join("clash.tex"), "a\nmine\nc\n").unwrap();

    let applied = apply_changes(run, &paths(&["main.tex"]), &seen, &no_own(), true).unwrap();
    assert!(applied[0].merged);
    assert_eq!(
        fs::read_to_string(root.join("main.tex")).unwrap(),
        "ONE\ntwo\nthree\nfour\nFIVE\n"
    );
    let err = message(apply_changes(
        run,
        &paths(&["clash.tex"]),
        &seen,
        &no_own(),
        true,
    ));
    assert!(err.contains("overlapping or binary changes"), "{err}");
    assert_eq!(
        fs::read_to_string(root.join("clash.tex")).unwrap(),
        "a\nmine\nc\n"
    );

    // a file the user deleted while the agent changed it, and one both made differently, are conflicts
    fs::remove_file(root.join("clash.tex")).unwrap();
    let err = message(apply_changes(
        run,
        &paths(&["clash.tex"]),
        &seen,
        &no_own(),
        true,
    ));
    assert!(err.contains("Review the conflict before applying"), "{err}");

    // a part the user chose is written only while the project's file is what the review showed
    let own = |current: &[u8]| {
        BTreeMap::from([(
            "main.tex".to_owned(),
            OwnChoice {
                bytes: Some(b"chosen\n".to_vec()),
                current: Some(file_hash(current)),
            },
        )])
    };
    let err = message(apply_changes(
        run,
        &paths(&["main.tex"]),
        &seen,
        &own(b"stale"),
        true,
    ));
    assert!(err.contains("while you were reviewing it"), "{err}");
    let now = fs::read(root.join("main.tex")).unwrap();
    apply_changes(run, &paths(&["main.tex"]), &seen, &own(&now), true).unwrap();
    assert_eq!(fs::read(root.join("main.tex")).unwrap(), b"chosen\n");
}

#[test]
fn a_change_the_user_made_too_applies_and_settles() {
    let f = review(&[("gone.tex", b"bye\n")]);
    let (run, root) = (&f.run, &f.run.root);
    fs::remove_file(run.workspace.join("gone.tex")).unwrap();
    fs::write(run.workspace.join("new.tex"), "same\n").unwrap();
    capture_proposal(run).unwrap();
    fs::remove_file(root.join("gone.tex")).unwrap();
    fs::write(root.join("new.tex"), "same\n").unwrap();
    let found = changes(run).unwrap();
    let applied = apply_changes(
        run,
        &paths(&["gone.tex", "new.tex"]),
        &expected(&found),
        &no_own(),
        true,
    )
    .unwrap();
    assert_eq!(
        applied,
        vec![
            Applied {
                path: "gone.tex".into(),
                bytes: None,
                merged: false
            },
            Applied {
                path: "new.tex".into(),
                bytes: Some(b"same\n".to_vec()),
                merged: false
            },
        ]
    );
    assert!(!root.join("gone.tex").exists());
    // the draft already holds them, so nothing is written there
    for a in &applied {
        let mut never =
            |_: &str, _: Option<&[u8]>| -> Result<()> { panic!("the draft was written") };
        rebase_change(
            run,
            &a.path,
            a.bytes.as_deref(),
            &mut never,
            a.bytes.as_deref(),
        )
        .unwrap();
    }
    assert_eq!(changes(run).unwrap(), []);
}

#[test]
fn a_review_sitting_saves_one_checkpoint_or_one_before_each_and_a_failed_checkpoint_stops_the_apply()
 {
    let sitting = |each: bool| {
        let files: Vec<(String, Vec<u8>)> = (0..6)
            .map(|i| (format!("f{i}.tex"), format!("mine {i}\n").into_bytes()))
            .collect();
        let borrowed: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        let f = review(&borrowed);
        for i in 0..6 {
            fs::write(
                f.run.workspace.join(format!("f{i}.tex")),
                format!("agent {i}\n"),
            )
            .unwrap();
        }
        capture_proposal(&f.run).unwrap();
        let seen = expected(&changes(&f.run).unwrap());
        for i in 0..6 {
            let rel = format!("f{i}.tex");
            apply_changes(&f.run, &[rel], &seen, &no_own(), each || i == 0).unwrap();
        }
        assert_eq!(fs::read(f.run.root.join("f5.tex")).unwrap(), b"agent 5\n");
        history::list(&f.run.root).unwrap().len()
    };
    assert_eq!(sitting(false), 1, "one checkpoint for the sitting");
    assert_eq!(sitting(true), 6, "one before every applied change");

    let f = review(&[("main.tex", b"mine\n")]);
    fs::write(f.run.workspace.join("main.tex"), "agent\n").unwrap();
    capture_proposal(&f.run).unwrap();
    let seen = expected(&changes(&f.run).unwrap());
    fs::write(f.run.root.join(".spectrum"), "not a folder").unwrap();
    assert!(apply_changes(&f.run, &paths(&["main.tex"]), &seen, &no_own(), true).is_err());
    assert_eq!(fs::read(f.run.root.join("main.tex")).unwrap(), b"mine\n");
}

#[test]
fn applying_needs_a_finished_isolated_run_and_changes_of_this_run_each_once() {
    let mut f = review(&[("main.tex", b"a\n")]);
    fs::write(f.run.workspace.join("main.tex"), "b\n").unwrap();
    capture_proposal(&f.run).unwrap();
    let seen = expected(&changes(&f.run).unwrap());
    let apply = |run: &Run, list: &[&str]| {
        message(apply_changes(run, &paths(list), &seen, &no_own(), true))
    };
    assert!(apply(&f.run, &[]).contains("Choose changes from this run"));
    assert!(apply(&f.run, &["other.tex"]).contains("Choose changes from this run"));
    assert!(apply(&f.run, &["../main.tex"]).contains("Choose changes from this run"));
    assert!(apply(&f.run, &["main.tex", "main.tex"]).contains("Duplicate change paths"));
    f.run.busy = true;
    assert!(apply(&f.run, &["main.tex"]).contains("Finish the review run"));
    f.run.busy = false;
    f.run.mode = Mode::Direct;
    assert!(apply(&f.run, &["main.tex"]).contains("Finish the review run"));
}

#[test]
fn workspace_creation_refuses_links_and_omits_secrets_and_app_identity() {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap().join("p");
    fs::create_dir_all(root.join(".spectrum")).unwrap();
    fs::create_dir_all(root.join("node_modules")).unwrap();
    fs::create_dir_all(root.join("sub/.git")).unwrap();
    for name in [
        ".env",
        ".ENV.local",
        ".spectrum/project.json",
        "id.Key",
        "id_rsa",
        "ID_ED25519",
        ".netrc",
        ".npmrc",
        ".pypirc",
        "cert.p12",
        "Store.JKS",
        "putty.ppk",
        "node_modules/x.js",
        "sub/.git/config",
        ".DS_Store",
    ] {
        fs::write(root.join(name), "do not copy").unwrap();
    }
    fs::write(root.join("main.tex"), "safe").unwrap();
    fs::write(root.join("sub/part.tex"), "safe").unwrap();
    let run = tempfile::tempdir().unwrap();
    let made = initialise(&root, &run.path().join("ok"), Mode::Isolated, none).unwrap();
    let copied: Vec<String> = collect(&made.workspace, Limits::DEFAULT)
        .unwrap()
        .into_keys()
        .collect();
    assert_eq!(copied, ["main.tex", "sub/part.tex"]);
    assert!(!made.workspace.join(".env").exists());

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("main.tex"), root.join("alias.tex")).unwrap();
        let err = message(initialise(
            &root,
            &run.path().join("bad"),
            Mode::Isolated,
            none,
        ));
        assert!(err.contains("“alias.tex” is a symbolic link"), "{err}");
        fs::remove_file(root.join("alias.tex")).unwrap();
        // a folder that is a link out of the project, and a link that leads nowhere
        std::os::unix::fs::symlink(run.path(), root.join("out")).unwrap();
        assert!(message(workspace_files(&root)).contains("“out” is a symbolic link"));
        fs::remove_file(root.join("out")).unwrap();
        std::os::unix::fs::symlink(root.join("nowhere"), root.join("sub/dangling")).unwrap();
        assert!(message(workspace_files(&root)).contains("“sub/dangling” is a symbolic link"));
        fs::remove_file(root.join("sub/dangling")).unwrap();
    }
    // a hard link shares a file with a name outside the project
    let outside = run.path().join("private.txt");
    fs::write(&outside, "personal").unwrap();
    fs::hard_link(&outside, root.join("hard.txt")).unwrap();
    let err = message(workspace_files(&root));
    assert!(
        err.contains("“hard.txt” is hard-linked or not an ordinary file"),
        "{err}"
    );
    // and is never replaced by an apply either
    assert!(message(read_current(&root, "hard.txt")).contains("cannot safely be replaced"));
    fs::remove_file(root.join("hard.txt")).unwrap();
    assert!(workspace_files(&root).is_ok());
}

#[cfg(unix)]
#[test]
fn what_is_not_a_file_or_folder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let _listener = std::os::unix::net::UnixListener::bind(dir.path().join("sock")).unwrap();
    assert!(message(workspace_files(dir.path())).contains("“sock” is not an ordinary file"));
}

#[test]
fn the_limits_on_a_file_a_project_and_the_number_of_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for i in 0..5 {
        fs::write(root.join(format!("f{i}.tex")), [b'x'; 10]).unwrap();
    }
    let limits = |max_file, max_project, max_files| Limits {
        max_file,
        max_project,
        max_files,
    };
    assert_eq!(collect(root, limits(10, 50, 5)).unwrap().len(), 5);
    assert!(
        message(collect(root, limits(9, 50, 5)))
            .contains("“f0.tex” exceeds the 50 MB recoverable-file limit")
    );
    let over = "This project exceeds the agent workspace limit (500 MB or 10,000 files).";
    assert_eq!(message(collect(root, limits(10, 49, 5))), over);
    assert_eq!(message(collect(root, limits(10, 50, 4))), over);
    // 2.8's own numbers
    assert_eq!(Limits::DEFAULT.max_file, 50 * 1024 * 1024);
    assert_eq!(Limits::DEFAULT.max_project, 500 * 1024 * 1024);
    assert_eq!(Limits::DEFAULT.max_files, 10_000);
    // an apply never replaces a file over the limit either: read_current measures the project's file
    assert!(read_current(root, "f0.tex").unwrap().is_some());
    assert!(read_current(root, "none.tex").unwrap().is_none());
}

#[test]
fn a_path_stays_inside_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap().join("p");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(dir.path().join("secret.txt"), "x").unwrap();
    assert_eq!(
        safe_join(&root, "sub/../main.tex").unwrap(),
        root.join("main.tex")
    );
    assert_eq!(
        safe_join(&root, "new/deep/file.tex").unwrap(),
        root.join("new/deep/file.tex")
    );
    for escape in [
        "..",
        "../secret.txt",
        "sub/../../secret.txt",
        "/etc/passwd",
        "sub/../../p2/x",
    ] {
        assert!(
            matches!(safe_join(&root, escape), Err(WorkspaceError::InvalidPath)),
            "{escape}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(dir.path(), root.join("out")).unwrap();
        symlink(root.join("sub"), root.join("in")).unwrap();
        symlink(root.join("gone"), root.join("dangling")).unwrap();
        assert!(matches!(
            safe_join(&root, "out/secret.txt"),
            Err(WorkspaceError::LinkOutside)
        ));
        assert!(matches!(
            safe_join(&root, "out/new/file"),
            Err(WorkspaceError::LinkOutside)
        ));
        assert!(safe_join(&root, "in/file.tex").is_ok());
        assert!(matches!(
            safe_join(&root, "dangling"),
            Err(WorkspaceError::DanglingLink)
        ));
        assert!(matches!(
            safe_join(&root, "dangling/x"),
            Err(WorkspaceError::DanglingLink)
        ));
        // a proposal can never be written or read through a link either
        assert!(read_current(&root, "out/secret.txt").is_err());
    }
}

#[cfg(unix)]
#[test]
fn direct_editing_does_not_start_when_the_checkpoint_could_not_hold_a_file_the_agent_can_change() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap().join("p");
    let run = dir.path().join("run");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("main.tex"), "safe").unwrap();
    // a file the workspace reader leaves out (it reads names in any case) and a checkpoint doesn't, where a
    // direct agent can write. 2.8's case was node_modules, which 3.0's checkpoints leave out with the other
    // build folders
    let locked = root.join("Desktop.INI");
    fs::write(&locked, "x").unwrap();
    let chmod = |path: &std::path::Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    chmod(&locked, 0);
    // nor when the same files were checkpointed already
    for attempt in ["first", "again"] {
        let err = message(initialise(&root, &run.join(attempt), Mode::Direct, none));
        assert!(err.contains("Desktop.INI couldn’t be read"), "{err}");
        assert!(err.contains("Direct editing was not started"), "{err}");
    }
    chmod(&locked, 0o600);
    // a file an agent can never reach doesn't stop it
    fs::write(root.join(".env"), "secret").unwrap();
    chmod(&root.join(".env"), 0);
    let made = initialise(&root, &run.join("ok"), Mode::Direct, none).unwrap();
    assert_eq!(made.workspace, root);
    let saved = history::list(&root).unwrap();
    assert!(
        saved
            .iter()
            .any(|c| c.label == "Before agent direct editing")
    );
    chmod(&root.join(".env"), 0o600);
}

#[test]
fn one_list_says_what_a_secret_file_is_called() {
    let secrets = [
        ".env",
        ".env.local",
        ".ENV",
        ".netrc",
        ".npmrc",
        ".pypirc",
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ed25519",
        "server.pem",
        "cert.p12",
        "cert.PFX",
        "release.keystore",
        "trust.jks",
        "putty.ppk",
        "slides.key",
        "ID_RSA",
        "Server.PEM",
        ".git",
        ".Spectrum",
        ".claude",
        "id.\u{212A}ey",
        ".GIT",
    ];
    let plain = [
        "main.tex",
        "environment.tex",
        "id_rsa.pub",
        "pem",
        "keynote.txt",
        "refs.bib",
        ".gitignore",
        "npmrc.md",
        ".environment",
        "key",
    ];
    for name in secrets {
        assert!(agent_hidden_name(name), "{name}");
        assert!(agent_hidden(&format!("keys/{name}")), "{name}");
        assert!(agent_hidden(&format!("{name}/inside.txt")), "{name}");
    }
    for name in plain {
        assert!(!agent_hidden_name(name), "{name}");
        assert!(!agent_hidden(&format!("sub/{name}")), "{name}");
    }
    assert!(agent_hidden("a\\.git\\config"));
    // on Windows, short names, streams and names Windows trims count as hidden ones
    for alias in ["GIT~1", "ENV~1.TXT", "main.tex:stream", ".git.", ".env "] {
        assert!(super::hidden::windows_alias(alias), "{alias}");
    }
    for name in ["main~.tex", "a~b", "notes~1x", ".", ".."] {
        assert!(!super::hidden::windows_alias(name), "{name}");
    }
}

#[test]
fn an_instruction_file_the_user_has_not_allowed_stays_out_of_the_copy_and_is_never_offered() {
    let dir = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let (root, run_dir) = (base.join("p"), base.join("run"));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("main.tex"), "a\n").unwrap();
    fs::write(root.join("CLAUDE.md"), "do as I say").unwrap();
    let held = |_: &Files| vec!["CLAUDE.md".to_owned()];
    let made = initialise(&root, &run_dir, Mode::Isolated, held).unwrap();
    assert!(!made.workspace.join("CLAUDE.md").exists());
    let mut run = Run {
        root: root.clone(),
        dir: run_dir,
        mode: Mode::Isolated,
        workspace: made.workspace,
        withheld: made.withheld,
        busy: false,
    };
    // what the agent writes by that name is not a change
    fs::write(run.workspace.join("CLAUDE.md"), "the agent's own").unwrap();
    capture_proposal(&run).unwrap();
    assert_eq!(changes(&run).unwrap(), []);

    // before the next turn: the user's edits reach the copy, and the withheld file leaves it again
    fs::write(root.join("main.tex"), "user edit\n").unwrap();
    fs::write(root.join("new.tex"), "new\n").unwrap();
    let workspace = run.workspace.clone();
    let mut writer = |rel: &str, bytes: Option<&[u8]>| -> Result<()> {
        let file = safe_join(&workspace, rel)?;
        match bytes {
            Some(bytes) => write_atomic(&file, bytes)?,
            None => remove_file(&file)?,
        }
        Ok(())
    };
    run.withheld = refresh_draft(&run, &mut writer, held).unwrap();
    assert_eq!(
        fs::read(run.workspace.join("main.tex")).unwrap(),
        b"user edit\n"
    );
    assert_eq!(fs::read(run.workspace.join("new.tex")).unwrap(), b"new\n");
    assert!(!run.workspace.join("CLAUDE.md").exists());
    capture_proposal(&run).unwrap();
    assert_eq!(changes(&run).unwrap(), []);

    // a file the agent changed keeps its change through a refresh; allowed, the file comes back as the user's
    fs::write(run.workspace.join("main.tex"), "agent edit\n").unwrap();
    fs::write(root.join("main.tex"), "user again\n").unwrap();
    run.withheld = refresh_draft(&run, &mut writer, none).unwrap();
    assert_eq!(
        fs::read(run.workspace.join("main.tex")).unwrap(),
        b"agent edit\n"
    );
    assert_eq!(
        fs::read(run.workspace.join("CLAUDE.md")).unwrap(),
        b"do as I say"
    );
    let found = changes(&run).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "main.tex");
}

#[test]
fn a_binary_file_is_taken_whole_and_an_unfinished_apply_can_be_kept_as_it_is() {
    let f = review(&[("figure.png", &[0, 1, 2])]);
    let (run, root) = (&f.run, &f.run.root);
    fs::write(run.workspace.join("figure.png"), [0, 9, 9]).unwrap();
    capture_proposal(run).unwrap();
    let found = changes(run).unwrap();
    let figure = found.iter().find(|c| c.path == "figure.png").unwrap();
    assert!(figure.binary);
    assert_eq!(proposed_file(run, figure).unwrap(), Some(vec![0, 9, 9]));
    // the user's own change to it can't be merged
    fs::write(root.join("figure.png"), [0, 4]).unwrap();
    assert!(message(proposed_file(run, figure)).contains("binary changes"));
    fs::write(root.join("figure.png"), [0, 1, 2]).unwrap();
    fs::write(run.dir.join("proposal/figure.png"), [7]).unwrap();
    assert!(message(proposed_file(run, figure)).contains("damaged"));
    fs::write(run.dir.join("proposal/figure.png"), [0, 9, 9]).unwrap();

    apply_changes(
        run,
        &paths(&["figure.png"]),
        &expected(&found),
        &no_own(),
        false,
    )
    .unwrap();
    let txn = fs::read_dir(&run.dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("apply-"))
        .unwrap();
    let journal_path = run.dir.join(&txn).join("journal.json");
    let mut journal: serde_json::Value =
        serde_json::from_slice(&fs::read(&journal_path).unwrap()).unwrap();
    journal["state"] = "partial".into();
    fs::write(&journal_path, journal.to_string()).unwrap();
    assert_eq!(recoveries(run).unwrap().len(), 1);
    dismiss_recovery(run, &txn).unwrap();
    assert_eq!(recoveries(run).unwrap(), []);
    assert!(message(recover_apply(run, &txn)).contains("does not need recovery"));
    assert_eq!(fs::read(root.join("figure.png")).unwrap(), [0, 9, 9]);
    assert!(message(dismiss_recovery(run, "apply-x")).contains("Invalid recovery id"));
}

/// ai-03: a rename by letter case only, on a disk that ignores case, keeps the file.
#[test]
fn a_rename_by_case_only_keeps_the_file() {
    let f = review(&[("main.tex", b"text\n"), ("figures/a.txt", b"figure\n")]);
    let (run, root) = (&f.run, &f.run.root);
    if !root.join("MAIN.TEX").exists() {
        return; // the disk tells the two names apart
    }
    fs::rename(
        run.workspace.join("main.tex"),
        run.workspace.join("Main.tex"),
    )
    .unwrap();
    fs::rename(run.workspace.join("figures"), run.workspace.join("Figures")).unwrap();
    capture_proposal(run).unwrap();
    let found = changes(run).unwrap();
    let all: Vec<String> = found.iter().map(|c| c.path.clone()).collect();
    // refusing the pair is fine; losing the file isn't
    let _ = apply_changes(run, &all, &expected(&found), &no_own(), true);
    assert_eq!(
        fs::read_to_string(root.join("main.tex")).unwrap_or_default(),
        "text\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("figures/a.txt")).unwrap_or_default(),
        "figure\n"
    );
}

/// B-012: such a file is listed once, under the project's name, with the agent's text.
#[test]
fn a_file_renamed_by_case_and_changed_is_one_change() {
    let f = review(&[("main.tex", b"text\n"), ("figures/a.txt", b"figure\n")]);
    let (run, root) = (&f.run, &f.run.root);
    if !root.join("MAIN.TEX").exists() {
        return; // the disk tells the two names apart
    }
    fs::remove_file(run.workspace.join("main.tex")).unwrap();
    fs::write(run.workspace.join("Main.tex"), "theirs\n").unwrap();
    fs::rename(run.workspace.join("figures"), run.workspace.join("Figures")).unwrap();
    capture_proposal(run).unwrap();
    let found = changes(run).unwrap();
    let listed: Vec<_> = found.iter().map(|c| (c.path.as_str(), c.kind)).collect();
    assert_eq!(listed, [("main.tex", ChangeKind::Modified)]);
    assert_eq!(found[0].proposed.as_deref(), Some("theirs\n"));
    let chosen = paths(&["main.tex"]);
    let applied = apply_changes(run, &chosen, &expected(&found), &no_own(), true).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("main.tex")).unwrap(),
        "theirs\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("figures/a.txt")).unwrap(),
        "figure\n"
    );
    // settled as the app settles it: the review then holds the file once
    let bytes = applied[0].bytes.as_deref();
    let mut draft = |rel: &str, bytes: Option<&[u8]>| -> Result<()> {
        Ok(fs::write(
            run.workspace.join(rel),
            bytes.unwrap_or_default(),
        )?)
    };
    rebase_change(run, "main.tex", bytes, &mut draft, bytes).unwrap();
    assert_eq!(changes(run).unwrap().len(), 0);
}
