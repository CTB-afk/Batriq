# Building & Packaging

| Script | Description |
| :--- | :--- |
| `.\scripts\build.ps1` | Builds browser bridge assets, then compiles optimized `Batriq.exe` and `BatriqLink.exe` into `target/release` with local developer paths stripped (`--remap-path-prefix`). |
| `.\scripts\package.ps1` | Produces the installer (`Batriq-Setup.exe`), portable archive (`Batriq-Portable.zip`), extension bundle, license notices, and `SHA256SUMS.txt` inside `dist/`. |
| `.\scripts\release.ps1` | Runs the full formatting, lint, and test suite (`test.ps1`), followed by `build.ps1` and `package.ps1`. |

## Reproducible & Clean Packaging

- The native Windows installer (`installer/`) compiles using the C# compiler bundled with Windows — zero external installer frameworks or downloads are required.
- `scripts/package.ps1` scans compiled binaries and fails immediately if any developer-machine path is detected inside an artifact.
- Unsigned local builds are not Authenticode-signed unless a code-signing certificate is configured.

## Testing the Installer Safely in Isolation

You can test silent installation in a throwaway sandbox directory without touching an existing installation:

```powershell
.\dist\Batriq-Setup.exe /S "/D=$PWD\.test-data\setup\app" "/L=$PWD\.test-data\setup\links" /T=trial
```
