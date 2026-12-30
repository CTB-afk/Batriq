# Local Bridge & IPC Protocol

**Current Protocol Version:** `1`  
Defined in exactly two places that must remain in sync:
- `crates/batriq-bridge/src/lib.rs` (`PROTOCOL`)
- `extension/src/link.ts` (`PROTOCOL`)

## Transport Path

`Browser Native Messaging` → `BatriqLink.exe` → `Current-User Windows Named Pipe` → `Batriq.exe`.  
Zero TCP/HTTP ports are opened on `localhost` or the network.

## Wire Framing

Each frame consists of a 4-byte little-endian length header followed by a UTF-8 JSON payload (maximum message size: `64 MB`). Outbound payloads larger than `400 KB` are chunked into `{ v, id, at, of, part }` envelopes.

Every client frame carries `v` (protocol version), `id` (monotonically increasing sequence number; duplicates are ignored), and `kind`:

| `kind` | Payload Fields | Runtime Response |
| :--- | :--- | :--- |
| `hello` | `version` | `wants`: expected bridge client version |
| `next` | `version` | `jobs`, `probes`, and `wants` (empty work list if client version is outdated) |
| `state` | `of`, `state`, `why`, `text`, `thread` | `go`: continue or abort flag |
| `probed` | `member`, `ok`, `why` | Empty acknowledgment |
| `reply` | `of`, `text` | `again` or `error` |
| `image` | `of`, `data` (base64) | Empty acknowledgment or `error` |

## Version Compatibility Rules

1. Frames bearing a mismatched `PROTOCOL` number are rejected without execution, returning `{ error, wants }`.
2. Outdated bridge clients receive `wants` with zero jobs and reload from the application-managed bundle (`update::renew_extension`).
3. Increment `PROTOCOL` **only** on breaking semantic changes. Additive fields and new `kind` variants are forward/backward ignored safely.

## Automated Protocol Tests

- `cargo test -p batriq-bridge`
- `cd extension && npm test`
- `cargo test -p batriq-runtime --test sites`
