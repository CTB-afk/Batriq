# Installation

Batriq runs natively on **Windows 10 and Windows 11 (64-bit)** and requires **no administrator privileges**.

## Standard Setup (`Batriq-Setup.exe`)

- Installs under `%LOCALAPPDATA%\Programs\Batriq` and creates a `Batriq` Start Menu shortcut.
- Automatically upgrades previous installations in-place and migrates existing user data on first launch.

## Portable Edition (`Batriq-Portable.zip`)

- Extract `Batriq-Portable.zip` into any writable folder and run `Batriq.exe`.
- All databases, settings, and backups are stored self-contained inside a `data/` folder next to `Batriq.exe`.

## Verifying Checksums

Community or pre-release builds that are not signed with a commercial Authenticode certificate may trigger a one-time Windows SmartScreen prompt. Always verify your download against `SHA256SUMS.txt`:

```powershell
Get-FileHash .\Batriq-Setup.exe -Algorithm SHA256
```

## Updating & Uninstalling

- **Updating:** Run the newer `Batriq-Setup.exe`. It asks any running Batriq instance to flush state and close cleanly before replacing application binaries.
- **Uninstalling:** Remove Batriq from Windows **Installed Apps**. Your projects and conversation database remain intact unless you explicitly choose to move app data to the Recycle Bin.
