# Platform Readiness & Porting Guide

## Current Platform Status

- **Windows 10 & 11 (x64):** Primary target — actively built, packaged, and verified (*Desktop-First* policy).
- **Linux & macOS:** Core crates are OS-agnostic and checked in CI, while full native desktop builds require platform-specific adapters in `batriq-system` and `batriq-bridge`.

## Crate-by-Crate Portability Map

| Component | Cross-Platform Readiness | Porting Notes |
| :--- | :--- | :--- |
| `batriq-core`, `batriq-storage`, `batriq-remote`, `batriq-net` | **OS-Independent (Pure Rust)** | Zero Win32 calls; compiles cleanly on Linux and macOS (`cargo check` verified in CI). `batriq-engine` joins as soon as `batriq-system` exposes a `#[cfg(unix)]` adapter. |
| `desktop` (Slint UI) | **Cross-Platform Framework** | Slint supports Windows, Linux (Wayland/X11), and macOS; system tray, window chrome controls, and file dialogs need host testing. |
| `batriq-system/src/win.rs` & `shell.rs` | **Windows-Specific** | Wraps DPAPI credential storage, Job Objects / AppContainer sandboxing, notifications, and folder launching. Needs macOS Keychain / Linux Secret Service + `notify` + `bwrap`/sandbox equivalents. |
| `mouth.rs`, `setup.rs`, `programs.rs` | **Windows Paths & Speech** | CLI binary discovery paths and speech synthesis hooks need POSIX path lookups and platform TTS adapters. |
| `batriq-bridge` | **Windows Named Pipes** | Replace Named Pipe transport with Unix domain sockets (`AF_UNIX`) using the exact same framing protocol, plus file-based browser Native Messaging manifests. |
| `batriq-code/src/term.rs` | **Windows ConPTY** | Replace ConPTY backend with POSIX `pty` (`openpty` / `portable-pty`). |
| `update.rs` & `installer/` | **Windows Installer** | Replace C# Setup `.exe` with `.dmg` / `.app` bundles on macOS and `.AppImage` / `.deb` / Flatpak on Linux. |

## Getting Started on Linux or macOS

1. Run `cargo check -p batriq-core -p batriq-storage -p batriq-remote -p batriq-net` on your target OS.
2. Implement a `#[cfg(unix)]` backend alongside `win.rs` and `shell.rs` in `crates/batriq-system` and Unix domain sockets in `crates/batriq-bridge`.
