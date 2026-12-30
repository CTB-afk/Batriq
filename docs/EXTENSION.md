# Browser Bridge Extension

`extension/` is a strict TypeScript Manifest V3 extension for Chromium-based browsers (Edge, Chrome, Brave). Running `npm run build` type-checks and bundles the extension into `extension/dist/`.

## Architecture & Security

`Extension` → `Browser Native Messaging` → `BatriqLink.exe` → `User-Scoped Windows Named Pipe` → `Batriq.exe`

- **Framing:** 4-byte little-endian length prefix + UTF-8 JSON (`64 MB` max message size; `400 KB` outbound chunks).
- **Version Handshake:** Initial handshake verifies `PROTOCOL = 1`; mismatched protocol versions fail closed with a clear upgrade prompt.
- **Idempotency:** Every message carries a monotonic sequence ID and timeout; duplicates are dropped.
- **Least-Privilege Permissions:** Uses `nativeMessaging`, `storage`, `alarms`, and user-authorized tab interaction only — **never** reads cookies, saved passwords, or unrelated browsing history.
