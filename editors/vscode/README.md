# بطريق داخل VS Code / Batriq in VS Code

إضافة صغيرة واختيارية. تفتح لك الملف والسطر نفسه في بطريق، أو تحط الأسطر اللي حددتها في صندوق المشروع هناك.
ما ترسل شيئاً في الشبكة، وما تشغّل إلا تطبيق بطريق. الملف لازم يكون داخل مشروع عندك في بطريق.

- **افتح هذا السطر في بطريق**: من قائمة الزر الأيمن داخل الملف.
- **حط المحدد في صندوق بطريق**: بعد ما تحدد أسطراً. ما يُرسل شيء لأحد إلا لما ترسله أنت من بطريق.
- إذا ما لقى التطبيق، حدد مكان `Batriq.exe` في إعداد `batriq.path`.

**Status:** the logic is tested (`node --test args.test.js`); and on 2026-12-26 it was installed in VS Code 1.151.1 in a separate folder, where both commands started the app with the right file and line, and a changed file was saved first.
It is not published anywhere. To try it, copy this folder into VS Code's `extensions` folder yourself and restart VS Code.
