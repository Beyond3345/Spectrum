## Things to Watch For (Opus 5.5 Execution Playbook & Landmines)

Having **Opus 5.5** build a large Rust + GPUI app is very achievable if you guard against the specific failure modes
that affect long-horizon AI coding in fast-moving Rust ecosystems. Treat these as mandatory guardrails.

#1 Biggest Risk: GPUI API Drift & Hallucinated Signatures

GPUI evolved rapidly across Zed releases (e.g., `Model<T>` & `View<T>` merged into `Entity<T>`;
`WindowContext` split into `&mut Window` + `&mut Context<Self>`; `cx.spawn` closure arguments changed).
**Rule for Opus 5.5:** Pin one exact **GPUI Kit** version and its exact matching `gpui` version/commit in Phase 0 (never mix mismatched `gpui` versions in `Cargo.lock`). Whenever a GPUI or GPUI Kit trait/method fails to compile,
**read the actual local source in `~/.cargo/registry/src` or `~/.cargo/git/checkouts`** instead of guessing from training memory.
