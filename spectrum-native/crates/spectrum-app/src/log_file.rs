//! The log Settings › Folders opens: what the app says as it runs, in the log folder as well as on stderr.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::OnceLock;

/// This run's log; the run before it is kept as [`BEFORE`].
pub const NAME: &str = "Spectrum.log";
const BEFORE: &str = "Spectrum.old.log";

static LOG: OnceLock<File> = OnceLock::new();

/// Keeps the log in `dir` from here on. Only the copy of Spectrum that stays running calls it: a second
/// one would write over the first one's.
pub fn keep_in(dir: &Path) -> io::Result<()> {
    let _ = LOG.set(start(dir)?);
    Ok(())
}

fn start(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let log = dir.join(NAME);
    if log.exists() {
        fs::rename(&log, dir.join(BEFORE))?;
    }
    // ponytail: no limit on one run's log; info level is a few lines an action
    File::create(log)
}

/// Writes to the log file, once there is one.
#[derive(Debug, Clone, Copy)]
pub struct Writer;

impl Write for Writer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOG.get()
            .map_or(Ok(bytes.len()), |mut log| log.write(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        LOG.get().map_or(Ok(()), |mut log| log.flush())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_logs_to_the_folder_and_keeps_the_run_before() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("logs");
        start(&dir).unwrap().write_all(b"first").unwrap();
        start(&dir).unwrap().write_all(b"second").unwrap();
        let read = |name| fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(
            (read(NAME), read(BEFORE)),
            ("second".into(), "first".into())
        );

        // nothing is lost to an error before the folder is known; then the lines go to it
        assert_eq!(Writer.write(b"early").unwrap(), 5);
        keep_in(&dir).unwrap();
        Writer.write_all(b"a line").unwrap();
        assert_eq!(
            (read(NAME), read(BEFORE)),
            ("a line".into(), "second".into())
        );
    }
}
