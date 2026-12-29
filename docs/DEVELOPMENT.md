# التطوير

يحتاج: Rust من `rust-toolchain.toml`، وأدوات MSVC مع Windows SDK، وNode 20+ (للإضافة وملفات المقارنة فقط).

- `scripts/dev.ps1`: نافذة ببيانات في `.test-data` وأعضاء وهميين.
- `scripts/look.sh <اسم> [منفذ]`: النافذة بلا شاشة. بعدها `press.py list|click|write|key|shot|scroll` و`watch.py`. تُقفل بـ `look-stop.ps1` فقط. **لا تُقفل باسم البرنامج**، لأن النسخة المثبتة لها الاسم نفسه.
- `BATRIQ_DATA` و`BATRIQ_PIPE` و`BATRIQ_OLD`: مكان البيانات والأنبوب والبيانات القديمة. `BATRIQ_FAKE`: برنامج بديل للأعضاء.
- نصوص الواجهة إنجليزية داخل `@tr`، وترجمتها في `desktop/lang/ar`. نصوص المحرك العربية تُترجم في `pages/said.rs`. اختباران يمنعان النقص.
- `start` في Slint تعني اليسار دائماً: استخدم `Theme.rtl` أو جهة النص نفسه، و`layout-order: Theme.at(n)` للترتيب.
