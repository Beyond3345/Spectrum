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
- Silent failures set a nonzero exit code and append to `%LOCALAPPDATA%\Spectrum\update.log`.

The cross-platform library provides `cli::Options::parse`, `migrate::clean_legacy` and
`payload::{pack, open}`. The payload is a zstd tar stream followed by a 64-byte footer.
`open` verifies the compressed stream before returning a `Payload` for extraction.
The xtask invokes the host setup binary's internal `--pack-payload <stub> <dir> <out>`
entry point. Use `cargo xtask package-windows --version <v> --out <dir>` for a full release.
