//! One Spectrum per user: a second launch (a file double-clicked in Explorer, `spectrum thesis.tex`
//! from a terminal, `open -n`) hands its files to the running copy and quits. macOS: a Unix socket in
//! the data folder. Windows: a named pipe whose first instance is the lock
//! (`FILE_FLAG_FIRST_PIPE_INSTANCE`). A message is the files' full paths, one per line; none means
//! "come to the front".

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

/// The biggest message read; a longer one is cut off there.
const MAX_MESSAGE: u64 = 64 * 1024;

/// What [`claim`] found.
pub enum Claim {
    /// This is the only copy: serve the listener so later launches can reach it.
    First(Listener),
    /// Another copy runs and has the files now: quit.
    Handed,
}

fn encode(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .filter_map(|p| p.to_str())
        .filter(|p| !p.contains('\n'))
        .fold(String::new(), |mut text, p| {
            text.push_str(p);
            text.push('\n');
            text
        })
}

fn decode(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect()
}

fn read_message(reader: impl io::Read) -> Vec<PathBuf> {
    let mut bytes = Vec::new();
    // a message cut short by the cap or a timeout keeps what arrived
    let _ = reader.take(MAX_MESSAGE).read_to_end(&mut bytes);
    decode(&String::from_utf8_lossy(&bytes))
}

#[cfg(unix)]
mod imp {
    use super::{Claim, read_message};
    use std::io::{self, Write as _};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    const SOCKET: &str = "instance.sock";

    pub struct Listener(UnixListener);

    // ponytail: two copies started in the same instant can both bind (the second removes the first's
    // socket); a lock file would close that gap if it's ever seen
    pub fn claim(dir: &Path, message: &str) -> io::Result<Claim> {
        let socket = dir.join(SOCKET);
        if let Ok(mut stream) = UnixStream::connect(&socket) {
            stream.set_write_timeout(Some(Duration::from_secs(2)))?;
            stream.write_all(message.as_bytes())?;
            return Ok(Claim::Handed);
        }
        // a socket left by a copy that crashed
        let _ = std::fs::remove_file(&socket);
        std::fs::create_dir_all(dir)?;
        Ok(Claim::First(super::Listener(Listener(UnixListener::bind(
            &socket,
        )?))))
    }

    impl Listener {
        pub fn serve(self, on_message: impl Fn(Vec<PathBuf>) + Send + 'static) {
            std::thread::spawn(move || {
                for stream in self.0.incoming() {
                    let Ok(stream) = stream else { continue };
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    on_message(read_message(stream));
                }
            });
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::{Claim, read_message};
    use crate::win32;
    use std::io::{self, Write as _};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_PIPE_BUSY: i32 = 231;

    pub struct Listener {
        name: String,
        first: std::os::windows::io::OwnedHandle,
    }

    /// The pipe's name, one per user (pipes are machine-wide).
    fn pipe_name() -> String {
        let user = std::env::var("USERNAME").unwrap_or_default();
        let user: String = user
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        format!(r"\\.\pipe\com.beyond3345.spectrum.{user}")
    }

    #[allow(clippy::unnecessary_wraps)] // one signature with the macOS side
    pub fn claim(_dir: &Path, message: &str) -> io::Result<Claim> {
        let name = pipe_name();
        // a few tries: the running copy may be between two callers, or another copy is starting too
        for _ in 0..40 {
            match std::fs::OpenOptions::new().write(true).open(&name) {
                Ok(mut pipe) => {
                    // lets the running copy bring its window to the front
                    win32::allow_foreground();
                    pipe.write_all(message.as_bytes())?;
                    return Ok(Claim::Handed);
                }
                Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) => {}
                Err(_) => match win32::create_pipe(&name, true) {
                    Ok(first) => {
                        return Ok(Claim::First(super::Listener(Listener { name, first })));
                    }
                    // another copy made it first: hand over to it
                    Err(err) if err.raw_os_error() == Some(ERROR_ACCESS_DENIED) => {}
                    Err(err) => return Err(err),
                },
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err(io::Error::other("the running Spectrum didn't answer"))
    }

    impl Listener {
        pub fn serve(self, on_message: impl Fn(Vec<PathBuf>) + Send + 'static) {
            std::thread::spawn(move || {
                let mut pipe = self.first;
                loop {
                    if let Err(err) = win32::wait_for_client(&pipe) {
                        tracing::warn!(%err, "single instance: the pipe failed");
                        return;
                    }
                    // the next instance exists before this one closes, so the name never lapses
                    let next = match win32::create_pipe(&self.name, false) {
                        Ok(next) => next,
                        Err(err) => {
                            tracing::warn!(%err, "single instance: can't keep the pipe");
                            on_message(read_message(std::fs::File::from(pipe)));
                            return;
                        }
                    };
                    on_message(read_message(std::fs::File::from(pipe)));
                    pipe = next;
                }
            });
        }
    }
}

/// The running copy's end: [`Listener::serve`] hands each later launch's files to `on_message` on a
/// thread of its own.
pub struct Listener(imp::Listener);

impl Listener {
    pub fn serve(self, on_message: impl Fn(Vec<PathBuf>) + Send + 'static) {
        self.0.serve(on_message);
    }
}

/// Becomes the one copy, or hands `paths` (full paths) to the copy already running. `dir` is the data
/// folder (macOS keeps the socket there).
pub fn claim(dir: &Path, paths: &[PathBuf]) -> io::Result<Claim> {
    imp::claim(dir, &encode(paths))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn a_second_launch_hands_its_files_over() {
        let tmp = tempfile::tempdir().unwrap();
        let Ok(Claim::First(listener)) = claim(tmp.path(), &[]) else {
            panic!("the first copy should get the socket");
        };
        let (tx, rx) = mpsc::channel();
        listener.serve(move |paths| {
            let _ = tx.send(paths);
        });
        let files = vec![
            PathBuf::from("/tmp/thesis/main.tex"),
            PathBuf::from("/tmp/a b/c.bib"),
        ];
        assert!(matches!(claim(tmp.path(), &files), Ok(Claim::Handed)));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), files);
        // no files: just come to the front
        assert!(matches!(claim(tmp.path(), &[]), Ok(Claim::Handed)));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn a_stale_socket_is_taken_over() {
        let tmp = tempfile::tempdir().unwrap();
        // a crashed copy's socket: bound, then the listener gone
        drop(std::os::unix::net::UnixListener::bind(tmp.path().join("instance.sock")).unwrap());
        assert!(matches!(claim(tmp.path(), &[]), Ok(Claim::First(_))));
    }

    #[test]
    fn messages_keep_only_full_paths() {
        assert_eq!(
            decode("/a/b.tex\nrelative.tex\n\n/c.typ"),
            [PathBuf::from("/a/b.tex"), PathBuf::from("/c.typ")]
        );
        assert_eq!(
            encode(&[PathBuf::from("/x\ny.tex"), PathBuf::from("/ok.tex")]),
            "/ok.tex\n"
        );
    }
}
