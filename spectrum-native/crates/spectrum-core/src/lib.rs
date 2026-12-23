//! Paths, project model, settings, keystore, file watcher, events and errors.

mod error;
pub mod folders;
pub mod import;
mod json;
pub mod keystore;
pub mod legacy;
mod locale;
pub mod names;
pub mod net;
pub mod paths;
pub mod project;
mod random;
pub mod settings;
pub mod setup;
pub mod template;
pub mod todos;
pub mod universe;
pub mod update;
pub mod watcher;
#[cfg(windows)]
mod win32;

pub use error::{CoreError, UserNotice};
pub use json::{rename_over, write_atomic, write_atomic_linked};
pub use locale::{notice_fill, notice_locale, notice_text, notices, set_notice_locale};
pub use paths::AppPaths;
pub use random::secret;
pub use settings::{AppSettings, ProjectSettings};
#[cfg(windows)]
pub use win32::EndingJob;
