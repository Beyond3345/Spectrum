### B. Modern Branded Windows Installer, Updater & Uninstaller (`spectrum-win-setup`)

Replace Tauri's dated, generic NSIS wizard with a **modern, Spectrum-branded Rust + GPUI Windows installer**
(`Spectrum_3.0.0_x64-setup.exe`) carrying an embedded `zstd`-compressed payload. No NSIS required!

Visual Design & Branding

- Sleek borderless/rounded modern window following Windows 10/11 Light & Dark mode (with Mica backdrop on Win11).

- Embeds the **redesigned Spectrum 3.0.0 logo** from `spectrum-v3-icons/app-icon.png` (rendered in the installer header UI) and `spectrum-v3-icons/icon.ico` (embedded as the Win32 `.exe` resource icon via `winresource` in `build.rs` — macOS uses `spectrum-v3-icons/icon.icns`), paired with a subtle 6-hue top hairline and clean mono progress bar.

- Clean single-card flow (no multi-page "Next → Next → Next" legacy wizard): version badge (`v3.0.0`), install path picker, and concise toggles (Desktop shortcut, Start Menu, register `.tex` / `.typ` file associations).

Smart Lifecycle Modes (Install / Update / Repair / Uninstall)

- **Auto-detect existing installs:** Inspects `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Spectrum` and existing binaries (including 2.8.x Tauri installs!).

- **Seamless Update (e.g. 2.8.x → 3.0.0):** Gracefully signals running Spectrum to flush & exit, cleans out stale 2.8.x files (Node/WebView/old DLLs), installs v3.0.0 atomically, and preserves all user projects, settings, and `keys.dpapi`.

- **Clean Reinstall / Repair:** Re-extracts & verifies SHA-256 of all binaries/DLLs/assets without touching user data.

- **Clean Uninstall:** Registered in Windows Apps & Features (`DisplayIcon`, `DisplayVersion = 3.0.0`, `UninstallString = "...\spectrum-setup.exe" --uninstall`); removes shortcuts, registry keys, file associations, and install dir — with an opt-in checkbox for app cache/settings (and **never** deletes `~/Documents/Spectrum`).

- **Silent Automation Flags:** Supports `--silent`, `--update`, `--repair`, `--uninstall` for in-app auto-updates and Winget.

### C. Simplified Windows Build Toolchain & Step-by-Step Build Guide (v3.0.0)

Eliminating Tauri, Node.js, `node-gyp`, Python, C#, and NSIS cuts the Windows toolchain down to just **3 tools**
(compared to 6+ in 2.8.0's `docs/BUILDING_ON_WINDOWS.md`):

```
# 1. One-time Windows 10/11 x64 setup (PowerShell)
winget install Git.Git Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

# In a new PowerShell session:
rustup default stable-x86_64-pc-windows-msvc
git config --global core.autocrlf false   # REQUIRED: dictionaries & templates must keep LF endings!

# 2. Fetch pinned Windows binaries (Tectonic, Typst, Pandoc, PDFium DLL, CJK fonts) & build TexLab
cargo run -p spectrum-xtask -- fetch-deps --target x86_64-pc-windows-msvc
cargo run -p spectrum-xtask -- build-texlab --target x86_64-pc-windows-msvc  # cached in %LOCALAPPDATA%\spectrum-build

# 3. Compile, test & verify (Hunspell C++ & Harper Rust compile automatically via Cargo!)
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 4. Build release binary + Windows sandbox worker + branded self-extracting installer
cargo build --release --target x86_64-pc-windows-msvc -p spectrum-app -p spectrum-win-sandbox -p spectrum-win-setup
cargo run -p spectrum-xtask -- package-windows --version 3.0.0
# Output: target\x86_64-pc-windows-msvc\release\bundle\Spectrum_3.0.0_x64-setup.exe
```

### D. Mandatory Windows Packaging & CI Requirements

- **Continuous Windows CI from Phase 0:** Keep `.github/workflows/windows.yml` green on every phase (running `cargo fmt --check`, `cargo clippy`, `cargo test --workspace`, and the Windows sandbox integration tests — including junction/symlink escape tests matching `agent-preview.test.js`).

- **Bundled Runtime Files Beside `spectrum.exe`:** Ship `pdfium.dll` (SHA-256 verified), `spectrum-win-sandbox.exe`, `tectonic.exe`, `typst.exe` + `vcruntime140.dll`, `texlab.exe` (built with static CRT where possible), and `assets/` (`dictionaries/`, `templates/`, `skills/`, `vendor/xjyutping`, fonts).

- **GPL 3.0 Compliance (TexLab):** Just as in 2.8.0, attach the exact SHA-256-verified `texlab-<ver>-source.tar.gz` and updated `SHA256SUMS.txt` alongside `Spectrum_3.0.0_x64-setup.exe` on every GitHub Release.

- **Zero Console Flashes & Safe Paths:** Every child process spawned on Windows must set `.creation_flags(0x0800_0000)` (`CREATE_NO_WINDOW`); handle Windows file locking gracefully (atomic rename with short retry for AV scanners) and reject NTFS junctions/reparse points in agent workspaces.

Section 06
