# Performance & Benchmarks

Measured on Windows x64 using Release builds with isolated test datasets (`scripts/measure.ps1`, `scripts/smooth.ps1`, and `scripts/soak.ps1`) and deterministic mock agents.

## Cold/Warm Startup & Baseline Footprint (`v3.0.0` vs. Legacy `v2.12.0`)

| Metric | Batriq 3.0.0 (Full Native App) | Legacy 2.12.0 (Engine Only, pre-WebView2) |
| :--- | :--- | :--- |
| **Launch to Visible Window** | `356–390 ms` (cold) / `41–87 ms` (warm) | `~350 ms` (backend only, excluding WebView2 startup) |
| **Total Memory (RAM)** | `134–164 MB` (entire app + UI) | `83 MB` (backend only, excluding WebView2 processes) |
| **Idle CPU Usage** | `0% – 1.6%` of a single core (with subtle/off motion) | Not measured |
| **5,035-Message Thread Open** | `166 ms` window ready, `167 MB` RAM | Not measured |
| **Installed Footprint** | `130–160 MB` (including 17,446 offline skills) | `163 MB` |

## Why Large Projects & Long Chats Stay Fast

- **Virtualized Viewport Rendering:** Only visible rows are painted by Slint.
- **Off-Thread Row Diffing:** View models build on background threads; only row deltas cross onto the UI thread.
- **Display-Sized Thumbnails:** Attached images are downsampled to their rendered dimensions rather than decoded at full resolution on every frame.

## Full Feature Matrix Benchmark (Before vs. After Stages 01–21)

| Benchmark Scenario | Pre-Feature Baseline | Full 21-Stage Build |
| :--- | :--- | :--- |
| **Window Launch (5 projects, 124 messages)** | `86 – 421 ms` | `94 – 439 ms` |
| **Window Launch (7 projects, 5,147 messages)** | `108 – 171 ms` | `107 – 182 ms` |
| **RAM After Open (Small Dataset)** | `148 – 149 MB` | `148 – 151 MB` |
| **RAM After Open (5,147-Message Dataset)** | `156 – 158 MB` | `161 – 163 MB` |
| **RAM After Full Scroll (5,035 Messages)** | `245 – 250 MB` | `254 – 268 MB` |
| **Idle CPU** | `0% – 2.1%` (1 core) | `0% – 1.6%` (1 core) |
| **Scroll Frame Time (p95)** | `0.7 – 1.8 ms` | `0.8 – 1.4 ms` |
| **Longest Scroll Frame Stall** | `10 ms` | `10 ms` |
| **Longest Window Resize Stall** | `11 ms` | `5 ms` |

## High-Load Soak Test (`scripts/soak.ps1 120`)

- **Workload:** `482` projects and `10,605` agent responses processed continuously in `120 seconds`.
- **Result:** SQLite database passed full integrity checks; memory grew by only `18 MB` total (`~41 KB` per retained deleted-project record in the Recycle Bin).
