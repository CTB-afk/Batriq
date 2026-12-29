# جرد بطريق: من الزر إلى المحرك

ينكتب من الشيفرة عن طريق `scripts/inventory.py`. قراءة شكل، وليست تجربة: يدل على مكان كل شيء ولا يثبت أنه يعمل. الضغط الفعلي على الأزرار عمل `scripts/every.py` و`scripts/journeys.py`.

- أوامر لها زر ورد: 495
- أوامر لها زر وما لقينا ردها بهذه القراءة: 10 (apart-stay، go-line، go-span، mark، name، offer، people، text، tongue-off، tongue-on)
- ردود ما لقينا زرها بهذه القراءة: 246
- رسائل خطأ ثابتة: 67

## الأوامر

| الأمر | الأزرار | الرد | ما يناديه في المحرك |
|---|---|---|---|
| `acc-add` | «أضفه» home:747 | actions:2271 | add_account، kept، told |
| `acc-drop` | «نشيل هذا الحساب؟» home:728 | actions:2282 | drop_account، told |
| `acc-use` | «استعمله» home:722 | actions:2278 | use_account، told |
| `accept` | council:628 | actions:1794 | task |
| `accept-all` | «تعتمد كل المهارات؟» skills:1732 | actions:1438 | accept_all، t |
| `add` | «أضف الملاحظة» studio:259 | studio:1251 | note_now |
| `after-pick` | board:134 | actions:350 | kept |
| `again` | «شات جديد لنفس المشروع» frame:150، «شات جديد لنفس المشروع» board:418 | actions:2177، studio:1216 | told، again، open_room، on_stage |
| `aide` | «اسأله من جديد» aide:68، «خذ هذا الحل» aide:91، «شغّله أو اختبره» aide:159، «جرّبه ثاني» aide:170 و4 غيرها | actions:161، aide:1068، mod:1462 | open_aide، aide_typed |
| `aide-again` | aide:742، aide:1189 | aide:1197 | w، get، code_again، open_aide، to_string |
| `aide-at` | aide:990 | aide:1179 | open |
| `aide-by` | aide:1103 | aide:1113 | wm، open_aide |
| `aide-mode` | aide:1085 | aide:1095 | wm، open_aide |
| `aide-next-by` | aide:931 | aide:1243 | next_link، drop_next، take |
| `aide-part` | aide:725، aide:758 | aide:1221 | see_part، take_part، refuse_part، back_part |
| `aide-quick` | aide:1019 | aide:1139 | chosen، t، faults_of، w، wm |
| `aide-send` | code:519 | aide:1073 | w، send، draft، code |
| `aide-tongue` | aide:1163 | aide:1168 | t، w، wm، send |
| `all-back` | «رجّعهم مثل ما كانوا» away:318 | actions:2326 | — |
| `all-leave` | «خلّهم موقوفين» away:319 | actions:2330 | — |
| `answer` | «اعتمد إجاباتي» council:566 | actions:1749 | get، kept، task |
| `answer-theirs` | «اعتمد اقتراحاتهم» council:567 | actions:1772 | task |
| `apart-of` | «خطته في النافذة الثانية» frame:374 | actions:488 | stay_with، apart |
| `archive` | «أرشفه» frame:375، «رجّعه» board:329، «أرشفه» board:391 | actions:2092 | told، archive |
| `area` | skills:352 | actions:401 | kept |
| `arrange` | «رتّبها» board:206، «احفظها قالباً» board:225، board:665، «احفظها قالباً» plan:659 | actions:345 | kept |
| `ask-about` | «اسأل {n} عن هذا» talk:20 | actions:1964 | write_box |
| `ask-shown` | home:266 | actions:374 | — |
| `assets-in` | «أضف صوراً…» studio:376 | studio:1460 | perform، choose_many، told، bring_assets، t |
| `assign` | plan:248 | actions:1799 | get، ctx، task |
| `back` | «رجّع القديم» aide:123، «أعد النظر» aide:126، «ارجع لها» studio:546 | aide:1228، net:751 | back_part |
| `back-good` | «ترجع للنسخة السابقة؟» council:382 | actions:1992 | told، back |
| `back-seen` | «أخفِ الملخص» council:869 | actions:521 | — |
| `beside` | app:126 | actions:484، side:1563 | apart، code، wm |
| `better` | «حسّنه» frame:122 | actions:2164 | better |
| `box-drop` | «احذف الصندوق» studio:641 | studio:1545 | on_stage، on_board |
| `box-new` | «أضف صندوقاً» studio:645 | studio:1520 | stage، on_board، kept، on_stage |
| `box-text` | «اكتبه» studio:640 | studio:1510 | kept، stage، on_board |
| `bring-files` | «اختر ملفاً» skills:813 | actions:1402 | bring_files |
| `bring-folder` | «اختر مجلداً» skills:814 | actions:1403 | bring_files |
| `bring-text` | «اقرؤوها ورتبوها» skills:827 | actions:1404 | kept، t، told |
| `build` | «ابدؤوا النقاش» skills:873 | actions:1418 | kept، told |
| `by-hand` | «أنقله بنفسي» council:710 | actions:518 | — |
| `came` | «شوف الخطة» away:284، «شوف النتيجة» away:285، «افتحه» away:286، «في المحادثة» drive:644 | actions:529 | open_room، show_plan |
| `cancel` | «ألغِ الباقي» council:355، «تلغي الباقي؟» council:357 | actions:1722 | — |
| `cap` | usage:251 | actions:2460 | get، told، set_room_budget، set_budget |
| `carry` | council:768 | actions:2209 | carry |
| `carry-ask` | «خلّ {n} يكتبه» chats:40 | actions:2163 | carry_ask |
| `carry-go` | «افتح المحادثة الجديدة» chats:37 | actions:2162 | carry_go |
| `carry-open` | «كمّل في محادثة جديدة بنفس السياق» frame:151، «افتح به محادثة جديدة» talk:340 | talks:265 | carry_open |
| `chat-drop` | «تحذف هذا الشات؟» skills:1817 | actions:1446 | skill |
| `chat-file` | «نزّل كل البيانات» skills:1752 | actions:1450 | save_as |
| `choose` | «اختر هذا» insight:250 | actions:1795، mod:1460 | task، choose_typed |
| `choose-shut` | code:763، code:769 | side:1812 | take |
| `choose-take` | code:769 | side:1826 | choose_take |
| `choose-this` | code:779 | side:1827 | choose_take |
| `clash` | «شوفه واحسمه» history:291 | actions:1618 | told، look_again، kept |
| `clash-end` | «خلّ الموجود كاملاً» history:292، «اعتمد الدمج» history:355، «خلّ الموجود كاملاً» history:356، history:370 | actions:1624 | clash_parts، kept، told، settle_clash |
| `clean-old` | «نظّف القديم» history:462 | actions:1709 | told، clear_old |
| `clear` | «أظهر كل شيء» net:579 | net:736 | — |
| `close-lost` | mod:685، show:194، show:222 | mod:1561 | let_go |
| `close-others` | tongue:731 | mod:1569 | w، let_go |
| `close-saved` | mod:684 | mod:1554 | save، let_go |
| `close-tab` | tongue:730، code:353 | mod:1553 | close_tab |
| `code` | mod:1678، show:502، frame:616، «كوده» studio:264 | actions:157، frame:412، frame:443 | stage، written_in، with_app، t |
| `commit` | code:708، code:709 | side:1705 | commit |
| `compare` | side:259، side:426، tongue:737، «قبل وبعد» insight:98 و1 غيرها | actions:1560، mod:1617 | compare |
| `copy` | md:379، «انسخه» health:199، «انسخ العنوان» home:401، «انسخه» home:861 و5 غيرها | actions:1509، mod:1626، mod:1716 | copied، edit |
| `copy-back` | actions:1668 | actions:1670 | told، go_back_to |
| `copy-back-ask` | «ارجع لها…» history:427 | actions:1660 | ask_first، t |
| `copy-data` | «احفظ نسخة» home:971، «احفظ نسخة» home:1717 | actions:1558 | copy_data |
| `copy-now` | «سوّ نسخة الآن» history:435 | actions:1645 | told، copy_now |
| `copy-path` | side:265، tongue:740 | side:1607 | copy، w |
| `copy-picture` | «انسخ الصورة المرفقة» council:813 | actions:1513 | find، to_string |
| `copy-text` | low:325، side:455، side:596 | side:1608 | copy |
| `copy-try` | «جرّب الاستعادة» history:426 | actions:1649 | try_copy، as_ref، told |
| `cr-drop` | «احذف الفريق» staff:408 | actions:1900 | drop_crew |
| `cr-edit` | «عدّله» staff:164 | actions:224 | staff، kept |
| `cr-new` | «فريق جديد» staff:178 | actions:224 | staff، kept |
| `cr-save` | «احفظه» staff:406 | actions:1890 | kept، staff، told، keep_crew |
| `cr-use` | «جيبهم» staff:440 | actions:1905 | told، use_crew |
| `credits` | «افتحها» home:1774 | actions:1556 | resource |
| `data-folder` | «افتح المجلد» home:1703 | actions:1531 | data |
| `dev` | «ألغِ السماح» result:60، «اسمح به» result:62، «اسمح بتشغيله وقت التجربة» result:632، studio:659 | actions:2012 | told، allow_dev |
| `drafts` | «المسودات والنسخ السابقة» result:683 | actions:1526 | told، records_of |
| `draw` | project:157 | actions:154 | — |
| `drive-again` | «سلّمهم شيئاً ثانياً» drive:857 | drive:62 | settled_look |
| `drive-allow` | «تسمح بتشغيل البرامج اللي كتبوها؟» drive:817 | drive:144 | get، task |
| `drive-diff` | «وش تغيّر» drive:734 | drive:172 | show_plan |
| `drive-drop` | «احذفه» drive:343 | drive:106 | drop_preset |
| `drive-edit` | «غيّر اختياراتك» drive:676، «غيّر اختياراتك» drive:858 | drive:126 | get، kept |
| `drive-files` | «الملفات» drive:733 | drive:172 | show_plan |
| `drive-give` | «20 طلباً زيادة» drive:684، «30 دقيقة زيادة» drive:687، «5 دولار زيادة» drive:690، «كمّلوا الناقص» drive:787 | drive:156 | task |
| `drive-keep` | «احفظه» drive:353 | drive:85 | orders، kept، told، keep_preset، driving |
| `drive-name` | «إلغاء» drive:353، «احفظ الاختيارات» drive:449 | drive:84 | driving |
| `drive-new` | «سلّمهم المشروع» frame:320 | drive:47 | kept |
| `drive-new-go` | «سلّمهم» drive:447 | drive:107 | kept، t، orders، begin_with، handed |
| `drive-offer` | «اطلبه» drive:964 | drive:165 | get، write_box |
| `drive-open` | «سلّمهم المشروع» frame:155 | drive:55 | get، settled_look |
| `drive-own` | «اعتمد جوابي» drive:534 | drive:151 | task، kept |
| `drive-pick` | drive:527 | drive:150 | task |
| `drive-same` | «إلغاء» drive:494 | drive:135 | driving |
| `drive-set` | «اعتمدها» drive:493 | drive:136 | driving، kept، task |
| `drive-sw` | drive:316 | drive:78 | driving |
| `drive-use` | «استخدمه» drive:342 | drive:96 | presets، kept، driving |
| `drive-vouch` | drive:618 | drive:160 | task |
| `drive-walk` | «جرّبوا القائمة من جديد» drive:811 | drive:161 | told، walk_now |
| `drop-look` | «احذفها» studio:529، «نحذف هذي النسخة؟» studio:529 | studio:1352 | drop_look، on_stage، told |
| `duplicate` | «نسخة للتجربة» board:376، «تنسخ المشروع للتجربة؟» board:378 | actions:2106 | told، duplicate، open_room |
| `edit` | «عدّل الطلب» council:484، «عدّل الطلب» plan:634، «عدّل الطلب» plan:656، «عدّل الطلب» plan:678 | actions:502، actions:1729، aide:1226 | get، task، kept، take_part |
| `edit-off` | «إلغاء» plan:443 | actions:506 | kept |
| `erase-all` | «احذف كل شيء واقفل» home:981 | actions:2382 | kept، refuse، t، data، quit |
| `example` | frame:319 | actions:588 | t، typed، put_idea |
| `ext-folder` | «افتح مجلد الإضافة» home:401 | actions:1532 | data |
| `figma-frame` | «الإطار كمرجع للشكل» studio:406 | studio:1440 | perform، kept، model_of، told |
| `figma-hues` | «ألوانه» studio:405 | studio:1433 | perform، kept، bring_colours، told |
| `file` | «افتح الملف» net:777، «افتحه في المحرر» net:1030 | net:834 | with_app |
| `files-of` | «افتحها» home:1740 | actions:305 | kept، show_plan |
| `find-back` | code:483 | mod:1641 | go_hit |
| `find-case` | code:480، code:699 | mod:1645، mod:1648 | seek_again، look_again |
| `find-next` | code:484 | mod:1640 | go_hit |
| `find-pattern` | code:482، code:701 | mod:1645 | seek_again، look_again |
| `find-put` | code:490، code:491 | mod:1643 | put |
| `find-put-all` | code:492 | mod:1644 | put |
| `find-shut` | code:479، code:485، code:490 | mod:1642 | shut_find |
| `find-word` | code:481، code:700 | mod:1645، mod:1649 | seek_again، look_again |
| `first-done` | «ابدأ» home:1016 | actions:2300 | — |
| `fit` | «اعرض الكل» net:1013 | net:822 | — |
| `fix` | «حوّلها ملاحظة» studio:471 | aide:105، studio:1492 | fix_note، on_stage |
| `fix-all` | «حوّلها كلها ملاحظات» studio:92 | studio:1496 | stage، fix_note، on_stage |
| `flip` | chats:59، staff:317، staff:332، staff:400 و2 غيرها | actions:217 | kept |
| `fold` | «باقي {n}» board:438، «اكتب جوابك» drive:529، rows:304 | actions:383، mod:1626، mod:1718 | kept، edit، contains |
| `folder` | «افتح مجلد المشروع» frame:149، «حطها في المجلد» drive:757، «افتح المجلد» result:532، «افتح المجلد» result:679 | actions:1524، side:1567 | told، folder_of، wm، follow_folder |
| `folder-of` | «افتح مجلده» frame:373 | actions:1525 | told، folder_of |
| `folder-off` | «بدون مجلد» home:251 | actions:555 | — |
| `forget` | «تمسح سجل الحركة؟» net:630، talk:62 | actions:2054، net:843 | told، forget، perform، forget_moves |
| `fork` | «محادثة جديدة من هنا» talk:33 | actions:2160 | fork |
| `fork-edit` | «عدّله وأعد إرساله» talk:39 | actions:2161 | fork |
| `form-off` | skills:396 | actions:564 | kept |
| `found-open` | «افتحه» recall:76 | actions:2570 | open_room، open |
| `frame` | side:517 | side:1784 | wm، w، open |
| `frame-begin` | «ابدأ منه» board:344 | actions:366 | kept، at_once |
| `frame-drop` | «احذف القالب» board:346، «تحذف هذا القالب؟» board:348 | actions:2158 | drop_frame |
| `frame-keep` | «احفظه» board:630 | actions:2147 | kept، told، keep_frame |
| `frame-use` | board:107 | actions:357 | kept، write_box |
| `full` | «اسحب الصلاحية» home:1630، «اقرأ ما تعنيه» home:1642، «صلاحية كاملة على جهازك» home:1642 | actions:2332 | set_full |
| `gather` | skills:1649 | actions:1428 | kept، told |
| `gather-on` | «كمّلوا الناقص» skills:1749 | actions:1428 | kept، told |
| `git-back` | side:408 | side:1704 | git_back |
| `git-ready` | side:411 | side:1687 | w، by_git |
| `git-unready` | side:402 | side:1687 | w، by_git |
| `give` | council:643، map:378، «سلّمها لـ{name}» net:1049، «أعطها {n}» plan:240 | actions:1830 | task |
| `give-all` | map:406 | actions:1809 | get، task |
| `go` | frame:627، frame:722، «افتحها» home:1663، mod:279 و2 غيرها | actions:156 | — |
| `grant-back` | «اسحبه» rights:108 | actions:2511 | told، take_back |
| `hand` | «خلّ {o} يسويها» council:794 | actions:1931 | hand |
| `hand-over` | «أوافق على الصلاحية، استلموا» council:1188 | actions:1986 | kept، told، set_auto |
| `hand-step` | «خلّ {n} يسويها» council:481 | actions:1789 | task |
| `health` | «شوفها» home:1770 | actions:1679 | health، data |
| `health-clean` | «نظّفها» health:142 | actions:1691 | clean، to_string، go |
| `health-report` | «شوف التقرير» health:154 | actions:1698 | ctx |
| `hide` | net:606، net:1014 | actions:2490، net:742 | set_hide |
| `hint` | «احفظه» result:303، «لا» result:304 | actions:2048 | told، hint |
| `his-browser` | «افتح متصفحي» council:704 | actions:2208 | told، open_his_browser |
| `hours` | council:1178 | actions:399 | kept |
| `hub-bring` | «أضف من ملف…» hub:764 | tools:174 | choose، read_pack_file |
| `hub-drop` | «أزلها» hub:505 | tools:278 | drop_source |
| `hub-file` | «اختر الملف…» hub:237 | tools:174 | choose، read_pack_file |
| `hub-folder` | «مجلد أسويه الآن…» hub:238 | tools:180 | choose_folder، told، look_at_it |
| `hub-give` | hub:333 | tools:194 | — |
| `hub-here` | hub:937 | tools:284 | told، set_tools_here |
| `hub-keyed` | «وصّله واحفظه» hub:560 | tools:241 | paint، kept، keep_keyed |
| `hub-look` | «شوفها» hub:219 | tools:170 | look_at_it، t |
| `hub-need` | «أعطها الإذن» hub:406، hub:425 | tools:267 | told، set_need |
| `hub-on` | hub:411 | tools:266 | told، set_source |
| `hub-out` | hub:901 | tools:467 | kept |
| `hub-pasted` | «اقرأها» hub:243 | tools:186 | kept، look_at_it، t، is_ok |
| `hub-ready` | «شغّله» hub:198 | tools:260 | told، add_ready |
| `hub-rule` | hub:445 | tools:272 | told، set_tool |
| `hub-save` | «احفظ الملف ({n})…» hub:913 | tools:471 | kept، told، pack_of، t، save_as |
| `hub-try` | «جرّبها معزولة» hub:338 | tools:202 | try_addon |
| `hub-version` | «ارجع لها» hub:455 | tools:273 | told، use_release |
| `hue-set` | «غيّره في كل مكان» studio:312 | studio:1400 | kept، stage، done، paint_colours |
| `import-old` | «استورد مشاريعي من النسخة السابقة» home:1032، «جيبها» home:1729 | actions:1559 | bring_old |
| `in-room` | home:694 | actions:2074 | get، told، set_team |
| `index-use` | «أوقفه» recall:303، «شغّله» recall:313 | actions:2569 | told، use_index |
| `keep` | «احفظ الوضع الحالي» studio:94 | studio:1283 | paint، perform، send_notes، send_plan، send_model |
| `keep-add` | «امنعه» recall:280، «احجبها» recall:282 | actions:2558 | kept، keep_place، keep_word، told |
| `keep-drop` | «ارفعه» recall:273، «ارفعه» recall:277 | actions:2558 | kept، keep_place، keep_word، told |
| `key` | frame:611، app:304 | actions:465 | with_app |
| `key-back` | «رجّعه إلى {to}» home:1325 | actions:474 | dressed |
| `key-change` | «غيّره» home:1322 | actions:469 | — |
| `key-none` | «ألغِ الاختصار» home:1328 | actions:474 | dressed |
| `key-take` | main:257 | actions:473 | take_key |
| `kind` | away:33 | actions:548، net:729، studio:1502 | kept، on_stage، on_board |
| `knot` | «أول تسليم لعضو ثاني» net:619، «روح للحظتها» net:779 | net:799 | — |
| `language` | frame:654 | actions:628 | set_language |
| `later` | «كمّلوا بدون رأيه» council:787 | actions:1930 | later |
| `learn` | «جرّبها» news:191 | actions:449، frame:479، frame:505 | — |
| `leave` | «أنا رايح، كمّلوا بدوني» council:926 | actions:398 | — |
| `licences` | «افتحها» home:1780 | actions:1557 | resource |
| `like` | staff:776 | actions:1843 | task |
| `limit-add` | «امنعه» plan:363 | actions:2055 | told، limit، kept |
| `limit-drop` | plan:355 | actions:2067 | told، drop_limit |
| `lm-add` | models:354 | actions:2403 | written_link، told، keep_link، kept، link |
| `lm-ask` | «اتصل واعرض نماذجه» models:315 | actions:2392 | written_link، offered، kept |
| `lm-drop` | «شيله» models:95، «تشيل هذا النموذج؟» models:97 | actions:2429 | drop_link |
| `lm-edit` | «عدّله» models:93 | actions:250 | link، adding |
| `lm-light` | «خله للمهام الخفيفة» usage:362 | actions:2449 | told، set_seat، set_light |
| `lm-new` | «أضف نموذجاً» models:127 | actions:250 | link، adding |
| `lm-reach` | actions:301 | actions:280، actions:2481 | ask_first، told، set_reach |
| `lm-seat` | models:192 | actions:2449 | told، set_seat، set_light |
| `lm-stand` | «شيله من البدلاء» models:161، «خله الأول» models:163، «خله بديلاً» models:168 | actions:2439 | told، set_standby |
| `lm-try` | «جرّبه» models:92 | actions:2421 | try_link، link |
| `lock-now` | «اقفله الآن» home:921 | actions:216 | lock_now |
| `lock-off` | «ألغِه» home:927 | actions:2370 | kept، refuse، t |
| `lock-on` | «شغّله» home:941 | actions:2357 | kept، refuse، t |
| `log-of` | «افتحه» rights:185 | actions:191 | kept، show_plan |
| `login` | «سجّل دخولك في {n}» home:459 | actions:2254 | told، sign_in |
| `lone` | net:781، net:1057 | net:762 | — |
| `look` | frame:643، frame:729، code:695، code:696 | actions:609، mod:1458، side:1647 | dressed، look_typed، look |
| `look-at` | «شف صورها» studio:521 | studio:1322 | on_stage، load_kept |
| `look-fold` | side:314 | side:1648 | wm |
| `look-in` | frame:765 | actions:603 | kept |
| `look-out` | side:312، side:331 | side:1655 | wm |
| `look-put` | code:704 | side:1664 | w، t، lines، files، sure |
| `looks-ok` | «مقصود» lab:233 | actions:2038 | told، meant |
| `low` | code:608، code:660 | low:663 | code، wm، take، open_low، take_low |
| `low-part` | code:641 | low:674 | wm، open_low، take_low |
| `map` | «خريطة العمل» frame:153، frame:621، «خريطتها» map:230، «خريطة مهمة وحدة» net:628 و2 غيرها | actions:232، frame:412، frame:474 | — |
| `map-play` | «وقّف» map:261، «أعد عرضها» map:263 | actions:1808 | play |
| `map-to` | «اللي قبل» map:266، «اللي بعد» map:270، «اعرضها» map:454 | actions:236 | kept |
| `mark-of` | skills:429 | actions:406 | kept، ctx |
| `mark-send` | «أرسل التعديل» result:656 | actions:2068 | send_mark |
| `mate` | pages:159 | actions:569 | ctx، t |
| `mcp-again` | «حاول مرة ثانية» hub:390، «حدّث قائمة أدواته» hub:484 | tools:395 | renew_server، told |
| `mcp-edit` | «عدّله» hub:485 | tools:299 | source، begin_server |
| `mcp-keep` | «وصّله واحفظه» hub:693 | tools:343 | written_server، paint، try_server، map_err، keep_server |
| `mcp-key` | «قيمة سرية يحتاجها» hub:650 | tools:338 | — |
| `mcp-new` | «وصّل خادم MCP…» hub:165، «وصّله» hub:203، «ابدأ» hub:573 | tools:290 | begin_server |
| `mcp-sign` | «سجّل دخولك» hub:619 | tools:309 | kept، t، map، paint، take_seat |
| `mcp-sign-out` | «انسَ الدخول» hub:609 | tools:333 | leave_seat |
| `mcp-sign-stop` | «أوقف» hub:604 | tools:332 | stop_signing |
| `mcp-test` | «اختبر الاتصال» hub:694 | tools:343 | written_server، paint، try_server، map_err، keep_server |
| `meet-open` | «اعقد اجتماعاً» frame:154، «افتحه» staff:487 | actions:240 | get، kept |
| `meet-pick` | «هذه الأفضل» staff:751، «ادمجوها في وحدة» staff:757 | actions:1834 | task |
| `meet-show` | «اكشف الأسماء» staff:759 | actions:1842 | task |
| `mode` | «حوّل {n} لبرنامجه» council:711، «خلّ {n} يرد وحده، عبر برنامجه الرسمي» council:824، «حوّله لبرنامجه، ويشتغل وحده» home:602، «استخدم الموقع بدل البرنامج» home:676 | actions:2258، net:724 | set_mode |
| `model` | home:631 | actions:2266، studio:512، studio:884 | ctx، told، set_model |
| `model-ask` | «خلّوا الصفحة مثله» studio:97 | studio:1283، studio:1296 | paint، perform، send_notes، send_plan، send_model |
| `model-asset` | «اجعلها المرجع» studio:371 | studio:1380 | folder_of، perform، take_model |
| `model-drop` | «شله» studio:596 | studio:1388 | on_stage، told، drop_reference |
| `model-file` | «صورة ثانية…» studio:595، «اختر صورة…» studio:607 | studio:1371 | perform، choose، take_model |
| `model-race` | «ثلاثة بدائل أختار منها» studio:98 | studio:1283، studio:1297 | paint، perform، send_notes، send_plan، send_model |
| `moment` | «أول اختبار ما نجح» net:623 | net:810 | — |
| `near` | «حل التعثر» net:1099، net:719 | net:681، net:746 | tell |
| `net` | net:265، net:667، net:703، app:171 و23 غيرها | actions:159، frame:412، frame:456 | on_net |
| `net-skill` | «اطلب غيرها» net:912 | actions:1958 | kept، write_box |
| `net-to` | «وجّهه» net:837، «وجّهه» net:1022 | actions:1947 | ctx، kept، write_box |
| `new-file` | side:262 | side:1585 | rel، rsplit_once، t، write_one |
| `new-folder` | side:263 | side:1585 | rel، rsplit_once، t، write_one |
| `new-name` | side:264 | side:1599 | write_one، t |
| `news-clear` | «امسح القائمة» news:102 | actions:448 | — |
| `no` | «ارفض» aide:117، «ارفض» aide:120، «ارفض» hub:975، «ارفض» rights:236 | aide:733، aide:1227 | t، refuse_part |
| `note-add` | «أضف» home:1197 | actions:2519 | told، remember، kept |
| `note-again` | «أضفها من جديد» studio:157 | studio:1264 | on_board |
| `note-both` | «الاثنتان صحيحتان» recall:52 | actions:2534 | told، both_right |
| `note-drop` | «احذف» home:1185، «تحذف هذه الملاحظة؟» home:1187، «شلها من هنا» studio:158، «احذفها» studio:226 | actions:2574، studio:1252 | told، drop_note، on_board |
| `note-edit` | «عدّل» home:1183 | actions:510 | — |
| `note-keep` | «خلّ هذي» recall:50 | actions:2535 | told، drop_note |
| `note-off` | «إلغاء» home:1172 | actions:511 | — |
| `note-save` | «احفظ» home:1171 | actions:2525 | kept، told، edit_note |
| `note-show` | «أظهرها في الصفحة» studio:225 | studio:1269 | easel، on_stage |
| `note-sure` | «ما زالت صحيحة» home:1181 | actions:2533 | told، still_right |
| `notes-bring` | «أضفها» recall:173 | actions:2553 | told، bring_notes |
| `notes-clean` | «نظّف المنتهية» studio:170 | studio:1253 | easel، note_state، on_board |
| `notes-in` | «استورد ذاكرة…» recall:249 | actions:2545 | choose، t |
| `notes-off` | «أغلق» recall:142، «إلغاء» recall:175 | actions:512 | — |
| `notes-out` | «احفظ الذاكرة في ملف…» recall:247 | actions:2539 | notes_paper، save_as |
| `now` | «ارجع للصفحة الحية» studio:115، «ارجع للصفحة الحية» studio:509، «أنه المقارنة» studio:581 | studio:1330 | on_stage |
| `off` | «أطفئ الشبكة» net:637، «تطفي الشبكة؟» net:637 | net:850 | dressed |
| `offer-edit` | skills:1128 | actions:1379، actions:1381 | form، draft_of، skill، clean_form |
| `offer-into` | «بدّلها بالجديدة» skills:1179 | actions:1379 | form، draft_of، skill، clean_form |
| `offer-join` | skills:1153 | actions:1379، actions:1382 | form، draft_of، skill، clean_form |
| `offer-more` | «ناقشوها أكثر» skills:1269 | actions:1393 | told |
| `offer-no` | «أبقِ الموجودة» skills:1178، «ارفض» skills:1271 | actions:1351 | skill |
| `offer-yes` | «أبقِ الاثنتين» skills:1180، «اعتمدها» skills:1265 | actions:1379 | form، draft_of، skill، clean_form |
| `open` | aide:745، side:1270، «شوف آخر نسخة» council:609، «صورته» drive:610 و11 غيرها | actions:1500، mod:1544، net:745 | open |
| `open-at` | side:327، side:571 | mod:1545 | open |
| `open-beside` | side:250 | side:1577 | w، split، go_place، open |
| `opt` | home:283 | actions:496 | — |
| `out-folder` | «افتح المجلد» chats:111 | actions:2167 | — |
| `out-go` | «صدّر» chats:74 | actions:2166 | export |
| `out-open` | «صدّر المحادثة» frame:152 | talks:267 | — |
| `out-pdf` | «افتح PDF» chats:113 | actions:2167 | — |
| `outside` | side:254، side:1358، tongue:739 | side:1614 | rel، w، open_outside |
| `pack-drop` | «تحذف هذه المجموعة؟» skills:1464 | actions:1350 | skill |
| `pack-set` | skills:1457 | actions:1349 | skill |
| `paint-here` | «أنشئها على جهازي» council:780، «أنشئها على جهازي» council:810 | actions:2246 | set_paint |
| `panel` | «أظهر اللوحة» net:626 | net:761 | — |
| `part` | app:240، code:746 | actions:181، side:1558، studio:1177 | kept، part، there، on_stage |
| `part-drop` | «شله من المكتبة» studio:343، «نشيله من مكتبتك؟» studio:345 | studio:1483 | drop_keepsake |
| `part-keep` | «احفظه في مكتبتي» studio:265، «احفظه في مكتبتي» studio:330 | studio:1471 | kept، perform، keep_component |
| `part-of` | frame:690 | actions:186 | show_plan |
| `part-use` | «أضفه» studio:277 | studio:1476 | keepsakes، note_now، on_stage |
| `pass-on` | council:636 | actions:1779 | get، task، kept |
| `past-forget` | «حذفا» skills:1345، «تحذف هذه الخبرة؟» skills:1347 | actions:1347 | skill |
| `past-set` | skills:1343 | actions:1346 | skill |
| `paste` | «ألصق الصورة» council:807، council:777 | actions:2210، mod:1626 | waiting، t، give_picture، paste_text، edit |
| `phone-code` | «اربط جوالاً» phone:131 | phone:62 | kept، told، new_phone_code |
| `phone-no` | «لا» phone:66 | phone:85 | told، answer_phone |
| `phone-off` | «اقفله» phone:80 | phone:58 | set_phone، close_phone |
| `phone-out` | «ألغِ وصوله» phone:146 | phone:88 | put_phone_out |
| `phone-pick` | phone:64 | phone:67 | kept، id |
| `phone-right` | phone:170 | phone:92 | told |
| `phone-uncode` | «ألغِ» phone:128 | phone:66 | drop_phone_code |
| `phone-yes` | «اقبله» phone:66 | phone:79 | kept، told، answer_phone |
| `pick` | council:558، «أظهره» studio:329 | actions:436، studio:1233 | kept، on_stage |
| `pick-image` | «اختر ملف الصورة» council:804 | actions:2236 | choose، picture_file، give_picture |
| `pin` | «ألغِ التثبيت» frame:369، «ثبّته فوق» frame:371 | actions:311 | — |
| `pin-msg` | «ألغِ التثبيت» talk:370، talk:32 | actions:2159 | told، pin |
| `place` | home:589 | actions:2263 | set_mode |
| `place-done` | «تم» board:636 | actions:2139 | kept، told، place_task |
| `place-rank` | «قدّمها على غيرها» board:209، «رجّعها مثل غيرها» board:214 | actions:2124، actions:2127 | told، place_task |
| `plan-clear` | «امسح المخطط» studio:669، «نمسح المخطط كله؟» studio:671 | studio:1549 | on_board، on_stage |
| `plan-race` | «ثلاثة بدائل أختار منها» studio:103 | studio:1283، studio:1295 | paint، perform، send_notes، send_plan، send_model |
| `plan-send` | «ابنوا عليه» studio:102 | studio:1283، studio:1294 | paint، perform، send_notes، send_plan، send_model |
| `point` | «شوف وش يصير لو رجعت» drive:845، «افتح» history:99 | actions:1572 | effect_of |
| `point-back` | «ارجع لها كلها» history:175، «ارجع له» history:187 | actions:1576 | told، go_to_point |
| `point-branch` | «ابدأ منها مشروعاً ثانياً» history:177 | actions:1586 | told، branch، open_room |
| `point-drop` | «احذف هذه النقطة» history:193 | actions:1601 | told، drop_point |
| `point-new` | «احفظ نقطة الآن» history:61 | actions:1561 | kept |
| `point-save` | «احفظها» history:209 | actions:1565 | kept، told، name_point |
| `point-with` | «إلغاء» history:70، «قارنها بنقطة ثانية» history:178 | actions:1596 | — |
| `points` | «قارن بها» history:96 | actions:1600 | compare_points |
| `preview` | «افتح النسخة الأولى» council:453، «جرّبه» drive:731، «شاهد المشروع» insight:95، studio:1605 | actions:1523 | told، page_path |
| `probe` | home:423 | actions:2253 | told، ask_site |
| `prompt-drop` | chats:180 | talks:270 | — |
| `prompt-keep` | «احفظه في طلباتي» talk:40 | talks:275 | get، prompt_open |
| `prompt-open` | «أضف طلباً» chats:164، «أضف طلباً» chats:168، «عدّله» chats:173 | talks:268 | prompt_open |
| `prompt-save` | «احفظه» chats:207 | talks:269 | prompt_save |
| `prompt-use` | «استخدمه» chats:171 | talks:281 | write_box |
| `put-term` | low:323 | low:763 | put_in_term |
| `quality-keep` | «احفظ تقرير الجودة» lab:324 | actions:2039 | ctx، told، keep_paper |
| `read-aloud` | talk:49 | actions:2165 | read_aloud |
| `read-usage` | «أعد القراءة» home:664 | actions:2288 | read_usage |
| `refresh` | «حدّث الحصص والحالة» home:1141 | actions:2293 | refresh_status، read_usage |
| `remove-room` | «إزالة من بطريق» home:1206، «تشيل هذا المشروع من القائمة؟» home:1208 | actions:2186 | told، remove، kept |
| `rename` | «غيّر الاسم في القائمة» frame:148، «غيّر الاسم في القائمة» frame:367 | actions:312 | kept |
| `rename-off` | «ارجع للاسم المختصر» mod:342 | actions:324 | kept |
| `rename-save` | «احفظ الاسم» mod:341 | actions:316 | kept |
| `reply` | «أضف الرد» council:818 | actions:2230 | paste_text، kept |
| `reply-off` | project:247 | actions:155 | drop_reply |
| `reply-to` | «رد عليه» talk:14 | talks:264 | answer |
| `report-save` | «احفظه ملفاً» health:200 | actions:1703 | save_as |
| `reset` | «إعادة هذا القسم إلى الأصل» home:1373، «إعادة هذا القسم إلى الأصل؟» home:1375 | actions:621 | dressed، t |
| `restore` | «رجّعه» board:367 | actions:2201 | told، restore |
| `resume` | «ابدأها الآن» board:222، «ابدؤوا الآن» council:467 | actions:1719، actions:2119 | unknown |
| `retry` | «أعيدوا المحاولة» council:621، «أعد المحاولة مع {n}» council:658، «جرّبوها مرة ثانية» net:1045 | actions:1773، actions:1928 | task، kept، retry |
| `reveal` | show:192، side:266، tongue:741، «اعرضه في مجلده» mod:370 و1 غيرها | actions:1501، side:1609 | find، w، to_string |
| `review` | «راجعوا تصميمها» result:715، «راجعوا تصميمها فقط» talk:52 | actions:1968، aide:126 | get، write_box، t |
| `room` | «فتح آخر مشروع: {name}» frame:330، «افتحه» frame:366، frame:685، «افتحه» news:98 و10 غيرها | actions:172، frame:412، frame:438 | open_room |
| `rounds` | staff:460 | actions:1915 | get، told، set_rounds |
| `rule` | actions:213، rights:138، rights:175 | actions:198، actions:2504 | get، ask_first، t، told، set_rule |
| `run` | code:607 | low:768 | choose_run |
| `run-file` | low:432 | low:786 | run_named |
| `run-script` | low:439 | low:781 | w، run_named |
| `run-suite` | low:423 | low:769 | w، allow، what_runs |
| `save-copy` | «نزّله…» result:712 | actions:1502 | find، save_as |
| `screen` | code:655 | low:696 | wm، take_low |
| `seal-drop` | «احذفها…» home:879، «تحذف النسخ القديمة؟» home:881 | actions:2499 | told، drop_plain_copies |
| `send` | «نفّذوا {what}» studio:87 | studio:1283، studio:1292 | paint، perform، send_notes، send_plan، send_model |
| `send-race` | «ثلاثة بدائل أختار منها» studio:88 | studio:1283، studio:1293 | paint، perform، send_notes، send_plan، send_model |
| `sense-look` | «شف المتوفر عندك» models:232، «شف مرة ثانية» models:239 | actions:2430 | sensers |
| `sense-set` | «أوقفه» models:224، «استعمله» models:244 | actions:2434 | set_sense، told |
| `settings-in` | «افتح ملف إعدادات…» update:297 | update:316 | choose، t، kept |
| `settings-not` | «لا» update:291 | update:338 | kept |
| `settings-out` | «احفظها…» update:296 | update:310 | settings_out، save_as |
| `settings-reset` | «ترجّع كل الإعدادات لوضعها الأصلي؟» update:304 | update:360 | keep_settings_before، put_settings |
| `settings-take` | update:288 | update:330 | kept |
| `settings-undo` | «رجّع اللي قبلها» update:299 | update:351 | put_settings |
| `settings-use` | «طبّقها» update:291 | update:339 | kept، keep_settings_before، put_settings |
| `setup` | «تحديث البرنامج» home:662، «تحديث البرنامج» home:698، home:676 | actions:2287 | get_ready |
| `shelf-add` | «حدّثها» skills:1448، «اقرأها وافحصها» skills:1543 | actions:1475 | kept، told |
| `shelf-set` | skills:1603 | actions:1348 | skill |
| `ship-again` | «أعد المحاولة» ship:284 | ship:57 | told، before_ship، shipping، begin_ship |
| `ship-commit` | «جهّز Commit…» ship:371 | ship:138 | told، folder_of، kept_out، t، get |
| `ship-commit-no` | «مو الآن» ship:364 | ship:164 | shipping |
| `ship-commit-yes` | «احفظه على جهازي» ship:363 | ship:165 | told، folder_of، shipping، kept، t |
| `ship-docs` | «اطلبه» ship:214 | ship:110 | write_box، t |
| `ship-fine` | «هذا مو سر» ship:277 | ship:70 | shipping |
| `ship-folder` | «افتح المجلد» ship:320، «افتح المجلد» ship:399 | ship:118 | t، delivery، get، save_as |
| `ship-go` | «اسمح وابدأ» ship:233 | ship:54 | begin_ship |
| `ship-last` | «ارجع لآخر نتيجة» ship:236 | ship:53 | shipping |
| `ship-mend` | «خلّهم يصلحونه» ship:286 | ship:95 | write_box |
| `ship-open` | «جهّز للتسليم» frame:156، «جهّز للتسليم» drive:736، «جهّز للتسليم» result:430 | ship:46 | shipping |
| `ship-out` | «خلّ الملف برّا الحزمة» ship:275 | ship:70 | shipping |
| `ship-plan` | «شوف الخطة» ship:288، «جهّز إصداراً ثانياً» ship:391 | ship:52 | shipping |
| `ship-pull` | «مسودة Pull Request» ship:373 | ship:133 | kept |
| `ship-save` | «احفظ نسخة…» ship:321 | ship:118 | t، delivery، get، save_as |
| `ship-stop` | «أوقفه» ship:245 | ship:55 | told، stop_ship |
| `shut` | «إلغاء» board:550، «إغلاق» board:560، «إلغاء» chats:42، «إلغاء» chats:74 و21 غيرها | actions:382، aide:737، net:755 | t |
| `side` | project:161، project:161 | actions:177 | paint |
| `side-of` | «قارن» history:263، «حطها في الجهة الثانية» history:264 | actions:1614 | sides |
| `signed` | «أكملت التسجيل» home:452 | actions:2255 | told، signed_in |
| `simple` | frame:652، «أظهر كل شيء» plan:640 | actions:609، actions:614 | dressed |
| `since-off` | «أخفِ الملخص» away:230، «أخفِ الملخص» away:296 | actions:522 | — |
| `site` | «أكمل عبر موقعه» council:657 | actions:1927 | retry |
| `site-retry` | «كمّل» council:702 | actions:2207 | go_on |
| `size` | «أظهرها» studio:462 | actions:609، studio:1193 | dressed، on_stage، load_kept |
| `skill-back` | «ارجع له» skills:578 | actions:1342 | skill |
| `skill-clear` | «تمام» skills:643، «تمام، شيل هذا الإشعار» skills:1068 | actions:1397 | told |
| `skill-file` | «احفظها كملف» skills:587 | actions:1456 | save_as |
| `skill-halt` | «أوقفهم» skills:1060، «أوقفهم» skills:1652 | actions:1401 | told |
| `skill-lacks` | skills:395 | actions:424 | kept، t |
| `skill-remove` | «حذفا» skills:592، «تحذف هذه المهارة؟» skills:594 | actions:1344 | skill |
| `skill-restore` | «رجّعها» skills:723 | actions:1345 | skill |
| `skill-save` | skills:1886 | actions:1366 | skill، form، kept، clean_form |
| `skill-set` | skills:590 | actions:1343 | skill |
| `skill-start` | skills:323 | actions:418 | t، kept |
| `skip` | «كمّلوا بدون رده» council:659، «تخطَّه» council:790 | actions:1929 | skip |
| `solo` | «كمّلوا هذه المهمة فقط» council:1198 | actions:1724 | — |
| `space` | app:127، code:578، code:581 | actions:162، frame:608 | — |
| `split` | code:364 | mod:1618 | split، w |
| `st` | studio:638، studio:650، studio:1604، app:172 و7 غيرها | actions:158 | on_studio |
| `st-drop` | «احذفه» staff:135، «تحذف هذا الموظف؟» staff:137 | actions:1876 | drop_staff |
| `st-edit` | «عدّله» staff:134 | actions:218 | one_of، kept |
| `st-here` | staff:452 | actions:1909 | told، set_works_here |
| `st-new` | «موظف جديد» staff:101 | actions:218 | one_of، kept |
| `st-ready` | «أضفه» hub:750، «أضفه» staff:190 | actions:1881 | told، take_ready |
| `st-save` | «احفظه» staff:334 | actions:1870 | kept، told، keep_staff |
| `st-team` | «أضفه» hub:758، «أضفه» staff:175 | actions:1885 | told، take_team |
| `step` | «اعتمدها» studio:526، «رجّعها مسودة» studio:527 | studio:1331 | step_look، told |
| `stop` | «أوقف الرد» aide:230، «أوقفها» board:219، «أوقف» council:351، «أجّلها» council:461 و3 غيرها | actions:1718، actions:2118، frame:607 | — |
| `stop-all` | app:125، shell:257 | actions:2318 | stop_all |
| `stop-off` | side:569 | side:1777 | stop_at |
| `sure` | mod:283 | actions:384 | ask_first |
| `switch` | side:1714 | side:1726 | w، switch |
| `tab` | «قارن الإجابات» council:456، «راجع الخطة» council:460، «شوف الخطة» council:486، «شوف وش تحتاج الاختبارات» council:503 و11 غيرها | actions:173، aide:803، mod:1121 | show_plan، file، wrote، go_place، open |
| `tab-apart` | app:325 | actions:495 | — |
| `tab-menu` | code:344، code:365 | mod:1624 | menu_of_tab |
| `tags` | «وسومه» board:375 | actions:329 | kept |
| `tags-save` | «احفظ» board:550 | actions:2084 | kept، told، set_tags |
| `take` | history:346 | actions:1623 | kept |
| `take-away` | side:267، tongue:742 | side:1605 | take_away |
| `take-back` | «رجّع القرار لي» council:533 | actions:1982 | told، set_auto |
| `take-words` | «حطه في الصندوق» talk:337 | talks:266 | take_words |
| `talk` | «اكتب المهمة» net:478، «شوفها في الشات» net:1034 | net:839 | — |
| `task` | council:293، «كمّلوا» drive:643، «سلّموه بدونها» lab:147، «تستلم المشروع بدون اختباراته؟» lab:149 و6 غيرها | actions:1716 | get، task، kept، unknown |
| `task-of` | board:203 | actions:2116 | unknown، told |
| `term-open` | low:716 | low:722 | open_low، new_term، take_low |
| `tests` | «اسحب السماح» lab:164، «اسمح به» lab:189 | actions:2025، aide:114 | told، allow_tests |
| `tests-now` | «شغّلوا الاختبارات» lab:157 | actions:2037 | told، test_now |
| `to` | frame:140 | actions:440 | — |
| `to-hours` | «غيّر ساعات العمل» council:464 | actions:536 | — |
| `to-member` | council:324 | actions:167 | paint |
| `to-msg` | frame:752، «روح لها» talk:369، «ارجع لها» talk:389، talk:169 | talks:263 | to_message |
| `to-net` | «شوفها في الشبكة» talk:36 | actions:160 | show_in_net |
| `together` | «رجعت، انتظروني» council:924 | actions:1723 | — |
| `tokens-from` | «ألوانه» studio:393 | studio:1447 | looks_of، done، bring_colours |
| `tokens-in` | «من ملف…» studio:380 | studio:1419 | perform، choose، t، bring_colours |
| `tokens-leave` | «خلها» studio:293 | studio:1459 | on_stage |
| `tokens-out` | «اكتبها ملف Design Tokens» studio:379 | studio:1406 | stage، told، export_look، done، map |
| `tokens-take` | «استعملها» studio:292 | studio:1458 | done، paint_colours، stage |
| `tpl-drop` | «احذفه» hub:849، «تحذف هذا القالب؟» hub:851 | tools:428 | drop_template |
| `tpl-from` | «خذه» hub:782 | tools:403 | template_of |
| `tpl-go` | «في مشروع جديد» hub:835، «أضف الخطوات له» hub:839، «حطه في صندوق البداية» hub:843 | tools:434 | template، written_steps، typed، put_idea، t |
| `tpl-keep` | «احفظه» hub:830، «احفظ التعديل» hub:847 | tools:408 | template، written_steps، kept، told، keep_template |
| `try` | «جرّبوها مرة ثانية» lab:322 | actions:2024 | told، try_now |
| `turn` | council:348، «أوقف هذا الدور» map:366، «أوقف دوره» net:840، «أوقف دوره» net:1020 | actions:1924، mod:1619 | retry، skip، later، hand، stop، wm |
| `undo` | «احذفه» result:718، «تحذف الملف من المشروع؟» result:720، «استعد السابق» result:729، «استعادة نسخته السابقة؟» result:731 | actions:2000، mod:1626، mod:1732 | told، undo، edit |
| `unlock` | «افتح» home:833 | actions:2340 | kept، to_string، t، moved |
| `unpick` | «ألغ» studio:260 | studio:1247 | kept، on_stage |
| `unsteer` | «اسحبه» steer:175 | actions:1788 | unsteer |
| `up` | «اللي حوله» studio:263 | net:675، studio:1240 | tell، on_stage |
| `update-back` | «ارجع له» update:226 | update:153 | go_back |
| `update-file` | «اختر ملفاً…» update:159 | update:136 | choose، check_update |
| `update-folder` | «اختره…» update:167، «مجلد ثاني…» update:171 | update:142 | choose_folder، look_for_updates |
| `update-go` | «حدّث» update:101 | update:152 | update_now |
| `update-heard` | «تمام» update:109 | update:154 | — |
| `update-look` | «ابحث فيه» update:170 | update:147 | look_for_updates |
| `update-not` | «مو الحين» update:101، «تمام» update:139 | update:141 | — |
| `update-see` | «شوفها» update:189 | update:140 | check_update |
| `usage-page` | «صفحة استهلاكه الرسمية» home:696 | actions:2289 | — |
| `use-path` | «استخدمه» home:316 | actions:2575 | kept، use_folder |
| `value-open` | side:501، side:596 | side:1798 | wm |
| `versions` | «قارن» history:111، «قارن» history:189 | actions:1606 | last_other، of_point، sides |
| `wait` | «يتجهز…» studio:77 | actions:1720، studio:1553 | — |
| `web` | side:360، side:1858، «افتح الصفحة» hub:536، «افتحه» plan:790 و2 غيرها | actions:1508، side:1620 | to_string |
| `when` | away:60، board:118، home:167، map:119 و9 غيرها | actions:400 | kept |
| `who` | net:614 | net:735 | — |
| `wish` | hub:970، rights:228 | actions:2510 | told، answer_wish |
| `with` | «قارن بالوضع السابق» studio:167، «قارنها بالآن» studio:523، «قارنه بالصفحة» studio:593 | mod:1457، studio:1361 | on_stage، compare_now |
| `write` | «خلّهم ينفذونها» council:514، «اسأل عنها» council:515، «اطلب تعديلاً» council:529، council:497 و12 غيرها | actions:1936، mod:1542 | write_box، take |
| `yes` | «اقبل» aide:116، «مرة وحدة» hub:971، «لهذي المهمة» hub:973، «اسمح لهذا الهدف» rights:231 و2 غيرها | actions:391، aide:729، aide:1225 | t، take_part |

## الاختصارات

| الاختصار | وش يسوي | الاسم |
|---|---|---|
| Ctrl N | مشروع جديد | `new` |
| Alt N | مشروع جديد، باختصار ثاني | `new-2` |
| Ctrl K | انتقل أو ابحث في أي شيء | `search` |
| Ctrl Shift P | كل الأوامر | `commands` |
| Ctrl B | أظهر القائمة أو اخفها | `side` |
| Ctrl J | أظهر الخطة أو اخفها | `plan` |
| Ctrl Shift O | الخطة في نافذة مستقلة | `apart` |
| Ctrl Shift F | ركّز على المحادثة | `focus` |
| Ctrl F | ابحث في المحادثة | `find` |
| Ctrl Shift N | الإشعارات | `news` |
| Ctrl , | الإعدادات | `settings` |
| Ctrl . | أوقف الكل | `stop` |
| Alt 1 | الخطة | `tab-0` |
| Alt 2 | المحضر | `tab-1` |
| Alt 3 | النتيجة | `tab-2` |
| Alt 4 | الملفات | `tab-3` |
| Alt 5 | خريطة العمل | `map` |
| Alt 6 | بين المجلس والمحرر والاستوديو والشبكة | `space` |
| Ctrl S | احفظ الملف | `save` |
| Ctrl Alt S | احفظ كل الملفات | `save-all` |
| Ctrl P | افتح ملفاً باسمه | `open-file` |
| Ctrl Alt N | ملف جديد | `new-file` |
| Ctrl W | اقفل الملف | `close` |
| Ctrl Shift T | رجّع آخر ملف قفلته | `reopen` |
| Ctrl F | ابحث في الملف | `find` |
| Ctrl H | ابحث واستبدل في الملف | `replace` |
| F3 | النتيجة التالية | `find-next` |
| Shift F3 | النتيجة السابقة | `find-back` |
| Ctrl Shift F | ابحث في المشروع | `look-all` |
| Ctrl G | انتقل إلى سطر | `line` |
| Ctrl Shift O | انتقل إلى اسم في الملف | `symbol` |
| F12 | وين مكتوب أصله | `definition` |
| Shift F12 | وين مستخدم | `uses` |
| F2 | غيّر اسمه في كل مكان | `rename` |
| Shift Alt F | رتّب الملف | `format` |
| Ctrl / | حوّله إلى ملاحظة أو رجّعه | `remark` |
| Ctrl D | حدّد اللي يشبهه بعده | `next-same` |
| Ctrl Shift K | احذف السطر | `drop-line` |
| Ctrl Alt - | اطوِ الجزء أو افتحه | `fold` |
| Ctrl Alt 0 | اطوِ كل الأجزاء | `fold-all` |
| Ctrl Alt = | افتح كل الأجزاء | `open-all` |
| Alt Z | لف الأسطر الطويلة أو لا | `wrap` |
| Ctrl \\ | قسّم المحرر | `split` |
| Ctrl Shift E | الملفات | `files` |
| Ctrl Shift G | Git | `git` |
| Ctrl Shift D | التشغيل والتوقف عند سطر | `bug` |
| Ctrl B | أظهر القائمة بجنب الكود أو اخفها | `beside` |
| Ctrl J | أظهر الطرفية وما معها أو اخفها | `low` |
| Ctrl ` | الطرفية | `terminal` |
| Ctrl Shift M | المشكلات | `faults` |
| Ctrl Shift U | المخرجات | `output` |
| Ctrl Shift B | شغّل أو اختبر | `run` |
| F5 | شغّل وتوقف عند النقاط، أو كمّل | `debug` |
| Shift F5 | أنهِ التشغيل | `debug-end` |
| F9 | توقف عند هذا السطر أو لا | `stop-at` |
| F10 | السطر التالي | `over` |
| F11 | ادخل فيما يُستدعى | `into` |
| Shift F11 | اخرج منه | `outof` |
| Ctrl Alt I | المساعد | `aide` |
| Ctrl I | اسأل المساعد عن المحدد | `aide-do` |
| Ctrl Alt D | قارنه بآخر حفظ في Git | `compare` |
| Ctrl Alt O | افتحه في محرر ثاني | `outside` |
| Ctrl = | كبّر الخط | `bigger` |
| Ctrl - | صغّر الخط | `smaller` |
| Ctrl Alt Z | الكود وحده | `quiet` |

## ردود بلا زر ظاهر في هذه القراءة

`add-package` (low:802)، `aide-all` (aide:1118)، `aide-bare` (aide:1117)، `aide-do` (aide:1138)، `aide-go` (aide:1233)، `aide-models` (aide:1257)، `aide-modes` (aide:1080)، `aide-next` (aide:1242)، `aide-next-open` (aide:1251)، `aide-other` (aide:1183)، `aide-out` (aide:1120)، `aide-out-off` (aide:1119)، `aide-rest` (aide:1232)، `aide-tongues` (aide:1160)، `aide-twins` (aide:1178)، `aide-who` (aide:1099)، `all` (aide:273)، `apart` (actions:1636)، `approve` (actions:1721)، `ask` (desk:423)، `asks` (actions:2467)، `attention` (desk:415)، `back-to` (studio:1335)، `backspace` (mod:1124)، `backtab` (mod:1122)، `before` (net:680)، `begin` (actions:609)، `bigger` (mod:1636)، `block` (side:488)، `box-pick` (studio:1539)، `branch` (side:1706)، `bring-back` (side:1606)، `broken` (studio:201)، `browser` (actions:2248)، `bug` (side:1559)، `chat` (net:744)، `chief` (actions:1910)، `choose-down` (side:1817)، `choose-up` (side:1817)، `close` (mod:1565)، `closure` (side:491)، `commands` (frame:605)، `compare-outside` (mod:1616)، `copies-every` (actions:1637)، `copies-stay` (actions:1641)، `cut` (mod:1626)، `dark` (desk:274)، `debug` (side:1760)، `debug-end` (side:1761)، `delete` (mod:1128)، `dense` (actions:609)، `did` (mod:1459)، `docs` (aide:118)، `done` (desk:414)، `down` (net:676)، `drive` (frame:411)، `drive-asks` (drive:70)، `drive-cost` (drive:71)، `drive-go` (drive:116)، `drive-kind` (drive:73)، `drive-level` (drive:66)، `drive-look` (drive:67)، `drive-minutes` (drive:69)، `drive-rounds` (drive:72)، `drive-run` (drive:76)، `drive-say` (drive:68)، `drive-ways` (drive:77)، `drop-line` (mod:1626)، `enter` (mod:1120)، `esc` (net:768)، `escape` (aide:813)، `every` (mod:1626)، `explain` (aide:101)، `faces` (actions:609)، `failed` (update:85)، `faint` (studio:197)، `fast` (aide:106)، `fault` (studio:1485)، `faults` (low:690)، `fetch` (side:1741)، `files` (side:1559)، `files-view` (actions:304)، `find` (mod:1452)، `first` (actions:2443)، `floor` (actions:2306)، `focus` (frame:606)، `fold-all` (mod:1626)، `follow` (net:824)، `font` (actions:609)، `general` (update:412)، `git` (side:1559)، `git-again` (side:1681)، `git-begin` (side:1682)، `git-more` (side:1734)، `global` (side:490)، `globals` (side:490)، `go-on` (mod:1662)، `going` (update:86)، `hours-from` (actions:2308)، `hours-on` (actions:2308)، `hours-to` (actions:2308)، `hours-week` (actions:2308)، `hub-bring-yes` (tools:229)، `hub-take` (tools:210)، `hue` (actions:609)، `install` (actions:1222)، `into` (side:1767)، `javascript` (low:162)، `keep-open` (actions:497)، `keys` (update:414)، `large` (desk:282)، `largest` (desk:283)، `left` (net:673)، `light` (desk:273)، `line` (side:1811)، `list` (net:743)، `live` (net:790)، `lm-maker` (actions:257)، `lm-where` (actions:256)، `local` (actions:2486)، `locals` (side:489)، `lock-idle` (actions:2381)، `log-kind` (actions:304)، `look-again-all` (side:1637)، `look-all` (side:1626)، `look-undo` (side:1679)، `look-with` (mod:1458)، `low-clear` (low:740)، `low-copy` (low:751)، `low-paste` (low:755)، `mcp-where` (tools:304)، `meet` (frame:412)، `meet-start` (actions:1847)، `mem-scope-pick` (actions:513)، `memory` (frame:469)، `mine` (mod:1593)، `minutes` (actions:2468)، `models` (frame:471)، `module` (side:490)، `motion` (actions:609)، `nameless` (studio:202)، `network` (actions:498)، `new-2` (frame:605)، `new-branch` (side:1731)، `news` (frame:477)، `next` (net:680)، `next-same` (mod:1626)، `notes` (aide:122)، `notify` (actions:497)، `on` (actions:2444)، `open-all` (mod:1626)، `open-file` (side:1810)، `outof` (side:1768)، `output` (low:691)، `over` (side:1766)، `page` (studio:1206)، `paint` (actions:2331)، `panel-near` (actions:609)، `pause` (side:1769)، `paused` (desk:418)، `phone` (studio:473)، `phone-on` (phone:54)، `place-after` (actions:2124)، `place-due` (actions:2124)، `place-repeat` (actions:2124)، `plan` (frame:606)، `play` (net:775)، `power` (actions:1674)، `powershell` (low:164)، `projects` (frame:466)، `prompts` (frame:478)، `pull` (side:1741)، `push` (side:1758)، `python` (low:163)، `quiet` (mod:1656)، `read-only` (actions:2503)، `recheck` (actions:1726)، `redo` (mod:1626)، `remark` (mod:1626)، `remove` (actions:1725)، `reopen` (mod:1577)، `replace` (mod:1639)، `right` (net:674)، `rights` (frame:412)، `road` (actions:2247)، `room-model` (actions:2069)، `run-stop` (low:796)، `save` (mod:1582)، `save-all` (mod:1585)، `saves` (mod:1588)، `scheduled` (frame:468)، `script` (side:490)، `seal` (actions:2491)، `secret` (aide:402)، `see` (aide:1224)، `settings` (frame:483)، `ship` (frame:412)، `ship-bump` (ship:50)، `ship-tests` (ship:51)، `silent` (studio:200)، `since` (frame:476)، `skill-area` (actions:560)، `skill-new` (actions:1355)، `skill-tab` (actions:559)، `skills` (frame:467)، `small` (desk:281)، `smaller` (mod:1637)، `speed` (net:789)، `staff` (frame:472)، `stall` (net:791)، `start-model` (actions:582)، `stop-at` (side:1770)، `stops-off` (side:1778)، `studio` (frame:412)، `study` (actions:2307)، `subl` (side:1389)، `tablet` (studio:474)، `tag-pick` (actions:334)، `team` (frame:470)، `term-end` (low:727)، `term-new` (low:707)، `terminal` (low:681)، `theirs` (actions:1629)، `there` (aide:398)، `tidy` (aide:110)، `tiny` (studio:198)، `to-keys` (actions:459)، `to-look` (actions:459)، `tool` (studio:1189)، `topic-past` (actions:431)، `tpl-kind` (tools:402)، `tried` (actions:1727)، `twice` (aide:394)، `typescript` (low:162)، `untested` (actions:1728)، `update` (actions:1223)، `update-channel` (update:148)، `usage` (frame:475)، `value` (mod:1461)، `way` (studio:1369)، `whole` (actions:1628)، `working` (frame:347)، `wrap` (mod:1630)، `yours` (frame:344)، `zed` (side:1389)، `zoom` (net:825)

## النوافذ

- `App` (desktop/ui/app.slint:93)
- `Beside` (desktop/ui/app.slint:280)
- `Recover` (desktop/ui/app.slint:336)

## رسائل الخطأ الثابتة

- Figma غير موصول. وصّله من المهارات، ثم الأدوات. (crates/batriq-runtime/src/hub.rs:287)
- {file} ممنوع تغييره: {} (crates/batriq-engine/src/files.rs:155)
- {what} الآن. لحظة. (crates/batriq-engine/src/site.rs:68)
- {} يعمل الآن. أوقفه أولاً ثم أخرجه. (crates/batriq-engine/src/project.rs:241)
- اختر شيئاً واحداً على الأقل. (crates/batriq-engine/src/hub.rs:878)
- اكتب اسم الفريق. (crates/batriq-engine/src/staff.rs:237)
- اكتب اسم القالب ونصه. (crates/batriq-engine/src/hub.rs:786)
- اكتب اسم ملف أو مجلد داخل المشروع، مثل contracts أو notes.md. (crates/batriq-engine/src/recall.rs:185)
- اكتب العنوان كاملاً، مثل http://127.0.0.1:1234/v1 (crates/batriq-core/src/link.rs:143)
- اكتب رابط مستودع في GitHub، مثل github.com/anthropics/skills. (crates/batriq-runtime/src/shelf.rs:43)
- الصورة غير موجودة. (crates/batriq-engine/src/phone.rs:282)
- العنوان غير صحيح. يبدأ بـ https، أو http على جهازك فقط. (crates/batriq-runtime/src/hub.rs:276)
- العنوان وحده، بلا كلمة سر ولا مفتاح داخله. (crates/batriq-core/src/link.rs:151)
- الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم غيّر التشفير. (crates/batriq-runtime/src/sealed.rs:62)
- المتصفح اللي سجّلت منه ما عاد موجوداً على جهازك. اختر غيره وسجّل من جديد. (crates/batriq-runtime/src/sites.rs:117)
- المسار {file} يخرج من مجلد المشروع. (crates/batriq-engine/src/files.rs:153)
- المشروع غير موجود. (crates/batriq-engine/src/phone.rs:124)
- الملف غير موجود. (crates/batriq-engine/src/files.rs:196)
- الملف ليس صورة PNG أو JPG أو WebP. (crates/batriq-engine/src/project.rs:540)
- النموذج اللي يكمل لك ما عاد في قائمتك. (crates/batriq-engine/src/aide.rs:164)
- انحذف من القائمة، لكن مجلده بقي لأن برنامجه يستعمله. أغلقه ثم احذف المجلد. (crates/batriq-runtime/src/accounts.rs:57)
- تعذرت قراءة الصورة التي نزّلتها. (crates/batriq-engine/src/site.rs:171)
- تعذّر إنشاء مجلد السجل لهذا المشروع. (crates/batriq-engine/src/project.rs:202)
- تعذّر نسخ مرفقات المحادثة. تأكد من المساحة ثم حاول. (crates/batriq-engine/src/branch.rs:109)
- تغيّر هذا الدور. حدّث الصفحة. (crates/batriq-engine/src/turns.rs:644)
- تغيّر هذا الهدف. حدّث الصفحة. (crates/batriq-engine/src/project.rs:1147)
- تغيّرت الخطة. حدّث الصفحة. (crates/batriq-engine/src/project.rs:863)
- تغيّرت القائمة. حدّث الصفحة. (crates/batriq-engine/src/drive.rs:602)
- طلب غير معروف في هذه النسخة. (crates/batriq-engine/src/hub.rs:770)
- لا توجد صفحة لتجربتها بعد. (crates/batriq-engine/src/looking.rs:479)
- لا توجد صفحة لمعاينتها بعد. (crates/batriq-engine/src/desk.rs:413)
- لا توجد نسخة سابقة للرجوع إليها. (crates/batriq-engine/src/files.rs:221)
- لا نعرف متى تتجدد الحصة الآن. اختر ساعة بدلاً من ذلك. (crates/batriq-engine/src/project.rs:605)
- لا يوجد عضو آخر يستطيع هذا الدور الآن. (crates/batriq-engine/src/site.rs:246)
- ما انحذفت نسخة: {e} (crates/batriq-runtime/src/sealed.rs:55)
- ما تغيّر التشفير، وسجلاتك كما كانت. التفاصيل في سجل الأخطاء. (crates/batriq-runtime/src/sealed.rs:66)
- ما فيه شغل مخلّص نختبره بعد. (crates/batriq-engine/src/lab.rs:227)
- ما قدرنا نجهز مجلد المتصفح على جهازك. تأكد من المساحة. (crates/batriq-runtime/src/sites.rs:121)
- ما قدرنا نجهّز الصورة. (crates/batriq-runtime/src/phone.rs:405)
- ما قدرنا نجهّز رمزاً. جرّب مرة ثانية. (crates/batriq-runtime/src/phone.rs:178)
- ما قدرنا نحفظ المفتاح على جهازك. (crates/batriq-runtime/src/hub.rs:279)
- ما قدرنا نحفظ مفتاح الاتصال على هذا الجهاز. (crates/batriq-runtime/src/phone.rs:82)
- ما قدرنا نفتح نافذة الموقع. جرّب مرة ثانية. (crates/batriq-runtime/src/sites.rs:255)
- ما قدرنا نقرأ ملفات الإضافة. (crates/batriq-runtime/src/hub.rs:400)
- ما لقينا {f}. (crates/batriq-engine/src/hub.rs:721)
- ما لقينا {f}، أو ما ينقرأ كنص. (crates/batriq-engine/src/hub.rs:712)
- ما لقينا متصفحاً على جهازك. (crates/batriq-runtime/src/sites.rs:207)
- ما ينفع: «{title}» تنتظر هذه المهمة من قبل، فكل وحدة بتبقى تنتظر الثانية. (crates/batriq-engine/src/board.rs:203)
- ملف addon.json غير صحيح. (crates/batriq-runtime/src/hub.rs:411)
- ملف هذا الإصدار ضاع أو تغيّر، فما نقدر نرجع له. (crates/batriq-engine/src/hub.rs:203)
- هذا الإصدار غير موجود. (crates/batriq-engine/src/hub.rs:201)
- هذا الاقتراح غير موجود. (crates/batriq-engine/src/aide.rs:142)
- هذا التصميم غير جاهز. (crates/batriq-engine/src/project.rs:848)
- هذا التوجيه غير موجود. (crates/batriq-engine/src/steer.rs:223)
- هذا السؤال غير موجود. (crates/batriq-engine/src/aide.rs:106)
- هذا العنوان بلا تشفير، فيقدر غيرك يقرأ ما يُرسل. استخدم عنواناً يبدأ بـhttps. (crates/batriq-core/src/link.rs:154)
- هذا الفريق غير موجود. (crates/batriq-engine/src/staff.rs:230)
- هذا المجلد غير موجود. (crates/batriq-engine/src/project.rs:179)
- هذا المجلس غير موجود. (crates/batriq-engine/src/ship.rs:43)
- هذا المشروع غير موجود. (crates/batriq-engine/src/board.rs:156)
- هذا الملف ليس ذاكرة محفوظة من بطريق. (crates/batriq-engine/src/recall.rs:591)
- هذا المنع غير موجود. (crates/batriq-engine/src/desk.rs:992)
- هذا النموذج غير موجود في قائمتك. (crates/batriq-engine/src/aide.rs:69)
- هذه الرسالة غير موجودة. (crates/batriq-engine/src/branch.rs:83)
- هذه المهمة غير موجودة. (crates/batriq-engine/src/board.rs:196)
- هذه المهمة ما هي مسلّمة بالكامل. (crates/batriq-engine/src/drive.rs:635)
- هذه النسخة صورة فقط، ما معها ملفات نرجع لها. (crates/batriq-engine/src/easel.rs:258)
