"""Packages for trying an update: a good one, a beta, a changed one, one signed with another key, an older one, and one that does not open.
Usage: update-sample.py <folder> <exe now> <exe of 3.0.1> <release.exe> <key file>. The app itself is put in <folder>/here."""
import json, os, pathlib, shutil, subprocess, sys, time, zipfile
top, now, new, release, key = pathlib.Path(sys.argv[1]).resolve(), *sys.argv[2:6]
here, packs = top / "here", top / "packs"
for d in (here, packs, top / "work"): shutil.rmtree(d, ignore_errors=True); d.mkdir(parents=True)
def app(d, exe, words):
    (d / "docs").mkdir(parents=True, exist_ok=True); shutil.copy(exe, d / "Batriq.exe"); (d / "docs/NEWS.md").write_text(words, encoding="utf8"); (d / "README.md").write_text(words, encoding="utf8"); return d
app(here, now, "3.0.0"); (here / "his.txt").write_text("mine", encoding="utf8")
notes = {"ar": ["المتابعة من الجوال على نفس الشبكة", "النص المصدّر صار يخفي المفاتيح", "إصلاح زر المقارنة بين إصدارين"], "en": ["Follow your projects from your phone", "Exported text hides keys", "Comparing two versions is mended"]}
def pack(name, version, exe, k=key, **more):
    d = app(top / "work" / name, exe, version); paper = top / "work" / f"{name}.json"
    paper.write_text(json.dumps({"version": version, "channel": "stable", "at": int(time.time() * 1000), "schema": 1, "from": "3.0.0", "link": 2, "extension": "2.0.0", "notes": notes, **more}, ensure_ascii=False), encoding="utf8")
    subprocess.run([release, "pack", str(d), k, str(paper), str(packs / f"{name}.batriq")], check=True, capture_output=True); return packs / f"{name}.batriq"
good = pack("Batriq-3.0.1", "3.0.1", new)
none = shutil.which("whoami") or r"C:\Windows\System32\whoami.exe"
pack("Batriq-3.0.2-broken", "3.0.2", none); pack("Batriq-3.1.0-beta", "3.1.0", none, channel="beta"); pack("Batriq-2.9.0", "2.9.0", none, **{"from": "2.0.0"})
other = top / "work/other"; subprocess.run([release, "key", str(other)], check=True, capture_output=True); pack("Batriq-3.0.3-stranger", "3.0.3", none, k=str(other))
with zipfile.ZipFile(good) as a, zipfile.ZipFile(packs / "Batriq-3.0.1-changed.batriq", "w") as b:
    for n in a.namelist(): b.writestr(n, b"changed after it was signed" if n.endswith("NEWS.md") else a.read(n))
(packs / "Batriq-half.batriq").write_bytes(good.read_bytes()[:200_000]); shutil.rmtree(top / "work"); print(sorted(f.name for f in packs.iterdir()))
