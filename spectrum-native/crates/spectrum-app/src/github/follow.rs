//! Settings that follow the user (2.8's `settings.ts` follow and `presenceService.js`): each computer
//! writes its own `settings/<machine id>.json` in the settings repository, never a key, a path or the
//! window's look, and takes in the newest file another computer wrote, except the settings changed here
//! since this computer last shared or took some in. The repository itself (personas and skills one file
//! each, commits, the merge) is spectrum-git's `SettingsRepo`. `DATA_DIR/settings-follow.json` keeps when
//! this computer last shared or took settings in and what they were, as 2.8 kept it in the window's
//! storage (read from there the first time).
// ponytail: newest by each computer's clock, as 2.8, which is fine while both keep the right time

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use spectrum_core::AppPaths;
use spectrum_core::folders::ProjectFolders;
use spectrum_core::keystore::{KeyStore, SystemSecretStore};
use spectrum_core::settings::{AppSettings, load_app_settings, update_app_settings};
use spectrum_git::github::{GitHub, GitHubAuth};
use spectrum_git::{GitError, Machine, SettingsRepo, read_computer, system_names};

type Settings = Map<String, Value>;

/// What goes to the user's other computers (2.8's `SHARED_KEYS`, less the personas, which the repository
/// keeps one file each). Never a key, nor the providers, endpoints and models that go with the keys, a
/// path, the window's see-through look, an editor font or compiler only one computer may have, or the
/// switch itself.
pub const SHARED_KEYS: [&str; 42] = [
    "theme",
    "accent",
    "colourStyle",
    "logos",
    "accentCustom",
    "pdfPageLight",
    "pdfPageDark",
    "editorThemeLight",
    "editorThemeDark",
    "editorColours",
    "editorFontSize",
    "editorKeymap",
    "autoInsertCite",
    "continueLists",
    "todoPlacement",
    "closeMaths",
    "mathPreview",
    "snippets",
    "shortcuts",
    "spellCheck",
    "grammarStyle",
    "oxfordComma",
    "languages",
    "englishGrammar",
    "syncDoubleClick",
    "syncHighlightColour",
    "syncHighlightCustom",
    "syncHighlightSeconds",
    "projectFolders",
    "tagColours",
    "defaultInstructions",
    "composerMixSets",
    "composerStylesOff",
    "composerMoments",
    "composerMohrShear",
    "composerVectorNotation",
    "composerSiUnits",
    "composerDiagrams",
    "composerGrid",
    "composerGridEvery",
    "composerDark",
    "composerMinimap",
];

/// What settings.ts already leaves out, checked again before anything leaves this computer. 2.8's check
/// took `editorKeymap` for a key, so the keymap never followed; here it does.
fn secret(key: &str) -> bool {
    let k = key.to_lowercase().replace("keymap", "");
    ["key", "token", "secret", "password", "saved", "path"]
        .iter()
        .any(|word| k.contains(word))
        || k.ends_with("dir")
}

fn value<'a>(settings: &'a Settings, key: &str) -> &'a Value {
    settings.get(key).unwrap_or(&Value::Null)
}

/// The shared settings of `settings` (those it has).
pub fn shared_part(settings: &Settings) -> Settings {
    SHARED_KEYS
        .iter()
        .filter(|k| !value(settings, k).is_null())
        .map(|k| ((*k).to_owned(), settings[*k].clone()))
        .collect()
}

/// `settings` with another computer's shared ones in; the rest stay as they are.
pub fn with_shared(settings: &Settings, shared: &Settings) -> Settings {
    let mut out = settings.clone();
    for key in SHARED_KEYS {
        if let Some(v) = shared.get(key) {
            out.insert(key.to_owned(), v.clone());
        }
    }
    out
}

/// `part`'s shared settings as this build stores them (2.8's `withShared` parsed them too): 2.8 writes 17
/// where this build writes 17.0, so the same setting compares equal whichever version wrote it.
fn as_stored(part: &Settings, settings: &Settings) -> Settings {
    let stored = AppSettings::from_value(Value::Object(with_shared(settings, part)))
        .map(|parsed| as_map(&parsed))
        .unwrap_or_default();
    SHARED_KEYS
        .iter()
        .filter_map(|k| Some(((*k).to_owned(), stored.get(*k).or(part.get(*k))?.clone())))
        .filter(|(k, _)| part.contains_key(k))
        .collect()
}

/// Another computer's newer shared settings taken in, except the ones changed here since this computer
/// last shared or took some in (`before`: what they were then; `None`: never, so every one counts as
/// changed here).
fn take_in_shared(settings: &Settings, theirs: &Settings, before: Option<&Settings>) -> Settings {
    let none = Settings::new();
    let before = before.unwrap_or(&none);
    let mut kept: Settings = SHARED_KEYS
        .iter()
        .filter(|k| value(settings, k) != value(before, k))
        .map(|k| ((*k).to_owned(), value(settings, k).clone()))
        .collect();
    // a folder tree this computer never shared joins theirs rather than replacing it, else whichever
    // computer shares next would empty the other's
    if !before.contains_key("projectFolders") && theirs.contains_key("projectFolders") {
        let mut joined = ProjectFolders::clean(value(theirs, "projectFolders"));
        let mine = ProjectFolders::clean(value(settings, "projectFolders"));
        for folder in mine.folders {
            if !joined.folders.iter().any(|f| f.id == folder.id) {
                joined.folders.push(folder);
            }
        }
        for (project, folder) in mine.placement {
            joined.placement.entry(project).or_insert(folder);
        }
        kept.insert("projectFolders".into(), joined.to_value());
    }
    // the user's own text: an empty box here that was never shared doesn't empty theirs
    if !before.contains_key("defaultInstructions")
        && value(settings, "defaultInstructions")
            .as_str()
            .is_none_or(str::is_empty)
    {
        kept.remove("defaultInstructions");
    }
    with_shared(&with_shared(settings, theirs), &kept)
}

/// `part` less the keys still at their default that neither what counts as shared nor `theirs` has: a
/// computer that never shared them doesn't send an empty box over the others'.
fn own_shared(
    part: &Settings,
    sent: Option<&Settings>,
    theirs: &Settings,
    defaults: &Settings,
) -> Settings {
    let mut kept = part.clone();
    for key in ["defaultInstructions", "languages"] {
        if !sent.is_some_and(|s| s.contains_key(key))
            && !theirs.contains_key(key)
            && value(part, key) == value(defaults, key)
        {
            kept.remove(key);
        }
    }
    kept
}

/// The newest settings another computer shared.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    pub updated_at: String,
    pub settings: Settings,
}

/// What one follow decided.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub settings: Settings,
    /// When this computer last shared or took settings in.
    pub at: String,
    /// What counted as shared then.
    pub sent: Option<Settings>,
    /// What to share now, if anything.
    pub share: Option<Settings>,
}

/// One follow, without storage or requests (2.8's `followStep`): `settings` with the newest file another
/// computer shared taken in when it is newer than `at`, and what to share. `theirs_first`: just turned on
/// or a first sign-in, so the other computers' settings win over this one's.
pub fn follow_step(
    settings: &Settings,
    latest: Option<&Shared>,
    at: &str,
    sent: Option<&Settings>,
    theirs_first: bool,
    defaults: &Settings,
) -> Step {
    let (mut settings, mut at, mut sent) = (settings.clone(), at.to_owned(), sent.cloned());
    if let Some(latest) = latest.filter(|l| l.updated_at.as_str() > at.as_str()) {
        // theirs first: only the folder tree counts as never shared, so it joins theirs
        let first = theirs_first.then(|| {
            let mut all = shared_part(&settings);
            all.remove("projectFolders");
            all
        });
        let before = if theirs_first {
            first.as_ref()
        } else {
            sent.as_ref()
        };
        settings = take_in_shared(&settings, &latest.settings, before);
        at.clone_from(&latest.updated_at);
        sent = Some(own_shared(
            &shared_part(&with_shared(&settings, &latest.settings)),
            sent.as_ref(),
            &latest.settings,
            defaults,
        ));
    }
    let mine = own_shared(
        &shared_part(&settings),
        sent.as_ref(),
        &Settings::new(),
        defaults,
    );
    let share = (Some(&mine) != sent.as_ref()).then_some(mine);
    Step {
        settings,
        at,
        sent,
        share,
    }
}

// ----- storage -----

fn read_json(file: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn state_file(paths: &AppPaths) -> PathBuf {
    paths.data_dir.join("settings-follow.json")
}

/// When this computer last shared or took settings in and what they were; the first time, as 2.8's
/// window kept it (`spectrum-settings-sync`, its `sent` a JSON string).
fn read_state(paths: &AppPaths) -> (String, Option<Settings>) {
    let own = read_json(&state_file(paths));
    let legacy = || {
        let stored = read_json(&paths.legacy_storage_file())?;
        let text = stored.get("spectrum-settings-sync")?.as_str()?.to_owned();
        let mut state: Value = serde_json::from_str(&text).ok()?;
        if let Some(sent) = state["sent"].as_str().map(str::to_owned) {
            state["sent"] = serde_json::from_str(&sent).unwrap_or(Value::Null);
        }
        Some(state)
    };
    let state = own.or_else(legacy).unwrap_or(Value::Null);
    (
        state["at"].as_str().unwrap_or_default().to_owned(),
        state["sent"].as_object().cloned(),
    )
}

fn write_state(paths: &AppPaths, at: &str, sent: Option<&Settings>) -> Result<(), GitError> {
    let state = json!({ "at": at, "sent": sent });
    spectrum_core::write_atomic(
        &state_file(paths),
        &serde_json::to_vec_pretty(&state).unwrap_or_default(),
    )?;
    Ok(())
}

fn settings_dir(paths: &AppPaths) -> PathBuf {
    paths.data_dir.join("settings-repo").join("settings")
}

/// The newest settings another computer shared, or `None`.
pub fn latest_shared(dir: &Path, own: &str) -> Option<Shared> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".json").is_some_and(|id| id != own)
        })
        .filter_map(|e| {
            let data = read_json(&e.path())?;
            Some(Shared {
                updated_at: data["updatedAt"].as_str()?.to_owned(),
                settings: data["settings"].as_object()?.clone(),
            })
        })
        .max_by(|a, b| a.updated_at.cmp(&b.updated_at))
}

/// This computer's settings for the others, in its own file; returns when they were shared.
pub fn share(dir: &Path, machine: &Machine, settings: &Settings) -> Result<String, GitError> {
    let updated_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let kept: Settings = settings
        .iter()
        .filter(|(key, _)| !secret(key))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let file = json!({
        "updatedAt": updated_at,
        "machineName": machine.name,
        "systemNames": system_names(),
        "settings": kept,
    });
    fs::create_dir_all(dir)
        .map_err(|e| GitError::Refused(format!("Couldn’t share this computer’s settings: {e}")))?;
    spectrum_core::write_atomic(
        &dir.join(format!("{}.json", machine.id)),
        &serde_json::to_vec_pretty(&file).unwrap_or_default(),
    )?;
    Ok(updated_at)
}

fn as_map(settings: &AppSettings) -> Settings {
    match serde_json::to_value(settings) {
        Ok(Value::Object(map)) => map,
        _ => Settings::new(),
    }
}

/// The follow on this computer's files, once the repository is up to date: takes the newest shared
/// settings in, shares this computer's when they differ, and returns the settings when they changed.
/// Blocking. `first`: this computer has no file in the repository yet.
pub fn follow_files(
    paths: &AppPaths,
    machine: &Machine,
    theirs_first: bool,
    first: bool,
) -> Result<Option<AppSettings>, GitError> {
    let file = paths.settings_file();
    let current = load_app_settings(&file)?;
    if !current.sync_settings {
        return Ok(None);
    }
    let dir = settings_dir(paths);
    let (settings, defaults) = (as_map(&current), as_map(&AppSettings::default()));
    let (at, sent) = read_state(paths);
    let sent = sent.map(|sent| as_stored(&sent, &settings));
    let latest = latest_shared(&dir, &machine.id).map(|theirs| Shared {
        settings: as_stored(&theirs.settings, &settings),
        ..theirs
    });
    let step = follow_step(
        &settings,
        latest.as_ref(),
        &at,
        sent.as_ref(),
        theirs_first || first,
        &defaults,
    );
    let mut changed = None;
    if step.at != at {
        write_state(paths, &step.at, step.sent.as_ref())?;
    }
    if step.settings != settings {
        let taken = shared_part(&step.settings);
        let next = update_app_settings(&file, |s| {
            let merged = with_shared(&as_map(s), &taken);
            if let Some(parsed) = AppSettings::from_value(Value::Object(merged)) {
                *s = parsed;
            }
        })?;
        changed = Some(next);
    }
    // a first sign-in shares this computer's settings at once, else the repository's would win again
    let to_share = step
        .share
        .clone()
        .or_else(|| first.then(|| shared_part(&step.settings)));
    if let Some(mine) = to_share {
        let shared_at = share(&dir, machine, &mine)?;
        // never before the file just taken in, so one from a computer whose clock is ahead isn't taken twice
        let at = if shared_at > step.at {
            shared_at
        } else {
            step.at.clone()
        };
        write_state(paths, &at, Some(&mine))?;
    }
    Ok(changed)
}

/// What a follow did, for Settings › GitHub.
#[derive(Debug, Clone, PartialEq)]
pub struct Followed {
    /// The settings, when another computer's were taken in (the window applies them).
    pub settings: Option<AppSettings>,
    /// Whether this computer's settings are in the repository (Settings › GitHub says "Up to date."
    /// or why not); `None` when nothing was followed.
    pub shared: Option<bool>,
    /// Why a skill of the user's couldn't sync; everything else did.
    pub skill_failure: Option<String>,
}

/// One sync of the settings repository at a time: a follow and a template's share both pull and push.
static SYNCING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The settings repository, when GitHub is signed in to and the repository is switched on.
async fn open_repo(paths: &AppPaths) -> Result<Option<(SettingsRepo, Machine)>, GitError> {
    let paths = paths.clone();
    tokio::task::spawn_blocking(move || -> Result<_, GitError> {
        let keys = KeyStore::new(SystemSecretStore::new(&paths));
        let auth = GitHubAuth::new(&paths, &keys);
        let Some(account) = auth.account() else {
            return Ok(None);
        };
        if !auth.status().settings_repo {
            return Ok(None);
        }
        let Ok(token) = auth.token() else {
            return Ok(None);
        };
        let machine = read_computer(&paths.data_dir)?;
        let repo = SettingsRepo::new(
            &paths.data_dir,
            GitHub::new(token)?,
            &account.login,
            auth.author(&machine.name),
            machine.clone(),
        );
        Ok(Some((repo, machine)))
    })
    .await
    .map_err(|_| GitError::Refused("The settings sync stopped unexpectedly.".into()))?
}

/// A template saved, uploaded, deleted or restored (2.8's `addTemplateToManifest`, `shareTemplate`): the
/// user's own templates shared with their other computers now, on the Tokio runtime, off the UI thread.
pub fn share_templates(paths: AppPaths) {
    crate::runtime::spawn_detached(async move {
        let _one_at_a_time = SYNCING.lock().await;
        let shared = async {
            let Some((repo, machine)) = open_repo(&paths).await? else {
                return Ok(());
            };
            let p = paths.clone();
            tokio::task::spawn_blocking(move || {
                crate::home::templates(&p).sync_shared(&machine.name)
            })
            .await
            .map_err(|_| GitError::Refused("The settings sync stopped unexpectedly.".into()))??;
            repo.sync(&paths.data_dir.join("skills").join("own"))
                .await?;
            Ok::<_, GitError>(())
        };
        if let Err(err) = shared.await {
            tracing::warn!(%err, "the templates weren't shared");
        }
    });
}

/// The whole follow (2.8's `followSharedSettings` and `syncSettingsRepo`): the repository brought up to
/// date both ways (with the user's own skills and templates), the newest shared settings taken in, this
/// computer's shared, the personas joined, and what that wrote pushed. Signed out, or with the repository
/// switched off, nothing happens. On the Tokio runtime.
pub async fn follow(paths: AppPaths, theirs_first: bool) -> Result<Followed, GitError> {
    let quiet = Followed {
        settings: None,
        shared: None,
        skill_failure: None,
    };
    let _one_at_a_time = SYNCING.lock().await;
    let Some((repo, machine)) = open_repo(&paths).await? else {
        return Ok(quiet);
    };
    let own_skills = paths.data_dir.join("skills").join("own");
    let state = repo.sync(&own_skills).await?;
    let (p, m) = (paths.clone(), machine.clone());
    let followed = tokio::task::spawn_blocking(move || -> Result<_, GitError> {
        // the user's own templates, which 2.8's syncSettingsRepo follows after the pull
        if let Err(err) = crate::home::templates(&p).sync_shared(&m.name) {
            tracing::warn!(%err, "the templates didn't follow");
        }
        let mut changed = follow_files(&p, &m, theirs_first, state.first)?;
        // the personas, one file each
        let file = p.settings_file();
        let current = load_app_settings(&file)?;
        let wanted = current.sync_settings;
        if wanted {
            let local: Vec<Value> = spectrum_ai::personas::personas(&current.personas)
                .iter()
                .filter_map(|persona| serde_json::to_value(persona).ok())
                .collect();
            let (joined, differ) = repo.sync_personas(&local)?;
            if differ {
                changed = Some(update_app_settings(&file, |s| {
                    s.personas = Value::Array(joined);
                })?);
            }
        }
        Ok((changed, wanted, repo))
    })
    .await
    .map_err(|_| GitError::Refused("The settings sync stopped unexpectedly.".into()))??;
    let (settings, wanted, repo) = followed;
    // what the follow wrote (this computer's file, the personas, the templates) goes up now
    let skill_failure = repo.sync(&own_skills).await?.skill_failure;
    Ok(Followed {
        skill_failure,
        settings,
        shared: Some(wanted),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::needless_pass_by_value, reason = "called with json! literals")]
    fn map(v: Value) -> Settings {
        v.as_object().cloned().unwrap_or_default()
    }

    fn defaults() -> Settings {
        as_map(&AppSettings::default())
    }

    #[test]
    fn keys_paths_and_the_windows_look_never_leave() {
        for key in SHARED_KEYS {
            assert!(!secret(key), "{key} would be filtered out of its own list");
            assert!(
                // the lists kept as 2.8 wrote them are left out of the file until they have something
                defaults().contains_key(key)
                    || ["snippets", "projectFolders", "composerDiagrams"].contains(&key),
                "{key} is a setting"
            );
        }
        for key in [
            "llmApiKey",
            "projectsDir",
            "texPath",
            "githubToken",
            "providerSaved",
        ] {
            assert!(secret(key), "{key}");
            assert!(!SHARED_KEYS.contains(&key));
        }
        for key in [
            "glass",
            "glassClarity",
            "syncSettings",
            "llmEndpoint",
            "llmModel",
            "editorFont",
        ] {
            assert!(!SHARED_KEYS.contains(&key), "{key} stays on each computer");
        }
        assert!(!secret("editorKeymap") && secret("keymapApiKey"));
    }

    #[test]
    fn the_newer_value_wins_per_setting_and_a_change_here_stays() {
        let d = defaults();
        // both computers last agreed on accent blue and font size 14
        let agreed = map(json!({ "accent": "blue", "editorFontSize": 14, "theme": "light" }));
        // since then: this computer changed the font size; the other changed the accent and the theme
        let mine = map(
            json!({ "accent": "blue", "editorFontSize": 16, "theme": "light", "llmApiKey": "k" }),
        );
        let theirs = Shared {
            updated_at: "2026-11-30T10:00:00.000Z".into(),
            settings: map(json!({ "accent": "green", "editorFontSize": 14, "theme": "dark" })),
        };
        let step = follow_step(
            &mine,
            Some(&theirs),
            "2026-11-29T10:00:00.000Z",
            Some(&agreed),
            false,
            &d,
        );
        assert_eq!(
            step.settings["accent"], "green",
            "theirs: only they changed it"
        );
        assert_eq!(step.settings["theme"], "dark");
        assert_eq!(
            step.settings["editorFontSize"], 16,
            "ours: changed here since"
        );
        assert_eq!(step.settings["llmApiKey"], "k", "never touched");
        assert_eq!(step.at, "2026-11-30T10:00:00.000Z");
        let share = step.share.expect("the font size goes to the others");
        assert_eq!(share["editorFontSize"], 16);
        assert_eq!(share["accent"], "green");
        assert!(!share.contains_key("llmApiKey"));

        // again with nothing new: nothing taken in, nothing shared once it's sent
        let again = follow_step(
            &step.settings,
            Some(&theirs),
            &step.at,
            Some(&share),
            false,
            &d,
        );
        assert_eq!(again.settings, step.settings);
        assert_eq!(again.share, None);
    }

    #[test]
    fn an_older_file_is_never_taken_in_and_a_first_sign_in_takes_theirs() {
        let d = defaults();
        let mine = map(json!({ "accent": "blue", "theme": "light" }));
        let theirs = Shared {
            updated_at: "2026-11-01T00:00:00.000Z".into(),
            settings: map(json!({ "accent": "green", "theme": "dark" })),
        };
        let stale = follow_step(
            &mine,
            Some(&theirs),
            "2026-11-02T00:00:00.000Z",
            Some(&mine),
            false,
            &d,
        );
        assert_eq!(stale.settings, mine);
        assert_eq!(stale.share, None);

        // never shared, not a first sign-in: everything here counts as changed here, so it stays
        let kept = follow_step(&mine, Some(&theirs), "", None, false, &d);
        assert_eq!(kept.settings["accent"], "blue");
        // a first sign-in (or the switch just turned on): the other computers' settings win
        let first = follow_step(&mine, Some(&theirs), "", None, true, &d);
        assert_eq!(first.settings["accent"], "green");
        assert_eq!(first.settings["theme"], "dark");
    }

    #[test]
    fn a_folder_tree_never_shared_joins_theirs() {
        let d = defaults();
        let folder = |id: &str, name: &str| json!({ "id": id, "name": name });
        let mine = map(
            json!({ "projectFolders": { "folders": [folder("f-mine", "Mine")], "placement": { "p1": "f-mine" } } }),
        );
        let theirs = Shared {
            updated_at: "2026-11-30T10:00:00.000Z".into(),
            settings: map(
                json!({ "projectFolders": { "folders": [folder("f-theirs", "Theirs")], "placement": { "p2": "f-theirs" } } }),
            ),
        };
        let step = follow_step(&mine, Some(&theirs), "", None, true, &d);
        let tree = ProjectFolders::clean(&step.settings["projectFolders"]);
        let names: Vec<&str> = tree.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Theirs", "Mine"]);
        assert_eq!(tree.place_of("p1"), Some("f-mine"));
        assert_eq!(tree.place_of("p2"), Some("f-theirs"));
    }

    #[test]
    fn each_computer_writes_its_own_file_without_keys_and_reads_the_newest_other() {
        let dir = tempfile::tempdir().unwrap();
        let me = Machine {
            id: "0f0e0d0c-1111-4222-a333-444455556666".into(),
            name: "Mac".into(),
        };
        let settings = map(
            json!({ "accent": "blue", "llmApiKey": "sk-secret", "projectsDir": "/Users/me/Spectrum" }),
        );
        let at = share(dir.path(), &me, &settings).unwrap();
        let written = fs::read_to_string(dir.path().join(format!("{}.json", me.id))).unwrap();
        assert!(written.contains("\"accent\"") && written.contains("\"machineName\": \"Mac\""));
        assert!(!written.contains("sk-secret") && !written.contains("projectsDir"));
        assert!(at.ends_with('Z'));
        assert_eq!(
            latest_shared(dir.path(), &me.id),
            None,
            "its own isn't another's"
        );
        for (id, when, accent) in [
            ("aaaaaaaa-1", "2026-11-01T00:00:00.000Z", "red"),
            ("bbbbbbbb-2", "2026-11-20T00:00:00.000Z", "green"),
        ] {
            fs::write(
                dir.path().join(format!("{id}.json")),
                json!({ "updatedAt": when, "settings": { "accent": accent } }).to_string(),
            )
            .unwrap();
        }
        let newest = latest_shared(dir.path(), &me.id).unwrap();
        assert_eq!(newest.settings["accent"], "green");
    }

    #[test]
    fn the_follow_on_disk_takes_theirs_in_shares_ours_and_remembers() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        fs::create_dir_all(&data).unwrap();
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().join("Spectrum"));
        let me = Machine {
            id: "0f0e0d0c-1111-4222-a333-444455556666".into(),
            name: "Mac".into(),
        };
        let theirs = settings_dir(&paths);
        fs::create_dir_all(&theirs).unwrap();
        fs::write(
            theirs.join("bbbbbbbb-2.json"),
            json!({ "updatedAt": "2026-11-20T00:00:00.000Z", "settings": { "editorFontSize": 17, "oxfordComma": true } })
                .to_string(),
        )
        .unwrap();
        // a first sign-in: theirs come in, and this computer's file is written at once
        let changed = follow_files(&paths, &me, false, true)
            .unwrap()
            .expect("taken in");
        assert_eq!(as_map(&changed)["editorFontSize"], 17.0);
        let own = theirs.join(format!("{}.json", me.id));
        let shared = fs::read(&own).unwrap();
        let (at, sent) = read_state(&paths);
        assert!(at.as_str() > "2026-11-20T00:00:00.000Z");
        assert_eq!(sent.unwrap()["editorFontSize"], 17.0);
        // nothing new: nothing changes, and 2.8's 17 against this build's 17.0 isn't a change to share
        assert_eq!(follow_files(&paths, &me, false, false).unwrap(), None);
        assert_eq!(fs::read(&own).unwrap(), shared, "shared once");
        // switched off: nothing is taken in or shared
        update_app_settings(&paths.settings_file(), |s| s.sync_settings = false).unwrap();
        fs::write(
            theirs.join("bbbbbbbb-2.json"),
            json!({ "updatedAt": "2099-01-01T00:00:00.000Z", "settings": { "editorFontSize": 9 } })
                .to_string(),
        )
        .unwrap();
        assert_eq!(follow_files(&paths, &me, false, false).unwrap(), None);
        let now = load_app_settings(&paths.settings_file()).unwrap();
        assert_eq!(as_map(&now)["editorFontSize"], 17.0);
    }
}
