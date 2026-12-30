# Security Policy

Batriq is designed around local-first data ownership, least-privilege agent execution, and defense-in-depth isolation.

## Security Architecture Highlights

- **Zero Open Network Ports by Default:** Batriq does not run an HTTP/WebSocket localhost server for desktop IPC. Internal helpers communicate strictly over current-user-scoped **Windows Named Pipes** (`BatriqLink.exe`) with protocol version checks and payload size caps.
- **OS-Level Execution Sandboxing (`crates/batriq-system/src/shut.rs`):** Untrusted project verification runs inside a zero-capability **Windows AppContainer + Job Object** sandbox, isolating user files, credentials, network access, and child processes.
- **Granular Capability Guard (`crates/batriq-runtime/src/guard.rs`):** File reads, writes, deletions, terminal execution, outbound network calls, and outside-folder access are checked at execution time per project, per agent, and per tool.
- **Automatic Secret Redaction (`crates/batriq-core/src/secrets.rs`):** `.env` files, API tokens, credentials, and private email patterns are blocked from context payloads, memory storage, and diagnostic logs.
- **Zero-Network Add-on Sandbox (`SDK v1.1`):** JavaScript add-ons execute in an isolated, empty-profile headless runtime with no Node.js or filesystem access; every `host.*` call is mediated by the Rust runtime.
- **Prompt-Injection Sanitization:** External skill guides and untrusted documents cannot escalate project permissions; hidden imperative model directives in imported skill guides are stripped and reported.

For additional details, see [`docs/SECURITY.md`](docs/SECURITY.md) and [`docs/PERMISSIONS.md`](docs/PERMISSIONS.md).

## Supported Versions

| Version | Supported | Notes |
| :--- | :---: | :--- |
| `3.0.x` (Native Rust + Slint) | Yes | Active development branch |
| `< 3.0` (Legacy v2.x) | No | Superseded by v3 native engine |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Instead, please report vulnerabilities privately using **[GitHub Private Vulnerability Reporting](https://github.com/CTB-afk/Batriq/security/advisories/new)** on this repository.

When reporting, please include:
1. Affected crate, file path, or subsystem (e.g., `batriq-system/src/shut.rs`, `batriq-bridge`, `SDK`).
2. Step-by-step reproduction instructions or a minimal proof-of-concept.
3. Expected boundary vs. observed behavior and potential impact.

We aim to acknowledge vulnerability reports within **72 hours** and coordinate remediation before public disclosure.
