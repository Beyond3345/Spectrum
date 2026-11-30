//! Cross-platform setup argument, migration, and payload logic.

pub mod cli;
pub mod migrate;
pub mod payload;

#[cfg(windows)]
#[allow(unsafe_code)]
mod ui;
#[cfg(windows)]
#[allow(unsafe_code)]
mod win_os;

/// Run the installer with Windows shell integration.
#[cfg(windows)]
pub fn windows_main(args: Vec<std::ffi::OsString>) -> std::process::ExitCode {
    let interactive = !args.iter().any(|arg| arg == "--silent");
    let result = (|| -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
        let options = cli::Options::parse(args)?;
        let setup = win_os::Setup::current(options)?;
        if interactive {
            return Ok(ui::run(setup)?);
        }
        setup.execute(|_, _| {})?;
        Ok(std::process::ExitCode::SUCCESS)
    })();
    match result {
        Ok(code) => code,
        Err(error) => {
            win_os::log_error(&error);
            if interactive {
                ui::show_error(&error.to_string());
            }
            std::process::ExitCode::FAILURE
        }
    }
}
