## PHASE 0 Workspace Bootstrap, GPUI Pinning & Theme Engine
Workspace Bootstrap, GPUI Pinning & Theme Engine
Crates: workspace, spectrum-theme, spectrum-app (skeleton)

#### Exact Implementation Steps

- Initialize Cargo workspace with `resolver = "2"`, `[workspace.package] version = "3.0.0"` (inherited across all 17 crates via `version.workspace = true`), `rust-toolchain.toml` (latest stable Rust), `rustfmt.toml`, `clippy.toml`, and `[workspace.lints]`.

- Run the initial **Dependency Upgrade Audit**: check latest compatible **GPUI Kit** (e.g. `gpui-component`) + matching `gpui` release, latest stable Rust crates, and latest `engines.json` / `checkers.lock.json` upstream versions before locking Phase 0.

- Pin **GPUI Kit** (e.g. `gpui-component`) and its exact matching `gpui` release/rev in `[workspace.dependencies]` (never let Cargo resolve two different `gpui` versions). Verify it compiles on macOS (Metal) and Windows (DX12) with a minimal smoke window before writing any domain code.

- Create the **Tokio Bridge** in `spectrum-app/src/runtime.rs`: a global `OnceLock<tokio::runtime::Runtime>` plus a tiny helper `spawn_tokio(cx, fut)` that runs Tokio futures on the multi-threaded Tokio pool and delivers results back onto GPUI's foreground executor via `oneshot`.

- Implement `spectrum-theme`:

- `AreaHue` enum with all 12 areas from `palette.json` (`Projects`, `Writing`, `Assistant`, `References`, `Composer`, `Circuits`, `Structures`, `Vectors`, `Flow`, `Plots`, `Forms`, `Symbols`).

- `ThemeMode` (`Light`, `Dark`, `System`), `ColourStyle` (`Spectrum`, `Simple`), `SpectrumTheme` global (`impl Global for SpectrumTheme`) holding every surface, text, border, syntax, diff, and effort colour token.

- Write a `sync_kit_theme(&SpectrumTheme, cx)` adapter that pushes Spectrum's Light/Dark tokens and radii into GPUI Kit's global theme on startup and whenever the user toggles appearance.

- `SpectrumGradient` helper for the 6-hue prism bar and Compile split button.

- Bundle SF/Lucide/Fluent monochrome SVG icons into `assets/icons/` and wire a custom GPUI `AssetSource` (using `rust-embed` in release builds, filesystem in debug).

#### Definition of Done

Blank Spectrum window opens in <100ms on macOS (vibrant titlebar with custom traffic-light offset) and Windows, toggling Light/Dark and Spectrum/Simple themes live.
`just check` (fmt + clippy + test) passes cleanly with zero warnings, workspace version is `3.0.0`, and dependency upgrade inventory is recorded.
