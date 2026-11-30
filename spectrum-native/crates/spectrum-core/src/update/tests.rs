use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use super::*;

const HOUR: u64 = 60 * 60 * 1000;
const MIN: u64 = 60 * 1000;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn versions_parse_as_semver() {
    assert_eq!(
        v("3.0.0"),
        Version {
            major: 3,
            minor: 0,
            patch: 0,
            pre: vec![]
        }
    );
    assert_eq!(v("v2.8.1").to_string(), "2.8.1");
    assert_eq!(v("3.0.0-beta.2").pre, ["beta", "2"]);
    assert_eq!(v("3.0.0-beta.2+abc").to_string(), "3.0.0-beta.2");
    for bad in [
        "",
        "3",
        "3.0",
        "3.0.0.1",
        "3.x.0",
        "3.0.0-",
        "3.0.0-beta..1",
        "-1.0.0",
        "3.0.0-bé",
    ] {
        assert_eq!(Version::parse(bad), None, "{bad}");
    }
}

#[test]
fn versions_compare_by_precedence() {
    let order = [
        "2.8.1",
        "2.10.0",
        "3.0.0-alpha",
        "3.0.0-alpha.1",
        "3.0.0-alpha.beta",
        "3.0.0-beta",
        "3.0.0-beta.2",
        "3.0.0-beta.11",
        "3.0.0-rc.1",
        "3.0.0",
        "3.0.1",
    ];
    for pair in order.windows(2) {
        assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
    }
    assert_eq!(
        v("3.0.0").cmp(&v("v3.0.0+build")),
        std::cmp::Ordering::Equal
    );
}

#[test]
fn betas_notify_betas_only() {
    assert!(v("3.0.0").notifies(&v("2.8.1")));
    assert!(v("3.0.0").notifies(&v("3.0.0-beta.4")));
    assert!(v("3.0.0-beta.5").notifies(&v("3.0.0-beta.4")));
    assert!(!v("3.1.0-beta.1").notifies(&v("3.0.0")));
    assert!(!v("3.0.0").notifies(&v("3.0.0")));
    assert!(!v("2.8.1").notifies(&v("3.0.0")));
}

#[test]
fn the_redirect_names_the_tag() {
    let tag = |l| tag_version(l).map(|v| v.to_string());
    assert_eq!(
        tag("https://github.com/Beyond3345/Spectrum/releases/tag/v2.8.1").as_deref(),
        Some("2.8.1")
    );
    assert_eq!(
        tag("/Beyond3345/Spectrum/releases/tag/3.0.0-beta.1/").as_deref(),
        Some("3.0.0-beta.1")
    );
    assert_eq!(tag("https://github.com/Beyond3345/Spectrum/releases"), None);
    assert_eq!(
        tag("https://github.com/Beyond3345/Spectrum/releases/tag/nightly"),
        None
    );
    assert_eq!(
        v("3.1.0").release_page(),
        "https://github.com/Beyond3345/Spectrum/releases/tag/v3.1.0"
    );
}

#[test]
fn a_success_is_kept_six_hours_and_a_failure_half_an_hour() {
    let now = 100 * HOUR;
    assert!(UpdateCheck::default().due(now));
    let ok = |at| UpdateCheck {
        checked_at: Some(at),
        version: "3.0.0".into(),
        ..UpdateCheck::default()
    };
    assert!(!ok(now - 5 * HOUR).due(now), "fresh");
    assert!(ok(now - 6 * HOUR).due(now), "stale");
    assert!(ok(now + HOUR).due(now), "clock moved back");
    let failed = |at| UpdateCheck {
        failed_at: Some(at),
        ..UpdateCheck::default()
    };
    assert!(!failed(now - 29 * MIN).due(now));
    assert!(failed(now - 30 * MIN).due(now));
    assert!(failed(now + MIN).due(now), "clock moved back");
    // 2.8 wrote a failure as an answer with no version, kept for a day: it's no answer here
    let old = UpdateCheck {
        checked_at: Some(now - MIN),
        version: String::new(),
        ..UpdateCheck::default()
    };
    assert!(old.due(now));
    assert_eq!(old.latest(), None);
}

#[test]
fn hidden_and_later_versions() {
    let now = 100 * HOUR;
    let current = v("3.0.0");
    let mut check = UpdateCheck {
        checked_at: Some(now),
        version: "3.1.0".into(),
        ..UpdateCheck::default()
    };
    assert_eq!(check.notice(&current), Some(v("3.1.0")));
    check.later_version = Some("3.1.0".into());
    check.later_at = Some(now - HOUR);
    assert_eq!(check.banner(&current, now), None, "Later hides the banner");
    assert_eq!(check.notice(&current), Some(v("3.1.0")), "but not the pill");
    assert_eq!(
        check.banner(&current, now + 24 * HOUR),
        Some(v("3.1.0")),
        "for a day"
    );
    check.hidden = Some("3.1.0".into());
    assert_eq!(check.notice(&current), None);
    check.version = "3.2.0".into();
    assert_eq!(
        check.notice(&current),
        Some(v("3.2.0")),
        "a later version shows again"
    );
    assert_eq!(check.banner(&current, now), Some(v("3.2.0")));
}

/// A stand-in for GitHub: answers every request with `status` and `location`, recording each
/// request's head.
fn github(status: u16, location: &str) -> (String, Arc<Mutex<Vec<String>>>) {
    let heads = Arc::new(Mutex::new(Vec::new()));
    let seen = heads.clone();
    let location = location.to_owned();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            seen.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&head).into_owned());
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
        }
    });
    (format!("http://127.0.0.1:{port}"), heads)
}

fn run<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}

#[test]
fn asks_with_a_head_request_and_keeps_the_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("update-check.json");
    let (base, heads) = github(
        302,
        "https://github.com/Beyond3345/Spectrum/releases/tag/v3.1.0",
    );
    let url = format!("{base}/Beyond3345/Spectrum/releases/latest");
    let now = 100 * HOUR;

    let first = run(check(&file, &url, now, false));
    assert!(first.asked);
    assert_eq!(first.error, None);
    assert_eq!(first.check.latest(), Some(v("3.1.0")));
    {
        let heads = heads.lock().unwrap();
        assert_eq!(heads.len(), 1, "the redirect isn't followed");
        assert!(
            heads[0].starts_with("HEAD /Beyond3345/Spectrum/releases/latest "),
            "{}",
            heads[0]
        );
        let lower = heads[0].to_ascii_lowercase();
        assert!(!lower.contains("cookie") && !lower.contains("authorization"));
        assert!(lower.contains("user-agent: spectrum\r\n"));
    }
    // kept: the next start within six hours doesn't ask
    let second = run(check(&file, &url, now + 5 * HOUR, false));
    assert!(!second.asked);
    assert_eq!(second.check.latest(), Some(v("3.1.0")));
    assert_eq!(heads.lock().unwrap().len(), 1);
    // after six hours it does; "Check for updates" always does
    assert!(run(check(&file, &url, now + 6 * HOUR, false)).asked);
    assert!(run(check(&file, &url, now + 6 * HOUR, true)).asked);
    assert_eq!(heads.lock().unwrap().len(), 3);
}

#[test]
fn a_failure_is_retried_and_never_reads_as_no_update() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("update-check.json");
    let now = 100 * HOUR;
    // an earlier answer, then GitHub can't be reached
    update_check(&file, |c| {
        c.checked_at = Some(now - 7 * HOUR);
        c.version = "3.1.0".into();
    });
    let dead = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://127.0.0.1:{}/latest", l.local_addr().unwrap().port())
    };
    let failed = run(check(&file, &dead, now, false));
    assert!(matches!(failed.error, Some(UpdateError::Unreachable(_))));
    assert_eq!(
        failed.check.latest(),
        Some(v("3.1.0")),
        "the last answer still stands"
    );
    assert_eq!(failed.check.failed_at, Some(now));
    assert!(!run(check(&file, &dead, now + 29 * MIN, false)).asked);
    assert!(run(check(&file, &dead, now + 30 * MIN, false)).asked);

    // a page that doesn't redirect, or names no tag, is a failure too
    let (ok_page, _) = github(200, "");
    assert_eq!(
        run(ask_latest(&ok_page)).err(),
        Some(UpdateError::Answer(200))
    );
    let (no_tag, _) = github(302, "https://github.com/Beyond3345/Spectrum/releases");
    assert_eq!(run(ask_latest(&no_tag)).err(), Some(UpdateError::NoTag));
}

#[test]
fn hiding_survives_a_check() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("update-check.json");
    let (base, _) = github(302, "/releases/tag/v3.1.0");
    hide(&file, &v("3.1.0"));
    later(&file, &v("3.1.0"), 5);
    let out = run(check(&file, &base, 100 * HOUR, true));
    assert_eq!(out.check.hidden.as_deref(), Some("3.1.0"));
    assert_eq!(out.check.later_at, Some(5));
    assert_eq!(out.check.notice(&v("3.0.0")), None);
    assert_eq!(load_check(&file), out.check);
}
