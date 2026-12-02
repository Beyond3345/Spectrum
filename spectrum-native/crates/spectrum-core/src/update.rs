//! Whether a newer Spectrum is out: the update notice (the plan's "Update notifier"), and the verified
//! self-updater on top of it (session 10e: [`manifest`], [`download`], [`macos`], [`windows`]). One fixed address is asked, the release page's `latest` link, with
//! a HEAD request whose redirect isn't followed: its `Location` names the newest release's tag. Nothing
//! about the user, the computer or a project goes with it.
//!
//! 2.8.1 kept each answer, and each failure, for a day, which hid a release published shortly after the
//! day's check. Here a success is kept for [`KEEP`] and a failure only stops asking for [`RETRY`]; a
//! failure never counts as "no update".
//!
//! Once a newer version is known, its signed `latest.json` ([`manifest::manifest_url`]) is fetched for
//! the Update sheet; a release without one, or with a bad signature, offers its release page only.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{json, net};

pub mod download;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod manifest;
#[cfg(test)]
mod serve;
pub mod windows;

/// Spectrum's releases on GitHub.
pub const RELEASES: &str = "https://github.com/Beyond3345/Spectrum/releases";
/// How long a successful answer is kept before the address is asked again.
pub const KEEP: Duration = Duration::from_hours(6);
/// How long after a failed ask the next one is made.
pub const RETRY: Duration = Duration::from_mins(30);
/// How long Home's "Later" hides its banner for (Blueprint 14's 24 h reminder).
pub const LATER: Duration = Duration::from_hours(24);
const ASK_TIMEOUT: Duration = Duration::from_secs(10);

/// The address asked: `releases/latest`.
pub fn latest_url() -> String {
    format!("{RELEASES}/latest")
}

/// Milliseconds since 1970, as the check file keeps times (2.8's `Date.now()`).
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// A semantic version: `3.0.0`, `3.0.0-beta.2` (build metadata after `+` is ignored).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// The pre-release identifiers (`["beta", "2"]`); empty for a release.
    pub pre: Vec<String>,
}

impl Version {
    /// `3.0.0`, `v3.0.0` or `3.0.0-beta.2`; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let text = text.split_once('+').map_or(text, |(core, _)| core);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let mut numbers = core.split('.').map(|n| {
            (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .then(|| n.parse::<u64>().ok())
                .flatten()
        });
        let (major, minor, patch) = (numbers.next()??, numbers.next()??, numbers.next()??);
        if numbers.next().is_some() {
            return None;
        }
        let pre = match pre {
            None => Vec::new(),
            Some(pre) => {
                let ids: Vec<String> = pre.split('.').map(str::to_owned).collect();
                let valid = |id: &String| {
                    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                };
                if !ids.iter().all(valid) {
                    return None;
                }
                ids
            }
        };
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    /// A pre-release (`3.0.0-beta.2`).
    pub fn is_beta(&self) -> bool {
        !self.pre.is_empty()
    }

    /// Whether a copy at `current` should hear of this version: it's later, and a beta only tells betas.
    pub fn notifies(&self, current: &Self) -> bool {
        self > current && (!self.is_beta() || current.is_beta())
    }

    /// This release's page: `…/releases/tag/v3.1.0`.
    pub fn release_page(&self) -> String {
        format!("{RELEASES}/tag/v{self}")
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if self.is_beta() {
            write!(f, "-{}", self.pre.join("."))?;
        }
        Ok(())
    }
}

impl Ord for Version {
    /// Semver precedence: a release beats its pre-releases; pre-release identifiers compare numbers
    /// as numbers, below words, and a longer list wins when the shorter is its start.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        let core =
            (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch));
        if core != Ordering::Equal {
            return core;
        }
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            (false, false) => {}
        }
        for (a, b) in self.pre.iter().zip(&other.pre) {
            let order = match (a.parse::<u64>(), b.parse::<u64>()) {
                (Ok(x), Ok(y)) => x.cmp(&y),
                (Ok(_), Err(_)) => Ordering::Less,
                (Err(_), Ok(_)) => Ordering::Greater,
                (Err(_), Err(_)) => a.cmp(b),
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        self.pre.len().cmp(&other.pre.len())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The version a redirect names: `…/releases/tag/v3.1.0` → 3.1.0.
pub fn tag_version(location: &str) -> Option<Version> {
    let (_, tag) = location.rsplit_once("/releases/tag/")?;
    let tag = tag.split(['?', '#']).next()?.trim_end_matches('/');
    Version::parse(tag)
}

/// Why an ask failed. Display is the user's copy.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    #[error("Spectrum couldn’t reach GitHub. It asks again in half an hour.")]
    Unreachable(String),
    #[error("GitHub’s release page answered oddly ({0}). Spectrum asks again in half an hour.")]
    Answer(u16),
    #[error("GitHub’s release page didn’t name a version. Spectrum asks again in half an hour.")]
    NoTag,
}

impl UpdateError {
    /// The user's copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        use crate::notices::Key as K;
        match self {
            Self::Unreachable(_) => crate::notice_text(K::UpdateUnreachable).to_owned(),
            Self::Answer(status) => crate::notice_fill(K::UpdateAnswer, &[("status", status)]),
            Self::NoTag => crate::notice_text(K::UpdateNoTag).to_owned(),
        }
    }
}

/// `DATA_DIR/update-check.json`: the last successful answer (2.8's `checkedAt` and `version`; 2.8
/// wrote `version: ""` for a failure, which reads as no answer), the last failure, and what the user
/// hid. Unknown keys are dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateCheck {
    /// When the address last answered with a version (ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<u64>,
    /// The newest release's version, as it answered.
    pub version: String,
    /// When an ask last failed (ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_at: Option<u64>,
    /// The version "Not now" hid, everywhere, until a later one comes out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<String>,
    /// The version Home's "Later" hid and when, for [`LATER`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub later_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub later_at: Option<u64>,
}

impl UpdateCheck {
    /// The newest release's version, when an ask has answered.
    pub fn latest(&self) -> Option<Version> {
        Version::parse(&self.version)
    }

    /// Whether the address should be asked at `now`: no answer kept for [`KEEP`], no failure in the last
    /// [`RETRY`]. A time from the future (the clock was moved back) doesn't count.
    pub fn due(&self, now: u64) -> bool {
        let recent =
            |at: Option<u64>, keep: Duration| at.is_some_and(|at| at <= now && now - at < ms(keep));
        let answered = self.latest().is_some() && recent(self.checked_at, KEEP);
        !(answered || recent(self.failed_at, RETRY))
    }

    /// The version to tell a copy at `current` about: newer, not a beta for a release, not hidden.
    pub fn notice(&self, current: &Version) -> Option<Version> {
        self.latest().filter(|v| {
            v.notifies(current) && self.hidden.as_deref() != Some(v.to_string().as_str())
        })
    }

    /// The version Home's banner shows at `now`: the notice, unless "Later" hid it in the last [`LATER`].
    pub fn banner(&self, current: &Version, now: u64) -> Option<Version> {
        let notice = self.notice(current)?;
        let snoozed = self.later_version.as_deref() == Some(notice.to_string().as_str())
            && self
                .later_at
                .is_some_and(|at| at <= now && now - at < ms(LATER));
        (!snoozed).then_some(notice)
    }
}

/// The check file as it is; empty when there's none or it can't be read.
pub fn load_check(file: &Path) -> UpdateCheck {
    let lock = json::lock_for(file);
    let _held = lock.lock();
    json::read_object(file)
        .ok()
        .flatten()
        .map(json::lenient)
        .unwrap_or_default()
}

/// Reads the check file, lets `f` change it and writes it back, one change at a time. Returns what it
/// holds now, even when it couldn't be written (the data folder is read-only).
pub fn update_check(file: &Path, f: impl FnOnce(&mut UpdateCheck)) -> UpdateCheck {
    let lock = json::lock_for(file);
    let _held = lock.lock();
    let mut check: UpdateCheck = json::read_object(file)
        .ok()
        .flatten()
        .map(json::lenient)
        .unwrap_or_default();
    f(&mut check);
    if let Err(err) = json::write_pretty(file, &check) {
        tracing::warn!(%err, "can't keep the update check");
    }
    check
}

/// "Not now": hides `version` everywhere until a later one comes out.
pub fn hide(file: &Path, version: &Version) -> UpdateCheck {
    update_check(file, |c| c.hidden = Some(version.to_string()))
}

/// Home's "Later": hides the banner for `version` for [`LATER`].
pub fn later(file: &Path, version: &Version, now: u64) -> UpdateCheck {
    update_check(file, |c| {
        c.later_version = Some(version.to_string());
        c.later_at = Some(now);
    })
}

/// Asks `url` (normally [`latest_url`]) for the newest release: HEAD, the redirect not followed, no
/// cookies, a plain user agent.
pub async fn ask_latest(url: &str) -> Result<Version, UpdateError> {
    let client = net::http_client()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(ASK_TIMEOUT)
        .user_agent("Spectrum")
        .build()
        .map_err(|e| UpdateError::Unreachable(e.to_string()))?;
    let res = client
        .head(url)
        .send()
        .await
        .map_err(|e| UpdateError::Unreachable(e.to_string()))?;
    if !res.status().is_redirection() {
        return Err(UpdateError::Answer(res.status().as_u16()));
    }
    res.headers()
        .get(reqwest::header::LOCATION)
        .and_then(|l| l.to_str().ok())
        .and_then(tag_version)
        .ok_or(UpdateError::NoTag)
}

/// What a check found: the check file as it is now, and why the ask failed if it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub check: UpdateCheck,
    pub error: Option<UpdateError>,
    /// The address was asked (false: the kept answer was fresh).
    pub asked: bool,
}

/// Asks `url` when the kept answer is due (or always with `force`, for "Check for updates"), keeping
/// the answer in `file`. Run it on Tokio; the file work is small.
pub async fn check(file: &Path, url: &str, now: u64, force: bool) -> Outcome {
    let kept = load_check(file);
    if !force && !kept.due(now) {
        return Outcome {
            check: kept,
            error: None,
            asked: false,
        };
    }
    let answer = ask_latest(url).await;
    let check = update_check(file, |c| match &answer {
        Ok(version) => {
            c.checked_at = Some(now);
            c.version = version.to_string();
            c.failed_at = None;
        }
        Err(_) => c.failed_at = Some(now),
    });
    Outcome {
        check,
        error: answer.err(),
        asked: true,
    }
}

/// The check file in the data folder.
pub fn check_file(paths: &crate::AppPaths) -> std::path::PathBuf {
    paths.data_dir.join("update-check.json")
}

#[cfg(test)]
mod tests;
