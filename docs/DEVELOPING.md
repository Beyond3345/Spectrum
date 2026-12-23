# Developing Spectrum

This document covers building Spectrum from source, its configuration and the layout of the repository. What Spectrum does is described in the [user guide](USER_GUIDE.md).

Since version 3.0 Spectrum is a native Rust application drawn with [GPUI](https://www.gpui.rs) through gpui-kit. There is no Node.js, web view or local server in it.

## Building from source

Building on a Mac requires Rust through rustup and Xcode. The Rust version and its targets are pinned in `spectrum-native/rust-toolchain.toml`, and rustup installs them the first time. All commands run in `spectrum-native`.

1. Run `cargo xtask fetch-pdfium` once, which downloads the pinned PDFium and checks its SHA-256
2. Run `cargo run` to build and open Spectrum
3. Run `cargo xtask check` before a commit, which checks the formatting, runs clippy with warnings as errors and runs all the tests

`cargo run` opens your own projects and settings, the same ones the installed Spectrum uses. A build run this way finds Tectonic, Typst, TexLab and pandoc on the `PATH`, or in the folder `SPECTRUM_ENGINES` names.

`cargo xtask check-windows` runs clippy for Windows from a Mac, with [cargo-xwin](https://github.com/rust-cross/cargo-xwin), so code only Windows compiles is checked as well.

## Building the installers

| Command | What it makes |
| --- | --- |
| `cargo xtask package-mac` | the signed app, the DMG and the archive the updater uses, on an Apple silicon Mac |
| `cargo xtask package-windows` | the x64 installer, on Windows or on an Apple silicon Mac with cargo-xwin |
| `cargo xtask package-linux` | the x86_64 `.tar.gz` |

Each takes `--version` and `--out`. The engines that go in are pinned with their SHA-256 sums in `spectrum-native/assets/engines.json`, and a sum that differs stops the build. `cargo xtask make-manifest` and `cargo xtask sign-manifest` write and sign the `latest.json` that Spectrum's updater reads. The [xtask notes](../spectrum-native/crates/spectrum-xtask/API.md) describe every step.

[Building Spectrum on Windows](BUILDING_ON_WINDOWS.md) and [WINDOWS_TEST_RELEASE.md](WINDOWS_TEST_RELEASE.md) were written for the 2.x versions.

## Configuration

Everything has a place in Settings, so none of these variables is needed for ordinary use. The three for the model can also be in a `.env` file in Spectrum's data folder, which Settings › System & Network shows.

| Variable | Purpose |
| --- | --- |
| `SPECTRUM_LLM_ENDPOINT` | OpenAI-compatible endpoint for the main model |
| `SPECTRUM_LLM_API_KEY` | its API key |
| `SPECTRUM_LLM_MODEL` | its model name |
| `SPECTRUM_PYTHON` | the Python used for DDGS web search |
| `SPECTRUM_MERMAID_CLI` | the Mermaid CLI (`mmdc`), when it is not on the `PATH` |
| `SPECTRUM_GITHUB_CLIENT_ID` | client id of the OAuth app (with Enable Device Flow) that Settings › GitHub signs in with. An empty one turns one-click sign-in off |

These are for development and tests, and name where a build looks for what the installed app carries.

| Variable | Purpose |
| --- | --- |
| `SPECTRUM_ENGINES` | folder with `tectonic`, `typst`, `texlab` and `pandoc` |
| `SPECTRUM_PDFIUM` | the PDFium library |
| `SPECTRUM_TEMPLATES`, `SPECTRUM_SKILLS` and `SPECTRUM_DICTIONARIES` | the folders of those names |
| `SPECTRUM_UPDATE_URL` | a stand-in for GitHub's latest release when testing the updater |

## Repository layout

- `spectrum-native` is the application, one Cargo workspace. Its crates are in `spectrum-native/crates`, each with an `API.md` that describes it: `spectrum-app` is the application itself, `spectrum-ui` and `spectrum-theme` its controls and colours, and `spectrum-i18n` every string in each language,
- `spectrum-native/assets` holds the icons and the pinned versions of PDFium and the engines,
- `templates` holds the bundled LaTeX, Typst and Markdown templates,
- `skills` holds the agent skills that ship with Spectrum, with their licences (see Personas and skills in the [user guide](USER_GUIDE.md)),
- `dictionaries` holds the spell-check dictionaries, with their licences,
- `native` holds Hunspell's source and
- `vendor` holds xjyutping, the LaTeX package for Jyutping.

Read `spectrum-native/CODING_STANDARD.md` before changing code, and `spectrum-native/DECISIONS.md` for why things are the way they are.
