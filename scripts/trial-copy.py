"""A separate copy to try one thing in, whole in one folder: the release program, made-up projects and made-up members. Nothing in dist besides that folder is touched.
Usage: trial-copy.py <name of the folder in dist> <folder of data under .test-data>. A copy that is there already is not written over."""
import hashlib, os, pathlib, shutil, sys, datetime
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent; os.chdir(root)
to = root / "dist" / sys.argv[1]; src = root / ".test-data" / sys.argv[2]; built = root / "target/release"
if to.exists(): sys.exit(f"{to.name} is there already: choose another name")
to.mkdir(parents=True); demo = to / "demo"; (demo / "members").mkdir(parents=True)
for f in ("Batriq.exe", "BatriqLink.exe"): shutil.copy(built / f, to)
shutil.copy("target/look/debug/examples/fake_member.exe", demo / "members")
shutil.copytree(src, demo / "data", ignore=shutil.ignore_patterns("logs", "backups", "open.txt", "lock*", "*.tmp"))
print_ = hashlib.sha256((to / "Batriq.exe").read_bytes()).hexdigest()[:16].upper()
(to / "افتح للتجربة.cmd").write_text("""@echo off
rem Made-up projects and made-up members. No account and no usage of yours is touched.
for %%I in ("%~dp0demo\\members\\fake_member.exe") do set "BATRIQ_FAKE=%%~fI"
set "BATRIQ_FAKE_BRAIN=%~dp0demo\\brain"
set "BATRIQ_DOWNLOADS=%~dp0demo\\downloads"
set "BATRIQ_DATA=%~dp0demo\\data"
set "BATRIQ_PIPE=\\\\.\\pipe\\BatriqTrial"
if not exist "%~dp0demo\\brain" mkdir "%~dp0demo\\brain"
if not exist "%~dp0demo\\downloads" mkdir "%~dp0demo\\downloads"
start "" "%~dp0Batriq.exe"
""".replace("\n", "\r\n"), encoding="ascii", newline="")
(to / "اقرأني.txt").write_text(f"""بطريق — نسخة تجربة الشبكة، {datetime.date.today()}
بصمة البرنامج: {print_}

افتح «افتح للتجربة.cmd» (لا تفتح Batriq.exe مباشرة).
المشاريع والأعضاء مصنوعين. ما تلمس نسختك ولا حساباتك ولا حصصك.

جرّب:
1) افتح «متجر النخلة» ثم «الشبكة».
2) اسحب عضواً واصدمه بعضو ثاني.
3) اضغط تشغيل في شريط الوقت، وغيّر السرعة، وارجع للحظة قديمة.
4) اضغط على قطار ماشي: يوقف عندك وتطلع تفاصيل النقلة.
5) اضغط «حل التعثر»: السبب، وكم ملف ينتظر، وتسلّمه لعضو ثاني.
6) ابحث عن ملف، وبدّل بين «خريطة» و«قائمة».
7) زر الفأرة الأيمن على الخريطة: كل الخيارات، ومنها إطفاء الشبكة.
8) افتح مشروعاً ثانياً واكتب لهم طلباً، وشوف الشبكة حية (الردود مصنوعة).

للحذف: احذف المجلد كله.
""", encoding="utf-8-sig")
size = sum(f.stat().st_size for f in to.rglob("*") if f.is_file()) / 2**20
print(f"OK   dist/{to.name}, {size:.0f} MB, {print_}")
