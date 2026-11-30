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
    #[test]
    fn the_setup_is_told_to_update_this_copy_silently() {
        assert_eq!(
            super::setup_args(4242),
            ["--update", "--pid", "4242", "--silent"]
        );
    }
}
