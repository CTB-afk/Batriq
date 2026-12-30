# Contributing to Batriq

Thank you for your interest in contributing to **Batriq**! Batriq is an open-source native desktop AI workspace and multi-agent orchestrator built with **Rust**, **Slint**, and **SQLite**.

Anyone can build, run, extend, and test Batriq completely offline and for free using our built-in simulated agents — **no paid AI subscriptions or API keys are required.**

---

## Table of Contents

1. [Ways to Contribute](#ways-to-contribute)
2. [Development Environment Setup](#development-environment-setup)
3. [Running & Testing Locally](#running--testing-locally)
4. [Architecture & Engineering Rules](#architecture--engineering-rules)
5. [Building Sandboxed Add-ons (JavaScript SDK)](#building-sandboxed-add-ons-javascript-sdk)
6. [Pull Request Checklist](#pull-request-checklist)

---

## Ways to Contribute

- **Rust Engine & Runtime (`crates/batriq-*`):** Improve multi-agent scheduling, conflict merging, memory/RAG indexing, LSP/DAP client features, or performance.
- **Native Slint UI (`desktop/`):** Polish layouts, animations, keyboard navigation, high-DPI scaling, or accessibility metadata.
- **Model Connectors & Local LLMs (`crates/batriq-system`):** Expand support for official CLIs (`Claude Code`, `Codex`, `Antigravity`), `Ollama`, `LM Studio`, `llama.cpp`, `OpenCode`, and MCP servers.
- **JavaScript Add-on SDK & Skills (`sdk/`, `seed/`):** Build sandboxed tools (`SDK v1.1`), starter templates, or curated skill collections.
- **Cross-Platform & Mobile Companion Ports (`companion/`, `docs/PLATFORMS.md`):** Help port and test platform abstractions (`win.rs`, `shell.rs`, Unix domain sockets, `pty`) on Linux, macOS, Android, and iOS.
- **Testing & Documentation (`scripts/`, `docs/`, `desktop/lang/`):** Add deterministic unit/journey tests, improve documentation, or refine English and Arabic translations.

---

## Development Environment Setup

### Prerequisites (Windows 10 / 11 x64)

- **Rust Toolchain:** Automatically pinned via [`rust-toolchain.toml`](rust-toolchain.toml) (includes `rustfmt` and `clippy`).
- **MSVC Build Tools:** Visual Studio C++ Build Tools + Windows 10/11 SDK.
- **Node.js 20+:** Used to type-check/bundle the optional browser bridge extension (`extension/`) and run local mock test harnesses.
- **Python 3.10+:** Used by the parallel test runner (`scripts/tests.py`) and UI journey runner (`scripts/journeys.py`).

### One-Time Setup

```powershell
git clone https://github.com/CTB-afk/Batriq.git
cd Batriq
.\scripts\setup.ps1
```

---

## Running & Testing Locally

Batriq strictly isolates development runs from real user installations (`%LOCALAPPDATA%\Batriq` is never touched during development or testing):

```powershell
# Launch Batriq with isolated data (.test-data/) and simulated AI agents
.\scripts\dev.ps1

# Run full verification: rustfmt, clippy (-D warnings), Rust tests, and extension tests
.\scripts\test.ps1

# Run fast incremental Rust test suites (re-runs only changed targets; set ALL=1 to force all)
python scripts/tests.py

# Run automated end-to-end UI journeys against the real Slint application
python scripts/journeys.py
```

> **Safety Rule on Windows:** Never kill processes globally by image name (`Batriq.exe`), because a developer may have a real installed copy running simultaneously. Always close headless UI test instances via `.\scripts\look-stop.ps1` or by specific PID.

---

## Architecture & Engineering Rules

1. **Pure Deterministic Engine (`crates/batriq-engine`):**
   - `batriq-engine` must **never** perform I/O, sleep, or block on network/disk calls.
   - Every transition mutates serializable state and returns declarative `Do` actions executed by `batriq-runtime` through the `Outside` trait (`docs/ARCHITECTURE.md`).
2. **UI Thread Discipline (`desktop/`):**
   - Slint view models (`Row` lists) are computed off the UI thread, diffed against current state, and applied incrementally so 5,000+ message threads remain smooth.
3. **Bilingual English (`LTR`) & Arabic (`RTL`) Parity:**
   - Wrap all user-facing UI strings in `@tr("...")` and add the corresponding translation under `desktop/lang/ar/`. Automated tests fail if any string is left untranslated in either language.
   - In Slint, `start` always means physical left. Use `Theme.rtl` and `layout-order: Theme.at(n)` so layouts mirror cleanly in both directions.
4. **No Machine-Specific Paths or Leaked Secrets:**
   - Never hardcode personal absolute paths (`C:\Users\...`) in code, scripts, or fixtures. `scripts/package.ps1` scans compiled artifacts and aborts if local paths are detected.
5. **No Fake Progress or Dead Controls:**
   - Every button in the UI must be wired to a real engine action and covered by a test or UI journey.

---

## Building Sandboxed Add-ons (JavaScript SDK)

You can extend Batriq without recompiling Rust by writing a sandboxed JavaScript add-on (`addon.json` + `main.js`). See [`docs/SDK.md`](docs/SDK.md) and [`sdk/examples/`](sdk/examples/) for full working examples (`word-counter` and `csv-summary`).

---

## Pull Request Checklist

Before opening a Pull Request:

- [ ] `cargo fmt --all -- --check` passes with zero diffs.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes with zero warnings.
- [ ] Relevant Rust tests (`python scripts/tests.py`) and UI journeys (`python scripts/journeys.py`) pass.
- [ ] If UI text changed, both English and Arabic translations are updated and verified in Light and Dark themes.
- [ ] No hardcoded local machine paths, credentials, or third-party secrets are included.
