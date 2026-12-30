# Changelog

## 3.0.0 (Pre-Release — Active Development)

### Native Rust & Slint Architecture
- **Complete Ground-Up Rewrite:** Replaced legacy web/Node.js runtime with a pure **Rust (`edition 2024`)** deterministic engine, native **Slint** GUI, and single-file **SQLite (`WAL`)** storage.
- **macOS-Inspired Bilingual Design:** Native Dark and Light themes with instant one-click switching between **English (`LTR`)** and **Arabic (`RTL`)**, custom font scaling, Focus Mode, resizable panels, and pinned multi-window project views.
- **Seamless Data Migration:** Safe, verified, read-only import from `v2.12.0` workspaces on first launch without modifying legacy files, plus automated daily backups and per-project database fault isolation.
- **Portable & Standard Installer:** Self-contained Portable edition (`data/` next to `Batriq.exe`) alongside a zero-admin Windows installer (`Batriq-Setup.exe`) and signed-update verification support.

### Multi-Agent Council, Live Network & Autopilot
- **Live Work Network Map (`batriq-net`):** Interactive real-time topology showing active agents, files, skills, tests, dependencies, animated payload trains, 7 filter modes, minimap, search, and zero-token DVR time-travel replay.
- **Live Mid-Execution Steering:** Send guidance while agents are actively working and choose exact delivery timing and target recipients without losing in-flight output.
- **Stall Cards & Automatic Recovery:** Consolidated stall diagnostics (goal, root cause, attempt count) with one-click teammate handoff and automatic single-field plan repair.
- **Full Autopilot ("Hand Over the Project"):** Configurable execution depth tiers, design tiers, autonomy gates, scheduled start times, working hours, and a concise Return Summary when you come back.
- **Virtual Specialists & Meetings:** Custom agent personas, ready-made engineering/design/QA crew templates, blind competitions, on-demand council meetings, and per-task performance scorecards.

### Built-In Native Code Editor, Design Studio & Quality Lab
- **Native Code Editor (`batriq-code`):** On-demand Slint code editor with file tree, split panes, syntax highlighting, multi-cursor, project search/replace preview, LSP client, DAP debugger, integrated terminal (`PowerShell`/`CMD`/`WSL`), Git integration, and an optional VS Code companion extension.
- **8 Smart Coding Assistant Modes:** *Ask*, *Edit*, *Agent*, *Plan*, *Review*, *Debug*, *Council*, and *Autocomplete* with hunk-level diff approval and secret-redacted terminal error diagnosis.
- **Design Studio & 3-Way Design Contest:** Competing visual prototypes prior to coding, multi-viewport isolated previews, click-on-screenshot visual change framing (PNG & JPG), and Figma design-token reader.
- **Quality Lab & "Prepare to Ship":** Automated unit/integration/UI testing, accessibility & viewport checks, requirement-to-evidence gating, and one-click release builder (builds, docs, license/secret audits, `.zip` bundles, and local Git commit/PR preparation).

### Security, Memory, Skills & Ecosystem
- **Defense-in-Depth Sandboxing:** Granular per-project/agent/tool permissions, Windows **AppContainer + Job Object** untrusted code isolation, `.env`/secret redaction, optional at-rest database encryption with recovery codes, and an emergency project kill switch.
- **Project Time Machine:** Visual checkpoint timeline, automatic pre-edit snapshots, side-by-side diffs with author/reason attribution, per-agent isolated workspaces, conflict merge review, and non-destructive project Recycle Bin.
- **Project Brain & Local RAG:** Scoped global/project/agent/team memory with explicit user consent, incremental local file indexing, keyword search, and optional local embedding semantic search.
- **Skills Hub, Add-on SDK (`v1.1`) & MCP:** 17,446 offline curated skills across 545 collections, prompt-injection sanitization, zero-network JavaScript Add-on SDK, `stdio` & `Streamable HTTP` MCP servers, local LLM support (`Ollama`, `LM Studio`, `llama.cpp`), and multi-account management.
