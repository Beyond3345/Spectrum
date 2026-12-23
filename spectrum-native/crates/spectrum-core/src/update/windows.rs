//! The Windows self-update (U12): the verified `Spectrum_<ver>_x64-setup.exe` runs as
//! `--update --pid <pid> --silent` (spectrum-win-setup waits for this copy to quit, writes the per-user
//! install in `%LOCALAPPDATA%\Programs\Spectrum` without UAC, and starts Spectrum again). The app quits
//! straight after so `spectrum.exe` and `pdfium.dll` aren't held.

/// The setup's arguments for an update of the copy running as `pid`.
pub fn setup_args(pid: u32) -> Vec<String> {
    vec![
        "--update".into(),
        "--pid".into(),
        pid.to_string(),
        "--silent".into(),
    ]
}

/// Why the last update didn't apply, in the setup's words, once: a silent setup that fails leaves it beside its log
/// (`spectrum-win-setup`'s `update-failed.txt`) and starts Spectrum again.
pub fn take_failure(paths: &crate::AppPaths) -> Option<String> {
    let file = paths.log_dir.parent()?.join("update-failed.txt");
    let reason = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::remove_file(&file);
    Some(reason.trim().to_owned()).filter(|reason| !reason.is_empty())
}

/// Starts `setup` detached, with no window and no elevation; the app quits next.
#[cfg(windows)]
pub fn hand_off(setup: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(setup)
        .args(setup_args(std::process::id()))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests {
    /// core-07: the app came back to the old version without a word, or didn't come back.
    #[test]
    fn a_failed_updates_reason_is_told_once() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name| dir.path().join(name);
        let paths = crate::AppPaths::new(at("data"), at("local/logs"), at("projects"));
        assert_eq!(super::take_failure(&paths), None);
        std::fs::create_dir(at("local")).unwrap();
        std::fs::write(at("local/update-failed.txt"), "The disk is full.\r\n").unwrap();
        assert_eq!(
            super::take_failure(&paths).as_deref(),
            Some("The disk is full.")
        );
        assert_eq!(super::take_failure(&paths), None);
    }

    #[test]
    fn the_setup_is_told_to_update_this_copy_silently() {
        assert_eq!(
            super::setup_args(4242),
            ["--update", "--pid", "4242", "--silent"]
        );
    }
}
