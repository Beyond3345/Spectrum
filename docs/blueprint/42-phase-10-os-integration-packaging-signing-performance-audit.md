## PHASE 10 OS Integration, Packaging, Signing & Performance Audit
OS Integration, Packaging, Signing & Performance Audit
Crate: spectrum-app + scripts/

#### Exact Implementation Steps

- **OS Lifecycle & Polish:**

- Single-instance IPC (Unix domain socket on macOS / named pipe on Windows) so double-clicking a `.tex` or `.typ` file in Finder/Explorer focuses the running window and opens the file.

- Graceful quit flush: intercept `Cmd+Q` / window close to synchronously flush all dirty editor buffers before exit.

- macOS native menu bar, LaunchServices default-handler registration for all 15 extensions in `tauri.conf.json`, window-state persistence (position/size/maximized), and **Verified Native Auto-Updater (`spectrum-core::update`, Blueprint 14 — Unsigned/Ad-Hoc Ready):** 24 h privacy-preserving check against a signed GitHub Releases manifest (`latest.json` + **mandatory Ed25519 signature** via `ed25519-dalek` + SHA-256 archive hash, since builds are currently unsigned on both macOS and Windows), surfacing a quiet Workspace titlebar pill (`↑ v3.x.y` before Compile) and dismissible Projects Home card. Clicking Download & Update downloads via `reqwest` (avoiding browser quarantine/MOTW prompts!), verifies Ed25519 + SHA-256, flushes all dirty buffers, and self-updates natively — on **macOS** via a detached helper that waits for `pid` exit, atomically swaps the ad-hoc signed `/Applications/Spectrum.app` (no Developer ID `codesign --strict` requirement; auto-rollback on error; falls back to opening the DMG if read-only/App Translocation), and relaunches; on **Windows** by launching `Spectrum_<ver>_x64-setup.exe --update --pid <pid> --silent` (zero UAC for per-user `%LOCALAPPDATA%\Programs\Spectrum`) and relaunching.

- **Release Bundling:**

- **macOS (`aarch64-apple-darwin`):** Bundle `Spectrum.app` with `libpdfium.dylib`, bundled engines, dictionaries, templates, skills, and fonts; ad-hoc sign (`codesign --force --deep --sign -`; optional Developer ID / notarization later), package into DMG + `.app.tar.gz`, and sign `latest.json` with the release Ed25519 key in CI.

- **Windows (`x86_64-pc-windows-msvc`):** Package `spectrum.exe` + `pdfium.dll` + `spectrum-win-sandbox.exe` + engines + assets into the modern branded `Spectrum_3.0.0_x64-setup.exe` (`spectrum-win-setup`, unsigned for now; signed in `latest.json` via Ed25519) via GitHub Actions.

- **Performance Gate Audit:**

- Profile with Instruments (macOS) / Tracy / `samply`. Verify: cold start <120ms, idle RAM <90 MB, 120Hz editor typing <4ms p99, PDF cache strictly bounded, zero memory leaks over 30-minute edit/compile soak test.

#### Definition of Done

Signed macOS DMG and modern branded Windows installer/updater/uninstaller (`Spectrum_3.0.0_x64-setup.exe`) for **Spectrum v3.0.0** build reproducibly from CI, pass all performance targets, and ship with updated `engines.json`, `checkers.lock.json`, and `THIRD_PARTY_NOTICES.md`.
