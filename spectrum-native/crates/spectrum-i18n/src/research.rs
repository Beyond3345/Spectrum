//! Research, References, Insights, To-dos, Checkpoints and Versions, Insert floats, GitHub and
//! Git, Review, Convert and Jyutping.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// The sidebar's Research tab.
        Research,
        /// The References list.
        References,
        /// The sidebar's To-dos tab.
        Todos,
        /// Checkpoints, the saved states of a project.
        Checkpoints,
        /// Tools › Versions.
        Versions,

        // ── group A: Research and References (research/*, references/*) ──
        // ── end group A ──

        // ── group B: Insights, To-dos, Checkpoints and Versions ──
        // ── end group B ──

        // ── group C: Insert figure and table, Review ──
        // ── end group C ──

        // ── group D: GitHub and Git, Convert, Jyutping, grammar panel, Logs and Tools ──
        // ── end group D ──
    }
}
