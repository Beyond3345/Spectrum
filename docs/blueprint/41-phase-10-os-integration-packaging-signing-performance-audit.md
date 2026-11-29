## PHASE 10 OS Integration, Packaging, Signing & Performance Audit
OS Integration, Packaging, Signing & Performance Audit
Crate: spectrum-app + scripts/

#### Exact Implementation Steps

- **OS Lifecycle & Polish:**

- Single-instance IPC (Unix domain socket on macOS / named pipe on Windows) so double-clicking a `.tex` or `.typ` file in Finder/Explorer focuses the running window and opens the file.

- Graceful quit flush: intercept `Cmd+Q` / window close to synchronously flush all dirty editor buffers before exit.

- macOS native menu bar, LaunchServices default-handler registration for all 15 extensions in `tauri.conf.json`, window-state persistence (position/size/maximized), and GitHub Releases update checker (`updateService`) that can trigger `spectrum-win-setup --update` on Windows or open the DMG on macOS.

- **Release Bundling:**

- **macOS (`aarch64-apple-darwin`):** Bundle `Spectrum.app` with `libpdfium.dylib`, bundled engines, dictionaries, templates, skills, and fonts; sign with Developer ID, notarize, and package into DMG.

- **Windows (`x86_64-pc-windows-msvc`):** Package `spectrum.exe` + `pdfium.dll` + `spectrum-win-sandbox.exe` + engines + assets into the modern branded `Spectrum_3.0.0_x64-setup.exe` (`spectrum-win-setup`) via GitHub Actions.

- **Performance Gate Audit:**

- Profile with Instruments (macOS) / Tracy / `samply`. Verify: cold start <120ms, idle RAM <90 MB, 120Hz editor typing <4ms p99, PDF cache strictly bounded, zero memory leaks over 30-minute edit/compile soak test.

#### Definition of Done

Signed macOS DMG and modern branded Windows installer/updater/uninstaller (`Spectrum_3.0.0_x64-setup.exe`) for **Spectrum v3.0.0** build reproducibly from CI, pass all performance targets, and ship with updated `engines.json`, `checkers.lock.json`, and `THIRD_PARTY_NOTICES.md`.
