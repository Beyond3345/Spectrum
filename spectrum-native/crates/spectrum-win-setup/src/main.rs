//! Spectrum installer, updater, repair and uninstaller for Windows.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [command, stub, directory, output] = args.as_slice()
        && command == "--pack-payload"
    {
        return match spectrum_win_setup::payload::pack(
            Path::new(stub),
            Path::new(directory),
            Path::new(output),
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Spectrum payload: {error}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(windows)]
    return spectrum_win_setup::windows_main(args);
    #[cfg(not(windows))]
    {
        eprintln!("Spectrum Setup runs on Windows.");
        ExitCode::FAILURE
    }
}
