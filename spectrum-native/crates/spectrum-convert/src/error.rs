//! The converter's errors. Display is user copy, as 2.8's `httpError` messages were.

use spectrum_core::UserNotice;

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
    pub(crate) fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    /// The error as the app shows it.
    pub fn notice(&self) -> UserNotice {
        let title = match self {
            Self::Refused(_) => "This can’t be converted",
            Self::Tool(_) => "The conversion stopped",
            Self::Io { .. } => "A file couldn’t be read or written",
        };
        UserNotice::new(title, self.to_string())
    }
}
