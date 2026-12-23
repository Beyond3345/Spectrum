//! The converter's errors. Display is user copy, as 2.8's `httpError` messages were, in the UI's language:
//! each is worded where it happens.

use std::fmt::Display;

use spectrum_core::notices::convert::Key as K;
use spectrum_core::{UserNotice, notice_fill, notice_text};

/// Why a conversion or a Jyutping step couldn't be done.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    /// The request can't be done as asked (2.8's 400s): the message says why.
    #[error("{0}")]
    Refused(String),
    /// pandoc or another tool failed (2.8's 502s).
    #[error("{0}")]
    Tool(String),
    /// A file couldn't be read or written.
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
}

impl ConvertError {
    /// Refused, for the reason `key` gives.
    pub(crate) fn refused(key: K) -> Self {
        Self::Refused(notice_text(key).to_owned())
    }

    /// [`Self::refused`] with the reason's values.
    pub(crate) fn refused_with(key: K, args: &[(&str, &dyn Display)]) -> Self {
        Self::Refused(notice_fill(key, args))
    }

    /// `file` couldn't be read.
    pub(crate) fn read(file: &str, source: std::io::Error) -> Self {
        Self::io(notice_fill(K::CouldntRead, &[("file", &file)]), source)
    }

    /// `file` couldn't be written.
    pub(crate) fn write(file: &str, source: std::io::Error) -> Self {
        Self::io(notice_fill(K::CouldntWrite, &[("file", &file)]), source)
    }

    /// There is no temporary folder to work in.
    pub(crate) fn work_folder(source: std::io::Error) -> Self {
        Self::io(notice_text(K::NoWorkFolder), source)
    }

    /// The conversion's record couldn't be written.
    pub(crate) fn record(why: &dyn Display) -> Self {
        Self::Tool(notice_fill(K::RecordNotWritten, &[("why", why)]))
    }

    pub(crate) fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    /// The error as the app shows it.
    pub fn notice(&self) -> UserNotice {
        let title = match self {
            Self::Refused(_) => K::CantConvert,
            Self::Tool(_) => K::Stopped,
            Self::Io { .. } => K::FileTrouble,
        };
        UserNotice::new(notice_text(title), self.to_string())
    }
}
