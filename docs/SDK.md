# Batriq Add-on SDK (`v1.1`) & MCP Integration

A Batriq add-on is a lightweight, sandboxed extension defined by a JSON manifest (`addon.json`) and a JavaScript module (`main.js`) — or packaged into a single distributable `.batriq` JSON file. Council agents can request add-on tools during a task, and Batriq executes every capability check inside the Rust runtime before granting access.

Complete working examples:
- [`sdk/examples/word-counter`](../sdk/examples/word-counter) (SDK `1.0`)
- [`sdk/examples/csv-summary`](../sdk/examples/csv-summary) (SDK `1.1`)

---

## Quickstart

1. Create a folder containing `addon.json` and `main.js`.
2. In Batriq, open **Skills → Tools → Add an add-on… → A folder I am developing…**
3. Click **Test in Sandbox**. The add-on runs against temporary sample files so you can inspect every `host.*` call and return value without modifying real project files.
4. To share as a single file, inline your JavaScript source into the `"code"` field of `addon.json` (instead of `"main"`) and save as `<name>.batriq` or `<name>.json`.

---

## `addon.json` Manifest Reference

| Field | Required | Description |
| :--- | :---: | :--- |
| `batriq` | Yes | Target SDK contract version: `"1.0"` or `"1.1"` |
| `id` | Yes | Stable lowercase slug (`a-z`, `0-9`, `-`, length `2..=41`) |
| `version` | Yes | Semantic version (`"1.0.0"`). Content changes require bumping the version |
| `name`, `about` | `name` | Localized metadata object: `{ "en": "…", "ar": "…" }` |
| `author`, `license`, `home` | No | Shown to the user prior to installation |
| `needs` | No | Requested permissions subset: `"read"`, `"write"`, `"web"` (each toggled independently by the user) |
| `hosts` | With `web` | Explicit allowlist of up to 10 `https` domain names; all other hosts are blocked |
| `main` / `code` | With `tools` | Relative JS filename (`main`) or inlined JS source string (`code`) |
| `tools` | No | Array of up to 40 tool definitions (`name`, `about`, `needs`, and JSON Schema `input`) |
| `skills`, `staff`, `crews`, `templates` | No | Bundled skills, virtual specialists, crews, and project templates |

> **Prompt-Injection Filtering:** Tool descriptions are strictly descriptive. Lines phrased as imperative instructions aimed at hijacking the AI model are automatically stripped at load time, and the user is shown how many lines were sanitized.

---

## Writing Tools (`main.js`)

```javascript
batriq.tool("words", async (args, host) => {
  const text = await host.read(args.file);
  return { file: args.file, words: text.trim().split(/\s+/).length };
});
```

- `batriq.sdk` exposes the active SDK version string.
- Return a string or any JSON-serializable value. Throw `new Error("…")` to report a structured tool error back to the requesting agent.

### Host Capabilities (`host.*`)

| Method | Since | Required Permission | Enforced Limits |
| :--- | :---: | :---: | :--- |
| `await host.read(path)` | `1.0` | `read` | UTF-8 text file inside project root, `<= 2 MB`, respecting forbidden-file rules |
| `await host.write(path, text)` | `1.0` | `write` | UTF-8 text file inside project root, `<= 1 MB`, creates an automatic restore checkpoint first |
| `await host.fetch(url)` | `1.0` | `web` | `https` text fetch strictly restricted to domains listed in `hosts` |
| `await host.list()` | `1.1` | `read` | Lists allowed project-relative file paths (up to `2,000` entries) |

---

## Sandbox Boundaries & User Controls

- **Zero-Network Isolated Runtime:** Add-ons execute inside a hidden, empty-profile browser sandbox with **no direct network access, no Node.js APIs, and no filesystem access**. Every `host.*` request crosses an IPC boundary and is authorized live by the Rust runtime.
- **Resource Limits:** `20s` max idle gap between host calls, `2 minutes` total wall time per invocation, max `200` host calls, and `24,000` characters returned to the model (tagged as untrusted external output).
- **No Silent Permission Escalation:** Every installed tool defaults to **"Ask Me"** (*Allow* / *Ask Me* / *Deny*). Upgrading an add-on never grants permissions that the previous version did not hold, up to 8 prior versions are retained for one-click rollback, and unexpected on-disk tampering disables the add-on immediately.

---

## Model Context Protocol (MCP) Servers

Batriq also connects to standard **MCP servers** over local `stdio` subprocesses or `Streamable HTTP` endpoints (**Skills → Tools**). Unlike sandboxed `.batriq` JavaScript add-ons, external MCP binaries run with your OS user privileges — Batriq clearly discloses this distinction in the UI and sets every discovered MCP tool to **"Ask Me"** by default.

## Contract Verification Tests

- `cargo test -p batriq-core hub` — Manifest validation & SDK version compatibility
- `cargo test -p batriq-system --test addon` & `--test mcp` — Sandbox isolation & `host.*` enforcement
- `cargo test -p batriq-runtime --test hub` — Permission revocation, tampering checks & version rollback
