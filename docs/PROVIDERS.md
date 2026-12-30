# AI Providers, Official CLIs & Model Connectors

Batriq orchestrates multiple AI models through official developer CLIs, official APIs, local LLM runtimes, and user-controlled handoff workflows.

## Supported Provider Channels

| Provider / Runtime | Primary Official Developer CLI | Official API / Local Endpoint | Optional User-Driven Workflows |
| :--- | :--- | :--- | :--- |
| **Claude (Anthropic)** | Official **Claude Code** CLI | Official Anthropic / OpenRouter API | User-authenticated session or manual clipboard handoff |
| **ChatGPT / Codex (OpenAI)** | Official **Codex** CLI | Official OpenAI / OpenRouter API | User-authenticated session or manual clipboard handoff |
| **Gemini (Google)** | Official **Antigravity** CLI | Official Gemini / OpenAI-compatible API | User-authenticated session or manual clipboard handoff |
| **Local Models (Offline)** | **Ollama**, **LM Studio**, **`llama.cpp`** | Local HTTP / CLI inference (`127.0.0.1`) | 100% air-gapped local-only mode supported |

## Credential & Subscription Safeguards

- **Vendor-Native Sign-In:** Official CLIs authenticate directly inside each provider's own login flow. Batriq never inspects passwords, browser cookies, or raw OAuth session tokens.
- **Subscription Billing Protection:** When running via official subscription-backed CLIs, Batriq strips ambient API-key environment variables from the child process environment unless you explicitly configure an API connector, preventing unexpected pay-per-token charges.
- **OS Credential Vault:** Optional API keys (OpenAI, Anthropic, OpenRouter, Figma, GitLab, custom endpoints) are stored encrypted via the Windows system credential store (`vault.rs`).
- **Accurate Quota Reporting:** Remaining subscription quotas and reset windows are read directly from official CLI status commands without issuing token-consuming prompts; unknown metrics are never fabricated.
