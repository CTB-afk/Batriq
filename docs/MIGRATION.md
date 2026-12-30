# Migrating Data from v2.12.0

On first launch (or anytime from **Settings → Your Data**), Batriq can import your existing workspace from `v2.12.0`. Migration never runs silently without your confirmation.

## How Safe Migration Works

1. You select your previous data directory, which Batriq opens strictly **read-only**.
2. Data is imported into a staging copy of the SQLite database, read back, and verified field-by-field against the source JSON files.
3. The staged database replaces the active database **only** if verification succeeds with zero discrepancies; any error leaves your current state untouched.
4. Importing is idempotent: existing records are never overwritten or duplicated if run more than once.
5. A detailed migration report is saved under the `imports/` folder inside your Batriq data directory.

## What Migrates

- All projects, conversations, tasks, requirements, and execution plans.
- Rendered images, attachments, and unsent drafts.
- Global and per-project memory notes, custom skills and their version history, and preferences.
- IDs, timestamps, ordering, and forward-compatible unknown JSON fields are preserved verbatim.

## What Does Not Migrate

- Browser session directories (`sites/` and `window/`) — simply sign into your preferred CLI tools or connectors anew.
- Existing permission levels are preserved as-is and are never escalated during migration.
- Your legacy `v2.12.0` directory remains completely unmodified on disk.
