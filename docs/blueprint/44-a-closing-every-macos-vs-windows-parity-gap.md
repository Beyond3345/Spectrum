### A. Closing Every macOS vs. Windows Parity Gap

Capability |
Spectrum 2.8.0 on Windows |
Spectrum 3.0.0 Native Rust Solution (Parity Target) |

**Windows Sandbox Worker** |
External C# `Worker.cs` compiled with `csc.exe`; AppContainer only. |
Replace `Worker.cs` with a pure-Rust crate (`spectrum-win-sandbox` using `windows-sys`) built into the workspace. Supports **AppContainer + Job Object** (for native binaries & Rust tools) and an optional **Restricted Token + Low Integrity (`S-1-16-4096`) + Job Object** tier for Node/npm agents that hit AppContainer global named-pipe `EACCES`. |

**Local Agents (Codex, Claude Agent, OpenCode, Pi, ZCode, DeepSeek Harness)** |
Node-based agents disabled due to Node's `\\.\pipe\uv-*` AppContainer stall; no Spectrum tools; Isolated-only; `.cmd` shims blocked. |

1. Spectrum's MCP tools server is now **pure Rust** (no Node/libuv global pipe bug) → works inside Windows isolation.

2. Support both native `.exe` discovery (`Program Files`, `%LOCALAPPDATA%\Programs`, Scoop, Winget, Cargo) and `.cmd`/Node agents via the Low-Integrity Restricted Token + Job Object tier.

3. Enable **Direct editing** (with mandatory `before-ai` checkpoint) and full Spectrum tools on Windows.
|

**Untrusted Compile & Draft Preview Confinement** |
Unconfined on Windows (relies only on TeX restricted shell escape; Biber/MakeIndex can read outside draft; Markdown draft PDF preview disabled). |
Run untrusted LaTeX, Typst, Biber, Pandoc, and Markdown draft compiles inside `spectrum-win-sandbox` (Job Object + restricted read/write ACLs limited to draft, build cache, and TeX/engine folders + `CREATE_NO_WINDOW`). Unlocks **Markdown draft PDF before/after preview** on Windows. |

**Per-Agent Network Host Allowlist** |
macOS only (via Seatbelt `gatePort`). |
Run the same Rust local HTTP/CONNECT proxy gate (`agent_network`) on Windows: deny direct internet in sandboxed child (drop `internetClient` AppContainer capability / set proxy env + loopback exemption to gate port only) so Windows enforces the exact same host allowlist. |

**API Key Storage** |
Spawns `powershell.exe` to call .NET `ProtectedData` on `keys.dpapi`. |
Call Win32 `CryptProtectData` / `CryptUnprotectData` directly in-process via `windows-sys` — zero PowerShell latency, 100% compatible with existing 2.8.0 `keys.dpapi`. |

**Window Chrome & Vibrancy** |
WebView2 solid window; macOS gets Liquid Glass / vibrancy. |
GPUI DirectX 12 / Blade rendering with Windows 11 **Mica / Acrylic** backdrop (gracefully falling back to solid surfaces on Windows 10 or Reduce Transparency), custom titlebar controls, and crisp Fluent monochrome SVG icons. |
