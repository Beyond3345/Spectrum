//! spectrum-win-setup: the Windows installer's screens.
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
        /// The installer window's title and its error boxes' caption.
        WindowTitle,
        /// The face the installer draws its text in (a Windows font that has this language).
        Font,
        /// Where Spectrum is installed.
        InstallFolder,
        /// The button that picks another install folder.
        Browse,
        /// The option to put Spectrum on the desktop.
        DesktopShortcut,
        /// The option to add Spectrum to the Start Menu.
        StartMenu,
        /// The option to open .tex and .typ files with Spectrum.
        Associations,
        /// Uninstalling: the option to remove the `AppData` folders too.
        RemoveData,
        /// The main button on a first installation.
        Install,
        /// The main button for an update: `{version}` is the new version.
        UpdateTo,
        /// The button (and the main button) that reinstalls the files.
        Repair,
        /// The button (and the main button) that removes Spectrum.
        Uninstall,
        /// Returns from Repair or Uninstall to the first page.
        Back,
        /// The main button once the work is done.
        Close,
        /// The subtitle on a fresh installation: `{version}` is the new version.
        SubtitleInstall,
        /// The subtitle on an update, from `{old}` to `{new}`.
        SubtitleUpdateFrom,
        /// The subtitle on an update whose installed version is unknown.
        SubtitleUpdate,
        /// The subtitle on the Repair page.
        SubtitleRepair,
        /// The subtitle on the Uninstall page.
        SubtitleUninstall,
        /// The status line while installing.
        Installing,
        /// The status line while updating.
        Updating,
        /// The status line while repairing.
        Repairing,
        /// The status line while uninstalling.
        Uninstalling,
        /// The status line when the work is done.
        Ready,
        /// The status line when the worker could not start.
        CouldNotStart,
        /// The status line when the work failed.
        CouldNotFinish,
        /// Error: the worker ended without a result.
        StoppedUnexpectedly,
        /// Error: Spectrum did not quit for an update.
        StillOpen,
        /// Error: the chosen folder `{path}` has other files in it.
        Occupied,
        /// Error: Spectrum is installed in `{path}`, not the folder given.
        WrongDirectory,
        /// Error: no Spectrum installation in `{path}`.
        Missing,
        /// Error: the payload has no spectrum.exe.
        Incomplete,
        /// Error: the payload carries the installer's own file `{name}`.
        Reserved,
        /// Error: the `AppData` folder `{path}` holds a project or a redirected folder.
        ProtectedData,
        /// Error: another Setup is running.
        Busy,
        /// Error: the setup .exe has no payload header.
        PayloadHeader,
        /// Error: the payload's format is newer or unknown.
        PayloadFormat,
        /// Error: the payload's offsets are wrong.
        PayloadBounds,
        /// Error: the payload failed its SHA-256 check.
        PayloadChecksum,
        /// Error: the payload has an unsafe entry `{entry}`.
        PayloadUnsafe,
    }
}

#[cfg(test)]
mod tests {
    use super::Key;
    use crate::{Locale, Message};

    // B-309: the Simplified table asked for the Traditional face. Both come with every Windows 10 and 11
    #[test]
    fn each_chinese_installer_asks_for_its_own_face() {
        let font = |locale| Key::Font.text(locale);
        assert_eq!(font(Locale::ZhCn), "Microsoft YaHei UI");
        assert_eq!(font(Locale::ZhTw), "Microsoft JhengHei UI");
        assert_eq!(font(Locale::ZhHk), "Microsoft JhengHei UI");
    }
}
