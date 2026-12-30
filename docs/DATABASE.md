# Database Schema & Storage

All application state is stored in a single SQLite file (`batriq.db`) configured with `WAL` mode, `synchronous = FULL`, foreign keys enabled, `STRICT` tables, and startup integrity verification. Schema definitions live in `crates/batriq-storage` and track schema revisions via SQLite `user_version`.

| Table | Contents |
| :--- | :--- |
| `setting` | User preferences and workspace configuration |
| `room`, `message`, `task`, `goal` | Projects, conversation histories, plans, tasks, and sub-goals |
| `removed` | Soft-deleted projects stored in the non-destructive Recycle Bin |
| `note` | Global, per-project, and team memory entries |
| `known` | Skills, skill revisions, proposals, and skill-builder sessions |

## Forward-Compatible Document Projection

Each record stores its complete canonical JSON payload in a `data` column alongside indexed generated columns for fast querying. Unknown fields from older or newer versions are preserved verbatim rather than dropped during round-trips.

## Durability & Fault Isolation

- Every write batch executes inside an atomic SQLite transaction (all-or-nothing).
- Automated daily backups are retained under `backups/`.
- If database corruption is ever detected on startup, the damaged file is preserved alongside a `.damaged-*` timestamped name without overwriting it, and Batriq automatically restores the latest verified backup.
- Individual corrupted project rows are quarantined by `Store::what_opens` so a single malformed record never prevents other projects from opening.
- Binary attachments and drafts reside on disk under `rooms/<project-id>/`.
