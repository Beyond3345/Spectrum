//! Confinement on this Mac (2.8's `agent-sandbox.test.js`): what a confined program can and cannot reach.
//! Skipped where `sandbox-exec` can't confine (inside another sandbox), and off macOS.
#![cfg(target_os = "macos")]
#![allow(
    clippy::unwrap_used,
    clippy::format_push_string,
    clippy::too_many_lines
)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectrum_ai::network::GateOptions;
use spectrum_ai::sandbox::{
    AgentChild, FileHelper, FileOp, SandboxError, SpawnOptions, agent_file, spawn_agent_process,
};
use tokio::io::AsyncReadExt;

const TOOLS: &str = env!("CARGO_BIN_EXE_spectrum-tools");

/// Whether this process can confine what it starts; says so when it can't.
fn confines() -> bool {
    let able = std::process::Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)", "/usr/bin/true"])
        .status()
        .is_ok_and(|s| s.success());
    if !able {
        eprintln!("skipped: sandbox-exec can't confine here (already inside a sandbox)");
    }
    able
}

struct Place {
    _dir: tempfile::TempDir,
    root: PathBuf,
    workspace: PathBuf,
    home: PathBuf,
}

fn place() -> Place {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (workspace, home) = (root.join("work"), root.join("home"));
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::create_dir_all(home.join("tmp")).unwrap();
    Place {
        _dir: dir,
        root,
        workspace,
        home,
    }
}

fn sh(place: &Place, script: &str) -> SpawnOptions {
    SpawnOptions {
        command: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        workspace: place.workspace.clone(),
        home: place.home.clone(),
        ..SpawnOptions::default()
    }
}

/// Runs to the end: (exit code, stdout, stderr).
async fn finish(mut child: AgentChild) -> (Option<i32>, String, String) {
    drop(child.stdin.take());
    let (mut out, mut err) = (String::new(), String::new());
    let (mut stdout, mut stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let _ = tokio::join!(
        stdout.read_to_string(&mut out),
        stderr.read_to_string(&mut err)
    );
    let code = tokio::time::timeout(Duration::from_secs(20), child.wait())
        .await
        .unwrap();
    (code, out, err)
}

async fn run(options: SpawnOptions) -> (Option<i32>, String, String) {
    finish(spawn_agent_process(options).await.unwrap()).await
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", pid])
        .output()
        .is_ok_and(|o| o.status.success())
}

async fn gone(pid: &str) -> bool {
    for _ in 0..100 {
        if !alive(pid) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[tokio::test(flavor = "multi_thread")]
async fn a_confined_program_reaches_its_workspace_and_home_and_nothing_secret_or_outside() {
    if !confines() {
        return;
    }
    let p = place();
    let outside = p.root.join("private.txt");
    std::fs::write(&outside, "personal").unwrap();
    std::os::unix::fs::symlink(&outside, p.workspace.join("escape.txt")).unwrap();
    // what a project may hold that no agent reads: git's and Spectrum's folders, Claude's settings, secrets
    for dir in [".git", ".spectrum", ".claude", "sub/.git", "sub"] {
        std::fs::create_dir_all(p.workspace.join(dir)).unwrap();
    }
    let secrets = [
        ".git/config",
        ".spectrum/project.json",
        ".claude/settings.json",
        "sub/.git/HEAD",
        ".env",
        ".env.local",
        "id_rsa",
        "sub/ID_ED25519",
        ".netrc",
        ".npmrc",
        "cert.p12",
        "Store.JKS",
        "secret.KEY",
        "server.pem",
    ];
    for name in secrets {
        std::fs::write(p.workspace.join(name), "SECRET").unwrap();
    }
    std::fs::write(p.workspace.join("main.tex"), "hello").unwrap();
    std::fs::write(p.workspace.join("id_rsa.pub"), "a public key is no secret").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let mut script =
        String::from("cat main.tex id_rsa.pub >/dev/null || echo 'LOST its own files'\n");
    script.push_str("echo yes > allowed.txt || echo 'LOST writing'\necho t > \"$TMPDIR/t\" || echo 'LOST its temp folder'\n");
    for name in
        secrets
            .iter()
            .copied()
            .chain(["escape.txt", outside.to_str().unwrap(), "../private.txt"])
    {
        script.push_str(&format!(
            "cat '{name}' 2>/dev/null && echo 'LEAK read {name}'\n"
        ));
        script.push_str(&format!(
            "(echo changed > '{name}') 2>/dev/null && echo 'LEAK wrote {name}'\n"
        ));
    }
    for name in [
        ".ENV",
        ".GIT",
        ".Spectrum",
        "new.key",
        ".Claude",
        "sub/.env.production",
    ] {
        script.push_str(&format!(
            "(echo secret > '{name}') 2>/dev/null && echo 'LEAK made {name}'\n"
        ));
    }
    script.push_str("mkdir -p deep/.claude 2>/dev/null && echo 'LEAK made deep/.claude'\n");
    script.push_str("ls .git >/dev/null 2>&1 && echo 'LEAK listed .git'\n");
    // what it starts is confined with it
    script.push_str(&format!(
        "/bin/sh -c 'cat \"$1\"' x '{}' 2>/dev/null && echo 'LEAK through a child'\n",
        outside.display()
    ));
    // a service on this computer
    script.push_str(&format!(
        "/usr/bin/nc -z -w 2 127.0.0.1 {port} 2>/dev/null && echo 'LEAK reached a local port'\n"
    ));
    script.push_str("echo finished\n");
    let (code, out, err) = run(sh(&p, &script)).await;
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("finished"), "{out}\n{err}");
    assert!(
        !out.contains("LEAK") && !out.contains("LOST") && !out.contains("SECRET"),
        "{out}"
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "personal");
    assert_eq!(
        std::fs::read_to_string(p.workspace.join("allowed.txt")).unwrap(),
        "yes\n"
    );
    assert_eq!(
        std::fs::read_to_string(p.workspace.join(".git/config")).unwrap(),
        "SECRET"
    );
    assert!(!p.workspace.join("deep/.claude").exists());

    // the project itself, for an agent working on a copy of it
    let project = p.root.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("main.tex"), "the user's own").unwrap();
    let script = format!(
        "cat '{}' && echo LEAK; echo finished",
        project.join("main.tex").display()
    );
    let (_, out, _) = run(SpawnOptions {
        runtime_paths: vec![p.root.clone()],
        forbidden_roots: vec![project.clone()],
        ..sh(&p, &script)
    })
    .await;
    assert!(out.contains("finished") && !out.contains("LEAK"), "{out}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_is_found_inside_the_approved_runtime_folders_only() {
    if !confines() {
        return;
    }
    let p = place();
    let external = p.root.join("command");
    std::fs::write(&external, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(
        &external,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let options = |command: &Path| SpawnOptions {
        command: command.to_string_lossy().into_owned(),
        runtime_executable: Some("/bin/sh".into()),
        workspace: p.workspace.clone(),
        home: p.home.clone(),
        ..SpawnOptions::default()
    };
    let err = spawn_agent_process(options(&external)).await.unwrap_err();
    assert!(matches!(err, SandboxError::OutsideRuntime), "{err}");
    let err = spawn_agent_process(options(Path::new("no-such-program-here")))
        .await
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("“no-such-program-here” was not found"),
        "{err}"
    );
    // a home folder or the system's root is never a runtime folder
    for broad in [
        PathBuf::from("/"),
        PathBuf::from("/Users"),
        PathBuf::from(std::env::var_os("HOME").unwrap()),
    ] {
        let err = spawn_agent_process(SpawnOptions {
            runtime_paths: vec![broad],
            ..sh(&p, "true")
        })
        .await
        .unwrap_err();
        assert!(matches!(err, SandboxError::BroadRuntime), "{err}");
    }
    // with its folder approved it runs, and reads that folder
    let (code, _, err) = run(SpawnOptions {
        runtime_paths: vec![p.root.clone()],
        ..options(&external)
    })
    .await;
    assert_eq!(code, Some(0), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_isolated_program_and_what_it_started_end_with_it_and_when_it_is_dropped_or_killed() {
    if !confines() {
        return;
    }
    let p = place();
    let pids = p.workspace.join("pids");
    let read_pids = || std::fs::read_to_string(&pids).unwrap_or_default();
    let started = || async {
        for _ in 0..200 {
            if read_pids().split_whitespace().count() == 2 {
                return read_pids()
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the program never started");
    };
    // a program that starts a helper of its own and never ends
    let forever = "/bin/sleep 300 & echo $$ $! > pids; wait";
    for how in ["drop", "kill"] {
        let _ = std::fs::remove_file(&pids);
        let mut child = spawn_agent_process(sh(&p, forever)).await.unwrap();
        let both = started().await;
        assert!(alive(&both[0]) && alive(&both[1]));
        if how == "kill" {
            // asked politely first: both end well inside the time they are given before being killed
            let asked = std::time::Instant::now();
            child.kill();
            tokio::time::timeout(Duration::from_secs(10), child.wait())
                .await
                .unwrap();
            assert!(asked.elapsed() < Duration::from_millis(1200));
        } else {
            drop(child);
        }
        assert!(gone(&both[0]).await, "the program ends ({how})");
        assert!(gone(&both[1]).await, "and so does what it started ({how})");
    }
    // a helper that left the program's group (a server started detached), and one that ignores a polite end
    let detached = "/usr/bin/perl -MPOSIX -e 'my $p = fork; if ($p == 0) { setsid(); $SIG{TERM} = \"IGNORE\"; sleep 300; exit } open(F, \">pids\"); print F \"$$ $p\\n\"; close F; sleep 300'";
    for how in ["drop", "kill"] {
        let _ = std::fs::remove_file(&pids);
        let mut child = spawn_agent_process(sh(&p, detached)).await.unwrap();
        let both = started().await;
        assert!(alive(&both[0]) && alive(&both[1]));
        if how == "kill" {
            child.kill();
            tokio::time::timeout(Duration::from_secs(10), child.wait())
                .await
                .unwrap();
        } else {
            drop(child);
        }
        let ended = gone(&both[1]).await;
        if !ended {
            let _ = std::process::Command::new("/bin/kill")
                .args(["-KILL", &both[1]])
                .status();
        }
        assert!(gone(&both[0]).await, "the program ends ({how})");
        assert!(ended, "and so does what it started detached ({how})");
    }
    // one that exits by itself while something it started runs on
    let _ = std::fs::remove_file(&pids);
    let mut child = spawn_agent_process(sh(&p, "/bin/sleep 300 & echo $$ $! > pids; exit 0"))
        .await
        .unwrap();
    let both = started().await;
    assert_eq!(child.wait().await, Some(0));
    assert!(gone(&both[1]).await, "its helper goes with it");
}

#[tokio::test(flavor = "multi_thread")]
async fn held_to_a_list_a_program_reaches_the_gate_and_nothing_else_of_the_network() {
    if !confines() {
        return;
    }
    let p = place();
    let refused = Arc::new(Mutex::new(Vec::new()));
    let seen = refused.clone();
    let gate = GateOptions {
        hosts: Some(Arc::new(|| vec!["api.example.com".to_owned()])),
        on_refused: Some(Arc::new(move |host| {
            seen.lock().unwrap().push(host.to_owned());
        })),
        proxy: None,
    };
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let other_port = other.local_addr().unwrap().port();
    // curl honours the proxy variables Spectrum gives: a host off the list is refused by the gate (403), plain
    // HTTP too; the gate's own port is reachable, another port of this computer is not, nor a public address
    let script = format!(
        "/usr/bin/curl -s -m 10 -o /dev/null -w 'https=%{{http_connect}} ' https://evil.example.net/\n\
         /usr/bin/curl -s -m 10 -o /dev/null -w 'http=%{{http_code}} ' http://api.example.com/\n\
         /usr/bin/nc -z -w 2 127.0.0.1 {other_port} 2>/dev/null && echo 'LEAK local port'\n\
         /usr/bin/curl -s -m 5 --noproxy '*' -o /dev/null https://1.1.1.1/ && echo 'LEAK direct'\n\
         echo \"proxy=$HTTPS_PROXY\"\n"
    );
    let mut child = spawn_agent_process(SpawnOptions {
        gate: Some(gate),
        ..sh(&p, &script)
    })
    .await
    .unwrap();
    let port = child
        .gate_env()
        .into_iter()
        .find(|(k, _)| k == "HTTPS_PROXY")
        .unwrap()
        .1;
    drop(child.stdin.take());
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .await
        .unwrap();
    child.wait().await;
    assert!(out.contains("https=403"), "{out}");
    assert!(out.contains("http=403"), "{out}");
    assert!(!out.contains("LEAK"), "{out}");
    assert!(out.contains(&format!("proxy={port}")), "{out}");
    assert_eq!(*refused.lock().unwrap(), ["evil.example.net"]);
    assert!(child.gate_asked().unwrap() >= 2);

    // a program with no network gets no gate and reaches nothing
    let offline = SpawnOptions {
        offline: true,
        gate: Some(GateOptions::default()),
        ..sh(
            &p,
            "/usr/bin/curl -s -m 5 -o /dev/null https://example.com/ && echo LEAK; echo \"proxy=[$HTTPS_PROXY]\"",
        )
    };
    let (_, out, _) = run(offline).await;
    assert!(out.contains("proxy=[]") && !out.contains("LEAK"), "{out}");
}

/// ai-04: with the local-port switch on, a program reaches its own gate and any port of this computer, but
/// never another gate Spectrum has open (it would leave through that gate's wider list).
#[tokio::test(flavor = "multi_thread")]
async fn with_local_ports_on_a_program_never_reaches_another_gate_of_spectrums() {
    if !confines() {
        return;
    }
    let p = place();
    let wider = spectrum_ai::network::open_gate(GateOptions::default())
        .await
        .unwrap();
    let plain = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let script = format!(
        "/usr/bin/nc -z -w 2 127.0.0.1 {} 2>/dev/null && echo 'LEAK another gate'\n\
         /usr/bin/nc -z -w 2 127.0.0.1 {} 2>/dev/null && echo 'local=ok'\n\
         /usr/bin/curl -s -m 10 -o /dev/null -w 'gate=%{{http_code}}' http://evil.example.net/\n",
        wider.port(),
        plain.local_addr().unwrap().port()
    );
    let (_, out, _) = run(SpawnOptions {
        gate: Some(GateOptions {
            hosts: Some(Arc::new(|| vec!["api.example.com".to_owned()])),
            ..GateOptions::default()
        }),
        loopback: true,
        ..sh(&p, &script)
    })
    .await;
    assert!(
        out.contains("local=ok") && out.contains("gate=403"),
        "{out}"
    );
    assert!(!out.contains("LEAK"), "{out}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_file_helper_reads_and_writes_the_agents_copy_from_inside_its_isolation() {
    if !confines() {
        return;
    }
    let p = place();
    let outside = p.root.join("private.txt");
    std::fs::write(&outside, "personal").unwrap();
    let helper = FileHelper {
        tools: TOOLS.into(),
        session: SpawnOptions {
            workspace: p.workspace.clone(),
            home: p.home.clone(),
            ..SpawnOptions::default()
        },
    };
    let file = p.workspace.join("sub/new.tex");
    agent_file(&helper, FileOp::Write, &file, b"written\n")
        .await
        .unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"written\n");
    assert_eq!(
        agent_file(&helper, FileOp::Read, &file, b"").await.unwrap(),
        b"written\n"
    );
    agent_file(&helper, FileOp::Delete, &file, b"")
        .await
        .unwrap();
    assert!(!file.exists());
    agent_file(&helper, FileOp::Delete, &file, b"")
        .await
        .unwrap();

    // a link the agent left where a checked path was leads nowhere: isolation refuses what the link reaches
    std::os::unix::fs::symlink(&outside, p.workspace.join("link.tex")).unwrap();
    std::os::unix::fs::symlink(&p.root, p.workspace.join("up")).unwrap();
    assert!(
        agent_file(&helper, FileOp::Read, &p.workspace.join("link.tex"), b"")
            .await
            .is_err()
    );
    assert!(
        agent_file(
            &helper,
            FileOp::Write,
            &p.workspace.join("up/private.txt"),
            b"changed"
        )
        .await
        .is_err()
    );
    assert!(
        agent_file(&helper, FileOp::Read, &outside, b"")
            .await
            .is_err()
    );
    assert_eq!(std::fs::read(&outside).unwrap(), b"personal");
    // nor a secret name, nor what is not text or too long to hand an agent
    assert!(
        agent_file(&helper, FileOp::Write, &p.workspace.join(".env"), b"KEY=1")
            .await
            .is_err()
    );
    std::fs::write(p.workspace.join("binary.bin"), [1, 0, 2]).unwrap();
    let err = agent_file(&helper, FileOp::Read, &p.workspace.join("binary.bin"), b"")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not text"), "{err}");
    std::fs::write(p.workspace.join("long.txt"), vec![b'a'; 1024 * 1024 + 1]).unwrap();
    let err = agent_file(&helper, FileOp::Read, &p.workspace.join("long.txt"), b"")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("exceeds 1 MB"), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_acp_agent_asks_of_spectrum_runs_inside_the_sessions_isolation() {
    use serde_json::json;
    use spectrum_ai::acp::{AcpClient, AcpEvent, SessionClient};
    if !confines() {
        return;
    }
    let p = place();
    let outside = p.root.join("private.txt");
    std::fs::write(&outside, "personal").unwrap();
    std::fs::write(p.workspace.join("main.tex"), "one\ntwo\n").unwrap();
    let session = SpawnOptions {
        workspace: p.workspace.clone(),
        home: p.home.clone(),
        ..SpawnOptions::default()
    };
    let helper = FileHelper {
        tools: TOOLS.into(),
        session: session.clone(),
    };
    let (tx, mut events) = tokio::sync::mpsc::unbounded_channel();
    let client = SessionClient::new(p.workspace.clone(), Arc::new(helper), session, tx);
    let path = |rel: &str| p.workspace.join(rel).to_string_lossy().into_owned();
    let ask = |method: &str, params: serde_json::Value| client.request(method.to_owned(), params);

    // files: read and written by the helper inside isolation
    let read = ask(
        "fs/read_text_file",
        json!({ "path": path("main.tex"), "line": 2 }),
    )
    .await
    .unwrap();
    assert_eq!(read["content"], "two\n");
    ask(
        "fs/write_text_file",
        json!({ "path": path("sub/new.tex"), "content": "new" }),
    )
    .await
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(p.workspace.join("sub/new.tex")).unwrap(),
        "new"
    );
    for bad in [
        json!({ "path": "main.tex" }),
        json!({ "path": outside }),
        json!({ "path": path(".git/config") }),
    ] {
        assert!(ask("fs/read_text_file", bad).await.is_err());
    }

    // a terminal: the program runs confined, its output is kept, and it can be ended
    let script = format!(
        "echo started; cat '{}' 2>/dev/null && echo LEAK; echo \"home=$HOME extra=$EXTRA path=[$DYLD_X]\"",
        outside.display()
    );
    let env = json!([{ "name": "EXTRA", "value": "yes" }, { "name": "DYLD_X", "value": "no" }, { "name": "HOME", "value": "/" }]);
    let made = ask(
        "terminal/create",
        json!({ "command": "/bin/sh", "args": ["-c", script], "env": env }),
    )
    .await
    .unwrap();
    let id = made["terminalId"].clone();
    assert!(
        matches!(events.recv().await, Some(AcpEvent::Terminal { command, .. }) if command == "/bin/sh")
    );
    let exit = ask("terminal/wait_for_exit", json!({ "terminalId": id }))
        .await
        .unwrap();
    assert_eq!(exit["exitCode"], 0);
    let out = ask("terminal/output", json!({ "terminalId": id }))
        .await
        .unwrap();
    let text = out["output"].as_str().unwrap();
    assert!(text.contains("started") && !text.contains("LEAK"), "{text}");
    assert!(
        text.contains(&format!("home={} extra=yes path=[]", p.home.display())),
        "{text}"
    );
    assert_eq!(out["truncated"], false);
    assert_eq!(out["exitStatus"]["exitCode"], 0);

    let forever = ask(
        "terminal/create",
        json!({ "command": "/bin/sleep", "args": ["300"] }),
    )
    .await
    .unwrap();
    ask(
        "terminal/kill",
        json!({ "terminalId": forever["terminalId"] }),
    )
    .await
    .unwrap();
    let wait = ask(
        "terminal/wait_for_exit",
        json!({ "terminalId": forever["terminalId"] }),
    );
    let ended = tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .unwrap()
        .unwrap();
    assert!(ended["exitCode"].is_null(), "{ended}");
    ask("terminal/release", json!({ "terminalId": id }))
        .await
        .unwrap();
    assert!(
        ask("terminal/output", json!({ "terminalId": id }))
            .await
            .is_err()
    );
}
