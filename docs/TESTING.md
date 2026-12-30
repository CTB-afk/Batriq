# Testing Strategy

`.\scripts\test.ps1` runs the complete verification pipeline offline. **Zero live AI accounts, zero API keys, zero internet access, and zero microphone access** are used: tests run deterministically against local simulated agents and mock endpoints (`scripts/pretend/`).

| Test Suite | What It Verifies |
| :--- | :--- |
| `batriq-core/tests` | Prompt construction, response parsing, skill sanitization, diffs, and path guards match golden specifications byte-for-byte |
| `batriq-engine` (`same_as_the_first`) | **240 end-to-end council scenarios** stepped deterministically against recorded golden traces |
| `batriq-storage/tests` | Atomic transactions, indexes, corruption quarantine & backup recovery, encryption seal, and idempotent v2 JSON migration |
| `batriq-system/tests` | Subprocess environment sanitization, AppContainer zero-capability sandboxing, isolated headless browser checks, MCP, and add-on limits |
| `batriq-runtime/tests/whole` | Full project lifecycle, mid-run force-kill & exact resume without duplicate side effects, and project delete/restore |
| `batriq-runtime/tests/owner` | Scheduled start times, side-by-side diffs, rollback, memory secret rejection, forbidden file enforcement, and scoped `npm` permissions |
| `batriq-runtime/tests/sites` | Browser bridge protocol and isolated browser sessions against local mock servers |
| `batriq-bridge` | Truncated frames, oversized payloads, sequence deduplication, and untrusted callers |
| `batriq-net` & `batriq-code` | Live network graph routing/collision/replay, native editor buffer edits, LSP client, and DAP integration |
| `desktop` | Page view-model projection, universal search, history, and 100% English/Arabic translation completeness |
| `extension/test` & `editors/vscode` | Message ordering, retries, timeouts, protocol negotiation, and VS Code CLI argument handling |

## Automated Visual & UI Journey Testing

- `scripts/journeys.py`: Drives full user journeys directly through the compiled Slint UI (`work`, `net`, `code`, `studio`, `rights`, `history`, `chats`, `hub`, `ship`, etc.).
- `scripts/look.sh` + `scripts/press.py`: Headless UI inspection, interaction, and screenshot capture.
- `scripts/long.py`: Stress-tests rendering and scrolling across multi-thousand-message conversations.
