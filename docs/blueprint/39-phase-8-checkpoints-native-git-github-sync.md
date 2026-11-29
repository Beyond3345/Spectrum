## PHASE 8 Checkpoints, Native Git & GitHub Sync
Checkpoints, Native Git & GitHub Sync
Crate: spectrum-git

#### Exact Implementation Steps

- **Local Checkpoints (`checkpoints.rs`):**

- Use `git2` (libgit2 statically linked) to initialize/commit/tag project checkpoints without requiring a system `git` binary.

- Render side-by-side or unified word-level diffs using `similar` with Spectrum's `--diff-added` / `--diff-removed` tokens and one-click restore.

- **GitHub Device Flow & Private Sync (`github.rs`):**

- Implement GitHub OAuth Device Flow using Spectrum's existing client ID `Ov23lictk8ESvCDcCwyF` (no client secret, overridable via `SPECTRUM_GITHUB_CLIENT_ID`), storing the token in OS keychain / Windows DPAPI.

- Push/pull private project repositories and settings-sync repo with conflict detection and clear recovery UI.

#### Definition of Done

Creating, diffing, and restoring checkpoints takes <50ms; GitHub Device Flow signs in and syncs a private repo cleanly.
