<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/batriq/batriq-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/batriq/batriq-light.svg">
  <img alt="Batriq Logo" src="assets/batriq/Original-transparent.png" width="128">
</picture>

# Batriq

**A native desktop multi-agent engineering workspace where Claude, ChatGPT / Codex, Gemini, and local LLMs collaborate as one coordinated team on your repositories — powered by the official developer CLIs on your own subscriptions, with optional official APIs, MCP, and local models.**

[![CI](https://github.com/CTB-afk/Batriq/actions/workflows/ci.yml/badge.svg)](https://github.com/CTB-afk/Batriq/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/CTB-afk/Batriq?include_prereleases&label=Release&style=for-the-badge&color=8b5cf6)](https://github.com/CTB-afk/Batriq/releases)
[![Status: Active Development](https://img.shields.io/badge/Status-Active%20Development%20(WIP)-f59e0b?style=for-the-badge)](#development-status--progress)
[![Overall Progress: 93%](https://img.shields.io/badge/Feature%20Progress-93%25%20(177%2F191)-2563eb?style=for-the-badge)](#development-status--progress)
[![Engine: Rust + Slint + SQLite](https://img.shields.io/badge/Stack-Rust%20%7C%20Slint%20%7C%20SQLite-0f172a?style=for-the-badge)](#how-batriq-works)
[![License: MIT](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge)](LICENSE)

*Native Windows desktop application (`v3.0.0-dev`) — Pure Rust engine & Slint UI. Zero Electron, zero WebView UI wrapper, and zero Node.js runtime. No network port stays open by default.*

[Project Idea](#the-idea-behind-batriq) •
[Product Showcase](#product-showcase) •
[Development Progress](#development-status--progress) •
[How It Works](#how-batriq-works) •
[Complete Feature List](#complete-feature-list) •
[Contribute & Develop](#contributing--extending-batriq)

</div>

---

> [!IMPORTANT]
> ### Project Status: Under Active Development (`v3.0.0 Pre-Release`)
> **Batriq is actively being built, refined, and verified in the open.** The entire `v3.0` native Rust engine, Slint user interface, SQLite storage layer, built-in code editor, design studio, and 21 feature stages are implemented in code and verified against deterministic test harnesses (`177/191` roadmap items verified, `14/191` partial). The project is currently in its **Windows Desktop-First Readiness & Live Sign-Off** phase ahead of signed releases and Linux/macOS/mobile builds.
>
> - **Official Pre-Release Downloads & SHA-256 Verification:** Download `Batriq-Setup.exe` or `Batriq-Portable.zip` from **[GitHub Releases](https://github.com/CTB-afk/Batriq/releases)** — every release is built on GitHub Actions from public source commits and published with **SHA-256 hashes** so you can check that your download matches the published build. Releases are not code-signed yet.
> - **Tested With Real Accounts & Simulated Agents:** Batriq has been run end to end with real **Claude (Claude Code)**, **ChatGPT (Codex CLI)**, and **Gemini** accounts on small sample projects (such as a coffee-shop website), and is verified daily against `240` deterministic Rust parity tests and automated UI journeys using simulated agents. Larger real-world projects are the next testing milestone.
> - **Open Source & Open to Everyone (`MIT License`):** Anyone can fork, run, test, and extend Batriq locally using built-in simulated agents — **no paid AI subscriptions or API keys are required to build or test the codebase.** See [Contributing & Extending Batriq](#contributing--extending-batriq) and [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

## Product Showcase

<div align="center">
  <img src="docs/images/batriq-demo.gif" alt="Batriq v3.0 Product Showcase — Multi-Agent Council, Live Work Network, DVR Replay, Native Code Editor, 17,446 Skills, MCP & Quotas" width="100%">
  <p>
    <em>13-chapter live capture from the native Rust + Slint desktop binary (`~150 MB RAM`, zero Electron/WebView).</em><br>
    <a href="docs/images/batriq-demo.mp4"><strong>Watch / Download Full-Resolution HD Showcase Video (`batriq-demo.mp4`)</strong></a>
  </p>
</div>

### Interface Gallery (100% Native Slint UI)

| Launch Workspace & Live Agent Readiness | Full Autopilot ("Hand It Over") Controls |
| :---: | :---: |
| <img src="docs/images/home-en-dark.png" alt="Batriq Home Workspace and Agent Quotas" width="480"> | <img src="docs/images/autopilot-en-dark.png" alt="Batriq Full Autopilot Delegation Tiers" width="480"> |
| **Multi-Agent Council, Peer Review & Live Steering** | **Live Work Network Topology (`127 Files · 90 Reviews`)** |
| <img src="docs/images/council-en-dark.png" alt="Batriq Multi-Agent Council and Audit Plan" width="480"> | <img src="docs/images/network-en-dark.png" alt="Batriq Live Work Network Dark Theme" width="480"> |
| **1-Click Stall Diagnosis, Minimap & Peer Handoff** | **Built-In Native Rust/Slint Code Editor (`batriq-code`)** |
| <img src="docs/images/network-stall-en-dark.png" alt="Batriq Stall Diagnosis and Minimap" width="480"> | <img src="docs/images/editor-en-dark.png" alt="Batriq Native Code Editor" width="480"> |
| **Sandboxed Add-on SDK (`v1.1`), MCP & Connectors** | **Official CLI Integration, Quotas & Light Theme** |
| <img src="docs/images/tools-mcp-en-dark.png" alt="Batriq Add-on SDK and MCP Connectors" width="480"> | <img src="docs/images/network-en-light.png" alt="Batriq Live Work Network Light Theme" width="480"> |

---

## Development Status & Progress

Batriq tracks engineering progress directly from source code and automated test suites rather than estimates (`docs/roadmap/FEATURE_MATRIX.md`, `FEATURE_PARITY.md`, and `docs/desktop/READINESS.md`).

### Overall Milestone Progress

![Overall Feature Matrix Progress](https://geps.dev/progress/93?dangerColor=ef4444&warningColor=f59e0b&successColor=3b82f6)

- **Feature Roadmap (Stages 01–21):** **`93%` (`177 / 191` features completely implemented & verified in test journeys; `14 / 191` partial; `0` missing)**
- **v2-to-v3 Native Rust & Slint Rewrite:** **`100%` (`9 / 9` migration phases complete; `240 / 240` golden behavioral parity scenarios passing)**
- **Live Work Network Visualization (`batriq-net`):** **`95%` (`42 / 42` UI journey assertions passing; final release hardware profiling remaining)**
- **Desktop-First Live Hardware & Account Sign-Off:** **`35%` (Stages `00–04` active; awaiting physical multi-account, microphone, and code-signing checks)**

### Subsystem Progress Breakdown

| Subsystem / Milestone | Progress | Ratio | Current State |
| :--- | :--- | :---: | :--- |
| **Core Multi-Agent Council Engine** | `████████████████████` **100%** | `240/240` | Deterministic state machine & golden parity verified |
| **Full Autopilot & Away Mode** | `████████████████████` **100%** | `37/37` | Stages 05 & 21 complete; crash-safe resume verified |
| **Security, Permissions & AppContainer Sandbox** | `████████████████████` **100%** | `11/11` | Stage 01 complete; OS-level process & path isolation |
| **Project Time Machine & Isolated Workspaces** | `████████████████████` **100%** | `9/9` | Stage 02 complete; visual timeline, diffs & conflict merge |
| **Project Management, Kanban & Quotas/Budgets** | `████████████████████` **100%** | `16/16` | Stages 04 & 09 complete; DAG tasks, schedules & caps |
| **Quality Assurance Lab & Release Packager** | `████████████████████` **100%** | `14/14` | Stages 06 & 18 complete; hidden browser & multi-stack builds |
| **Live Work Network Map (`batriq-net`)** | `███████████████████░` **95%** | `42/42` | 7 modes, live packet trains, DVR replay & minimap ready |
| **Project Brain, Multi-Tier Memory & Local RAG** | `██████████████████░░` **89%** | `8/9` | Keyword RAG verified; live local embedding model optional |
| **AI Providers, Local LLMs & Multi-Account** | `██████████████████░░` **88%** | `7/8` | CLIs, extension, Ollama/LM Studio & vault implemented |
| **Native Code Editor (`batriq-code`) & AI Aide** | `█████████████████░░░` **84%** | `16/19` | Editor, LSP, DAP, Git & 8 AI modes ready (WSL/live autocomplete pending) |
| **Design Studio & Skills/Add-on Hub (SDK 1.1)** | `█████████████████░░░` **87%** | `13/15` | 17,446 offline skills, JS sandbox & MCP ready (live Figma key optional) |
| **UX, Accessibility, Voice & Conversations** | `████████████████░░░░` **82%** | `14/17` | Bilingual RTL/LTR, themes & PDF export ready (physical mic/2nd monitor pending) |
| **Windows Installer, Portable & Signed Updates** | `██████████████░░░░░░` **71%** | `5/7` | Installer & portable builds ready; awaiting public signing certificate & Linux/macOS hosts |
| **Remote Mobile Companion (`companion/`)** | `█████████████░░░░░░░` **67%** | `4/6` | Encrypted pairing & Windows simulator ready; Android/iOS SDK builds pending |

> **Why are 14 items marked "Partial"?** Every partial item is already implemented and tested against local mock servers or simulated harnesses, and only awaits physical hardware or external credentials (such as a physical microphone test, a secondary monitor, WSL installed on the host, a live Figma/GitHub token, an Authenticode signing certificate, or macOS/Android build toolchains — documented transparently in [`docs/roadmap/GAPS.md`](docs/roadmap/GAPS.md) and [`BLOCKERS.md`](BLOCKERS.md)).

---

## The Idea Behind Batriq

Most AI coding tools either lock you into a single model's blind spots or force you to manually copy files, diffs, and prompts across separate terminal windows and tools for **Claude Code**, **Codex**, **Gemini**, and local models.

**Batriq unifies multi-model software engineering in one native desktop workspace:**

1. **Multi-Agent Orchestration Across Official Tools & Local Models:** Batriq brings **Claude** (via official **Claude Code** CLI or API), **ChatGPT / Codex** (via official **Codex** CLI or API), **Gemini** (via official **Antigravity** CLI or API), and local offline models (**Ollama**, **LM Studio**, **`llama.cpp`**) into a single coordinated engineering council — using your existing official developer CLI sign-ins or encrypted OS-vault API credentials.
2. **Debate, Build, Peer-Review, and Verify:** Instead of trusting a single model's first draft, you describe your goal once. The agents clarify ambiguities, debate architecture, split tasks by specialty, write code in isolated workspaces, **peer-review each other's diffs**, and **test the rendered application in an isolated headless browser and test lab** before claiming a project is finished.
3. **100% Native Performance & Local Ownership:** Rebuilt from the ground up in **Rust (`edition 2024`)**, **Slint** (native GPU/CPU UI with a clean macOS-inspired aesthetic), and **SQLite (WAL)**. There is no Electron, no WebView UI shell, no Node.js runtime, and no telemetry. Network ports open only for features you turn on, such as the local-network mobile companion, a project's dev-server preview, or a sign-in callback on `127.0.0.1`. It launches in **~90–390 ms**, idles at **~150 MB RAM**, and scrolls 5,000+ message conversations smoothly.

---

## How Batriq Works

### 1. Official CLIs, APIs, Local Models & Secure User Channels

Batriq never asks for your passwords, never reads browser cookies or raw session tokens, and always authenticates through vendor-native flows or the Windows OS Credential Vault:

| Provider / Ecosystem | Primary Official Developer CLI | Official API & Local Endpoints | Optional User-Driven Workflows |
| :--- | :--- | :--- | :--- |
| **Claude (Anthropic)** | Official **Claude Code** CLI | Anthropic API / OpenRouter (OS Vault) | User-authenticated bridge or manual clipboard handoff |
| **ChatGPT / Codex (OpenAI)** | Official **Codex** CLI | OpenAI API / OpenRouter (OS Vault) | User-authenticated bridge or manual clipboard handoff |
| **Gemini (Google)** | Official **Antigravity** CLI | Gemini / OpenAI-compatible API | User-authenticated bridge or manual clipboard handoff |
| **Local LLMs (Offline)** | **Ollama**, **LM Studio**, **`llama.cpp`** | Local inference (`127.0.0.1`) | 100% air-gapped local-only privacy mode |

- **Official Developer CLIs First:** Sign in once through each vendor's official CLI login flow. Batriq protects subscription-backed CLI runs from accidental ambient environment-variable billing and reads remaining quota directly from CLI status output without wasting tokens.
- **Named-Pipe Local IPC (`BatriqLink.exe`):** Optional browser Native Messaging uses **Windows Named Pipes** scoped strictly to the current Windows user — zero open TCP/localhost ports.
- **OS Credential Vault & Manual Handoff:** Optional API keys are sealed in the Windows system credential store, and a full manual copy/paste handoff mode is built in for strict air-gapped environments.

### 2. End-to-End Autonomous Project Lifecycle

```mermaid
flowchart LR
    A["1. Your Idea or Existing Folder"] --> B["2. Clarification & 3-Way Design Contest"]
    B --> C["3. Council Debate & Dependency Plan"]
    C --> D["4. Isolated Coding & Live Steering"]
    D --> E["5. Cross-Model Peer Review"]
    E --> F["6. Headless Browser & Quality Lab"]
    F --> G["7. Verified Result & Release Package"]
    E -- "Rejected (up to 3x) or Stalled" --> D
    F -- "Missing Req or Failing Test" --> D
```

1. **Intake & Clarification:** Point Batriq at a new or existing project folder (system directories are automatically blocked). The council inspects your stack, asks targeted pre-execution questions (or proceeds with documented reversible assumptions), and can pitch **3 competing UI design directions** before writing application code.
2. **Council Debate & Planning:** Agents debate architectural trade-offs, raise formal objections, and reach a ruling (where **automated test results always outrank majority voting**). Tasks are organized into a dependency-checked plan (with cycle detection, Kanban board, timeline, and manual assignee override).
3. **Isolated Execution & Mid-Run Steering:** Agents work in isolated per-agent workspaces so your unsaved manual edits are never overwritten, and untrusted project code runs inside a Windows **AppContainer + Job Object** sandbox. In **Full Permission** mode the agent CLIs run with their own full tool access, and staying inside the project is an instruction rather than an enforced lock (see [`docs/PERMISSIONS.md`](docs/PERMISSIONS.md)). While they work, you can send **live steering instructions** (apply immediately, at the next safe checkpoint, or to a specific member).
4. **Cross-Agent Peer Review & Stall Recovery:** No agent grades its own homework when teammates are available. A second model audits every file diff. If an agent stalls or hits a quota ceiling, Batriq surfaces a single **Stall Card** (goal, root cause, attempt count) for one-click handoff — or auto-hands off according to your rules. After 3 review rejections, the decision escalates cleanly to you.
5. **Quality Lab & Requirement Gate:** Before marking work complete, Batriq opens web pages in an isolated zero-network hidden browser (testing both desktop and mobile viewports), runs project unit/integration suites, checks visual diffs, and verifies every requirement item-by-item. Missing files or failing tests block premature delivery.

### 3. Crash-Proof Deterministic Engine

Internally, `batriq-engine` **never blocks, sleeps, or performs I/O**. Every step takes the persisted state plus an incoming event, mutates state deterministically, and returns a list of declarative actions (`Do`: ask an agent, inspect a page, run a sandboxed test, set a timer). `batriq-runtime` executes those actions through a unified `Outside` trait, persists every transition to SQLite (`WAL` + `synchronous = FULL`), and computes the next step from saved state.

Because of this design:
- **Force-closing the app or losing power mid-project loses zero progress** and never repeats side-effecting commands when resumed.
- **Every single engine decision can be replayed and unit-tested 100% offline** in milliseconds using deterministic mock implementations of `Outside`.

---

## Complete Feature List

### 1. AI Council, Virtual Staff & Team Modes
- **Unified Multi-Model Council:** Run Claude, ChatGPT, and Gemini together, pick a custom subset, or use a single model for quick edits without unnecessary debate overhead.
- **Custom Virtual Specialists & Templates:** Create specialized virtual staff members with custom names, avatars, personas, responsibilities, permissions, primary/fallback models, and ready-made crew templates (Architecture, Product, Frontend, Backend, QA, Security, Release).
- **Virtual Meeting Room & Blind Competitions:** Convene an on-demand council meeting on any topic, or run anonymous blind competitions where agents propose independent solutions and you pick a winner or merge the best parts.
- **Performance Scorecards:** Track model accuracy, test pass rates, error frequency, speed, and cost per task category.
- **Interactive Animated Characters:** Three reactive council characters reflect live agent state in the header (with subtle or zero-motion accessibility options).

### 2. Full Autopilot ("Hand Over the Project") & Away Mode
- **4 Execution Depth Tiers:** *Rapid Prototype*, *Complete Project*, *Professional Project*, and *Production-Grade with Maximum Polish* — each with explicit scope, testing depth, and exclusions.
- **4 Design Direction Tiers:** *Clean & Minimal*, *Professional*, *Bespoke / High-Craft*, or *Follow Existing Brand Kit* (attach logos, references, and anti-examples).
- **Granular Autonomy Controls:** Choose *Approve Every Stage*, *Approve Major Decisions Only*, or *Autonomous Execution Within Delegation* (never treating silence as unauthorized consent).
- **9 Independent Autopilot Toggles:** Logic completion, brand identity, assets/imagery, full screen/route coverage, visual audit, automated test generation, self-improvement loops, independent reviewer, and release packaging.
- **"I'm Stepping Away" Mode & Schedules:** Set scheduled start times, active working hours, loop/budget circuit breakers, and return to a concise **Morning / Return Summary** of everything accomplished and any decisions awaiting you.

### 3. Live Interactive Work Network Map (`batriq-net`)
- **Real-Time Project Topology:** Watch your project unfold as a live interactive graph showing active agents, files, skills, tests, dependencies, and who is waiting on whom.
- **Animated Payload "Trains":** Every file handoff, diff, skill load, decision, and test result travels along routed tracks with attempt IDs, payload badges, congestion side-tracks, and click-to-isolate journey inspection.
- **7 View Modes, Minimap & Search:** Filter by overview, file transfers, stalls & steering, skills, test gates, performance, or tabular event log — complete with keyboard navigation and a minimap for large repositories.
- **Zero-Token DVR Time-Travel Replay:** Scrub backward to any timestamp (`2:00`, `5:10`, or `Live`) to inspect exact historical node states and counters. Pausing or replaying the network map never pauses actual execution and **sends zero model requests / consumes zero tokens**.

### 4. Built-In Native Code Editor (`batriq-code`) & Smart AI Coding Assistant
- **Lightweight On-Demand Rust/Slint Editor:** Loads instantly when needed with full mixed Arabic/English (`RTL`/`LTR`) text editing and large-file support.
- **Full IDE Essentials:** File tree explorer, tabs, horizontal & vertical split panes, syntax highlighting, line numbers, code folding, multi-cursor editing, session persistence, external change detection, and project-wide search & replace with batch preview.
- **LSP & DAP Debugging:** Language Server Protocol support (completions, go-to-definition, references, rename, formatting, live diagnostics) and Debug Adapter Protocol support (breakpoints, stack inspection, Problems & Output panels).
- **Integrated Terminal & Git:** Built-in terminal (`PowerShell`, `CMD`, and `WSL` when available), Git diff viewer, branch management, and an optional **VS Code Companion Extension** (`editors/vscode/`) to jump straight to any file and line without bloated embeds.
- **8 Smart Coding Assistant Modes:** *Ask*, *Edit*, *Agent*, *Plan*, *Review*, *Debug*, *Council* (escalate a code selection to the full council), and *Autocomplete* — featuring multi-file hunk-by-hunk diff accept/reject, secret-redacted terminal error diagnosis, test/doc generation, and language conversion.

### 5. Design Studio & Visual Point-and-Edit
- **3-Direction Design Contest:** Compare three distinct visual prototypes side-by-side before committing to implementation.
- **Multi-Viewport Isolated Preview:** Preview pages across Mobile, Tablet, and Desktop viewports using isolated rendering tools without embedding a heavy browser inside Batriq's native UI.
- **Click-on-Screenshot Visual Editing:** Click, frame, draw, or pin comments directly onto a rendered screenshot (PNG/JPG) to tell agents *exactly* which UI element to change, plus Before/After & Reference-vs-Result sliders.
- **Brand System & Figma Connector:** Manage project color palettes, typography, icons, wireframes, responsive contrast checks, and read design tokens via authorized Figma keys.

### 6. Quality Assurance Lab & One-Click Release Builder ("Prepare to Ship")
- **Automated Multi-Layer Testing:** Runs unit, integration, and end-to-end suites tailored to the project stack, testing interactive forms, invalid inputs, multi-step flows, responsive viewports, Arabic/English layouts, Light/Dark themes, and screenshot regression diffs.
- **Strict Traceability Report:** Maps every user requirement to concrete test evidence (`Verified`, `Pending Verification`, `Partial`, or `Blocked`) and offers **"Complete Missing Items Only"** without touching working code.
- **"Prepare to Ship" Packager:** Auto-detects project type (Rust, Node.js, .NET, static web, etc.), runs release builds and installers where supported, generates `README` / user guides / changelogs, audits dependencies & licenses, scans for leaked secrets, packages clean `.zip` artifacts, and prepares local Git commits / PR drafts (never pushing to remotes without explicit approval).

### 7. Project Time Machine, Isolated Workspaces & Crash-Safe Storage
- **Visual Project Time Machine:** Browse automatic pre-edit checkpoints and named manual restore points, compare versions side-by-side (text & visual diffs with author and reason), branch from historical snapshots, and restore single files or the entire project while protecting manual edits.
- **Per-Agent Isolated Workspaces:** Agents can work in isolated copies of the repository (no Git dependency required) with automatic conflict detection, merge review cards, and pre-accept test verification.
- **Single-File SQLite WAL Storage & Corruption Isolation:** All app data lives in one local SQLite database with daily backups, one-click backup/restore, non-destructive project Recycle Bin (never deletes your disk files), seamless one-time migration from `v2.12.0`, and automatic per-project fault isolation so a damaged record never prevents Batriq from opening.
- **Optional At-Rest Database Encryption:** Seal your conversation logs and database on disk with authenticated encryption and an offline recovery code.

### 8. Project Brain, Multi-Tier Memory & Local RAG
- **4 Scoped Memory Tiers:** Global user preferences, per-project architectural memory, per-agent notes, and shared team decisions — with strict cross-project isolation.
- **Explicit Consent & Secret Rejection:** Nothing is ever saved to memory or skills without your explicit approval, and anything resembling an API key, token, password, or private email is automatically rejected.
- **Local Indexing & Context Compression:** Incremental local codebase/document indexing, file dependency & impact mapping, contradiction/staleness detection, long-chat context summarization, forbidden-file exclusion lists (`don't read / don't index`), keyword search, and optional local embedding semantic search.

### 9. Skills Hub, Sandboxed Add-on SDK (`v1.1`) & MCP Tools
- **17,446+ Built-In Offline Skills:** Browse and search **545 curated skill collections (17,446 skills)** compiled directly into the standalone binary, import collections via URL/file/folder, or build custom versioned skills interactively with the council.
- **Prompt-Injection Sanitizer:** External skill guides are treated strictly as static text; hidden imperative instructions aimed at hijacking models are automatically stripped and reported to you.
- **Zero-Trust JavaScript Add-on SDK (`v1.1`):** Write single-file `.batriq` / JSON+JS add-ons that execute inside a zero-network, empty-profile headless sandbox. Every `host.read`, `host.write`, `host.fetch` (allowlisted `https` hosts only), and `host.list` call is checked live against user permissions, with isolated dry-run testing and 8-version rollback history.
- **Model Context Protocol (MCP) & Connectors:** Connect local `stdio` or `Streamable HTTP` MCP servers (every tool defaults to *"Ask Me"*), local SQLite inspection, and optional GitHub, GitLab, and Figma connectors.

### 10. Security, Granular Permissions & Windows AppContainer Sandboxing
- **Per-Project, Per-Agent & Per-Tool Policy Matrix:** Independently control Read, Write, Delete, Terminal, Network, and Outside-Workspace access (*Allow Once*, *Project Scope*, or *Deny*) with live enforcement at execution time and a redacted audit log.
- **OS-Level Sandboxing for Untrusted Project Code (`shut.rs`):** Untrusted project runs (not the agent CLIs themselves) execute inside a zero-capability **Windows AppContainer + Job Object** sandbox restricting filesystem, credential, network, CPU, memory, and child-process escape.
- **Local-Only Air-Gapped Mode & Emergency Kill Switch:** Force 100% local offline operation with zero outbound requests, lock the app when away, and hit the **Emergency Project Stop** button at any moment to halt queues and terminate spawned child processes cleanly.

### 11. Quota Protection, Cost Budgets & Resource Profiles
- **Personal Quota Floor:** Reserve a percentage of your subscription quota for yourself (e.g., pause automated council work at `30%` remaining and auto-resume when the quota window resets, or hand off to an authorized teammate).
- **Daily, Monthly & Per-Project Budgets:** Set hard caps on requests, wall-clock duration, review rounds, and reported token/cost budgets across *Eco*, *Balanced*, and *Maximum Quality* profiles, plus system *Power Saver* mode and live CPU/RAM diagnostics.

### 12. Rich Conversations, Bilingual UX & Remote Mobile Companion
- **macOS-Inspired Bilingual UI:** Native Dark & Light themes, customizable fonts/colors/zoom, full **English (`LTR`)** and **Arabic (`RTL`)** switching in one click with proper mixed bidirectional text rendering, multi-window project pinning, Focus Mode, `Ctrl+Shift+P` Command Palette, and `Ctrl+K` Universal Search.
- **Branching & Rich Markdown Chats:** Multiple chats per project, non-destructive branching from any historical message, message pinning, `@file` mentions, `/skill` commands, personal prompt library, Markdown + tables + code blocks + LaTeX math, drag-and-drop attachments, voice input/TTS, and full **Markdown & Arabic/English PDF export**.
- **Local-Network Mobile Companion (`companion/` & `batriq-remote`):** Optional standalone Slint mobile companion architecture with authenticated local pairing, remote progress & screenshot viewing, expiring action approval/denial cards, and remote emergency stop — without opening public ports or granting arbitrary shell control.

---

## Architecture & Workspace Layout

```text
Batriq/
├── desktop/                # Native Slint GUI, pages, bilingual i18n (en + ar), themes & accessibility
├── crates/
│   ├── batriq-core/        # Pure domain logic: prompts, parsing, skills shelf, secrets, merges & budgets
│   ├── batriq-engine/      # Pure deterministic state machine: rooms, council debate, autopilot & rights
│   ├── batriq-runtime/     # Action executor (`Outside`), thread orchestration, guards & save queue
│   ├── batriq-net/         # Live interactive work network layout, collision routing, animation & replay
│   ├── batriq-code/        # Native code editor core, syntax highlighting, LSP client, DAP & Git integration
│   ├── batriq-storage/     # SQLite WAL engine, schema migrations, encryption seal, backups & RAG index
│   ├── batriq-system/      # Windows integration, AppContainer sandbox, CLIs, hidden browser, MCP & add-ons
│   ├── batriq-bridge/      # `BatriqLink.exe` Windows Named Pipe bridge for the browser extension
│   └── batriq-remote/      # Authenticated remote pairing & protocol for the mobile companion app
├── extension/              # Manifest V3 browser extension (TypeScript) connecting web AI tabs via Named Pipes
├── editors/vscode/         # Optional lightweight VS Code companion extension
├── companion/              # Standalone Slint mobile companion app & desktop simulator
├── sdk/                    # Batriq Add-on SDK v1.1 templates and working examples (`word-counter`, `csv-summary`)
├── installer/              # Zero-dependency native Windows setup & uninstaller (built with Windows built-in C#)
├── seed/                   # Curated skill collection credits (`CREDITS.md`)
├── scripts/                # PowerShell & Python automation, UI journey runners, benchmarks & `pretend/` mocks
└── docs/                   # Deep-dive technical documentation, architecture, security & roadmap evidence
```

---

## Contributing & Extending Batriq

**Batriq is built so that any developer can explore, customize, extend, and contribute to it.** Whether you are a Rust systems programmer, a UI/UX designer, a TypeScript extension author, a prompt/skill curator, or someone testing edge cases, there is a clear place for you to build.

### Ways Anyone Can Contribute

1. **Core Rust Engine & Native Slint UI (`crates/*`, `desktop/`):**
   Improve multi-agent scheduling, refine Slint components, optimize memory/rendering performance, or expand screen-reader and keyboard accessibility.
2. **Build Sandboxed Add-ons with the JavaScript SDK (`sdk/`):**
   Anyone who knows basic JavaScript can add new agent tools in minutes without touching Rust! Create a folder with `addon.json` and `main.js`:
   ```javascript
   // main.js — runs inside Batriq's zero-network sandbox with runtime permission checks
   batriq.tool("count-words", async (args, host) => {
     const text = await host.read(args.file);
     return { file: args.file, words: text.trim().split(/\s+/).length };
   });
   ```
   Load and test it live inside Batriq via **Skills → Tools → Add an add-on… → Test in Sandbox**. See [`docs/SDK.md`](docs/SDK.md) and [`sdk/examples/`](sdk/examples/).
3. **Curate Skills, Crew Templates & Workflows (`seed/`, `sdk/templates.json`):**
   Create reusable domain skills, specialist agent personas, and starter project templates that users can import or export as `.batriq` bundles.
4. **Model Connectors, LSP/DAP Support & MCP Integrations (`batriq-system`, `batriq-code`):**
   Help expand local LLM runners (`Ollama`, `LM Studio`, `llama.cpp`, `OpenCode`), add smooth setup guides for additional Language Servers and Debug Adapters, or test MCP servers.
5. **Cross-Platform & Mobile Companion Ports (`companion/`, `docs/PLATFORMS.md`):**
   While current official verification follows a **Windows Desktop-First** discipline, contributors with Linux, macOS, Android SDK/NDK, or Xcode setups are encouraged to help test and harden cross-platform builds.
6. **Automated UI Journeys, Localization & Documentation (`scripts/`, `desktop/lang/`, `docs/`):**
   Add deterministic end-to-end UI tests, polish English and Arabic phrasing (both languages are enforced by automated completeness tests so no string goes untranslated!), or translate technical docs.

### Zero-Cost, Offline-First Developer Setup

You **do not** need paid Claude, ChatGPT, or Gemini subscriptions, API keys, or even an internet connection after setup to develop and test Batriq:
- Running in development or test mode automatically uses **isolated `.test-data/` directories** (never touching `%LOCALAPPDATA%\Batriq`) and **deterministic simulated AI agents & mock websites** (`scripts/pretend/`).

#### Prerequisites (Windows 10 / 11)
- **Rust Toolchain** (automatically pinned via [`rust-toolchain.toml`](rust-toolchain.toml) with `rustfmt` and `clippy`)
- **Visual Studio C++ Build Tools (MSVC)** + **Windows 10/11 SDK**
- **Node.js 20+** (used only to bundle the browser extension and run local mock test servers)
- **Python 3.10+** (used for parallel test runners and automated UI journey drivers)

#### Quickstart Commands (PowerShell)

```powershell
# 1. Clone the repository
git clone https://github.com/CTB-afk/Batriq.git
cd Batriq

# 2. One-time environment & extension setup
.\scripts\setup.ps1

# 3. Launch Batriq in isolated development mode (uses `.test-data` & simulated agents)
.\scripts\dev.ps1

# 4. Run formatting, Clippy lints, unit/integration suites & golden parity tests
.\scripts\test.ps1

# 5. Build optimized release binaries (`Batriq.exe` & `BatriqLink.exe`)
.\scripts\build.ps1

# 6. Full verification + package installer, portable zip & SHA-256 checksums into `dist/`
.\scripts\release.ps1
```

#### Targeted Testing Tips for Contributors
- Run fast incremental Rust & UI tests (re-runs only changed suites unless `ALL=1` is set):
  ```powershell
  python scripts/tests.py
  python scripts/journeys.py
  ```
- Note on Slint RTL/LTR layout rules: In Slint, `start` always resolves to physical left — use `Theme.rtl` and `layout-order: Theme.at(n)` so every screen mirrors cleanly between English (`LTR`) and Arabic (`RTL`).
- All user-facing UI strings live inside `@tr("...")` with complete translations in `desktop/lang/ar`; automated translation tests ensure 100% parity between English and Arabic.

### Contribution Workflow

1. **Fork** the repository and create a focused feature or bugfix branch (`git checkout -b feat/your-feature`).
2. **Develop** against isolated test data (`.\scripts\dev.ps1`) — never hardcode machine-specific paths (`package.ps1` automatically rejects binaries containing local developer paths).
3. **Verify** your changes with `cargo fmt --check`, `cargo clippy`, and the relevant test suite or UI journey (`python scripts/tests.py` / `python scripts/journeys.py`).
4. **Open a Pull Request** explaining what changed, how it was tested, and screenshots or journey logs if it updates the Slint UI.

---

## Documentation Index

| Document | Topic |
| :--- | :--- |
| [`docs/INSTALLATION.md`](docs/INSTALLATION.md) | Installing Batriq (Setup `.exe` vs. Portable edition) |
| [`docs/MIGRATION.md`](docs/MIGRATION.md) | Seamless automatic data migration from v2.12.0 |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Pure state-machine design, `Outside` trait, lock ordering & UI diffing |
| [`docs/SECURITY.md`](docs/SECURITY.md) & [`docs/PERMISSIONS.md`](docs/PERMISSIONS.md) | Named pipes, sandbox boundaries, secret redaction & user permissions |
| [`docs/PROVIDERS.md`](docs/PROVIDERS.md) & [`docs/EXTENSION.md`](docs/EXTENSION.md) | Official CLIs, browser extension protocol & zero-API-key safeguards |
| [`docs/SDK.md`](docs/SDK.md) | Building sandboxed JavaScript add-ons and connecting MCP servers |
| [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) & [`docs/BUILD.md`](docs/BUILD.md) | Dev environment variables, headless UI automation & release packaging |
| [`docs/TESTING.md`](docs/TESTING.md) & [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) | Test suites, 240 golden parity checks, startup & 5,000-message benchmarks |
| [`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md) | Common setup, CLI login, and troubleshooting solutions |

---

## License, Credits & Governance

- **License:** Distributed under the OSI-approved [**MIT License**](LICENSE).
- **Community & Security:** Please review [`CONTRIBUTING.md`](CONTRIBUTING.md), [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md), [`SECURITY.md`](SECURITY.md), and [`CHANGELOG.md`](CHANGELOG.md).
- **Skill Credits:** Pre-packaged community skills remain the property of their respective authors — full attribution is listed in [`seed/CREDITS.md`](seed/CREDITS.md).
- **Third-Party Notices:** Open-source Rust and TypeScript library notices are compiled in [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
