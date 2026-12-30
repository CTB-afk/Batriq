# Troubleshooting

| Symptom | Resolution |
| :--- | :--- |
| **Clicking the shortcut opens nothing new** | Batriq runs as a single instance and focuses the existing window — check the system tray icon near the Windows clock. |
| **An agent card says "Sign in required"** | Go to **Team & Quotas**, click **Sign In** on that member's card, complete authentication in the official window, and close it. |
| **"Quota reached" during a project** | Batriq automatically hands the task to an authorized teammate or pauses cleanly until your quota reset window and resumes on its own. |
| **Browser bridge shows disconnected** | In **Team & Quotas**, click the **Extension Folder** button once (which registers the `BatriqLink.exe` Native Messaging host for Chrome/Edge), then reload the unpacked extension. |
| **Web page preview did not run** | Headless preview requires Microsoft Edge, Chrome, or Brave installed. Node/Vite dev-server previews also require granting scoped run permission in **Files**. |
| **Voice dictation does not hear audio** | Voice input uses Edge's speech helper window, which requires Microsoft Edge, an internet connection, and microphone permission inside that prompt. |
| **"Database was damaged and restored"** | Batriq automatically recovered from your latest verified backup and preserved the damaged file alongside `batriq.db` without data loss. |

## Logs & Data Locations

- **Installed Edition Data:** `%LOCALAPPDATA%\Batriq` (logs live in `%LOCALAPPDATA%\Batriq\logs`, accessible directly from **Settings**).
- **Portable Edition Data:** `data\` folder located next to `Batriq.exe`.
