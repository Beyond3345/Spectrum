## PHASE 6 AI Assistant, Rust Agent Loop & MCP/ACP Workspace
AI Assistant, Rust Agent Loop & MCP/ACP Workspace
Crate: spectrum-ai

#### Exact Implementation Steps

- **Unified Streaming LLM Client (`providers.rs` — port exact API protocols from `apps/backend/src/services/providers.js`):**

- Define a clean `LlmProvider` trait supporting streaming text deltas, reasoning/thinking deltas, tool calls, vision image attachments, and token usage (with `models.dev` 6-hour auto-price cache for cost estimation).

- Support all 4 model roles (`main`, `fast`, `vision`, `references`) and the exact protocol quirks from 2.8.0:

• **OpenAI:** Use the **Responses API** (`reasoning: { effort }`) — Chat Completions refuses tools with effort above `none`.

• **Anthropic:** Use the **Messages API** (`output_config: { effort }`; `thinking: { type: "disabled" }` when effort is `none`).

• **Gemini, OpenRouter, DeepSeek, Moonshot Kimi (+ China region), Z.ai GLM (+ BigModel China), Alibaba Qwen (+ Beijing/HK regions & `enable_thinking`/`thinking_budget`), Ollama (live model list, no key):** Map effort levels accurately to each provider's fields and Spectrum's 6 effort colours (`--eff-off`..`--eff-max`).

- Read/write API keys using the 2.8.0-compatible OS keychain / Windows DPAPI store (`spectrum-core::keystore`).

- **Inline Assistant & Diff Review (`assistant.rs`):**

- Context-aware actions: Explain compile error, Polish, Rewrite, Translate, custom Personas, and AI inline ghost-text autocomplete (debounced request using the `fast` model).

- Return edits as structured search/replace hunks rendered directly in `spectrum-editor` with per-hunk Accept / Reject buttons, optional `checkpointEveryApply`, `compileAfterApply`, and `offerFixAfterApply` automations.

- **Native Agent Workspace, Sandboxing & MCP/ACP (`agent.rs`, `sandbox.rs`, `workspace.rs`, `mcp.rs`, `acp.rs`):**

- Replace LangGraph with an explicit, deterministic Rust state machine (`Plan → ToolCall → Observe → Verify`) with max-step budgets, cancellation tokens, and bundled `skills/` loading.

- **Port exact isolation & security invariants (from `agentSandbox.js` & `agentWorkspace.js`):**

• Enforce **50 MB max single file, 500 MB max project, 10,000 max files**; reject symlinks and hardlinks (`O_NOFOLLOW`, `nlink == 1`).

• Support **Isolated** mode (baseline snapshot + isolated `work/` copy + SHA-256 verified `proposal.json` + 3-way merge on apply) and **Direct** mode (mandatory `before-ai` checkpoint; abort if any exposed file fails backup).

• macOS Seatbelt profile denying `.spectrum`, `.git`, `.claude`, and secret file extensions, with optional host-allowlist local proxy gate (`agentNetwork`) and `com.apple.SecurityServer`/`trustd` rules for `rustls-native-certs`; Windows native restricted sandbox helper (`native/agent-sandbox`).

- Implement MCP client (stdio & Streamable HTTP/SSE) and ACP JSON-RPC bridge for external local agents (OpenCode, Codex, Claude Agent).

- **Agent Workspace UI, Local Adapters, Personas, Skills & Memory (Sessions `6e`, `6f`, `6g`):**

- **`6e` Agent Workspace UI:** Spectrum Agent & Local Agents tabs, transcript cards, plan/questions, chips, image attachments, usage & cost meter, changes tray + **HunkReview / SplitDiffView**, "Send to agent", automations, and Outside Tools switch.

- **`6f` Local Agents & Adapters:** Agent profiles (Claude Code, Codex, OpenCode, Pi, ZCode, DeepSeek Harness), auto-discovery, adapter install/update, Settings › Agents cards, sign-in & refusal handling.

- **`6g` Personas, Skills & Memory:** Custom Personas, bundled & user Skills (per-project & shared), `AGENTS.md` / instruction-file review & approval cards (`InstructionFiles`), and persistent project agent memory.

#### Definition of Done

Streaming chat works across OpenAI, Anthropic, Gemini, and Ollama with native Markdown rendering and one-click Apply Diff in the editor.
Built-in Spectrum agent and at least one external ACP agent + MCP server execute tool calls safely inside an isolated workspace.
