//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::WindowTitle => "Spectrum Setup",
        Key::Font => "Segoe UI",
        Key::InstallFolder => "Install folder",
        Key::Browse => "Browse…",
        Key::DesktopShortcut => "Desktop shortcut",
        Key::StartMenu => "Start Menu",
        Key::Associations => "Associate .tex / .typ",
        Key::RemoveData => "Remove Spectrum settings and cache",
        Key::Install => "Install",
        Key::UpdateTo => "Update to {version}",
        Key::Repair => "Repair",
        Key::Uninstall => "Uninstall",
        Key::Back => "Back",
        Key::Close => "Close",
        Key::SubtitleInstall => "Install Spectrum v{version} (Native Rust + GPUI)",
        Key::SubtitleUpdateFrom => "Update detected: v{old} → v{new} (Native Rust + GPUI)",
        Key::SubtitleUpdate => "Update Spectrum to v{version} (Native Rust + GPUI)",
        Key::SubtitleRepair => "Restore Spectrum’s installed files",
        Key::SubtitleUninstall => "Remove Spectrum from this Windows account",
        Key::Installing => "Installing Spectrum…",
        Key::Updating => "Updating Spectrum…",
        Key::Repairing => "Repairing Spectrum…",
        Key::Uninstalling => "Uninstalling Spectrum…",
        Key::Ready => "Spectrum is ready.",
        Key::CouldNotStart => "Setup could not start.",
        Key::CouldNotFinish => "Setup could not finish.",
        Key::StoppedUnexpectedly => "Setup stopped unexpectedly",
        Key::StillOpen => "Spectrum is still open. Close it before running Setup again.",
        Key::Occupied => {
            "Choose a dedicated Spectrum installation folder. {path} already contains other files."
        }
        Key::WrongDirectory => {
            "Spectrum is already installed in {path}. Use that folder for servicing."
        }
        Key::Missing => "A Spectrum installation was not found in {path}.",
        Key::Incomplete => "The setup payload does not contain spectrum.exe.",
        Key::Reserved => "The setup payload contains a reserved installer file: {name}",
        Key::ProtectedData => {
            "Cannot remove app data from {path} because it contains a project or a redirected folder."
        }
        Key::Busy => "Another Spectrum Setup operation is in progress.",
        Key::PayloadHeader => {
            "The setup executable has an invalid or missing Spectrum payload header"
        }
        Key::PayloadFormat => "The setup executable uses an unsupported payload format",
        Key::PayloadBounds => "The Spectrum payload has invalid bounds",
        Key::PayloadChecksum => "The Spectrum payload failed SHA-256 verification",
        Key::PayloadUnsafe => "The Spectrum payload contains an unsafe entry: {entry}",
    }
}
