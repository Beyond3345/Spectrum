use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Update,
    Repair,
    Uninstall,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub mode: Mode,
    pub pid: Option<u32>,
    pub directory: Option<PathBuf>,
    pub silent: bool,
    pub remove_data: bool,
    pub no_relaunch: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ArgumentError(String);

impl Options {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, ArgumentError> {
        let mut options = Self {
            mode: Mode::Auto,
            pid: None,
            directory: None,
            silent: false,
            remove_data: false,
            no_relaunch: false,
        };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--update") => options.set_mode(Mode::Update)?,
                Some("--repair") => options.set_mode(Mode::Repair)?,
                Some("--uninstall") => options.set_mode(Mode::Uninstall)?,
                Some("--silent") => options.silent = true,
                Some("--remove-data") => options.remove_data = true,
                Some("--no-relaunch") => options.no_relaunch = true,
                Some("--pid") if options.pid.is_none() => {
                    options.pid = Some(
                        args.next()
                            .and_then(|value| value.to_str()?.parse().ok())
                            .filter(|pid| *pid != 0)
                            .ok_or_else(|| {
                                ArgumentError("--pid requires a nonzero process ID".into())
                            })?,
                    );
                }
                Some("--dir") if options.directory.is_none() => {
                    options.directory = Some(PathBuf::from(
                        args.next()
                            .filter(|value| {
                                !value.is_empty() && !value.to_string_lossy().starts_with("--")
                            })
                            .ok_or_else(|| {
                                ArgumentError("--dir requires an installation path".into())
                            })?,
                    ));
                }
                _ => {
                    return Err(ArgumentError(format!(
                        "Unknown or repeated argument {}",
                        arg.display()
                    )));
                }
            }
        }
        if options.remove_data && options.mode != Mode::Uninstall {
            return Err(ArgumentError("--remove-data requires --uninstall".into()));
        }
        Ok(options)
    }

    /// Whether Setup starts Spectrum once an update has ended. After one that failed only when Spectrum handed over
    /// to it and quit for it (`--pid`): the version still in place comes back, rather than nothing.
    pub fn starts_spectrum(&self, updated: bool) -> bool {
        !self.no_relaunch && (updated || self.pid.is_some())
    }

    fn set_mode(&mut self, mode: Mode) -> Result<(), ArgumentError> {
        if self.mode != Mode::Auto {
            return Err(ArgumentError("Select one setup mode".into()));
        }
        self.mode = mode;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, ArgumentError> {
        Options::parse(args.iter().map(OsString::from))
    }

    #[test]
    fn parses_supported_modes() {
        let update = parse(&["--update", "--pid", "1234", "--silent", "--no-relaunch"]).unwrap();
        assert_eq!(update.mode, Mode::Update);
        assert_eq!(update.pid, Some(1234));
        assert!(update.silent && update.no_relaunch);
        assert_eq!(parse(&["--repair"]).unwrap().mode, Mode::Repair);
        let uninstall = parse(&["--uninstall", "--remove-data"]).unwrap();
        assert_eq!(uninstall.mode, Mode::Uninstall);
        assert!(uninstall.remove_data);
        assert_eq!(
            parse(&["--dir", "Spectrum Test"]).unwrap().directory,
            Some("Spectrum Test".into())
        );
    }

    /// core-07: after a failed update nothing was started again.
    #[test]
    fn a_failed_self_update_starts_spectrum_again() {
        let from_the_app = parse(&["--update", "--pid", "1234", "--silent"]).unwrap();
        assert!(from_the_app.starts_spectrum(true) && from_the_app.starts_spectrum(false));
        let by_hand = parse(&["--update"]).unwrap();
        assert!(by_hand.starts_spectrum(true) && !by_hand.starts_spectrum(false));
        let never = parse(&["--update", "--pid", "1234", "--no-relaunch"]).unwrap();
        assert!(!never.starts_spectrum(true) && !never.starts_spectrum(false));
    }

    #[test]
    fn rejects_ambiguous_or_invalid_arguments() {
        for args in [
            &["--update", "--repair"][..],
            &["--remove-data"],
            &["--pid", "0"],
            &["--dir", "--silent"],
            &["--unknown"],
        ] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }
}
