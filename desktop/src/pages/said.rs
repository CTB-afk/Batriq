//! Sentences the engine writes, which are Arabic in its records, said in English. What people and members wrote is never touched.
//! A place that changes is written `{}`: the same thing stands there in both languages.
use batriq_core::words::Lang;

const SAID: &[(&str, &str)] = &[
    (
        "المشروع جاهز للتسليم. مثبت بالتجربة {} من {}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.",
        "The project is ready to hand over. Proven by trying: {} of {}, with {} requests in {} min. Nothing was published.",
    ),
    (
        "المشروع جاهز للتسليم. مثبت بالتجربة {} من {}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.\nالباقي:",
        "The project is ready to hand over. Proven by trying: {} of {}, with {} requests in {} min. Nothing was published.\nLeft:",
    ),
    (
        "المشروع جاهز للتجربة، وما هو جاهز للتسليم. مثبت بالتجربة {} من {}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.",
        "The project is ready to try, and not ready to hand over. Proven by trying: {} of {}, with {} requests in {} min. Nothing was published.",
    ),
    (
        "المشروع جاهز للتجربة، وما هو جاهز للتسليم. مثبت بالتجربة {} من {}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.\nالباقي:",
        "The project is ready to try, and not ready to hand over. Proven by trying: {} of {}, with {} requests in {} min. Nothing was published.\nLeft:",
    ),
    (
        "المشروع ما اكتمل. مثبت بالتجربة {} من {}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.",
        "The project is not finished. Proven by trying: {} of {}, with {} requests in {} min. Nothing was published.",
    ),
    (
        "المشروع ما اكتمل. مثبت بالتجربة {} من {}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.\nالباقي:",
        "The project is not finished. Proven by trying: {} of {}, with {} requests in {} min. Nothing was published.\nLeft:",
    ),
    ("جرّبنا قائمة التسليم بنفسنا: نجح {} من {}.", "The app tried the list itself: {} of {} worked."),
    (
        "جرّبنا قائمة التسليم بنفسنا: نجح {} من {}.\nما نجح:",
        "The app tried the list itself: {} of {} worked.\nWhat did not:",
    ),
    (
        "جرّبنا قائمة التسليم بنفسنا: نجح {} من {}.\nو{} ما انجرّب، وسببه مكتوب عنده في صفحة التسليم.",
        "The app tried the list itself: {} of {} worked.\nNot tried: {}. Each says why on its page.",
    ),
    (
        "قائمة التسليم من {} ينقصها، فأعدتها ليكملها:",
        "{} left these out of the list, so it was sent back to be completed:",
    ),
    (
        "صحّح {} أسماء في خطوات {} من بنود التجربة، بلا حذف أي تأكد. نجرّبها من جديد.",
        "{} corrected names in the steps of {} lines, and removed no check. They are tried again.",
    ),
    ("أفضل نسخة مجرّبة ({} من {})", "The best version tried ({} of {})"),
    (
        "انتهت الميزانية اللي حددتها لهذا المشروع. اللي خلص محفوظ. زِدها إذا تبيهم يكملون.",
        "The limit you set for this project is reached. What is finished is kept. Give more if you want them to go on.",
    ),
    (
        "ما بدؤوا فيه، لأن الميزانية اللي حددتها وصلت للجزء المحجوز للمراجعة والتقرير.",
        "Not begun: only the part of your limit kept for the review and the report was left.",
    ),
    (
        "فهموا طلبك. راجع فهمهم قبل الخطة.",
        "They have read your request. Look at how they understood it before the plan.",
    ),
    ("الخطة جاهزة. تنتظر موافقتك قبل البناء.", "The plan is ready. It waits for your yes before the building."),
    (
        "خلص البناء. تنتظر موافقتك قبل التجربة والتدقيق.",
        "The building is done. It waits for your yes before the trying and the audit.",
    ),
    ("صلاحيات المشروع تمنع فتح الصفحات.", "The project's permissions do not let them open pages."),
    ("اكتب قرارك أولاً.", "Write your decision first."),
    ("تغيّرت القائمة. حدّث الصفحة.", "The list changed. Refresh the page."),
    ("ألغيت هذه المهمة.", "You cancelled this task."),
    ("هذه المهمة ما هي مسلّمة بالكامل.", "This task was not handed over whole."),
    ("انتظر حتى ينتهون، ثم جرّبه.", "Wait until they finish, then try it."),
    ("هذا البند انجرّب، ونتيجته مكتوبة.", "This line was tried, and its result is written."),
    ("ما انجرّب.", "Not tried."),
    ("انتظر حتى ينتهون.", "Wait until they finish."),
    ("ما فيه شيء نجرّبه.", "There is nothing to try."),
    ("ما كتب أحد كيف يُجرَّب، فما نقدر نقول إنه مثبت.", "Nobody wrote how it is tried, so it cannot be told as proven."),
    ("جرّبه التطبيق بنفسه", "The app tried it itself"),
    ("بخطوات قائمة التسليم.", "By the steps of the list."),
    ("ما فيه قائمة تسليم", "There is no list of what is handed over"),
    ("ما كتب أحد وش يُسلَّم، فما فيه شيء نثبته.", "Nobody wrote what is handed over, so there is nothing to prove."),
    ("بنود ما نجحت عند تجربتها", "Lines that failed when they were tried"),
    ("بنود ما انجرّبت", "Lines that were not tried"),
    ("كل بند في قائمة التسليم انجرّب", "Every line of the list was tried"),
    ("{} من {} بنود لها دليل", "{} of {} lines have evidence"),
    ("قرارات تنتظرك", "Decisions wait for you"),
    ("ما اخترنا عنك.", "Nothing was chosen for you."),
    ("انتهت الميزانية قبل ما يكتمل", "The limit was reached before it was finished"),
    ("ما بدؤوا في:", "Not begun:"),
    ("صور أو ملفات ناقصة", "Pictures or files are missing"),
    ("بقي كلام مؤقت أو رابط فارغ", "Placeholder text or an empty link is left"),
    ("أقفلتها أنت، فما نقول إنها تحققت", "You turned these off, so they are not told as checked"),
    ("الفحص البصري", "The look at the pages"),
    ("الاختبارات", "Tests"),
    ("المراجع المستقل", "The reviewer who did not write it"),
    ("تغطية كل الشاشات والمسارات", "All the screens and paths"),
    ("{}: نص مؤقت", "{}: placeholder text"),
    ("{}: صورة مؤقتة من موقع خارجي", "{}: a placeholder picture from another site"),
    ("{}: رابط لا يفتح شيئاً", "{}: a link that opens nothing"),
    ("{}: ملاحظة TODO", "{}: a TODO note"),
    ("الصفحة تجمّدت.", "The page froze."),
    ("موجود لكنه مقفل.", "It is there but switched off."),
    ("مغطى بشيء آخر، فلا يصل إليه الضغط.", "Something covers it, so it cannot be pressed."),
    ("الصفحة غير موجودة.", "The page is not there."),
    ("ما لقيناه في الصفحة.", "It was not found in the page."),
    ("ما لقيناه في الصفحة. الموجود: {}.", "It was not found in the page. What is there: {}."),
    ("الخيار مقفل.", "The choice is switched off."),
    ("مفتاح ما نعرفه: {}", "An unknown key: {}"),
    ("ما ظهر. الظاهر الآن: «{}»", "It did not show. What shows now: “{}”"),
    ("ظهر، والمفروض ما يظهر.", "It showed, and should not."),
    ("خطوة ما تصلح لصفحة: {}", "A step that does not suit a page: {}"),
    ("الملف {} غير موجود.", "The file {} is not there."),
    ("نشغّل ملفات ‎.py و‎.js فقط، وهذا {}.", "Only .py and .js files are run, and this is {}."),
    ("المسار {} خارج النسخة، فما شغّلناه.", "The path {} is outside the copy, so it was not run."),
    ("ما انتهى خلال {} ثانية، فأوقفناه.", "It did not finish in {} seconds, so it was stopped."),
    ("لم يرسل نتيجة البحث بالشكل المطلوب.", "It did not send what it found in the form asked for."),
    ("لم يحكم على كل المهارات.", "It did not judge every skill."),
    ("رفض مهارة بلا سبب.", "It refused a skill without a reason."),
    ("الخطة لا تحتوي على أهداف.", "The plan has no tasks in it."),
    ("لم يكتب سجل المتطلبات.", "It did not write the list of what you asked for."),
    ("الخطة فارغة.", "The plan is empty."),
    ("انقطع الرد قبل نهاية الملف.", "The answer was cut before the end of the file."),
    (
        "لم يكتب الملف بالشكل المطلوب، أو انقطع قبل نهايته.",
        "It did not write the file in the form asked for, or was cut before its end.",
    ),
    ("انقطع التعديل قبل نهايته.", "The change was cut before its end."),
    ("لم يكتب ما الذي يتغيّر.", "It did not say what changes."),
    ("جزء من التعديل بلا نص قديم.", "A part of the change does not say what it replaces."),
    ("النص القديم غير موجود في الملف حرفياً: {}", "What it replaces is not in the file word for word: {}"),
    ("النص القديم مكرر في الملف: {}", "What it replaces is in the file more than once: {}"),
    ("الملف شبه فارغ.", "The file is nearly empty."),
    ("ملف JSON غير صالح.", "The JSON file is not valid."),
    ("صفحة HTML غير مكتملة: لا تنتهي بـ </html>.", "The HTML page is not whole: it does not end with </html>."),
    ("ملف SVG غير مكتمل.", "The SVG file is not whole."),
    (
        "لم يستطع المراجع رؤية الصورة، فلم يحكم عليها.",
        "The reviewer could not see the picture, so it did not judge it.",
    ),
    ("لم يرجع المراجع حكماً كاملاً على كل شرط.", "The reviewer did not judge every condition."),
    ("لم يحكم على المتطلبات واحداً واحداً.", "It did not judge what you asked for one by one."),
    ("التقرير النهائي غير واضح.", "The final report is not clear."),
    ("لم يحكم التقرير على المتطلبات واحداً واحداً.", "The report did not judge what you asked for one by one."),
    ("لم يحدد الخطوة التالية.", "It did not say what comes next."),
    ("لم يحسم القرار.", "It did not settle the question."),
    ("تشغيل بمدخل سليم ونتيجته المعروفة مسبقاً", "A run with a good entry and the result known before"),
    ("عند «{}»: {}", "At “{}”: {}"),
    ("لم يرتب النصوص.", "It did not put the texts in order."),
    (
        "لم يرسل المعلومات والمهارات بالشكل المطلوب.",
        "It did not send what it knows and the skills in the form asked for.",
    ),
    ("لم يقترح خطوات.", "It proposed no steps."),
    ("لم يقل موافق أو معترض.", "It did not say whether it agrees."),
    ("لم يكتب الأجزاء.", "It did not write the parts."),
    ("ما رجع رمز.", "It gave no code."),
    ("اسم ملف التجربة ما يصلح.", "The name of the trial file cannot be used."),
    ("ما رجع رمز خروج.", "It gave no exit code."),
    ("رجع {}. {}", "It gave {}. {}"),
    ("كتب: {}", "It wrote: {}"),
    ("كتبه، والمفروض ما يكتبه.", "It wrote it, and should not."),
    ("ما فيه أمر قبلها نعيده.", "There is no command before it to repeat."),
    ("المرة الثانية رجع {}.", "The second time it gave {}."),
    ("تغيّر {} في المرة الثانية.", "{} changed the second time."),
    ("اختلف كلامه: {}", "It said something else: {}"),
    ("اسم ملف ما يصلح: {}", "A name of a file that cannot be used: {}"),
    ("الملف فارغ.", "The file is empty."),
    ("ما لقيناه في الملف.", "It was not found in the file."),
    ("المحتوى مختلف: {}", "What is in it differs: {}"),
    ("ما يبدأ بعنوان رئيسي.", "It does not begin with a main heading."),
    ("قفزة في مستوى العناوين عند «{}».", "A level of headings is skipped at “{}”."),
    ("عنوان فارغ في المستوى {}.", "An empty heading at level {}."),
    ("خطوة ما تصلح لملف: {}", "A step that does not suit a file: {}"),
    ("نصدّر صفحات HTML إلى PDF فقط.", "Only HTML pages are exported to PDF."),
    ("ما طلع ملف PDF سليم.", "No sound PDF came out."),
    ("الصفحة {} غير موجودة.", "The page {} is not there."),
    ("ما قدرنا نجهز نسخة للتجربة.", "A copy for the trial could not be made."),
    (
        "المشروع أكبر من أن يُنسخ للتجربة، أو تعذّر نسخه.",
        "The project is too large to copy for a trial, or could not be copied.",
    ),
    ("ما له خطوات نجرّبها.", "It has no steps to try."),
    ("ما له خطوات نجرّبها: {}", "It has no steps to try: {}"),
    ("انتهى وقت التجربة قبله.", "The time for trying ended before it."),
    ("ما انفتح المتصفح المخفي.", "The hidden browser did not open."),
    (
        "تحتاج إذنك، لأنها تشغّل برنامجاً كتبوه على جهازك.",
        "It needs your yes, because it runs a program they wrote on your computer.",
    ),
    (
        "وصلنا للجزء المحجوز من ميزانيتك للمراجعة والتقرير، فما بدأنا في:",
        "Only the part of your limit kept for the review and the report is left, so these were not begun:",
    ),
    (
        "سجّلنا قرارك. هو يخص البناء فقط: ما ننشر ولا ندفع ولا نرسل شيئاً من هنا.",
        "Your decision is noted. It is for the building only: nothing is published, paid or sent from here.",
    ),
    ("زدت الميزانية، كمّلوا.", "You gave more. Go on."),
    ("كمّلوا الناقص.", "Finish the rest."),
    (
        "سمحت بتشغيل البرامج اللي كتبوها، على نسخة من المشروع وفي هذه المهمة فقط.",
        "You let them run the programs they wrote, on a copy of the project and for this task only.",
    ),
    (
        "غيّرت اختيارات التسليم. تسري على اللي ما بدؤوا فيه.",
        "You changed your choices. They hold for what has not begun.",
    ),
    ("ما قدرنا نجرّب قائمة التسليم: {}", "The list could not be tried: {}"),
    ("اكتب رسالتك أولاً.", "Write your message first."),
    ("الجوال ما عاد ينتظر. ابدأ من جديد.", "The phone is no longer waiting. Begin again."),
    ("المشروع غير موجود.", "This project is not there."),
    ("ما عطيت هذا الجوال صلاحية الكتابة.", "You did not let this phone write."),
    ("ما عطيت هذا الجوال صلاحية الموافقة.", "You did not let this phone allow or refuse."),
    ("ما عطيت هذا الجوال صلاحية الإيقاف.", "You did not let this phone stop anything."),
    ("ما قدرنا نجهّز الصورة.", "The picture could not be made ready."),
    ("ما قدرنا نجهّز رمزاً. جرّب مرة ثانية.", "A code could not be made. Try again."),
    ("ما قدرنا نحفظ مفتاح الاتصال على هذا الجهاز.", "The key of the connection could not be kept on this computer."),
    (
        "ما قدرنا نفتح الاتصال: المنفذ مستخدم أو ويندوز منعه.",
        "The connection could not be opened: the port is in use, or Windows refused it.",
    ),
    (
        "ما لقينا شبكة خاصة على هذا الجهاز. اتصل بشبكة بيتك ثم جرّب.",
        "No private network was found on this computer. Connect to your home network, then try.",
    ),
    ("وصلت أقصى عدد من الأجهزة. ألغِ واحداً أولاً.", "You have reached the most phones. Take one out first."),
    ("هذا الجوال ما له وصول.", "This phone has no access."),
    ("انتهى هذا الطلب قبل ما توصل إجابتك.", "This request ended before your answer arrived."),
    ("انتهت صلاحية الطلب. حدّث وشوفه من جديد.", "The request ran out. Refresh, and look at it again."),
    (
        "الطلب تغيّر بعد ما شفته. حدّث وشوفه من جديد.",
        "The request changed after you saw it. Refresh, and look at it again.",
    ),
    ("الوضع المحلي شغّال، فالاتصال بالجوال مقفل.", "Local mode is on, so the phone cannot reach this computer."),
    ("شغّل الاتصال بالجوال أولاً.", "Switch on the connection for the phone first."),
    ("ما فيه ملفات تتسلّم بعد.", "There are no files to hand over yet."),
    ("الفريق يعمل الآن. جهّزها بعد أن ينتهوا.", "The team is working now. Make it ready once they finish."),
    ("التجهيز شغّال الآن.", "It is being made ready now."),
    (
        "تغيّرت ملفات البناء أو الاختبارات بعد ما شفت الخطة. راجعها وابدأ من جديد.",
        "The files that decide the build or the tests changed after you saw the plan. Look at it and begin again.",
    ),
    ("وقفت قبل ما تخلص.", "It was stopped before it finished."),
    ("ما وصلنا لها.", "Not reached."),
    ("ما فيه اختبارات في المشروع.", "The project has no tests."),
    ("ما انشغلت، باختيارك.", "Not run, as you chose."),
    ("فشل منها: {}.", "Failed: {}."),
    ("منها اللي ما انشغل.", "Some of them did not run."),
    ("نجحت كلها ({}).", "All passed ({})."),
    ("نجحت كلها.", "All passed."),
    ("ما يحتاج بناء: ملفاته تُستخدم كما هي.", "No build needed: its files are used as they are."),
    ("ما خلص {} خلال {} دقيقة، فأوقفناه.", "{} did not finish in {} minutes, so it was stopped."),
    ("فشل {} (رمز {}).", "{} failed (code {})."),
    ("ما طلع برنامج من {}، فالحزمة فيها المصدر.", "{}: no program came out of it, so the package holds the source."),
    (
        "ما لقينا مجلد الناتج بعد {}، فالحزمة فيها المشروع كاملاً.",
        "{}: the folder it wrote in was not found, so the package holds the whole project.",
    ),
    (
        "المشروع ما فيه إعداد مثبّت، فالحزمة نسخة محمولة.",
        "The project is not set up for an installer, so the package is a portable copy.",
    ),
    ("انتهى {}، وما لقينا ملف المثبّت.", "{} ended, and no installer file was found."),
    ("غير موقّع رقمياً، فويندوز قد يحذّر منه.", "It has no digital signature, so Windows may warn about it."),
    (
        "README كتبه التطبيق من بيانات المشروع، وسجل التغييرات تحدّث.",
        "The app wrote README from what it knows of the project, and the list of changes is up to date.",
    ),
    ("README موجود، وسجل التغييرات تحدّث.", "README is there, and the list of changes is up to date."),
    ("ما فيه دليل استخدام مستقل.", "There is no separate guide."),
    (
        "ملفات تغيّرت أثناء التجهيز، فبقيت في المشروع كما هي.",
        "Files that changed meanwhile stay in the project as they are.",
    ),
    ("نسختها الجديدة داخل الحزمة.", "Their new version is inside the package."),
    ("ما انكتب {}: {}", "{} could not be written: {}"),
    ("ما يستخدم حزماً من غيره.", "It uses no packages of others."),
    ("حزم من غيره: {}.", "Packages of others: {}."),
    ("رخصتها غير معروفة: {}.", "With an unknown licence: {}."),
    ("رخصتها تُلزمك بشروط: {}.", "With a licence that binds you: {}."),
    ("المشروع نفسه بدون ملف رخصة.", "The project itself has no licence file."),
    (
        "فيه ما يشبه مفتاحاً أو كلمة سر ({})، فما انعملت حزمة.",
        "Something looks like a key or a password ({}), so no package was made.",
    ),
    ("{}، السطر {}", "{}, line {}"),
    ("فحصنا {} من الملفات وما لقينا أسراراً.", "{} files were looked at, and no secrets were found."),
    ("وتجاوزنا ما قلت إنه ليس سراً ({}).", "What you said is no secret was passed over ({})."),
    ("ما فيه ملفات خاصة في المشروع.", "The project has no private files."),
    ("بقي برّا الحزمة: {}.", "Left out of the package: {}."),
    ("{} · {} من الملفات", "{} · files: {}"),
    (
        "المشروع أكبر من أن ينضغط هنا (الحد 2 غيغابايت).",
        "The project is too large to be packed here (the limit is 2 GB).",
    ),
    (
        "المشروع أكبر من أن يُنسخ هنا (الحد 400 م.ب و20 ألف ملف).",
        "The project is too large to be copied here (the limit is 400 MB and 20 thousand files).",
    ),
    ("ما قدرنا ننسخ المشروع: {}", "The project could not be copied: {}"),
    ("ما انكتبت الحزمة: {}", "The package could not be written: {}"),
    ("ما انفكت الحزمة: {}", "The package could not be unpacked: {}"),
    ("الملفات بعد الفك ليست نفسها قبل الضغط.", "The files that came out are not the ones that went in."),
    ("انفكت كاملة، وما انفتحت للتجربة: {}", "It unpacked whole, but was not opened for a trial: {}"),
    ("انفكت في مجلد نظيف واشتغلت.", "It unpacked in an empty folder and works."),
    (
        "تحتاج استضافة أو خادماً محلياً، وما تنفتح بضغطتين على الملف.",
        "It needs a host or a local server, and does not open by double-clicking the file.",
    ),
    (
        "انفكت في مجلد نظيف، وانفتحت الصفحة بدون أخطاء.",
        "It unpacked in an empty folder, and the page opened without errors.",
    ),
    ("انفتحت الصفحة من الحزمة وفيها أخطاء.", "The page opened from the package with errors."),
    ("انفكت كاملة.", "It unpacked whole."),
    ("البرنامج له نافذة، فما شغّلناه عنك.", "The program opens a window, so it was not run for you."),
    ("جرّبه بنفسك.", "Try it yourself."),
    ("انفكت في مجلد نظيف، واشتغل البرنامج منها.", "It unpacked in an empty folder, and the program ran from it."),
    (
        "انفكت، واشتغل البرنامج وانتهى برمز {} مع --help.",
        "It unpacked, and the program ran and ended with code {} for --help.",
    ),
    ("البرنامج من الحزمة ما اشتغل (رمز {}).", "The program in the package did not run (code {})."),
    ("اختبارات المشروع فشلت من الحزمة نفسها.", "The project's tests failed when run from the package."),
    ("انفكت في مجلد نظيف، ونجحت اختباراتها منه.", "It unpacked in an empty folder, and its tests passed there."),
    ("انفكت كاملة، وما انشغلت اختباراتها من الحزمة.", "It unpacked whole, but its tests did not run from the package."),
    ("انفكت في مجلد نظيف، وكل ملف مطابق.", "It unpacked in an empty folder, and every file is the same."),
    ("انفكت كاملة، وما جرّبنا تشغيلها هنا.", "It unpacked whole, but running it was not tried here."),
    (
        "جهّزنا الإصدار {} للتسليم. الحزمة على جهازك، وما انرفع شيء.",
        "Version {} is ready to hand over. The package is on your computer, and nothing was uploaded.",
    ),
    ("أوقفت تجهيز الإصدار {}. ما انعملت حزمة.", "You stopped getting version {} ready. No package was made."),
    ("ما تجهّز الإصدار {}: {}", "Version {} was not made ready: {}"),
    ("Inno Setup غير موجود على هذا الجهاز.", "Inno Setup is not on this computer."),
    ("توقف التجهيز", "Getting it ready broke off"),
    ("أداة تحتاج صلاحية ما طلبتها الإضافة.", "A tool needs a permission the add-on did not ask for."),
    ("أدوات الإضافة أكثر من المسموح.", "The add-on has more tools than is allowed."),
    ("اختر شيئاً واحداً على الأقل.", "Choose one thing at least."),
    ("اسم أداة غير صحيح أو مكرر.", "The name of a tool is wrong or used twice."),
    ("اكتب أمر الخادم أو عنوانه.", "Write the server's command or its address."),
    ("اكتب اسم الخادم.", "Write the server's name."),
    ("اكتب اسم القالب ونصه.", "Write the template's name and its text."),
    ("الإضافة تطلب الإنترنت ولا تقول أي موقع.", "The add-on asks for the internet and does not say which site."),
    ("الإضافة تكتب ملفات نصية فقط.", "An add-on writes text files only."),
    ("الإضافة ما طلبت هذا الإذن.", "The add-on did not ask for this permission."),
    (
        "الإضافة ناقصة: الأدوات بدون كودها، أو الكود بدون أدواته.",
        "The add-on is not whole: tools without their program, or a program without its tools.",
    ),
    ("الخادم رد، لكن ما عنده أدوات.", "The server answered, but it has no tools."),
    ("الخادم ما عنده أدوات.", "The server has no tools."),
    ("المسار خارج المشروع أو غير صحيح.", "The path is outside the project, or wrong."),
    ("الملف أكبر من أن نحفظ نسخته، فلم نغيّره.", "The file is too large to keep a copy of, so it was not changed."),
    ("الملف أكبر من المسموح (2 ميغابايت).", "The file is larger than is allowed (2 MB)."),
    ("الملف بدون اسم.", "The file has no name in it."),
    ("الملف فاضي: ما فيه أداة ولا مهارة ولا قالب.", "There is nothing in the file: no tool, skill or template."),
    ("النص أكبر من المسموح.", "The text is larger than is allowed."),
    ("برنامج {} غير مثبت على جهازك.", "The program {} is not installed on your computer."),
    ("رقم الإصدار غير صحيح. مثاله 1.0.0", "The version number is wrong. An example: 1.0.0"),
    ("طلب غير معروف في هذه النسخة.", "This version does not know that request."),
    ("عندك أداة ثانية بنفس المعرّف.", "You have another tool with the same id."),
    ("عندك أدوات كثيرة. أزل منها أولاً.", "You have many tools. Remove some first."),
    (
        "عندك نفس الإصدار بمحتوى مختلف. اطلب من صاحبها رقماً جديداً.",
        "You have the same version with other content. Ask its maker for a new number.",
    ),
    ("عنوان من عناوين الإضافة غير صحيح.", "One of the add-on's addresses is wrong."),
    (
        "فيه شيء يشبه كلمة سر أو مفتاح في اللي اخترته، فما كتبنا الملف. عدّله أولاً.",
        "Something you chose looks like a password or a key, so the file was not written. Change it first.",
    ),
    ("كود الإضافة أكبر من المسموح.", "The add-on's program is larger than is allowed."),
    ("ما فيه خطوات.", "There are no steps."),
    ("ما قدرنا نقرأ ملفات الإضافة.", "The add-on's files could not be read."),
    ("ما لقينا {}.", "{} was not found."),
    ("ما لقينا {}، أو ما ينقرأ كنص.", "{} was not found, or cannot be read as text."),
    ("ملف addon.json غير صحيح.", "The file addon.json is not right."),
    (
        "ملف هذا الإصدار ضاع أو تغيّر، فما نقدر نرجع له.",
        "The file of this version is lost or was changed, so there is no going back to it.",
    ),
    ("هذا الإصدار غير موجود.", "This version is not there."),
    ("هذا العنوان ليس من المواقع التي أعلنتها الإضافة.", "This address is not one of the sites the add-on named."),
    ("هذا المعرّف محجوز لموصل في المجلس.", "This id belongs to a connector of Batriq."),
    ("هذا الملف ما فيه أدوات.", "There are no tools in this file."),
    ("هذا الملف ممنوع عن الأعضاء.", "You keep this file from the members."),
    ("هذا الملف منع صاحب المشروع تغييره.", "You do not allow this file to be changed."),
    ("هذا الموصل عندك ومعطّل. شغّله من صفحته.", "You have this connector and it is off. Switch it on from its page."),
    ("هذه الأداة لم تعد موجودة.", "This tool is not there any more."),
    ("هذا القالب غير موجود.", "This template is not there."),
    (
        "العنوان غير صحيح. يبدأ بـ https، أو http على جهازك فقط.",
        "The address is wrong. It begins with https, or with http on this computer only.",
    ),
    ("البرنامج «{}» غير موجود على جهازك.", "The program “{}” is not on your computer."),
    ("البرنامج ما اشتغل: {}", "The program did not run: {}"),
    ("الخادم قال: {}", "The server said: {}"),
    (
        "الخادم يطلب تسجيل دخول. ضع قيمته السرية، أو استخدمه من برنامجه.",
        "The server wants a sign-in. Give it its secret value, or use it from its own program.",
    ),
    (
        "العنوان رد برد غير مفهوم ({}). تأكد أنه خادم MCP.",
        "The address gave an answer that makes no sense ({}). See that it is an MCP server.",
    ),
    ("الخادم ما رد في الوقت المحدد.", "The server did not answer in time."),
    ("ما قدرنا نوصل إلى العنوان.", "The address could not be reached."),
    ("البرنامج انقفل قبل ما يرد. تأكد من الأمر.", "The program closed before it answered. Check the command."),
    (
        "الخادم طلب معلومات إضافية أثناء العمل، وهذا غير مدعوم هنا.",
        "The server asked for more while it worked, and that is not supported here.",
    ),
    ("لا يوجد متصفح على الجهاز لتشغيل الإضافة.", "There is no browser on this computer to run the add-on in."),
    ("الإضافة ما اشتغلت: {}", "The add-on did not run: {}"),
    ("طولت أكثر من المسموح، فأوقفناها.", "It took longer than is allowed, so it was stopped."),
    ("اسم المستودع غير صحيح. مثاله owner/name", "The repository's name is wrong. An example: owner/name"),
    ("يحتاج رقماً في number", "It needs a number in “number”"),
    ("هذه الأداة غير موجودة.", "There is no such tool."),
    ("ما رد في الوقت المحدد.", "It did not answer in time."),
    ("برنامج {} غير مسجل دخوله. سجّل دخولك منه بنفسك.", "The program {} is not signed in. Sign in from it yourself."),
    ("ما اشتغل، وما قال السبب.", "It did not work, and did not say why."),
    ("ما لقينا ملف القاعدة.", "The database file was not found."),
    ("ما انفتح الملف كقاعدة SQLite.", "The file does not open as an SQLite database."),
    ("ما قدرنا نقرأ القاعدة: {}", "The database could not be read: {}"),
    ("القراءة فقط: السؤال يبدأ بـ SELECT.", "Reading only: the question begins with SELECT."),
    ("السؤال فيه خطأ: {}", "There is a mistake in the question: {}"),
    ("القراءة فقط: هذا الأمر يغيّر القاعدة.", "Reading only: this would change the database."),
    ("السؤال طوّل أكثر من المسموح، فأوقفناه.", "The question took longer than is allowed, so it was stopped."),
    ("المشروع مسلّم للفريق وما فيه أحد يأذن الآن.", "The team has the project, and nobody is there to allow it now."),
    ("صاحب المشروع رفض استخدامها.", "You refused it."),
    (
        "ملف الإضافة تغيّر بعد تركيبها، فأوقفناها. ركّبها من جديد إذا تثق فيها.",
        "The add-on's file changed after it was installed, so it was stopped. Install it again if you trust it.",
    ),
    ("عطّلها صاحب المشروع.", "You switched it off."),
    ("منعها صاحب المشروع.", "You said no to it."),
    ("ما عندها إذن تقرأ ملفات المشروع.", "It may not read the project's files."),
    ("ما عندها إذن تكتب في المشروع.", "It may not write in the project."),
    ("ما عندها إذن الإنترنت.", "It may not reach the internet."),
    ("هذه الأداة ليست في هذا المشروع.", "This tool is not used in this project."),
    (
        "كل شيء يبقى على جهازه الآن، وهذه الأداة قد تتصل بالخارج.",
        "Everything stays on your computer now, and this tool could reach outside.",
    ),
    ("العضو ما عنده إذن الكتابة في هذا المشروع.", "The member may not write in this project."),
    ("العضو ما عنده إذن الإنترنت في هذا المشروع.", "The member may not use the internet in this project."),
    ("صاحب المشروع منع الأدوات هنا.", "You do not allow tools here."),
    (
        "طلب أدوات أكثر من المسموح ولم يكتب رده",
        "They asked for more tools than is allowed and did not write the answer",
    ),
    ("ما وصلت نتيجتها.", "Its result did not come."),
    ("انتهى الدور الذي طلبها.", "The turn that asked for it is over."),
    ("الإضافة ما عرّفت هذه الأداة في برنامجها.", "The add-on's program does not have this tool."),
    ("الإضافة ما عرّفت هذه الأداة في برنامجها. ({})", "The add-on's program does not have this tool. ({})"),
    ("طلبت الإضافة أشياء أكثر من المسموح، فأوقفناها.", "The add-on asked for more than is allowed, so it was stopped."),
    ("ما لقينا الملف.", "The file was not found."),
    ("ما اشتغلت الأداة.", "The tool did not run."),
    ("توقفت الأداة قبل أن ترد.", "The tool stopped before it answered."),
    ("التجربة بدون إنترنت.", "The trial has no internet."),
    ("الإضافة ما أعلنت أنها تحتاج هذا.", "The add-on did not say it needs this."),
    ("اسم ملف البرنامج غير صحيح.", "The name of the program's file is wrong."),
    ("هذا الملف ليس إضافة أو قالباً للمجلس.", "This file is neither an add-on nor a template of Batriq."),
    ("هذا الملف يحتاج نسخة أحدث من المجلس.", "This file needs a newer Batriq."),
    (
        "هذا الملف مكتوب لنسخة قديمة من المجلس وما يشتغل هنا.",
        "This file was written for an older Batriq and does not work here.",
    ),
    (
        "معرّف الإضافة غير صحيح. حروف إنجليزية صغيرة وأرقام وشرطة.",
        "The add-on's id is wrong. Small English letters, numbers and a dash.",
    ),
    ("المدخلات ليست JSON صحيحاً", "What it was given is not right JSON"),
    ("ألوان: {}", "Colours: {}"),
    ("اكتب اسماً للمكوّن.", "Write a name for it."),
    ("اكتب اسماً للنسخة.", "Write a name for the version."),
    ("اكتب اللون بصيغة مثل ‎#6b4a2b‎.", "Write the colour in a form such as #6b4a2b."),
    ("اكتب وش تبي يتغيّر.", "Write what you want changed."),
    ("المشروع لا يشتغل: {}", "The project does not run: {}"),
    ("الملاحظات كثيرة. أرسل اللي عندك أولاً.", "There are many notes. Send the ones you have first."),
    ("الملف ما ينقرأ، أو أكبر من 30 ميجا.", "The file cannot be read, or is larger than 30 MB."),
    ("تغيّرت ملفات التشغيل بعد السماح.", "The files that start it changed after you allowed it."),
    ("صور وأيقونات", "Pictures and icons"),
    ("لم يشتغل المشروع.", "The project did not run."),
    ("ما تغيّر شيء: اللون مثل ما هو في الملفات.", "Nothing changed: the colour is what it was in the files."),
    ("ما فيه صورة للصفحة نحفظها.", "There is no picture of the page to keep."),
    ("ما فيه ملاحظات جديدة ترسلها.", "There is no new note to send."),
    ("ما لقينا ألواناً أو خطوطاً في ملفات المشروع.", "No colours or fonts were found in the project's files."),
    ("هذا الملف مو صورة ولا أيقونة.", "This file is neither a picture nor an icon."),
    (
        "هذه النسخة صورة فقط، ما معها ملفات نرجع لها.",
        "This version is only a picture; there are no files to go back to.",
    ),
    (
        "ما فيه عضو جاهز في هذا المشروع. ضف عضواً أو نموذجاً أولاً.",
        "No member is ready in this project. Add a member or a model first.",
    ),
    ("هذا السؤال غير موجود.", "This question is not there."),
    ("السؤال عندهم الآن.", "They have the question now."),
    ("منعت تغيير هذا الملف.", "You do not allow this file to be changed."),
    ("النموذج اللي يكمل لك ما عاد في قائمتك.", "The model that writes the next words is no longer in your list."),
    ("منعت قراءة هذا الملف، فما يُرسل منه شيء.", "You do not allow this file to be read, so nothing of it is sent."),
    ("{} ما يرد الآن.", "{} does not answer now."),
    ("وصلت للحد اللي حددته، فالإكمال متوقف.", "The limit you set is reached, so the next words are off."),
    (
        "النموذج اللي اخترته ما عاد في قائمتك. سؤالك ما راح لغيره.",
        "The model you chose is no longer in your list. Your question went to nobody else.",
    ),
    ("{} ما يرد الآن. سؤالك ما راح لغيره.", "{} does not answer now. Your question went to nobody else."),
    (
        "{} ما يُستخدم في هذا المشروع. سؤالك ما راح لغيره.",
        "{} is not used in this project. Your question went to nobody else.",
    ),
    (
        "{} خارج جهازك، وهذا المشروع ما يسمح بالخدمات المضافة. غيّر المسموح لهم من صفحة الخطة. سؤالك ما راح لغيره.",
        "{} is outside your computer, and this project does not allow added services. Change what they may do on the plan page. Your question went to nobody else.",
    ),
    ("{} ما يُستخدم في هذا المشروع.", "{} is not used in this project."),
    (
        "{} خارج جهازك، وهذا المشروع ما يسمح بالخدمات المضافة. غيّر المسموح لهم من صفحة الخطة.",
        "{} is outside your computer, and this project does not allow added services. Change what they may do on the plan page.",
    ),
    ("هذا الموظف غير موجود.", "This specialist is not there."),
    ("{} يراجع فقط وما يكتب ملفات.", "{} only reviews and writes no files."),
    ("{} يشتغل بعقل {}، وما هو في فريق هذا المشروع.", "{} works with the mind of {}, who is not in this project."),
    ("اختر اثنين على الأقل.", "Choose two at least."),
    ("اختر بعقل مين يشتغل.", "Choose whose mind it works with."),
    ("اختر موظفاً واحداً على الأقل.", "Choose one specialist at least."),
    ("اكتب اسم الفريق.", "Write the team's name."),
    ("اكتب اسم الموظف.", "Write the specialist's name."),
    ("انتهت هذه المهمة.", "This task is over."),
    ("ثمانية يكفون. شيل واحداً منهم.", "Eight are enough. Take one of them out."),
    ("عندك فرق كثيرة. احذف منها أولاً.", "You have many teams. Delete one first."),
    ("عندك موظف بهذا الاسم.", "You have a specialist with this name."),
    ("عندك موظفون كثير. احذف منهم أولاً.", "You have many specialists. Delete one first."),
    (
        "ما فيه أحد من هذا الفريق يشتغل بعقل عضو موجود في المشروع.",
        "Nobody in this team works with the mind of a member of this project.",
    ),
    ("هذا الفريق غير موجود.", "This team is not there."),
    ("يشتغلون عليها الآن. انتظر لين يخلص هذا الدور.", "They are at it now. Wait until this turn ends."),
    ("أسندت «{}» إلى {}.", "You gave “{}” to {}."),
    ("اخترت إجابة {}.", "You chose the answer of {}."),
    ("هذه من شغل {}", "this is {}'s kind of work"),
    ("أسندتها أنت إلى {}", "you gave it to {}"),
    ("ما قدر {} يحضر هذه الجولة، فكمّلوا بدونه.", "{} could not attend this round, so they went on without."),
    ("وصلت إجابة: {} من {}.", "An answer came: {} of {}."),
    (
        "ما وصل رد أي أحد منهم. اضغط أكمل ونسألهم مرة ثانية.",
        "Not one answer came. Press Resume and they are asked again.",
    ),
    ("الإجابات جاهزة، وتنتظر اختيارك.", "The answers are ready and wait for your choice."),
    (
        "وصلوا لحد الجولات اللي اخترته ({})، وبقي {} على رأيه. يُحسم الخلاف بالدليل ويُكتب سببه.",
        "They reached the number of rounds you set ({}), and {} did not change. It is settled by the proof, and the reason is written.",
    ),
    ("اكتملت ميزانية اليوم من الطلبات: {} من {}.", "The day's budget of requests is reached: {} of {}."),
    ("اكتملت ميزانية اليوم من دقائق العمل: {} من {}.", "The day's budget of working minutes is reached: {} of {}."),
    (
        "ما بقي في ميزانية اليوم ما يكفي لطلب جديد: {} من {} دولار.",
        "Too little is left in the day's budget for a new request: {} of {} dollars.",
    ),
    ("اكتملت ميزانية الشهر من الطلبات: {} من {}.", "The month's budget of requests is reached: {} of {}."),
    ("اكتملت ميزانية الشهر من دقائق العمل: {} من {}.", "The month's budget of working minutes is reached: {} of {}."),
    (
        "ما بقي في ميزانية الشهر ما يكفي لطلب جديد: {} من {} دولار.",
        "Too little is left in the month's budget for a new request: {} of {} dollars.",
    ),
    ("اكتملت ميزانية المشروع من الطلبات: {} من {}.", "The project's budget of requests is reached: {} of {}."),
    (
        "اكتملت ميزانية المشروع من دقائق العمل: {} من {}.",
        "The project's budget of working minutes is reached: {} of {}.",
    ),
    (
        "ما بقي في ميزانية المشروع ما يكفي لطلب جديد: {} من {} دولار.",
        "Too little is left in the project's budget for a new request: {} of {} dollars.",
    ),
    (
        "طلب ثانٍ شغال الآن، وننتظر تكلفته حتى ما تتعدى الميزانية.",
        "Another request is at work now. Its cost is awaited, so that the budget is not passed.",
    ),
    (
        "ما وصل رأي أي أحد منهم. اضغط أكمل ونسألهم مرة ثانية.",
        "Not one opinion came. Press Resume and they are asked again.",
    ),
    (
        "ما اعترض أحد على رأي زميله، فانتقلنا للخلاصة مباشرة.",
        "Nobody objected to another's opinion, so the summary comes next.",
    ),
    (
        "آراؤهم متطابقة، فانتقلنا للخلاصة بدون جولة نقاش لا تضيف شيئاً.",
        "Their opinions are the same, so the summary comes next without a round that adds nothing.",
    ),
    (
        "تناقشوا {} جولات، وبقي {} على رأيه. تلقى الخلاف كما هو في الخلاصة.",
        "They talked for {} rounds, and {} kept to the same view. The summary tells the disagreement as it is.",
    ),
    ("خارج ساعات العمل اللي حددتها. يكملون {}.", "Outside the work hours you set. They go on {}."),
    (
        "وصلوا للحد اللي حددته: {} دقيقة شغل. اللي خلص محفوظ، وإذا ضغطت أكمل يأخذون مثلها.",
        "They reached the limit you set: {} minutes of work. What is finished is saved, and Resume gives them as much again.",
    ),
    (
        "وصلوا لحد الوقت، فوقفوا ورجع القرار لك.",
        "They reached the time limit, so they stopped and the decisions are yours again.",
    ),
    ("أوقفت الكل، فما اكتمل رد {}.", "You stopped everything, so the answer of {} was not finished."),
    ("أوقفت الكل.", "You stopped everything."),
    ("انقطع الإنترنت عن الجهاز.", "The internet of this computer went."),
    ("ما قدر {} يوصل لخدمته: الاتصال مقطوع.", "{} could not reach its service: the connection is down."),
    ("تنتظر «{}» لين تكتمل.", "It waits for “{}” to be done."),
    ("ثمانية وسوم تكفي للمشروع الواحد.", "Eight tags are enough for one project."),
    (
        "فيه شغل ماشي أو له موعد في هذا المشروع. أوقفه أولاً ثم أرشفه.",
        "Something is going on or has a time in this project. Stop it first, then archive it.",
    ),
    ("هذه المهمة غير موجودة.", "This task is not there."),
    ("المهمة ما تنتظر نفسها.", "A task cannot wait for itself."),
    ("هذه المهمة ملغاة. اختر غيرها.", "This task is cancelled. Choose another."),
    (
        "ما ينفع: «{}» تنتظر هذه المهمة من قبل، فكل وحدة بتبقى تنتظر الثانية.",
        "Not possible: “{}” already waits for this task, so each would wait for the other.",
    ),
    ("اختر وقتاً ما فات.", "Choose a time that is not past."),
    ("هذه المهمة بدأت، فما تنتظر غيرها.", "This task has begun, so it cannot wait for another."),
    (
        "الشروط انكتبت في الخطة. اطلب التعديل منهم في المحادثة.",
        "The conditions are in the plan already. Ask them for the change in the talk.",
    ),
    (
        "كانت تنتظر «{}»، وتلك انلغت أو انشالت. اضغط أكمل لتبدأ هذه الآن.",
        "It waited for “{}”, and that one was cancelled or removed. Press Resume to begin this one now.",
    ),
    ("تتكرر. تبدأ {} إن بقي الجهاز والتطبيق شغالين.", "It repeats. It begins {} if the computer and the app stay on."),
    ("فات موعدها والتطبيق مقفول. موعدها الجاي {}.", "Its time passed while the app was closed. The next one is {}."),
    ("اكتب اسماً للقالب.", "Write a name for the template."),
    ("عندك قوالب كثيرة. احذف منها أولاً.", "You have many templates. Delete some first."),
    ("عندهم سؤال لك قبل ما يبدؤون", "They have a question before they start"),
    (
        "الوضع المحلي مفعّل، فلا يخرج شيء من جهازك. هذا العضو يعمل عبر الإنترنت، فتوقف حتى توقف الوضع المحلي من الإعدادات.",
        "Local mode is on, so nothing leaves this computer. This member works over the internet, and stops until you turn local mode off in the settings.",
    ),
    ("الوضع المحلي مفعّل، فلا يخرج شيء من جهازك.", "Local mode is on, so nothing leaves this computer."),
    (
        "هذا المشروع للقراءة فقط، فلا يكتبون في ملفاته. غيّرها من صلاحيات المشروع، ثم اضغط أكمل.",
        "This project is read only, so they do not write in its files. Change it in the project's permissions, then resume.",
    ),
    (
        "ما فيه عضو مسموح له يكتب في هذا المشروع. غيّرها من صلاحيات المشروع، ثم اضغط أكمل.",
        "No member may write in this project. Change it in the project's permissions, then resume.",
    ),
    (
        "سحبت من {} إذن الكتابة، فبقي عمله في المسودات ولم يدخل المشروع.",
        "You took back the leave of {} to write, so the work stayed in the drafts and did not enter the project.",
    ),
    ("ما عند {} إذن يكتب في هذا المشروع.", "{} has no leave to write in this project."),
    (
        "سحبت الإذن من {}، فتوقف دوره الآن. ما عمله محفوظ.",
        "You took back the leave of {}, and that turn stopped. The work is kept.",
    ),
    ("سحبت الإذن من {}.", "You took back the leave of {}."),
    ("{} ينتظر إذنك", "{} waits for your permission"),
    (
        "ما فتحنا الصفحة للتجربة، لأن صلاحيات المشروع تمنعها.",
        "The page was not opened to be tried, because the project's permissions do not allow it.",
    ),
    (
        "حجبنا كلمات سر أو مفاتيح قبل ما توصل للأعضاء. مكانها رمز، وترجع قيمتها في ملفاتك وحدها.",
        "Passwords or keys were hidden before the members got them. A mark stands in their place, and the value goes back into your own files by itself.",
    ),
    ("هذه النقطة لم تعد موجودة.", "This point is gone."),
    ("اكتب اسماً للنقطة.", "Write a name for the point."),
    (
        "هذا المشروع للقراءة فقط. ألغها أولاً من صلاحيات المشروع.",
        "This project is read only. Turn that off first in the project's permissions.",
    ),
    ("ما فيه شيء يتغيّر: الملفات مثل ما كانت.", "Nothing would change: the files are as they were."),
    ("نسخة من هذه النقطة ناقصة، فلم نغيّر شيئاً.", "A copy of this point is missing, so nothing was changed."),
    (
        "ملف في المشروع أكبر من أن نحفظ نسخته، فلم نغيّر شيئاً.",
        "A file in the project is too big for a copy to be kept, so nothing was changed.",
    ),
    ("هذه النقطة ما فيها ملفات.", "There are no files in this point."),
    ("رجع المشروع إلى نقطة «{}». تغيّرت هذه الملفات:", "The project went back to the point “{}”. These files changed:"),
    ("رجع الملف إلى نقطة «{}». تغيّرت هذه الملفات:", "The file went back to the point “{}”. These files changed:"),
    ("وحفظنا الوضع اللي قبلها نقطة لحالها.", "How it was before is kept as a point of its own."),
    ("رجوع إلى «{}»", "Going back to “{}”"),
    (
        "{} عدّله أنت و{} في مواضع مختلفة، فجمعنا التعديلين. النسختان محفوظتان في سجل الملف.",
        "{} was changed by you and by {} in different places, and the two were put together. Both versions are in the file's record.",
    ),
    (
        "{} عدّله {} و{} في مواضع مختلفة، فجمعنا التعديلين. النسختان محفوظتان في سجل الملف.",
        "{} was changed by {} and by {} in different places, and the two were put together. Both versions are in the file's record.",
    ),
    (
        "{} عدّله أنت و{} في نفس المكان. ما كتبنا فوق أي نسخة، والقرار لك.",
        "{} was changed by you and by {} in the same place. Nothing was written over, and you choose.",
    ),
    (
        "{} عدّله {} و{} في نفس المكان. ما كتبنا فوق أي نسخة، والقرار لك.",
        "{} was changed by {} and by {} in the same place. Nothing was written over, and you choose.",
    ),
    ("{} تغيّر من جهتين، والقرار لك", "{} was changed from two sides, and you choose"),
    (
        "تغيّر الملف مرة ثانية وأنت تختار. شوف التعارض من جديد.",
        "The file changed again while you were choosing. Look at it once more.",
    ),
    ("حسمت تعارض {}.", "You settled {}."),
    ("ما قدرنا نحفظ نسخة. تأكد من مساحة القرص.", "A copy could not be kept. See whether there is room on the disk."),
    (
        "هذه النسخة تالفة وما تنفتح. بياناتك الحالية ما تغيّرت.",
        "This copy is damaged and does not open. What you have now did not change.",
    ),
    ("هذه النسخة لم تعد موجودة.", "This copy is gone."),
    (
        "الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم ارجع للنسخة.",
        "The team is working now. Wait for them or pause them, then go back to the copy.",
    ),
    (
        "ما قدرنا نرجع لهذه النسخة. الوضع السابق محفوظ في مجلد النسخ.",
        "Going back to this copy did not work. How it was before is in the folder of the copies.",
    ),
    ("كل واحد عرف شغله:", "Each one knows their work:"),
    ("ألغيتها أنت.", "You cancelled it."),
    ("اخترته أنت", "you chose it"),
    ("استُغني عنه: {}", "It was not needed: {}"),
    ("بعد أن جرّبها كل من يستطيع", "after everyone who can had tried it"),
    ("{} غير متاح الآن", "{} is not available now"),
    ("{}% من أعماله انقبلت من أول مراجعة", "{}% of its work was accepted at the first review"),
    ("اجتماع الطوارئ نقلها من {}", "the emergency meeting moved it from {}"),
    (
        "استخدموا {} دوراً دون أن ينتهوا. راجع ما وصلوا إليه، ثم اضغط أكمل إن أردت.",
        "They used {} turns and did not finish. Look at what they reached, then resume if you want.",
    ),
    (
        "بقي لك {}% أو أقل من حصة {}، وهو الحد الذي وضعته.",
        "You have {}% or less left of the usage of {}, the limit you set.",
    ),
    ("تبدأ {} إن بقي الجهاز والتطبيق شغالين.", "It begins {} if the computer and Batriq are still open."),
    (
        "تعثّرت التجربة قبل أن تكتمل. افتح الصفحة وجرّبها بنفسك.",
        "The trial stopped before its end. Open the page and try it yourself.",
    ),
    (
        "تغيّر package.json أو إعدادات vite بعد أن سمحت بالتشغيل، فلم أشغّله. راجع التغيير، ثم اسمح به من جديد من تبويب الملفات.",
        "package.json or the settings of vite changed after you allowed it to run, so it was not run. Look at the change, then allow it again under Files.",
    ),
    ("لا توجد صفحة للتجربة.", "There is no page to try."),
    (
        "ما قدروا يشغّلونه هنا. قراءة الكود وحدها ما تكفي.",
        "They could not run it here. Reading the code alone is not enough.",
    ),
    ("رد ما وصل", "An answer did not arrive"),
    ("الخطة تنتظر موافقتك", "The plan waits for your approval"),
    ("انتهوا، وفيه شيء يحتاج نظرك", "They finished, and something needs a look from you"),
    ("أوقفتهم أنت.", "You stopped them."),
    (
        "هذا المشروع على جهازك فقط، وما فيه نموذج على جهازك جاهز الآن. شغّل نموذجك أو غيّر المسموح لهم من صفحة الخطة.",
        "This project stays on your computer, and no model here is ready now. Start your model, or change who is allowed in the plan.",
    ),
    ("هذا النموذج غير موجود في قائمتك.", "This model is not on your list."),
    ("اختر النموذج أول.", "Choose the model first."),
    (
        "هذا برنامج على جهاز، وعنوانه خارج شبكتك.",
        "This is a program on a computer, and the address is outside your network.",
    ),
    ("وصلت إلى 20 نموذجاً. شيل ما لا تستخدمه.", "You have 20 models. Take away what you do not use."),
    ("هذا العضو غير معروف.", "This member is not known."),
    ("لم يرد {} خلال الوقت المحدد.", "{} did not answer in time."),
    ("ما قدرنا نوصل إلى {}. تأكد أن {} شغال.", "We could not reach {}. Check that {} is running."),
    ("ما قدرنا نوصل إلى {}.", "We could not reach {}."),
    ("{} لم يقبل المفتاح.", "{} did not accept the key."),
    ("خلص رصيدك في {}.", "Your balance at {} is used up."),
    ("وصل {} إلى حد الطلبات.", "{} reached its limit of requests."),
    ("{}: النموذج «{}» غير موجود هناك.", "{}: the model “{}” is not there."),
    ("الطلب أطول مما يقرأه {} مرة واحدة.", "The request is longer than {} can read at once."),
    ("الطلب أطول مما يقرأه {}.", "The request is longer than {} can read."),
    ("توقف {} في منتصف الرد. {}", "{} stopped in the middle of its answer. {}"),
    (
        "{} يحوّل إلى عنوان ثانٍ، وما نرسل مفتاحك إلى غير العنوان الذي كتبته.",
        "{} sends us on to another address, and your key goes nowhere but to the one you wrote.",
    ),
    ("خدمة {} لا ترد الآن.", "The service of {} does not answer now."),
    ("{} رفض الطلب ({}).", "{} refused the request ({})."),
    ("العنوان رد بشيء غير متوقع. تأكد منه.", "The address answered with something else. Check it."),
    ("كتب {} أكثر من اللازم فتوقف.", "{} wrote far too much and was stopped."),
    ("انقطع الاتصال مع {} قبل ما يكمل رده.", "The connection to {} was cut before its answer was whole."),
    ("رد {} فاضي.", "{} answered with nothing."),
    ("اكتب العنوان كاملاً، مثل http://127.0.0.1:1234/v1", "Write the whole address, such as http://127.0.0.1:1234/v1"),
    ("العنوان وحده، بلا كلمة سر ولا مفتاح داخله.", "The address alone, with no password or key inside it."),
    (
        "هذا العنوان بلا تشفير، فيقدر غيرك يقرأ ما يُرسل. استخدم عنواناً يبدأ بـhttps.",
        "This address is not encrypted, so others could read what is sent. Use one that begins with https.",
    ),
    ("ما قدرنا نحفظ المفتاح على جهازك.", "We could not keep the key on your computer."),
    ("أوقفته أنت.", "You stopped it."),
    ("أوقفتها أنت.", "You stopped it."),
    ("هذا المشروع غير موجود.", "This project is not here."),
    ("اكتب طلبك أولاً.", "Write what you want first."),
    ("اختر عضواً واحداً على الأقل.", "Choose at least one member."),
    // a talk and its branches
    ("تقدر تعدّل رسائلك أنت فقط.", "You can change your own messages only."),
    (
        "تعذّر نسخ مرفقات المحادثة. تأكد من المساحة ثم حاول.",
        "The talk's pictures could not be copied. Check the room on the disk, then try.",
    ),
    ("ثبّتّ 50 رسالة. ألغِ تثبيت وحدة أولاً.", "You pinned 50 messages. Unpin one first."),
    ("الرسالة اللي ترد عليها ما عادت موجودة.", "The message you answer is not there any more."),
    // skills
    ("الصق نصاً أو اختر ملفاً أولاً.", "Paste a text or choose a file first."),
    ("فيها ما يشبه كلمة سر أو مفتاحاً. شلها أولاً.", "It holds something like a password or a key. Take it out first."),
    ("أوقفهم أولاً.", "Stop them first."),
    (
        "ما فيه عضو يقدر يكمل الآن. شغلهم محفوظ، اضغط «كمّلوا» لما تتجدد الحصة.",
        "No member can go on now. Their work is kept: press “Resume the work” when the usage renews.",
    ),
    ("هذه الخبرة غير موجودة.", "This lesson is not here."),
    ("اكتب وش تبيهم يتقنون.", "Write what they should master."),
    ("اكتب الموضوع اللي تبيهم يجمعون عنه.", "Write the subject they should gather about."),
    ("يشتغلون عليه الآن.", "They are working on it now."),
    ("عندك {} شات. احذف شاتاً ما تحتاجه أولاً.", "You have {} chats. Delete one you do not need first."),
    ("وقفوا من قبل.", "They had stopped already."),
    ("انقفل المتصفح اللي يشتغل منه {}.", "The browser {} works from was closed."),
    ("يشتغلون على مهارة الآن. انتظر تخلص أو أوقفها.", "They are working on a skill now. Wait for it, or stop it."),
    ("عندك مهارات كثيرة تنتظر موافقتك. راجعها أولاً.", "Many skills wait for your approval. Review them first."),
    (
        "ما فيه عضو يقدر يشتغل الآن. لازم واحد له حصة باقية، أو متصفحك مفتوح ومتصل.",
        "No member can work now. One with usage left is needed, or your browser open and connected.",
    ),
    (
        "ما فيه عضو يقدر يشتغل الآن. لازم عضو واحد يعمل ببرنامجه وله حصة باقية.",
        "No member can work now. One that works by its program, with usage left, is needed.",
    ),
    (
        "صار خطأ داخل التطبيق، وتفاصيله في سجل الأخطاء.",
        "Something went wrong inside the app. The details are in the log.",
    ),
    ("ما فيه عضو يقدر يقرأها الآن.", "No member can read it now."),
    ("ما وصل رد من أحد. جرّب بعد شوي.", "Nobody answered. Try again in a little while."),
    ("ما قدر أحد يكتب المسودة. جرّب بعد شوي.", "Nobody could write the draft. Try again in a little while."),
    ("ما قدروا يقسمون الموضوع. اكتبه بتفصيل أكثر.", "They could not divide the subject. Write it in more detail."),
    (
        "ما رجع البحث بشيء ينفتح. جرّب بعد شوي أو اكتب الموضوع بتفصيل أكثر.",
        "The search brought nothing that opens. Try again in a little while, or write the subject in more detail.",
    ),
    (
        "اكتب رابط مستودع في GitHub، مثل github.com/anthropics/skills.",
        "Write the address of a repository on GitHub, such as github.com/anthropics/skills.",
    ),
    ("يقرأ مستودعاً الآن. انتظره يخلص.", "A repository is being read now. Wait for it."),
    ("ما طلعت منه مهارة كاملة", "No whole skill came of it"),
    // the project and its files
    ("مجلد المشروع غير متاح: {}", "The project's folder cannot be reached: {}"),
    ("لا توجد صفحة لمعاينتها بعد.", "There is no page to look at yet."),
    (
        "هذا المشروع لا يعمل بأمر بسيط مثل npm run dev أو npm start، فلا أستطيع تشغيله.",
        "This project does not run with a simple command such as npm run dev or npm start, so it cannot be started.",
    ),
    ("هذا الموديل غير موجود في قائمة برنامجه الآن.", "This model is not in the list of its program now."),
    ("هذا الاقتراح غير موجود.", "This suggestion is not here."),
    ("وصلت إلى 30 منعاً. احذف ما لا تحتاجه.", "You have 30 limits. Delete what you do not need."),
    ("هذا المنع غير موجود.", "This limit is not here."),
    ("المسار {} يخرج من مجلد المشروع.", "The path {} leaves the project's folder."),
    ("{} ممنوع تغييره: {}", "{} may not be changed: {}"),
    ("الملف غير موجود.", "The file is not there."),
    ("تغيّر الملف بعد أن كتبه الفريق، فلن أستبدله.", "The file changed after the team wrote it, so it is not replaced."),
    ("لا توجد نسخة سابقة للرجوع إليها.", "There is no earlier copy to go back to."),
    ("الفريق يعمل الآن. أوقفهم أولاً.", "The team is working now. Stop them first."),
    ("لا توجد صفحة لتجربتها بعد.", "There is no page to try yet."),
    ("الفريق يعمل الآن. جرّبها بعد أن ينتهوا.", "The team is working now. Try it when they finish."),
    ("النص طويل جداً (الحد {} حرف).", "The text is too long (the most is {} letters)."),
    ("هذه المهمة غير موجودة.", "This task is not here."),
    ("هذا المجلد غير موجود.", "This folder is not there."),
    ("اختر مجلداً أو اكتب اسماً للمشروع.", "Choose a folder, or write a name for the project."),
    ("تعذّر إنشاء مجلد السجل لهذا المشروع.", "The folder of this project's records could not be made."),
    ("اترك عضواً واحداً على الأقل.", "Leave one member at least."),
    ("{} يعمل الآن. أوقفه أولاً ثم أخرجه.", "{} is working now. Stop it first, then take it out."),
    ("هذا الشات غير موجود.", "This chat is not here."),
    ("ما زال يتوقف. جرّب بعد لحظات.", "It is still stopping. Try again in a moment."),
    ("هذه الرسالة غير موجودة.", "This message is not here."),
    ("الملف ليس صورة PNG أو JPG أو WebP.", "The file is not a PNG, JPG or WebP picture."),
    ("الصورة غير موجودة.", "The picture is not there."),
    ("اختر من يرد.", "Choose who answers."),
    (
        "لا نعرف متى تتجدد الحصة الآن. اختر ساعة بدلاً من ذلك.",
        "It is not known when the usage renews. Choose an hour instead.",
    ),
    ("اختر وقتاً قادماً خلال أسبوعين.", "Choose a time to come, within two weeks."),
    (
        "هذه المهمة نفسها موجودة عندهم وما خلصت. أكملها من تبويب المهام بدل تكرارها.",
        "They already have this same task, and it is not finished. Go on with it instead of asking again.",
    ),
    ("أوقفها أولاً، ثم ألغها.", "Stop it first, then cancel it."),
    ("لا يوجد ما يحتاج تجربتك هنا.", "Nothing here needs you to try it."),
    ("انتهت هذه المهمة.", "This task has ended."),
    (
        "بدؤوا من قبل. اكتب ملاحظتك في الشات وتصلهم.",
        "They have already begun. Write your remark in the chat, and it reaches them.",
    ),
    ("هذا التصميم غير جاهز.", "This design is not ready."),
    (
        "بدؤوا البناء على تصميم. اطلب التغيير في مهمة جديدة.",
        "They have begun to build on a design. Ask for the change in a new task.",
    ),
    ("تغيّرت الخطة. حدّث الصفحة.", "The plan has changed. Look at it again."),
    ("هذه المهمة ما يقدر عليها إلا اللي اختاروه.", "Only the member they chose can do this."),
    ("لا توجد نسخة لتقبلها.", "There is no copy to accept."),
    (
        "انتهت هذه المهمة. اكتب مهمة جديدة بما تريد تغييره.",
        "This task has ended. Write a new one with what you want changed.",
    ),
    ("المهمة متوقفة من قبل.", "The task had stopped already."),
    ("تغيّر هذا الهدف. حدّث الصفحة.", "This goal has changed. Look at it again."),
    // websites
    ("هذا الدور ينتظر صورة، لا نصاً.", "This turn waits for a picture, not a text."),
    ("هذا الدور لا ينتظر صورة.", "This turn does not wait for a picture."),
    ("{} الآن. لحظة.", "{} now. One moment."),
    ("نفحص هذا الرد الآن. لحظة.", "This answer is being checked. One moment."),
    ("تعذرت قراءة الصورة التي نزّلتها.", "The picture you downloaded could not be read."),
    ("أوقف المهمة بدلاً من تخطي الدور.", "Stop the task instead of skipping the turn."),
    ("لا يوجد عضو آخر يستطيع هذا الدور الآن.", "No other member can take this turn now."),
    ("تغيّر هذا الدور. حدّث الصفحة.", "This turn has changed. Look at it again."),
    ("متصفحك غير متصل. افتحه، ثم جرّب.", "Your browser is not connected. Open it, then try."),
    (
        "المتصفح اللي سجّلت منه ما عاد موجوداً على جهازك. اختر غيره وسجّل من جديد.",
        "The browser you signed in from is not on your computer any more. Choose another and sign in again.",
    ),
    (
        "ما قدرنا نجهز مجلد المتصفح على جهازك. تأكد من المساحة.",
        "The browser's folder could not be made. Check the free space.",
    ),
    ("هذا المتصفح غير موجود على جهازك.", "This browser is not on your computer."),
    ("ما لقينا متصفحاً على جهازك.", "No browser was found on your computer."),
    ("نتأكد من تسجيلك الآن. انتظر لحظة.", "Your sign-in is being checked. One moment."),
    ("ما قدرنا نفتح نافذة الموقع. جرّب مرة ثانية.", "The website's window could not be opened. Try again."),
    ("أغلق نافذة الموقع، ونتأكد بعدها.", "Close the website's window, and it is checked after that."),
    // the members' programs
    ("لم يرد {} خلال الوقت المحدد.", "{} did not answer in time."),
    ("وصل {} إلى حد الاستخدام في اشتراكك.", "{} reached the usage limit of your subscription."),
    (
        "أُغلق التطبيق أثناء العمل. اضغط أكمل ليتابعوا من حيث توقفوا.",
        "Batriq was closed while they worked. Press “Resume the work” and they go on from where they stopped.",
    ),
    (
        "أُغلق التطبيق وهم ينتظرون. اضغط أكمل ليتابعوا من حيث توقفوا.",
        "Batriq was closed while they waited. Press “Resume the work” and they go on from where they stopped.",
    ),
    ("توقف موقع {}.", "The website of {} stopped."),
    (
        "فات موعدها والتطبيق مقفول. اضغط أكمل ليبدؤوا الآن.",
        "Its time passed while Batriq was closed. Press “Resume the work” and they begin now.",
    ),
    (
        "الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم انقل بياناتك.",
        "The team is working now. Wait for them or pause them, then move your data.",
    ),
    (
        "برنامج ثاني على جهازك ماسك الملف {}، وما قدرنا نكتب فيه.",
        "Another program on your computer holds the file {}, and it could not be written.",
    ),
    ("هذا المجلس غير موجود.", "This project is not there any more."),
    (
        "ما قدرنا ننقل بياناتك، وما تغيّر شيء. التفاصيل في سجل الأخطاء.",
        "Your data could not be moved, and nothing changed. The details are in the error log.",
    ),
    ("{} يحتاج تسجيل دخول. افتح «الفريق والحصص» وسجّل دخوله.", "{} needs signing in. Open “Team and usage” to do it."),
    ("{} يحتاج تسجيل دخول. افتح «الحسابات» وسجّل دخولك.", "{} needs signing in. Open “Team and usage” to do it."), // kept from before
    ("توقف {} دون رسالة (رمز {}).", "{} stopped without a message (code {})."),
    ("برنامج {} غير موجود على هذا الجهاز.", "The program of {} is not on this computer."),
    ("رد Gemini لكنه لم يُنشئ صورة.", "Gemini answered, but made no picture."),
    ("كل المقاسات", "Every size"),
    ("وضوح النص", "Text that can be read"),
    ("المظهر الداكن", "The dark theme"),
    ("اللغة الثانية", "The second language"),
    ("النماذج والمدخلات الخاطئة", "Forms and wrong input"),
    ("السرعة والذاكرة", "Speed and memory"),
    (
        "اكتب اسم ملف أو مجلد داخل المشروع، مثل contracts أو notes.md.",
        "Write the name of a file or a folder inside the project, like contracts or notes.md.",
    ),
    ("اكتب كلمة أو اسماً من 3 إلى 80 حرفاً.", "Write a word or a name of 3 to 80 letters."),
    ("وصلت إلى 60. ارفع ما لا تحتاجه.", "You have reached 60. Allow what you no longer need to keep."),
    ("هذه الملاحظة غير موجودة.", "This note is not there."),
    ("هذا الملف ليس ذاكرة محفوظة من المجلس.", "This file is not a memory saved by Batriq."),
    ("منعت قراءته، فلا يغيّره أحد.", "You said it is not to be read, so nobody changes it."),
    ("الرجوع بعد انقطاع", "Coming back after a cut"),
    ("ما انفحصت: انتهى وقت التجربة.", "Not checked: the time of the trial was over."),
    ("كمبيوتر وتابلت وجوال.", "Computer, tablet and phone."),
    ("ما انفحص: ما فيه نص على خلفية بلون واحد.", "Not checked: no text stands on a background of one colour."),
    ("انفحص {} من نصوصها، وكلها تُقرأ.", "{} of its texts were checked, and all of them can be read."),
    (
        "نصوص يصعب قراءتها: {}. المطلوب تباين 4.5 على الأقل.",
        "Texts that are hard to read: {}. The contrast should be 4.5 at least.",
    ),
    ("«{}» تباينها {}", "The contrast of “{}” is {}"),
    ("ما انفحص: الصفحة لها مظهر واحد.", "Not checked: the page has one theme."),
    ("يتبع مظهر الجهاز. والنصوص تُقرأ فيه.", "It follows the computer's theme, and its texts can be read."),
    ("من زر «{}». والنصوص تُقرأ فيه.", "From the button “{}”, and its texts can be read."),
    (
        "يتبع مظهر الجهاز. وفيه نصوص يصعب قراءتها.",
        "It follows the computer's theme, and some of its texts are hard to read.",
    ),
    ("من زر «{}». وفيه نصوص يصعب قراءتها.", "From the button “{}”, and some of its texts are hard to read."),
    ("ما انفحصت: ما لقينا زر لغة في الصفحة.", "Not checked: the page has no language button."),
    ("ما انفحصت: «{}» يفتح صفحة ثانية ({}).", "Not checked: “{}” opens another page ({})."),
    ("ضغطنا «{}» وما تغيّر النص.", "“{}” was pressed and the text did not change."),
    ("زر اللغة لا يعمل", "The language button does nothing"),
    ("ضغطنا «{}»، وتغيّر النص والاتجاه.", "“{}” was pressed, and the text and its direction changed."),
    ("ضغطنا «{}».", "“{}” was pressed."),
    ("أعرض من الشاشة بـ {} بكسل", "Wider than the screen by {} pixels"),
    ("بقيت نصوص بلا ترجمة.", "Some texts were left untranslated."),
    ("اتجاه الصفحة ما تغيّر مع اللغة", "The direction of the page did not change with the language"),
    ("ما انفحصت: ما فيه نموذج في الصفحة.", "Not checked: the page has no form."),
    ("«{}» انملى كما يجب وما رد بشيء", "“{}” was filled in rightly and answered nothing"),
    ("«{}» انرسل وهو فاضي", "“{}” was sent empty"),
    ("«{}» قبل قيماً خاطئة، مثل بريد abc@", "“{}” accepted wrong values, such as the e-mail abc@"),
    ("أرسلناه فاضياً وبقيم خاطئة وكما يجب.", "It was sent empty, with wrong values, and as it should be."),
    (
        "{} نماذج، أرسلنا كل واحد فاضياً وبقيم خاطئة وكما يجب.",
        "{} forms, each sent empty, with wrong values, and as it should be.",
    ),
    ("فتحت في {} ثانية", "It opened in {} seconds"),
    ("زادت الذاكرة من {} إلى {} م.ب بعد {} ضغطة", "The memory grew from {} to {} MB after {} presses"),
    (
        "فتحت في {} ث، والذاكرة {} م.ب، وبعد {} ضغطة {}.",
        "It opened in {} s, with {} MB of memory, and after {} presses {}.",
    ),
    ("انفتحت فارغة", "It opened empty"),
    (
        "انفتحت من جديد كما كانت. وما تحفظ بيانات على الجهاز.",
        "It opened again as it was. It keeps no data on the computer.",
    ),
    ("لا تفتح إذا انقطع حفظ بياناتها في نصفه", "It does not open when the saving of its data was cut in the middle"),
    ("قطعنا بياناتها المحفوظة من النصف وفتحناها من جديد.", "Its saved data was cut in half, and it was opened again."),
    ("Node.js غير موجود على هذا الجهاز.", "Node.js is not on this computer."),
    ("{} غير موجود على هذا الجهاز.", "{} is not on this computer."),
    ("يحتاج npm install أولاً، والمجلس لا ينزّل حزماً.", "It needs npm install first, and Batriq downloads no packages."),
    ("تغيّرت ملفات الاختبارات بعد السماح.", "The files of the tests changed after they were allowed."),
    ("ما قدرت أنسخ المشروع للاختبار: {}", "The project could not be copied for the test: {}"),
    (
        "المشروع أكبر من أن يُنسخ للاختبار (الحد 400 م.ب و20 ألف ملف).",
        "The project is too large to be copied for a test (400 MB and 20,000 files at most).",
    ),
    ("ما خلصت خلال {} دقائق، فأوقفناها.", "They were not finished within {} minutes, so they were stopped."),
    ("ما فيه اختبار انشغل.", "No test ran."),
    ("ما فيه اختبارات تقدر تشتغل هنا.", "There are no tests that can run here."),
    ("ما فيه شغل مخلّص نختبره بعد.", "There is no finished work to test yet."),
    ("اسمح بتشغيل اختبارات المشروع أولاً.", "Allow the project's tests to run first."),
    ("ما انشغلت اختبارات المشروع: {}", "The project's tests did not run: {}"),
    (
        "شغّلنا اختبارات المشروع على نسخة مؤقتة، وفشل منها:",
        "The project's tests ran on a temporary copy, and these failed:",
    ),
    (
        "شغّلنا اختبارات المشروع على نسخة مؤقتة ({}). نجحت كلها.",
        "The project's tests ran on a temporary copy ({}). All of them passed.",
    ),
    (
        "شغّلنا اختبارات المشروع على نسخة مؤقتة ({}). نجحت كلها ({}).",
        "The project's tests ran on a temporary copy ({}). All of them passed ({}).",
    ),
    ("اختبارات من المشروع ما انشغلت:", "Tests of the project that did not run:"),
    (
        "سمحت بتشغيل اختبارات المشروع ({}) على نسخة مؤقتة. إن تغيّرت ملفاتها أطلب إذنك من جديد.",
        "You allowed the project's tests ({}) to run on a temporary copy. If their files change, you are asked again.",
    ),
    (
        "هذا المشروع يعمل بخادم، ولم تسمح بتشغيله بعد. اضغط «اسمح بتشغيله وقت التجربة» في نتيجة المهمة، ثم جرّبوها.",
        "This project runs on a server, and you have not allowed it to run yet. Press “Allow running it while it is tried” in the task's result, then have it tried.",
    ),
    (
        "سمحت بتشغيل خادم المشروع وقت التجربة فقط، على نسخة مؤقتة لا يقرأ ولا يكتب خارجها. إن تغيّر package.json أطلب إذنك من جديد.",
        "You let the project's server run while it is tried only, on a temporary copy, and it reads and writes nothing outside it. If package.json changes you are asked again.",
    ),
    (
        "سمحت بتشغيل npm run dev لهذا المشروع، وقت التجربة فقط. إن تغيّر package.json أو إعدادات vite أطلب إذنك من جديد.",
        "You let npm run dev run for this project, while it is tried only. If package.json or the settings of vite change you are asked again.",
    ),
    ("ألغيت السماح بتشغيل هذا المشروع.", "You took back the permission to run this project."),
    (
        "المشروع أكبر من أن يُنسخ للتجربة (الحد 400 م.ب و20 ألف ملف).",
        "The project is too large to copy for a trial (at most 400 MB and 20 thousand files).",
    ),
    (
        "ملف يحتاجه المشروع ولم يكتبه أحد، فأضفناه هدفاً:",
        "The project needs a file that nobody wrote, so it was added to the work:",
    ),
    (
        "اخترت من المكتبة مهارة لكل جزء، وتصل لمن يكتبه ويراجعه فقط:",
        "A skill was chosen from the library for each part, and only whoever writes or reviews that part gets it:",
    ),
    ("ما عندي في المكتبة مهارة لهذا:", "The library has no skill for this:"),
    (
        "يفضل تجيب لي مهارة عنه من صفحة المهارات حتى يطلع أحسن. ما نوقف الشغل: نكمل بخبرتنا، وإذا أضفتها يستخدمها كل جزء ما بدأ.",
        "It would turn out better if you add a skill for it on the skills page. The work does not stop: they go on with what they know, and once you add it, every part that has not begun uses it.",
    ),
    (
        "ما انفحص: الموقع يمرّر ما يُرسل إليه إلى خادم آخر، فما أرسلنا له شيئاً.",
        "Not checked: the site passes on what is sent to it to another server, so nothing was sent to it.",
    ),
    ("يحتاجها «{}»", "needed by “{}”"),
    ("أساس لهذا النوع من الملفات", "the ground of this kind of file"),
    ("تعثّر {} مرتين، فيكمل {} مكانه.", "{} failed twice, so {} goes on in its place."),
    ("لم تنجح هذه الخطوة ثلاث مرات. آخر سبب: {}", "This step did not work three times. The last reason: {}"),
    (
        "لم تنجح هذه الخطوة مرتين، وبنفس السبب. آخر سبب: {}",
        "This step did not work twice, for the same reason. The last reason: {}",
    ),
    (
        "لم تنجح هذه الخطوة بعد أن جرّبها كل من يستطيع. آخر سبب: {}",
        "This step did not work, and all who can do it have tried. The last reason: {}",
    ),
    ("اكتب التوجيه أولاً.", "Write what to tell them first."),
    (
        "التوجيه طويل. اختصره، أو اطلبه كمهمة بعد هذه.",
        "That is long for a word on the way. Make it shorter, or ask for it as a task after this one.",
    ),
    ("انتهت هذه المهمة. اكتب ما تريد كمهمة جديدة.", "This task is over. Write what you want as a new task."),
    ("هذا العضو ليس في فريق المشروع.", "This member is not on the project's team."),
    ("هذا التوجيه محفوظ عندهم من قبل، ويصل مع أول طلب.", "These words are kept already, and go with the next request."),
    (
        "التوجيهات كثيرة على مهمة واحدة. اطلب الباقي كمهمة بعدها.",
        "That is a lot to add to one task. Ask for the rest as a task after it.",
    ),
    ("هذا التوجيه غير موجود.", "These words are no longer there."),
    ("خرج مع طلب من قبل. اكتب توجيهاً جديداً يغيّره.", "It already went with a request. Write new words that change it."),
    (
        "ما كان فيه دور شغال نوقفه. التوجيه يصل مع أول طلب.",
        "Nobody was at work to be stopped. Your words go with the next request.",
    ),
    (
        "أوقفنا دور {} على جهازك، ويبدأ من جديد وفيه توجيهك. ما عندنا تأكيد أن الخدمة نفسها أوقفته، فقد ينحسب من حصتك.",
        "The turn of {} was stopped on your computer and begins again with your words. The service itself has not confirmed that it stopped, so it may count from your share.",
    ),
    (
        "قاطعت {} بعد ما شغّل: {}. ما نعيده وحدنا حتى لا يتكرر أثره. شف النتيجة، ثم اضغط أكمل.",
        "You stopped {} after it had run: {}. It is not run again by itself, so that nothing happens twice. Look at what it did, then press Resume.",
    ),
    (
        "وصل توجيهك وهم يخلصون، فيدققون مرة ثانية وهو معهم.",
        "Your words came while they were finishing, so they go over it once more with them.",
    ),
    ("ألغيت السماح بتشغيل اختبارات المشروع.", "You took back the permission to run the project's tests."),
    ("المطلوب", "What was asked for"),
    ("الملفات المسلّمة موجودة وسليمة", "The files handed over are there and sound"),
    ("راجع العمل غير كاتبه", "Somebody other than its writer reviewed the work"),
    ("جزء من التدقيق الأخير سواه كاتبه", "Part of the last audit was done by the writer"),
    ("مهام ما انقبلت", "Tasks that were not accepted"),
    ("طلعت أخطاء عند فتح الصفحة", "Errors showed when the page was opened"),
    ("التجربة ما اكتملت", "The trial was not finished"),
    ("انفتحت الصفحة في المتصفح بلا أخطاء", "The page opened in the browser without errors"),
    ("انجرّب بالتشغيل", "It was tried by running it"),
    ("فشل عند التشغيل", "It failed when it ran"),
    ("ما انجرّب بالتشغيل", "It was not tried by running it"),
    ("جرّبته أنت", "You tried it yourself"),
    ("اختبارات المشروع فشلت", "The project's tests failed"),
    ("اختبارات المشروع نجحت", "The project's tests passed"),
    ("اختبارات المشروع ما انشغلت", "The project's tests did not run"),
    ("الممنوعات ما انمسّت", "What is off limits was not touched"),
    ("تحقق {} من {} متطلباً", "{} of {} requirements met"),
    ("المدقق الأخير: {}.", "The last auditor: {}."),
    (
        "على الجوال والكمبيوتر، وضُغطت أزرارها الظاهرة.",
        "On a phone and a computer, and the buttons that show were pressed.",
    ),
    ("على الجوال والكمبيوتر.", "On a phone and a computer."),
    (
        "{}: تحتاج إذنك لأنها تشغّل كود المشروع على جهازك.",
        "{}: they need your permission, because they run the project's code on your computer.",
    ),
    ("{}: تغيّرت الملفات بعد آخر مرة.", "{}: files changed after the last time."),
    ("ما فيه اختبارات توقف التسليم.", "No tests hold the project back."),
    ("صلاحيات المشروع تمنع تشغيل الأوامر.", "The rights of this project do not let any command run."),
    ("{}: صلاحيات المشروع تمنع تشغيل الأوامر.", "{}: the rights of this project do not let any command run."),
    (
        "الخادم يطلب تسجيل دخول، لكنه ما قال من وين. استخدم قيمته السرية بدلاً منه.",
        "The server asks for signing in, but does not say where. Use its secret value instead.",
    ),
    ("ما تم تسجيل الدخول. {}", "The sign-in was not finished. {}"),
    (
        "هذا الخادم ما يقبل تطبيقات جديدة. استخدم قيمته السرية بدلاً من تسجيل الدخول.",
        "This server takes no new apps. Use its secret value instead of signing in.",
    ),
    ("انقطع الاتصال أثناء تسجيل الدخول.", "The connection was cut during the sign-in."),
    ("ما انفتح متصفحك.", "Your browser did not open."),
    ("انتهى الوقت قبل ما يكتمل تسجيل الدخول.", "The time was over before the sign-in was finished."),
    (
        "صفحة تسجيل الدخول ما تطابق الخادم، فما فتحناها.",
        "The sign-in page does not belong to the server, so it was not opened.",
    ),
    ("انتهى تسجيل دخولك في هذا الخادم. سجّل دخولك مرة ثانية.", "Your sign-in at this server is over. Sign in again."),
    (
        "الخادم يطلب تسجيل دخول. سجّل دخولك فيه، أو ضع قيمته السرية.",
        "The server asks for signing in. Sign in there, or give its secret value.",
    ),
    ("انقطع الاتصال قبل ما يكتمل الرد.", "The connection was cut before the answer was whole."),
    (
        "الملف أكبر من أن يُقرأ كاملاً. اطلب إطاراً واحداً منه.",
        "The file is too large to be read whole. Ask for one frame of it.",
    ),
    (
        "المفتاح ما يسمح بهذا. أعطه إذن قراءة الملفات من صفحة الخدمة.",
        "The key does not allow this. Let it read files, on the page of the service.",
    ),
    (
        "الخدمة ما قبلت المفتاح. تأكد منه، أو سوّ واحداً جديداً.",
        "The service did not accept the key. Check it, or make a new one.",
    ),
    ("ما لقيناه هناك، أو حسابك ما يشوفه.", "It is not there, or your account cannot see it."),
    ("وصلت حد الطلبات عند الخدمة. جرّب بعد شوي.", "The service's limit of requests is reached. Try again in a while."),
    ("الخدمة ردت بخطأ ({}). {}", "The service answered with an error ({}). {}"),
    (
        "رابط ملف Figma غير صحيح. انسخه من زر المشاركة فيه.",
        "This is no link of a Figma file. Copy it from its share button.",
    ),
    (
        "اكتب رقم الإطار في node، أو انسخ رابط الإطار نفسه.",
        "Give the frame's number in node, or copy the link of the frame itself.",
    ),
    (
        "هذا رابط الملف كله. انسخ رابط الإطار نفسه من Figma.",
        "This is the link of the whole file. Copy the link of the frame itself from Figma.",
    ),
    ("ما قدر Figma يرسم هذا الإطار.", "Figma could not draw this frame."),
    ("الملف تالف، وما ينفتح في Office.", "The file is damaged, and Office does not open it."),
    ("الملف أكبر من أن يُفحص.", "The file is too large to be checked."),
    ("مفتاح هذه الخدمة غير موجود. وصّلها مرة ثانية.", "The key of this service is not there. Connect it again."),
    ("اكتب المفتاح.", "Write the key."),
    ("Figma غير موصول. وصّله من المهارات، ثم الأدوات.", "Figma is not connected. Connect it from Skills, then Tools."),
    ("هذا النموذج ليس على جهازك.", "This model is not on your computer."),
    ("هذا النموذج ما يصلح للبحث بالمعنى.", "This model cannot be used to find by meaning."),
    ("برنامج هذا العضو ما يدعم أكثر من حساب.", "This member's program does not support more than one account."),
    ("هذا الحساب غير موجود.", "This account is not there."),
    (
        "انحذف من القائمة، لكن مجلده بقي لأن برنامجه يستعمله. أغلقه ثم احذف المجلد.",
        "It is off the list, but its folder stays because its program is using it. Close it, then delete the folder.",
    ),
    ("اكتب اسماً للحساب.", "Write a name for the account."),
    ("عندك حسابات كثيرة. احذف منها أولاً.", "You have many accounts. Remove some first."),
    ("عندك حساب بهذا الاسم.", "You have an account of that name."),
    ("الرمز 32 حرفاً ورقماً. تأكد منه.", "The code is 32 letters and figures. Check it."),
    ("هذا الرمز لا يفتح هذه السجلات.", "This code does not open these records."),
    ("ما انحذفت نسخة: {}", "A copy was not deleted: {}"),
    (
        "الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم غيّر التشفير.",
        "The team is working now. Wait for them to finish or stop them, then change the encryption.",
    ),
    (
        "ما تغيّر التشفير، وسجلاتك كما كانت. التفاصيل في سجل الأخطاء.",
        "The encryption was not changed, and your records are as they were. The details are in the error log.",
    ),
    (
        "هذه النسخة مشفرة برمز ثاني، وما تنفتح هنا. بياناتك الحالية ما تغيّرت.",
        "This copy is encrypted with another code, and does not open here. Your data was not changed.",
    ),
    ("التصاميم جاهزة. اختر واحداً، أو اعتمد اختيارهم.", "The designs are ready. Choose one, or go with their choice."),
    (
        "شكل الشاشة الرئيسية جاهز. تنتظر موافقتك قبل البناء عليه.",
        "The look of the main screen is ready. It waits for your approval before it is built on.",
    ),
    (
        "ما انرسم: {}. يكملون على الألوان والخطوط المكتوبة في الخطة.",
        "Not drawn: {}. They go on with the colours and fonts written in the plan.",
    ),
    (
        "طلبت تصاميم تختار منها، وما في الفريق عضو يرسم. يكملون بلا تصاميم.",
        "You asked for designs to choose from, and no member of the team draws. They go on without them.",
    ),
    ("التكبير", "Zoom"),
    ("اللمس بالإصبع", "Touch"),
    ("لوحة المفاتيح وحدها", "The keyboard alone"),
    ("ما يقرؤه قارئ الشاشة", "What a screen reader reads"),
    ("تقليل الحركة", "Less motion"),
    ("عند تكبير {} تصير أعرض من الشاشة بـ {} بكسل", "At a zoom of {} it is wider than the screen by {} pixels"),
    ("نص ينقص إذا كبر الخط: {}", "Text that is cut when the letters grow: {}"),
    ("كبّرناها 200% و400%، وضاعفنا حجم الخط.", "It was zoomed to 200% and 400%, and its letters were doubled."),
    ("«{}» صغير على الإصبع: {}×{}", "“{}” is small for a finger: {}×{}"),
    ("اللمس ما يضغط الزر", "Touch does not press the button"),
    ("ما انفحص: ما فيه شيء ينضغط في الصفحة.", "Not checked: nothing in the page can be pressed."),
    (
        "انفحص حجم {} مما ينضغط، ولمسنا أول زر.",
        "The size of {} things that can be pressed was checked, and the first button was touched.",
    ),
    ("مفتاح Tab يعلق وما يكمل لبقية الصفحة", "The Tab key gets stuck and does not reach the rest of the page"),
    ("ما يوصل لها مفتاح Tab: {}", "The Tab key does not reach: {}"),
    ("تنضغط بالفأرة فقط: {}", "Only the mouse presses: {}"),
    ("ما يبان عليها أنها المختارة: {}", "Nothing shows that it is the chosen one: {}"),
    ("مشينا بمفتاح Tab على {} من {}.", "The Tab key was walked over {} of {}."),
    ("{} بلا اسم يُقرأ: {}", "{} without a name to be read: {}"),
    ("ما فيها عنوان رئيسي h1", "It has no main heading h1"),
    ("قفزة في مستوى العناوين عند: {}", "A jump in the levels of the headings at: {}"),
    (
        "لغة الصفحة غير مكتوبة، فيقرؤها بنطق غلط",
        "The language of the page is not written, so it is read in a wrong voice",
    ),
    (
        "قرأنا ما يعطيه المتصفح لقارئ الشاشة: {} مما يُستخدم.",
        "What the browser gives a screen reader was read: {} things that are used.",
    ),
    ("ما فيها حركة مستمرة.", "Nothing in it keeps moving."),
    ("تهدأ إذا طلب صاحب الجهاز تقليل الحركة.", "It calms down when the computer asks for less motion."),
    ("تستمر رغم طلب تقليل الحركة.", "It goes on moving though less motion was asked for."),
    (
        "نشغّل ‎.py و‎.js و‎.go و‎.java وCargo.toml و‎.csproj فقط، وهذا {}.",
        "Only .py, .js, .go, .java, Cargo.toml and .csproj are run, and this is {}.",
    ),
    ("العنوان لازم يبدأ بـ /، وهذا {}.", "The address has to begin with /, and this is {}."),
    ("الخدمة توقفت قبل ما ترد", "The service stopped before it answered"),
    ("الخدمة ما فتحت المنفذ المعطى لها في PORT", "The service did not open the port given to it in PORT"),
    ("ما فيه خدمة شغالة قبلها.", "No service is running before it."),
    ("طلب ما نعرفه.", "A request that is not known."),
    ("الخدمة ما ردت خلال 15 ثانية.", "The service did not answer within 15 seconds."),
    ("الخدمة قطعت الاتصال وما ردت.", "The service cut the connection without an answer."),
    // since the app is called Batriq
    ("هذا المعرّف محجوز لموصل في بطريق.", "This id belongs to a connector of Batriq."),
    ("هذا الملف يحتاج نسخة أحدث من بطريق.", "This file needs a newer Batriq."),
    (
        "هذا الملف مكتوب لنسخة قديمة من بطريق وما يشتغل هنا.",
        "This file was written for an older Batriq and does not work here.",
    ),
    ("هذا الملف ليس ذاكرة محفوظة من بطريق.", "This file is not a memory saved by Batriq."),
    ("يحتاج npm install أولاً، وبطريق لا ينزّل حزماً.", "It needs npm install first, and Batriq downloads no packages."),
    // the pages of a site and the way from its cart to paying: the longer sentences stand first
    ("صفحات الموقع", "The pages of the site"),
    ("صفحات ما انجرّبت", "Pages that were not tried"),
    ("من السلة إلى الدفع", "From the cart to paying"),
    ("عدد ما انفتح: {}. وهي: {}.", "Opened: {}. They are: {}."),
    ("انفتحت صفحة واحدة فقط.", "Only one page was opened."),
    (
        "انفتحت صفحته الوحيدة، وما لقينا فيها روابط لصفحات ثانية.",
        "Its only page was opened, and no links to other pages were found in it.",
    ),
    (
        "أضفنا منتجاً ووصلنا صفحة الدفع بالكوبون «{}»، واخترنا «{}». ما أرسلنا الطلب.",
        "Something was put in the cart and brought to the checkout with the code “{}” and “{}” chosen. The order was not sent.",
    ),
    (
        "أضفنا منتجاً ووصلنا صفحة الدفع بالكوبون «{}». ما أرسلنا الطلب.",
        "Something was put in the cart and brought to the checkout with the code “{}”. The order was not sent.",
    ),
    (
        "أضفنا منتجاً ووصلنا صفحة الدفع بلا كوبون، لأننا ما عرفنا رمزاً صالحاً، واخترنا «{}». ما أرسلنا الطلب.",
        "Something was put in the cart and brought to the checkout with “{}” chosen. No code was used, since none that works was known. The order was not sent.",
    ),
    (
        "أضفنا منتجاً ووصلنا صفحة الدفع بلا كوبون، لأننا ما عرفنا رمزاً صالحاً. ما أرسلنا الطلب.",
        "Something was put in the cart and brought to the checkout. No code was used, since none that works was known. The order was not sent.",
    ),
    (
        "أضفنا منتجاً ووصلنا صفحة الدفع، واخترنا «{}». ما أرسلنا الطلب.",
        "Something was put in the cart and brought to the checkout with “{}” chosen. The order was not sent.",
    ),
    (
        "أضفنا منتجاً ووصلنا صفحة الدفع. ما أرسلنا الطلب.",
        "Something was put in the cart and brought to the checkout. The order was not sent.",
    ),
    (
        "اخترنا «{}» في السلة، وصفحة الدفع صارت على «{}».",
        "“{}” was chosen in the cart, and the checkout stands on “{}”.",
    ),
    (
        "اخترنا «{}» في السلة، وصفحة الدفع تحسب توصيلاً بـ {}.",
        "“{}” was chosen in the cart, and the checkout charges {} for delivery.",
    ),
    (
        "الكوبون «{}» خصم {} في السلة، واختفى في صفحة الدفع: صار الإجمالي {} بدل {}.",
        "The code “{}” took off {} in the cart and is gone at the checkout: the total is {} instead of {}.",
    ),
    (
        "الإجمالي في السلة {} وفي صفحة الدفع {}، وما فيه سطر يوضح الفرق.",
        "The total is {} in the cart and {} at the checkout, and no line there explains the difference.",
    ),
    ("ما لقينا الإجمالي في السلة، فما قارنّاه.", "No total was found in the cart, so it was not compared."),
    ("ما لقينا الإجمالي في صفحة الدفع، فما قارنّاه.", "No total was found at the checkout, so it was not compared."),
    ("ما اكتمل: تجمدت الصفحة.", "Not finished: the page froze."),
    ("ما اكتمل: ما قدرنا نقرأ الصفحة.", "Not finished: the page could not be read."),
    ("ما اكتمل: انتهى وقته.", "Not finished: its time was over."),
    (
        "ما انفحص: الموقع يمرّر ما يُرسل إليه إلى خادم آخر، فما أرسلنا له شيئاً.",
        "Not checked: the site hands what it is sent on to another server, so nothing was sent to it.",
    ),
    ("ما انفحص: زر الإضافة إلى السلة ما ينضغط.", "Not checked: the button that adds to the cart cannot be pressed."),
    (
        "ما انفحص: أضفنا منتجاً وما لقينا طريقاً إلى السلة.",
        "Not checked: something was added, and no way to the cart was found.",
    ),
    (
        "ما انفحص: ضغطنا زر الإضافة وبقيت السلة فارغة.",
        "Not checked: the button that adds was pressed, and the cart stayed empty.",
    ),
    ("ما انفحص: ما لقينا في السلة طريقاً إلى الدفع.", "Not checked: no way to pay was found in the cart."),
    (
        "ما انفحص: السلة والدفع في صفحة واحدة، فما فيه ما نقارنه.",
        "Not checked: the cart and the checkout are one page, so there is nothing to compare.",
    ),
    ("ما انفحص: صفحة الدفع تطلب تسجيل الدخول.", "Not checked: the checkout asks for a sign-in."),
    (
        "ما انفحص: ضغطنا زر الدفع وما انفتحت صفحته.",
        "Not checked: the button to pay was pressed, and its page did not open.",
    ),
];
/// What stands in the changing places of `s`, when it is this sentence.
fn filled<'a>(form: &str, s: &'a str) -> Option<Vec<&'a str>> {
    let mut parts = form.split("{}");
    let mut rest = s.strip_prefix(parts.next()?)?;
    let mut out = vec![];
    let parts: Vec<&str> = parts.collect();
    for (i, p) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let at = if last { rest.ends_with(p).then(|| rest.len() - p.len())? } else { rest.find(p)? };
        out.push(&rest[..at]);
        rest = &rest[at + p.len()..];
    }
    rest.is_empty().then_some(out)
}
/// A day and an hour inside the engine's sentence: «الأربعاء 5:49 م».
fn at_time(s: &str) -> String {
    const WORDS: [(&str, &str); 21] = [
        ("الأحد", "Sunday"),
        ("الاثنين", "Monday"),
        ("الثلاثاء", "Tuesday"),
        ("الأربعاء", "Wednesday"),
        ("الخميس", "Thursday"),
        ("الجمعة", "Friday"),
        ("السبت", "Saturday"),
        ("يناير", "January"),
        ("فبراير", "February"),
        ("مارس", "March"),
        ("أبريل", "April"),
        ("مايو", "May"),
        ("يونيو", "June"),
        ("يوليو", "July"),
        ("أغسطس", "August"),
        ("سبتمبر", "September"),
        ("أكتوبر", "October"),
        ("نوفمبر", "November"),
        ("ديسمبر", "December"),
        ("ص", "AM"),
        ("م", "PM"),
    ];
    let comma = |w: &str| w.trim_end_matches('،').to_string();
    s.split(' ')
        .map(|w| match WORDS.iter().find(|x| x.0 == comma(w)) {
            Some((_, en)) if w.ends_with('،') => format!("{en},"),
            Some((_, en)) => (*en).into(),
            None if w == "في" => "at".into(),
            None => w.into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn said(l: Lang, s: &str) -> String {
    if l == Lang::Ar {
        return s.into();
    }
    const AGAIN: &str = " يعيدون المحاولة وحدهم بعد عشر دقائق.";
    if let Some(why) = s.strip_suffix(AGAIN) {
        return format!("{} They try again by themselves in ten minutes.", said(l, why));
    }
    if let Some(when) = s.strip_prefix("تبدأ ").and_then(|x| x.strip_suffix(" إن بقي الجهاز والتطبيق شغالين."))
    {
        return format!("It begins {} if the computer and Batriq are still open.", at_time(when));
    }
    if let Some((why, when)) = s.strip_suffix(" إن بقي التطبيق مفتوحاً.").and_then(|x| x.rsplit_once(" يكملون وحدهم "))
    {
        return format!("{} They go on by themselves {} if the app stays open.", said(l, why), at_time(when));
    }
    if let Some((who, why)) =
        s.strip_suffix(" سؤالك ما راح لغيره.").and_then(|x| x.strip_prefix("لم يرد ")).and_then(|x| x.split_once(": "))
    {
        return format!("{who} did not answer: {} Your question went to nobody else.", said(l, why));
    }
    // a turn that failed, and a reason that has its own sentence
    for (ar, en) in [
        ("تعثّر دور ", "The turn of {} failed"),
        ("لم يرد ", "{} did not answer"),
        ("ما اكتمل بحث ", "The research of {} was not finished"),
    ] {
        if let Some((who, why)) = s.strip_prefix(ar).and_then(|x| x.split_once(": ")) {
            return format!("{}: {}", en.replace("{}", who), said(l, why));
        }
    }
    // which task of a plan, and which of its fields
    if let Some(rest) = s.strip_prefix(batriq_core::answers::LACKING).and_then(|x| x.strip_prefix(". ")) {
        let mut out = rest.to_string();
        for (ar, en) in [
            ("الهدف ", "Task "),
            ("بلا title", "no title"),
            ("بلا شروط في check", "no conditions"),
            ("بلا file", "no file"),
            (
                "صورة، ولا أحد في الفريق ينشئ صوراً. احذفه أو اجعله ملف svg من النوع file",
                "a picture, and nobody in the team makes pictures",
            ),
            ("الملف ", "the file "),
            (" لا يُقبل: ", " cannot be used: "),
            (" لا يُكتب فيه، فاختر مجلداً باسم آخر", " is not written in"),
            ("مجلد ", "the folder "),
            (
                "ما يبدأ بنقطة لا يكتبه التطبيق، فاحذف الهدف أو ضع ما فيه في README.md",
                "the app writes nothing that begins with a dot",
            ),
            (
                "اسمه يشبه اسم ملف سري، فسمّه باسم آخر، مثل auth-hash.js بدل password.js",
                "its name looks like that of a secret file",
            ),
            (
                "نوعه لا يكتبه التطبيق، فاحذف الهدف أو أدِّ غرضه بملف نصي. أمر التشغيل مكانه scripts في package.json",
                "the app does not write this type",
            ),
            ("المسار لا يصلح: اكتب مسار ملف واحد بالإنجليزية داخل المشروع", "its path is not one inside the project"),
            ("، ", ", "),
            ("؛ ", "; "),
        ] {
            out = out.replace(ar, en);
        }
        return format!("A task in the plan is not whole. {out}");
    }
    // what a service said in its own words goes on as it is
    if let Some((head, own)) = s.split_once(" قال: ") {
        return format!("{} It said: {own}", said(l, head));
    }
    if let Some((a, b)) = s.split_once("\n\n") {
        return format!("{}\n\n{}", said(l, a), said(l, b));
    }
    // a list under one sentence: its lines are names and files, and a sentence may end it
    if let Some((head, list)) = s.split_once("\n- ") {
        let (list, end) = match list.rsplit_once('\n') {
            Some((list, end)) if !end.starts_with("- ") => (list, format!("\n{}", said(l, end))),
            _ => (list, String::new()),
        };
        let list = list.replace("، ويحتاجها ", ", needed by ").replace("، ويحتاجه ", ", needed by ");
        let list = list.replace(": يحتاجها ", ": needed by ");
        let list = list.replace(": أساس لهذا النوع من الملفات", ": the ground of this kind of file").replace('،', ",");
        return format!("{}\n- {list}{end}", said(l, head));
    }
    // whole sentences first: one with changing places could swallow another
    let mut all = SAID.iter().filter(|x| !x.0.contains("{}")).chain(SAID.iter().filter(|x| x.0.contains("{}")));
    all.find_map(|(ar, en)| Some(filled(ar, s)?.iter().fold((*en).to_string(), |en, x| en.replacen("{}", x, 1))))
        .unwrap_or_else(|| s.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use batriq_core::re;
    use batriq_core::text::Find;
    use std::path::Path;

    #[test]
    fn what_changes_stays_in_its_place() {
        assert_eq!(said(Lang::En, "لم يرد Claude خلال الوقت المحدد."), "Claude did not answer in time.");
        assert_eq!(said(Lang::En, "توقف Gemini دون رسالة (رمز 3)."), "Gemini stopped without a message (code 3).");
        assert_eq!(said(Lang::En, "كلام كتبه أحد."), "كلام كتبه أحد.", "nobody's own words are changed");
        assert_eq!(
            said(Lang::En, "تبدأ الأربعاء، 5 يناير في 5:49 م إن بقي الجهاز والتطبيق شغالين."),
            "It begins Wednesday, 5 January at 5:49 PM if the computer and Batriq are still open."
        );
        assert_eq!(
            said(Lang::En, "كل واحد عرف شغله:\n- Gemini: style.css، صورة"),
            "Each one knows their work:\n- Gemini: style.css, صورة"
        );
        assert_eq!(
            said(
                Lang::En,
                "اكتملت ميزانية اليوم من الطلبات: 7 من 7. يكملون وحدهم السبت، 26 ديسمبر في 12:00 ص إن بقي التطبيق مفتوحاً."
            ),
            "The day's budget of requests is reached: 7 of 7. They go on by themselves Saturday, 26 December at 12:00 AM if the app stays open."
        );
        assert_eq!(
            said(Lang::En, "لم يرد qwen: هذا السؤال غير موجود. سؤالك ما راح لغيره."),
            "qwen did not answer: This question is not there. Your question went to nobody else."
        );
        assert_eq!(said(Lang::Ar, "انتهت هذه المهمة."), "انتهت هذه المهمة.");
        assert_eq!(
            said(Lang::En, "تعثّر دور Claude: لم يرد Claude خلال الوقت المحدد."),
            "The turn of Claude failed: Claude did not answer in time."
        );
    }
    /// They are not refusals, so the search below does not find them.
    #[test]
    fn what_the_talk_tells_of_skills_and_servers_is_there_in_english() {
        let two = "اخترت من المكتبة مهارة لكل جزء، وتصل لمن يكتبه ويراجعه فقط:\n- SQLite: يحتاجها «db»\n- HTML: أساس لهذا النوع من الملفات\n\nما عندي في المكتبة مهارة لهذا:\n- Payments، ويحتاجها «checkout»\nيفضل تجيب لي مهارة عنه من صفحة المهارات حتى يطلع أحسن. ما نوقف الشغل: نكمل بخبرتنا، وإذا أضفتها يستخدمها كل جزء ما بدأ.";
        for s in [
            two,
            "ملف يحتاجه المشروع ولم يكتبه أحد، فأضفناه هدفاً:\n- app.js، ويحتاجه index.html",
            "هذا المشروع يعمل بخادم، ولم تسمح بتشغيله بعد. اضغط «اسمح بتشغيله وقت التجربة» في نتيجة المهمة، ثم جرّبوها.",
            "سمحت بتشغيل خادم المشروع وقت التجربة فقط، على نسخة مؤقتة لا يقرأ ولا يكتب خارجها. إن تغيّر package.json أطلب إذنك من جديد.",
            "سمحت بتشغيل npm run dev لهذا المشروع، وقت التجربة فقط. إن تغيّر package.json أو إعدادات vite أطلب إذنك من جديد.",
            "ألغيت السماح بتشغيل هذا المشروع.",
            "المشروع أكبر من أن يُنسخ للتجربة (الحد 400 م.ب و20 ألف ملف).",
        ] {
            let en = said(Lang::En, s);
            assert!(!en.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)), "{en}");
        }
    }
    fn sources(d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).expect("a folder").flatten() {
            if e.path().is_dir() {
                sources(&e.path(), out);
            } else if e.path().extension().is_some_and(|x| x == "rs") {
                let s = std::fs::read_to_string(e.path()).expect("read");
                // the first mark may stand before one line only; the tests themselves are at the end
                out.push(s.split("#[cfg(test)]\nmod tests {").next().unwrap_or("").into());
            }
        }
    }
    /// Every refusal of the engine is known in English.
    #[test]
    fn every_refusal_is_there_in_english() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project").join("crates");
        let mut all = vec![];
        for c in ["batriq-core", "batriq-engine", "batriq-runtime", "batriq-system"] {
            sources(&crates.join(c).join("src"), &mut all);
        }
        let (mut n, mut missing) = (0, vec![]);
        for s in &all {
            for from in ["need(", "UserError::new(", "Off::Why(", "why = ", "bad(", "BadReply(", "Bad::Reply("] {
                for chunk in s.split(from).skip(1) {
                    let head: String = chunk.chars().take(260).collect();
                    let Some(q) =
                        head.split('"').nth(1).filter(|q| q.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)))
                    else {
                        continue;
                    };
                    let form = re!(r"\{[^}]*\}").swap(q, "{}").to_string();
                    n += 1;
                    let known = [
                        "لم يكتب الملف بالشكل المطلوب، أو انقطع قبل نهايته.{}",
                        "ما لقيناه في الصفحة.{}",
                        ". السبب: {}",
                        "{} يعيدون المحاولة وحدهم بعد عشر دقائق.",
                        "{} يكملون وحدهم {} إن بقي التطبيق مفتوحاً.",
                    ];
                    if known.contains(&form.as_str()) {
                        continue;
                    }
                    if !SAID.iter().any(|(ar, _)| *ar == form) {
                        missing.push(form);
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(n > 60, "the engine's sentences were found: {n}");
        assert!(missing.is_empty(), "not in English: {missing:#?}");
        for (ar, en) in SAID {
            assert_eq!(ar.matches("{}").count(), en.matches("{}").count(), "{ar}");
        }
    }
}
