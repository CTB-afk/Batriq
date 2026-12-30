# Security & Isolation Details

- **No Open Localhost Ports:** Internal browser helpers and the optional browser bridge communicate exclusively through current-user **Windows Named Pipes**. `BatriqLink.exe` validates extension origin IDs, message byte limits, sequence IDs, and protocol versions.
- **Isolated Page Verification & Untrusted Code Sandbox:** Web previews run inside a temporary, empty-profile headless browser with network access disabled and access restricted to project assets. Untrusted Node/Python project runs execute inside a zero-capability **Windows AppContainer + Job Object** sandbox (`crates/batriq-system/src/shut.rs`).
- **Safe External Link Handling:** URLs cited by models are opened only if they use public `https://` schemes; local, loopback, and private-LAN addresses are blocked.
- **Static Skill Sanitization:** Imported third-party skills are parsed strictly as static text at pinned revisions — never executed as code — and embedded prompt-injection directives are stripped and disclosed.
- **Non-Executable Artifact Clicks:** Clicking a model-generated file opens code previews or folders rather than executing scripts or binaries directly.
- **Redacted Local-Only Logs:** Diagnostic logs rotate locally on disk (`4 × 2 MB` files maximum) with automatic scrubbing for token, secret, and email patterns. Batriq includes **zero telemetry or analytics**.
- **Optional Voice Input Disclosure:** When the user activates voice dictation, audio is processed via Microsoft Edge's speech recognition window only while the microphone is explicitly open and permitted by the user; audio is never stored by Batriq.
