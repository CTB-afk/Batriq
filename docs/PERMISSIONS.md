# Permissions & Capability Model

Every capability in Batriq is independent and **locked by default** until you explicitly grant it.

| Permission Tier | What It Allows | Scope / Where Configured |
| :--- | :--- | :--- |
| **Default (Read/Write Scoped)** | Agents return structured proposals/diffs; Batriq writes approved project files strictly inside the selected project folder. | Default for every new project |
| **Run Project Preview (`npm`)** | Allows running a project dev server during isolated verification; automatically revoked if `package.json` or build scripts change. | Project → **Files** |
| **Untrusted Code Sandbox** | Runs Node/Python verification inside a zero-capability **Windows AppContainer + Job Object** sandbox with no user-file or credential access. | Project → **Project Permissions** |
| **Away Mode ("I'm Stepping Away")** | Agents continue executing planned tasks without pausing for routine prompts, **without** expanding filesystem or OS permissions. | Project toolbar / Start options |
| **Full Autopilot ("Hand Over Project")** | Agents resolve delegated decisions and advance across tasks autonomously within the project's configured permission boundary. | Project creation / Project menu |
| **Full CLI Tool Access** | Allows official CLI agents to invoke their built-in local toolchains directly across projects (automatic pre-turn snapshots are still saved). | **Settings → Permissions** |

## Invariant Safeguards (Always Enforced)

- `.env` files and detected secrets/tokens are blocked from model context payloads and logs.
- Path traversal outside the project root (including via symlinks or junctions) is rejected.
- Operating-system and protected user directories cannot be opened as project workspaces.
- Untrusted instructions inside project files, skills, or web pages can **never** escalate permissions — only direct owner interaction in the native UI can grant a capability.
