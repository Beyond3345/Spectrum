# spectrum-xtask API

Build tasks, run from `spectrum-native/` as `cargo xtask <command>` (alias in `.cargo/config.toml`).
No library: the commands are the API.

- `check`: the gate (`cargo fmt --all --check`, clippy `-D warnings` on every target, `cargo test --workspace`).
- `fetch-pdfium [--target <triple>]`: the pinned PDFium (`assets/pdfium.json`), SHA-256 checked, into
  `target/pdfium/<triple>/`, where spectrum-pdf's tests and a dev build find it.
- `package-mac [--version <v>] [--out <folder>]` (Apple silicon Mac only; `v` defaults to the workspace version,
  `folder` to `OpenPrism/builds` beside the main checkout):
  1. `cargo build --release -p spectrum-app --target aarch64-apple-darwin` with `SPECTRUM_VERSION=<v>`
     (the app's `spectrum_app::VERSION`, shown in Settings and `spectrum --version`).
  2. `target/bundle/Spectrum.app` from `package_mac/plan.rs::layout()`: `MacOS/spectrum` (rpath
     `@executable_path/../Frameworks`), `MacOS/{tectonic,typst,texlab}` (beside the executable, where
     `spectrum_compile::bundled_dir` looks), `Frameworks/libpdfium.dylib` (id `@executable_path/../Frameworks/libpdfium.dylib`,
     found by `spectrum_pdf::find_library`), `Info.plist` (`plan::info_plist`: bundle id, 2.8's document types,
     category, macOS 13.5), `Resources/icon.icns`, `Resources/{dictionaries,templates,skills}` from the repo,
     `Resources/fonts/cjk` (2.8's six CJK fonts and licences).
     Engines are kept in `target/engines/<triple>/<name>-<version>`: 2.8's `src-tauri/binaries/<name>-<triple>`
     (this worktree's or the main checkout's) when `--version` reports the manifest's version, else the
     `assets/engines.json` archive, SHA-256 checked. Fonts are kept in `target/fonts`, SHA-256 checked against
     2.8's `apps/backend/src/data/fonts.json` (from 2.8's build cache or downloaded).
  3. Signs inside out with the hardened runtime: Developer ID Application when the keychain has one (with
     `--timestamp`), else ad hoc. Entitlements: `plan::ENTITLEMENTS`. Never notarises.
  4. `hdiutil` UDZO DMG (app + `/Applications` link, volume "Spectrum 3.0.0 beta 1") as
     `<folder>/Spectrum_<v>_aarch64.dmg` and `<dmg>.sha256` (`shasum` format).
  5. `package_mac/verify.rs`: mounts the DMG read-only, copies the app to a temp folder and checks the
     Applications link, `codesign --verify --deep --strict`, `lipo -archs` (arm64 only), `otool -L` (system
     libraries only, PDFium's id), `spectrum --version`, and a launch with an empty HOME and `RUST_LOG=info`
     whose "bundled resources" log line must point inside the bundle and which must log "window open".
     Prints PASS/FAIL per check; a failure keeps the temp copy and its `launch.log`.
