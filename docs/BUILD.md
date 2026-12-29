# البناء

| الأمر | يعمل |
|---|---|
| `scripts/build.ps1` | الإضافة، ثم `Batriq.exe` و`BatriqLink.exe` في `target/release`، بدون مسارات هذا الجهاز |
| `scripts/package.ps1` | المثبّت والمحمولة والإضافة والتراخيص و`SHA256SUMS.txt` في `dist` |
| `scripts/release.ps1` | كل الفحوص، ثم الاثنان |

المثبّت (`installer/`) يُبنى بمترجم C# الموجود في ويندوز، فلا تنزيل. `package.ps1` يتوقف إذا وجد مسار هذا الجهاز داخل أي ملف. لا توقيع رقمي، لأنه يحتاج شهادة.

تجربة المثبّت دون لمس التثبيت الحقيقي:
```powershell
.\dist\Batriq-Setup.exe /S "/D=$PWD\.test-data\setup\app" "/L=$PWD\.test-data\setup\links" /T=trial
```
