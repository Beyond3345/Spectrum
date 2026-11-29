Spectrum 3.0.0 — Rust & GPUI Rewrite Architecture, Implementation Plan & Code Standard

Spectrum 3.0.0

Rust + GPUI Rewrite Plan

Light
Dark

Rebuild Checklist
0 / 0

Blueprint

1. Goals & Targets
2. Cargo Workspace & Upgrades
2B. Disk Formats & Migration
3. Spectrum Theme & UI Plan
3B. Visual Mockups & GPUI Code

Execution Phases

4. Phases 0–10 (Exact Details)
Phase 0–1: Core & UI Kit
Phase 2–4: Editor, Compile, PDF
Phase 5–7: LSP, AI, Research
Phase 8–11: Git, Convert, Parity, Ship

Governance

5. Windows Build & Parity
6. Unified Code Standard
7. Watch-Outs for Opus 5.5

Target Release: v3.0.0 • Architecture Blueprint • Opus 5.5 Ready

# Rebuilding Spectrum 3.0.0 in Rust & GPUI

A complete, end-to-end engineering blueprint for building **Spectrum v3.0.0** by replacing v2.8.1's
Tauri + React + Node.js/Fastify stack (~188k LOC across WebView and Node sidecar) with a single native, GPU-accelerated
Rust + GPUI desktop application for macOS (Apple Silicon / Metal) and Windows (x64 / DirectX 12) — upgrading all bundled
engines, checkers, and libraries to their latest verified releases while preserving the signature **Spectrum of Colours**
visual identity and 100% on-disk compatibility with existing 2.x projects.

Cold Startup

< 120 ms

vs. ~1.5–3s WebView + Node boot

Idle Memory (RAM)

< 90 MB

vs. ~400–700 MB WebView + V8

Frame Budget

120 Hz (8.3 ms)

Metal / DX12, zero GC pauses

Workspace Crates

17 Crates

Strict acyclic DAG (incl. Win sandbox, setup & xtask)

Section 01
