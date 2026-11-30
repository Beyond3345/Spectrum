use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAGIC: &[u8; 8] = b"SPCTRM3\0";
const FOOTER_SIZE: u64 = 64;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("The setup executable has an invalid or missing Spectrum payload header")]
    Header,
    #[error("The setup executable uses an unsupported payload format")]
    Version,
    #[error("The Spectrum payload has invalid bounds")]
    Bounds,
    #[error("The Spectrum payload failed SHA-256 verification")]
    Checksum,
    #[error("The Spectrum payload contains an unsafe entry: {0}")]
    Entry(String),
}

pub struct Payload {
    file: File,
    offset: u64,
    length: u64,
}

pub fn pack(stub: &Path, payload_dir: &Path, out_exe: &Path) -> Result<(), Error> {
    let parent = out_exe
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut output = tempfile::NamedTempFile::new_in(parent)?;
    let offset = io::copy(&mut File::open(stub)?, output.as_file_mut())?;
    let mut writer = HashWriter {
        file: output.as_file_mut(),
        hash: Sha256::new(),
    };
    let encoder = zstd::stream::write::Encoder::new(&mut writer, 10)?;
    let mut tar = tar::Builder::new(encoder);
    tar.follow_symlinks(false);
    append_directory(&mut tar, payload_dir, Path::new(""))?;
    tar.into_inner()?.finish()?;
    let digest = writer.hash.finalize();
    let length = output.as_file_mut().stream_position()? - offset;
    output.write_all(MAGIC)?;
    output.write_all(&offset.to_le_bytes())?;
    output.write_all(&length.to_le_bytes())?;
    output.write_all(&digest)?;
    output.write_all(&1_u32.to_le_bytes())?;
    output.write_all(&0_u32.to_le_bytes())?;
    persist(output, out_exe)?;
    Ok(())
}

fn append_directory<W: Write>(
    tar: &mut tar::Builder<W>,
    root: &Path,
    relative: &Path,
) -> Result<(), Error> {
    let mut entries = fs::read_dir(root.join(relative))?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_unstable_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = relative.join(entry.file_name());
        let meta = fs::symlink_metadata(entry.path())?;
        if is_link(&meta) {
            return Err(Error::Entry(path.display().to_string()));
        }
        if meta.is_dir() {
            tar.append_dir(&path, entry.path())?;
            append_directory(tar, root, &path)?;
        } else if meta.is_file() {
            tar.append_file(&path, &mut File::open(entry.path())?)?;
        } else {
            return Err(Error::Entry(path.display().to_string()));
        }
    }
    Ok(())
}

struct HashWriter<W> {
    file: W,
    hash: Sha256,
}

impl<W: Write> Write for HashWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.file.write(bytes)?;
        self.hash.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

pub fn open(exe_path: &Path) -> Result<Payload, Error> {
    let mut file = File::open(exe_path)?;
    let file_len = file.metadata()?.len();
    if file_len < FOOTER_SIZE {
        return Err(Error::Header);
    }
    file.seek(SeekFrom::Start(file_len - FOOTER_SIZE))?;
    let mut magic = [0; 8];
    file.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(Error::Header);
    }
    let mut number = [0; 8];
    file.read_exact(&mut number)?;
    let offset = u64::from_le_bytes(number);
    file.read_exact(&mut number)?;
    let length = u64::from_le_bytes(number);
    let mut expected = [0; 32];
    file.read_exact(&mut expected)?;
    file.read_exact(&mut number)?;
    if number != [1, 0, 0, 0, 0, 0, 0, 0] {
        return Err(Error::Version);
    }
    if offset == 0
        || length == 0
        || offset
            .checked_add(length)
            .and_then(|end| end.checked_add(FOOTER_SIZE))
            != Some(file_len)
    {
        return Err(Error::Bounds);
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut writer = HashWriter {
        file: io::sink(),
        hash: Sha256::new(),
    };
    let count = io::copy(&mut (&mut file).take(length), &mut writer)?;
    if count != length || writer.hash.finalize()[..] != expected {
        return Err(Error::Checksum);
    }
    file.seek(SeekFrom::Start(offset))?;
    Ok(Payload {
        file,
        offset,
        length,
    })
}

impl Payload {
    /// Reports compressed bytes consumed and the compressed payload length.
    pub fn extract(
        &mut self,
        dest_dir: &Path,
        mut on_progress: impl FnMut(u64, u64),
    ) -> Result<(), Error> {
        ensure_directory(dest_dir)?;
        self.file.seek(SeekFrom::Start(self.offset))?;
        let mut consumed = 0;
        let mut bytes = (&mut self.file).take(self.length);
        let input = io::Read::by_ref(&mut bytes);
        let tracked = ReadProgress {
            input,
            consumed: &mut consumed,
            update: &mut on_progress,
            total: self.length,
        };
        let decoder = zstd::stream::read::Decoder::new(tracked)?;
        let mut tar = tar::Archive::new(decoder);
        for entry in tar.entries()? {
            let mut entry = entry?;
            let kind = entry.header().entry_type();
            let path = entry.path_bytes();
            let relative = relative_path(&path)?;
            if kind.is_dir() {
                ensure_directory(&dest_dir.join(relative))?;
            } else if kind.is_file() {
                let target = dest_dir.join(relative);
                let parent = target.parent().ok_or(Error::Bounds)?;
                ensure_directory(parent)?;
                let mut staged = tempfile::NamedTempFile::new_in(parent)?;
                io::copy(&mut entry, &mut staged)?;
                persist(staged, &target)?;
            } else {
                return Err(Error::Entry(String::from_utf8_lossy(&path).into_owned()));
            }
        }
        // Drain through the zstd frame end so decoder errors at EOF are propagated.
        io::copy(&mut tar.into_inner(), &mut io::sink())?;
        on_progress(self.length, self.length);
        Ok(())
    }

    /// Copies the complete executable, including the verified payload, for offline servicing.
    pub fn save_installer(&mut self, target: &Path) -> Result<(), Error> {
        let parent = target.parent().ok_or(Error::Bounds)?;
        ensure_directory(parent)?;
        self.file.seek(SeekFrom::Start(0))?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        let length = self.offset + self.length + FOOTER_SIZE;
        if io::copy(&mut (&mut self.file).take(length), &mut staged)? != length {
            return Err(Error::Bounds);
        }
        self.file.seek(SeekFrom::Start(self.offset))?;
        persist(staged, target)?;
        Ok(())
    }
}

struct ReadProgress<'a, R, F> {
    input: R,
    consumed: &'a mut u64,
    update: &'a mut F,
    total: u64,
}

impl<R: Read, F: FnMut(u64, u64)> Read for ReadProgress<'_, R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.input.read(buf)?;
        *self.consumed += n as u64;
        (self.update)(*self.consumed, self.total);
        Ok(n)
    }
}

pub(crate) fn relative_path(bytes: &[u8]) -> Result<PathBuf, Error> {
    let invalid = || Error::Entry(String::from_utf8_lossy(bytes).into_owned());
    let path = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let mut result = PathBuf::new();
    for part in path.trim_end_matches('/').split('/') {
        let stem = part
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_ascii_uppercase();
        let device = matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|n| {
                matches!(
                    n,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            });
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
            || part.chars().any(char::is_control)
            || device
        {
            return Err(invalid());
        }
        result.push(part);
    }
    Ok(result)
}

pub(crate) fn ensure_directory(path: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        ensure_directory(parent)?;
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !is_link(&meta) => Ok(()),
        Ok(_) => Err(io::Error::other(format!(
            "Unsafe directory {}",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(path),
        Err(error) => Err(error),
    }
}

pub(crate) fn is_link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

pub(crate) fn persist(mut staged: tempfile::NamedTempFile, target: &Path) -> io::Result<()> {
    staged.as_file().sync_all()?;
    for _ in 0..10 {
        match staged.persist(target) {
            Ok(_) => return Ok(()),
            Err(error) if locked(&error.error) => {
                staged = error.file;
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(error) => return Err(error.error),
        }
    }
    staged
        .persist(target)
        .map(|_| ())
        .map_err(|error| error.error)
}

pub(crate) fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..10 {
        match fs::rename(from, to) {
            Err(error) if locked(&error) => std::thread::sleep(Duration::from_millis(150)),
            result => return result,
        }
    }
    fs::rename(from, to)
}

fn locked(error: &io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

#[cfg(test)]
mod tests;
