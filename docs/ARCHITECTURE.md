# Architecture

```text
desktop              Native UI: Slint components, page view-models, and action routing
  └ batriq-runtime   Executes engine effects, persists transitions, and notifies the UI
      ├ batriq-engine    Rooms & tasks: pure state transitions from persisted state
      ├ batriq-core      Domain logic: prompts, responses, skills, secrets, diffs & paths
      ├ batriq-net       Live work network graph layout, collision routing & replay
      ├ batriq-code      Built-in native editor core, syntax highlighting, LSP, DAP & Git
      ├ batriq-storage   SQLite WAL persistence, migrations, backups & encryption
      ├ batriq-system    OS integration, AppContainer sandbox, CLIs, hidden browser & MCP
      ├ batriq-bridge    `BatriqLink.exe` Windows Named Pipe bridge for browser integration
      └ batriq-remote    Authenticated local-network protocol for the mobile companion
```

## Core Design Principles

1. **The Engine Never Blocks or Executes I/O (`batriq-engine`):**
   Every transition mutates in-memory serializable state and returns a list of declarative effects (`Do`: query a model, inspect a rendered page, run a sandboxed check, schedule a timer). `batriq-runtime` executes those effects and feeds the results back in; the next step is always derived purely from persisted state. Consequently, terminating the app or losing power at any instant loses zero progress, never repeats side-effecting operations on resume, and allows every decision path to be unit-tested offline.

2. **Unified External World Boundary (`Outside`):**
   All OS, process, filesystem, and model interactions pass through a single `Outside` trait — backed by real system integrations in production and deterministic mocks in automated tests.

3. **UI Decoupling & Off-Thread View Diffing (`desktop`):**
   The Slint window never holds direct engine references. Each screen is projected onto flat data rows (`Row`) constructed off the UI thread, diffed against currently rendered rows, and updated incrementally so only changed rows repaint. Button presses emit compact action tokens parsed by `desktop/src/actions.rs`.

4. **Strict Lock Ordering:**
   `Rooms` → `Bridge` → `Shelf / Sites`. No lock is ever held across an asynchronous wait or I/O operation.

5. **Dedicated Persistence Queue:**
   SQLite writes run sequentially on a dedicated background thread in strict causal order. Transient disk errors are retried and surfaced cleanly to the user without halting in-flight work.
