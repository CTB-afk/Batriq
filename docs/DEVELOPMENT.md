# Development Guide

## Prerequisites

- **Rust Toolchain:** Pinned automatically via [`rust-toolchain.toml`](../rust-toolchain.toml) (`rustfmt` + `clippy`).
- **MSVC Build Tools:** Visual Studio C++ Build Tools with the Windows 10/11 SDK.
- **Node.js 20+:** Required for building/testing `extension/` and running local mock test harnesses.
- **Python 3.10+:** Required for parallel test and UI journey runners in `scripts/`.

## Workflows & Environment Variables

- `.\scripts\dev.ps1`: Launches Batriq against isolated `.test-data` storage using simulated agents (`scripts/pretend/`). Real user data under `%LOCALAPPDATA%\Batriq` is never touched.
- `scripts/look.sh <name> [port]`: Launches a headless automated UI inspection session. Drive and inspect elements with `python scripts/press.py list|click|write|key|shot|scroll` and `scripts/watch.py`.
- **Stopping Test Instances Safely:** Always stop headless test sessions using `.\scripts\look-stop.ps1` (or by specific PID). **Never** terminate processes globally by name (`Batriq.exe`), as a user's installed copy shares the same executable name.
- **Override Variables:**
  - `BATRIQ_DATA`: Custom data directory path.
  - `BATRIQ_PIPE`: Custom Named Pipe identifier for isolated bridge testing.
  - `BATRIQ_OLD`: Path to legacy v2 data directory for migration testing.
  - `BATRIQ_FAKE`: Path to a simulated agent executable for deterministic tests.

## Internationalization & Bidirectional Slint Layout

- All Slint UI strings are authored in English inside `@tr("...")`, with Arabic translations maintained in `desktop/lang/ar/`. Engine diagnostic messages map through `desktop/src/pages/said.rs`. Two automated test suites enforce 100% translation coverage in both languages.
- Note on Slint alignment: `start` in Slint always resolves to physical left. Always use `Theme.rtl` or text-natural alignment together with `layout-order: Theme.at(n)` so layouts mirror properly between LTR and RTL.
