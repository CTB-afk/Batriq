# بنية الأصل (Batriq 2.12.0)

`Batriq.exe` (C#، نافذة WebView2 وأيقونة) يشغّل `node.exe server.mjs` على `127.0.0.1:4890`، والواجهة HTML وJavaScript في `public/`.

| الجزء | أسطر | عمله | صار |
|---|---|---|---|
| `server.mjs` | 231 | مسارات API والأحداث والحفظ | لا حاجة له: النافذة تنادي المحرك مباشرة |
| `lib/rooms.mjs` | 1403 | محرك الغرف والمهام | `batriq-engine` |
| `lib/prompts.mjs` | 643 | نصوص الأوامر | `batriq-core/prompts` (minijinja) |
| `lib/shelf*.mjs` `skill*.mjs` `school.mjs` | 1500+ | المهارات | `batriq-core` و`batriq-runtime` |
| `lib/members.mjs` `usage.mjs` `setup.mjs` | 300 | برامج الأعضاء وحصصها وتثبيتها | `batriq-system` |
| `lib/try.mjs` `browser` `reckon.mjs` | 230+ | المتصفح المخفي | `batriq-system` عبر أنبوب CDP |
| `lib/project.mjs` `keep.mjs` `files.mjs` | 200 | ملفات المشروع وحدودها | `batriq-core` |
| `extension/` | — | نقل الرسائل عبر HTTP محلي | TypeScript مع Native Messaging |
| `public/*.js` | 1300 | الواجهة | `desktop` (Slint) |

الحفظ في ملفات JSON داخل `%LOCALAPPDATA%\Batriq`، ملف لكل غرفة.
