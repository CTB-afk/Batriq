# بيانات الأصل ومكانها الجديد

| ملف الأصل | الجديد |
|---|---|
| `rooms/*.json` (الغرفة ورسائلها ومهامها وأهدافها) | `room` و`message` و`task` و`goal` |
| مجلدات `rooms/<id>` (صور ومسودات ونسخ) | `rooms/<id>` كما هي |
| غرف محذوفة | `removed` |
| `settings.json` | `setting` |
| `memory.json` | `note` |
| `skills.json` | `known` |
| `shelf/` | `shelf/` |
| `usage.json` | تُقرأ من البرامج من جديد |
| `sites` و`window` | لا تُنقل: فيها دخول المتصفح |

المخطط الكامل في [../DATABASE.md](../DATABASE.md). كل حقل لا يعرفه البرنامج الجديد يُحفظ في `more` ويرجع عند الكتابة.
