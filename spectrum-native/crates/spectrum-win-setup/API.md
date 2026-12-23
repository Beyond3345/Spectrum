# spectrum-win-setup

Spectrum's per-user x64 Windows installer. Run a packaged `Spectrum_<version>_x64-setup.exe`
without flags to open the installer card. It selects Install, Update or Repair from the
registered installation and the packaged version. The installed `spectrum-setup.exe`
retains the payload for offline repair and uninstall.

- `--update [--pid <id>] [--silent] [--no-relaunch]` updates an existing installation.
  With a PID, Setup waits for Spectrum to exit and asks its window to close after five seconds.
- `--repair [--silent]` replaces installed files from the verified payload.
- `--uninstall [--silent] [--remove-data]` removes registered integration and managed files.
  The optional flag removes the two AppData `Spectrum` folders. Legacy data and projects remain.
- `--dir <path>` selects a dedicated installation directory.
- Silent failures set a nonzero exit code and append to
  `%LOCALAPPDATA%\com.beyond3345.spectrum\update.log`. A silent update with `--pid` that fails also writes why to
  `update-failed.txt` there (`spectrum_core::update::windows::take_failure` shows it once) and, unless Spectrum never
  quit or another Setup is at work, starts the version still in place.
- Only this Spectrum's entry, folder and shortcuts are taken for its own (`migrate::{is_ours, holds_spectrum}`); beside
  another vendor's Spectrum it uses the entry `Beyond3345.Spectrum` and `Spectrum (Beyond3345).lnk`.
- An upgrade from 1.5.1 to 2.8.1 takes away what only those installed (`migrate::{V2_FILES, V2_FOLDERS}`), never a
  name the new payload has, nor `data` and `tex`, where a person may have added files. A folder holding any name 2.x didn't put there, a project or a link stays whole and is
  named in `update.log`; all of it comes back when the upgrade fails.
- An uninstall starts only while none of the installed programs runs; it closes nothing itself.

The cross-platform library provides `cli::Options::parse`, `migrate::{is_ours, holds_spectrum, stage_legacy}` and
`payload::{pack, open}`. The payload is a zstd tar stream followed by a 64-byte footer.
`open` verifies the compressed stream before returning a `Payload` for extraction.
The xtask invokes the host setup binary's internal `--pack-payload <stub> <dir> <out>`
entry point. Use `cargo xtask package-windows --version <v> --out <dir>` for a full release.
