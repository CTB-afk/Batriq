# Batriq

Claude وChatGPT وGemini فريق واحد يشتغل على مشروعك، بحساباتك أنت وبدون مفاتيح API.
تكتب الفكرة، يتناقشون، يوزعون المهام، يكتبون الملفات، يراجع بعضهم بعضاً، ويجرّبون الصفحة قبل ما يقولون «اكتملت».

تطبيق ويندوز أصلي: المحرك Rust، والنافذة Slint، والبيانات SQLite. ما فيه صفحة ويب ولا Node.js ولا خادم محلي.

- التثبيت: [docs/INSTALLATION.md](docs/INSTALLATION.md)
- نقل شغلك من النسخة السابقة: [docs/MIGRATION.md](docs/MIGRATION.md)
- وش يقدرون يسوون على جهازك: [docs/PERMISSIONS.md](docs/PERMISSIONS.md)
- مشكلة؟ [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)

## للتطوير
```powershell
.\scripts\setup.ps1     # مرة واحدة
.\scripts\dev.ps1       # نافذة ببيانات معزولة وأعضاء وهميين
.\scripts\test.ps1      # كل الفحوص والاختبارات
.\scripts\release.ps1   # الفحوص ثم البناء ثم ملفات dist
```
البداية من [PROJECT_CONTEXT.md](PROJECT_CONTEXT.md) ثم [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

المهارات الجاهزة لأصحابها، وأسماؤهم في [seed/CREDITS.md](seed/CREDITS.md). المكتبات في `THIRD_PARTY_LICENSES.md`.
"# Batriq" 
