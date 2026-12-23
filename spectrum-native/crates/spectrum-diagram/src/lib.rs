//! The Diagram Composer (Blueprint 9): a window of its own with a gallery of starters, then a
//! canvas (Draw) and the file (Code) kept in step, a compiled preview, and Insert as figure.
//!
//! Session 9b builds the frame every studio plugs into ([`studio::Studio`]) and 2.8's file format
//! verbatim ([`format`]); sessions 9c–9e build the five studios in [`studios`]. See `API.md`.

pub mod catalogue;
pub mod draw;
mod files;
pub mod format;
mod i18n;
pub mod preview;
pub mod scene;
pub mod session;
pub mod studio;
pub mod studios;
pub mod units;
mod view;

pub use files::to_system_bin;
pub use format::{
    DIAGRAM_FOLDER, DiagramCode, DiagramLanguage, Drawing, has_drawing, read_diagram_file,
};
pub use preview::{PreviewCompiler, PreviewError, PreviewJob, PreviewOutcome, SheetOutcome};
pub use session::{Opened, Session, Tab};
pub use studio::{ComposerDefaults, Studio, StudioId, Studios};
pub use view::{ComposerEvent, ComposerOptions, ComposerView, KEY_CONTEXT, bind_keys};
