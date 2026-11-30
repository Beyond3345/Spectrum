## Windows Build Guide & macOS / Windows Feature Parity Plan

In Spectrum 2.8.0, Windows lagged behind macOS in several critical areas (documented in `docs/WINDOWS_AGENT_CHECKS.md`
and `apps/backend/src/services/compileSandbox.js`): Node-based agents stalled on libuv named pipes inside Windows AppContainer,
local agents lacked Spectrum's tools and Direct editing, compiles and Markdown draft previews ran unconfined, and host allowlists were macOS-only.
**The v3.0.0 Rust rewrite is our opportunity to bring Windows to near-100% parity with macOS** while dramatically simplifying the Windows build.
