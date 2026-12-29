# How the network is made

One view on what the project already keeps. It has no store, no coordinator and no way of its own to ask a member for anything.

| Part | Where | What it does |
|---|---|---|
| The record | `crates/batriq-core/src/clock.rs`, `Clock.gave` | As each turn ends: who, what, how long, and which files were written into its request (name, version, size; never the text). At most 400 turns for each task. |
| The network | `crates/batriq-core/src/net.rs`, `net()` | Reads a room and makes items, ties, transfers and events of it. Pure: the same room gives the same network, with the same ids. `state(at)` answers for any moment. |
| The map | `crates/batriq-net` | Places, motion, collisions, names that do not cover each other, drawing with tiny-skia. Knows nothing of Batriq's data. |
| The thread | `desktop/src/net.rs`, `Loomer` | Owns the map. It draws when something moves and the page is in sight; otherwise it stands still. The window only shows the last picture. |
| The page | `desktop/src/pages/net.rs`, `desktop/ui/net.slint` | Words, panel, list, bar of time. Every action goes the same way as in the council, and the engine asks again whether it is allowed. |

## Rules
- A transfer is shown only when the file stood in a request that was truly given (`Clock.gave`). A dependency in the plan is a tie, never a transfer.
- Looking at the past reads the same record with another `at`. It sends nothing; the actions that change work are not offered.
- A thing keeps its place: it is found from its id and its ties, not from the order in which things came.
- Each event moves something once. Opening the page does not play what is over.
- `alone`, `off`, the camera and what he moved by hand are kept for each project in `window.json`.

## Made-up data and checks
- `scripts/net-sample.py <folder>`: a shop with 126 files. `crates/batriq-storage/examples/reads.rs` says whether the app can read it, without a window.
- `cargo test -p batriq-core net::`, `cargo test -p batriq-net`, `cargo test -p batriq-runtime --test net`.
- `scripts/journeys.py net`: through the window. The made-up members count their requests, so "nobody was asked" is measured.
- `cargo run --release -p batriq-net --example pace`: how long one picture takes.
