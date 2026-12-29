# مقارنة المميزات بالأصل (Batriq 2.12.0)

الحالات: `Not Started` / `In Progress` / `Implemented` / `Tested` / `Verified` / `Blocked`.
- **Tested**: له اختبار آلي ناجح بأعضاء وهميين.
- **Verified**: شُغّل من النافذة نفسها وتأكدنا من أثره، بأعضاء وهميين لا بحسابات حقيقية. لا يُكتب قبل ذلك.

`مطابقة` = اختبار `same_as_the_first`، يشغّل 240 شغلة ويقارنها بسلوك مسجل. أُعيد التسجيل في 27 ديسمبر 2026 بعد تغييرات مقصودة (القرار 49).

## من الفكرة إلى النتيجة
| الميزة | المحرك | النافذة | الدليل |
|---|---|---|---|
| مشروع جديد واختيار مجلد ومنع مجلدات النظام | Tested | Implemented | مطابقة، `the_same_answers` |
| أسئلة قبل التنفيذ، والصمت يعني اقتراحهم | Tested | Implemented | مطابقة |
| النقاش والاعتراض والحسم | Tested | Verified | مطابقة، `try.py work` |
| الخطة والموافقة عليها وتوزيع المهام وتغيير المنفّذ | Tested | Verified | مطابقة، `try.py work` |
| التنفيذ والمراجعة، والقرار لك بعد 3 مرات رفض | Tested | Verified | مطابقة، `try.py work` |
| تجربة الصفحة في متصفح مخفي (جوال وكمبيوتر) | Tested | Verified | `sees_what_the_first_version_saw`، `try.py work` |
| تشغيل مشروع npm بإذنك | Tested | Implemented | `the_leave_to_run_a_project_ends…` (الإذن فقط، دون تشغيل) |
| التدقيق متطلباً متطلباً ومنع التسليم مع النقص | Tested | Verified | مطابقة، `try.py work` |
| استوديو التصاميم ومنافسة 3 اتجاهات | Tested | Verified | مطابقة، `try.py contest` ثم اعتماد الخطة |
| التعديل بالضغط على الصورة | Implemented | Verified | `a_place_is_framed_and_cut_out`، `try.py hand` (كانت لا تعمل مع صور JPG، وأُصلحت) |
| قبل وبعد لكل ملف | Tested | Verified | `a_change_is_shown_beside…`، `try.py talk` |

## الاستمرار والحصة
| الميزة | المحرك | النافذة | الدليل |
|---|---|---|---|
| إيقاف وإكمال من نفس النقطة | Tested | Verified | `he_stops_it_and_it_stays_stopped`، `try.py work` |
| الإكمال بعد إغلاق التطبيق دون تكرار | Tested | Verified | `a_project_closed_in_the_middle_goes_on…`، `try.py cut` ثم `after`: أُغلق بالقوة وأكمل دون تكرار |
| انتهاء الحصة: تسليم لزميل أو انتظار التجدد | Tested | Implemented | مطابقة |
| الحد المحجوز لك من الحصة | Tested | Verified | وقف عند 30% وأكمل وحده لما رُفع الحد |
| قراءة الحصص من البرامج نفسها | Tested | Tested | `what_is_left_is_read_and_remembered`، والنافذة بأرقام مصنوعة. لم تُقرأ حصة حقيقية بهذه النسخة |
| موعد بدء | Tested | Verified | `work_waits_for_its_time…`، `try.py talk` |
| «أنا رايح» والتسليم الكامل | Tested | Tested | مطابقة، «لا تنتظروني» بـ`try.py away`. التسليم الكامل بصلاحيته لم يُجرَّب من النافذة |
| ملخص عند الرجوع | Implemented | Verified | لا اختبار، والأصل كذلك، `try.py away` |

## المهارات والذاكرة
| الميزة | المحرك | النافذة | الدليل |
|---|---|---|---|
| اختيار المهارات للمهمة، وإصداراتها والرجوع لها | Tested | Implemented | مطابقة |
| لا شيء ينحفظ بلا موافقتك | Tested | Verified | `skills_are_made_as_before`، `try.py skill`، واقتراح الذاكرة بـ`try.py talk` |
| مهارة من ملف أو مجلد أو نص | Tested | Implemented | `what_is_brought_is_read_as_before` |
| بناء مهارة بالنقاش، وشات الجمع | Tested | Implemented | `skills_are_made_as_before` |
| المهارات الجاهزة (545 مجموعة) وإضافة مجموعة برابط | Tested | Tested | `shelf.rs`، `a_collection_from_its_link…`، `alone.sh`: 17446 مهارة تظهر وتُبحث من ملف البرنامج وحده. إضافة مجموعة برابط لم تُجرَّب من النافذة |
| فحص الأوامر الخفية في المهارات | Tested | لا شاشة | `the_same_lines_are_taken_out_of_guides` |
| الذاكرة العامة ولكل مشروع، ورفض الأسرار | Tested | Verified | `what_he_wants_remembered…`، `try.py talk` |
| الممنوعات والتلميحات | Tested | Tested | `what_he_wants_remembered…`، `try.py limit`، ومُنع الملف فعلاً أثناء التنفيذ. التلميحات لم تُجرَّب من النافذة |

## الأعضاء والمواقع
| الميزة | المحرك | النافذة | الدليل |
|---|---|---|---|
| تشغيل البرامج الثلاثة وقراءة ردودها | Tested | Implemented | `programs.rs` |
| التثبيت والتحديث وتسجيل الدخول | Implemented | Implemented | لا يُختبر حقيقياً بدون إذن |
| اختيار الموديل لكل عضو ولكل مشروع | Tested | Implemented | `what_he_wants_remembered…` (رفض غير المعروض) |
| العمل من الموقع بإضافة المتصفح | Tested | Implemented | `the_real_extension_finishes_a_project…` |
| العمل من نوافذ التطبيق المخفية | Tested | Implemented | `three_websites_in_the_apps_own_browsers…` |
| النقل باليد: نسخ ولصق وصورة منزّلة | Implemented | Verified | `try.py hand`: مشروع كامل بأعضاء يُنقل كلهم باليد، والحافظة الحقيقية يجرّبها صاحب المشروع |
| الصلاحية الكاملة، مقفلة حتى تفتحها | Tested | Implemented | `a_turn_is_read_only_unless_the_owner_opened_it` |
| حذف مفاتيح API من بيئة البرامج | Tested | لا شاشة | `programs.rs` |

## البيانات والنظام
| الميزة | المحرك | النافذة | الدليل |
|---|---|---|---|
| حفظ، ونسخة سليمة عند التلف | Tested | Implemented | `store.rs` |
| نقل بيانات النسخة السابقة | Tested | Verified | `the_old_data_comes_in_whole_and_once`، من شاشة البداية، بنسخة معزولة |
| حذف مشروع واسترجاعه | Tested | Verified | `a_project_he_removed_comes_back_whole…`، `try.py choices` |
| نسخة احتياطية بزر | Tested | Implemented | نفس الاختبار |
| نسخة واحدة تعمل، والإغلاق بطلب | Tested | Verified | `try-release.ps1` على الملفات النهائية |
| إشعارات، أيقونة بجانب الساعة | Implemented | Implemented | تحتاج عين صاحب المشروع |
| الكتابة بالصوت بالعربي (نافذة Edge صغيرة، مثل الأصل) | Implemented | Implemented | المايك الحقيقي لا يُفتح في الاختبارات، فيحتاج تجربة منك |
| العربية والإنجليزية بضغطة | — | Verified | `every_word_is_there_in_arabic`، `every_refusal_is_there_in_english`، بالعين، فاتح وداكن |
| المثبّت والإزالة والنسخة المحمولة | Verified | — | `try-release.ps1` على الملفات النهائية في مكان معزول |
