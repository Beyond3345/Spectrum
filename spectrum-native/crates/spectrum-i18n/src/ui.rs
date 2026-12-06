//! spectrum-ui's own words: the shared widgets (dialogs, toasts, the palette, menus, rows).
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// A dialog's Cancel button.
        Cancel,
        /// The Undo action on a toast.
        Undo,
        /// The hint at the end of the palette's field.
        EscToClose,
        /// A picker menu's trigger before anything is chosen.
        Choose,
        /// A split button's menu half, named for screen readers and its tooltip.
        MenuOptions,
        /// The sidebar's tab strip: the project's files.
        SidebarFiles,
        /// The sidebar's tab strip: Research and References.
        SidebarResearch,
        /// The sidebar's tab strip: the project's to-dos.
        SidebarTodos,
    }
}
