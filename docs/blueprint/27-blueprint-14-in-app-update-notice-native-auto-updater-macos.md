### Blueprint 14 — In-App Update Notice & Native Auto-Updater (macOS & Windows — `10a`)

Privacy-preserving 24 h check against a signed GitHub Releases manifest (`latest.json` + Ed25519 signature, toggleable in `Settings › System & Network`). Surfaces quietly as a **titlebar pill** before `Compile` and a dismissible **Projects Home card** — never a blocking modal — and performs verified native self-updates on both **macOS** (atomic `.app` swap + relaunch) and **Windows** (`spectrum-win-setup --update --pid <pid>`, zero UAC for per-user installs).

Spectrum
— thesis-2026

↑ v3.1.0

▶ Compile | ▾

**Workspace Titlebar Slot (`workspace/view.rs`):** Calm sage pill sits directly before `Compile` only when a newer verified version exists. Clicking opens the Update Sheet.

↑

Spectrum 3.1.0 is ready

You have 3.0.0 • Verified release (42 MB)

Later
Update

**Projects Home Slot (`home/content.rs`):** Slim banner above the project grid; dismissing hides until the next version or 24 h reminder.

-
-
-
-
Update Spectrum**
3.0.0 → 3.1.0

✓ Ed25519 + SHA-256 Verified

WHAT'S NEW IN 3.1.0

- Bidirectional `Code ↔ Canvas` sync across all 5 Diagram Composer studios.

- Citation Standard switcher with automatic preamble rewrite & stale-code cleanup.

- Sync-safe `.spectrum/tex-build/` sweep for OneDrive & Windows.

Downloading & verifying update…**
29.4 / 42.1 MB (70%)

All dirty buffers flush safely before restart • Projects & settings untouched

Skip 3.1.0
Release page ↗
Restart to Update

NATIVE SELF-UPDATE MECHANISM (NO WEBVIEW / NO NSIS)

macOS (Unsigned / Ad-Hoc Atomic `.app` Swap)**

1. Download `Spectrum_3.1.0_aarch64.app.tar.gz` via `reqwest` (no browser `com.apple.quarantine` xattr!) → verify mandatory **Ed25519 + SHA-256**.

2. Extract ad-hoc signed bundle to staging dir (no Developer ID `codesign --strict` gate; check not running from read-only DMG / App Translocation).

3. Flush buffers → detached helper waits on `pid` → atomic swap `/Applications/Spectrum.app` (auto-rollback on error) → `open -n` relaunch.

Windows (Unsigned `spectrum-win-setup --update`)**

1. Download `Spectrum_3.1.0_x64-setup.exe` via `reqwest` (no browser `Zone.Identifier` MOTW → avoids SmartScreen!) → verify mandatory **Ed25519 + SHA-256**.

2. Flush buffers → spawn `setup.exe --update --pid <pid> --silent` and exit `spectrum.exe` to release `.exe`/`pdfium.dll` locks.

3. Extract `zstd` payload to `%LOCALAPPDATA%\Programs\Spectrum` (no UAC) → update Registry version → relaunch.
