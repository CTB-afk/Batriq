"""What passed and has not changed since is not run again. A mark is made of the program itself and of every file its test reads."""
import hashlib, json, pathlib
class Book:
    def __init__(self, file):
        self.file = pathlib.Path(file); self.marks = json.loads(self.file.read_text(encoding="utf8")) if self.file.exists() else {}
    def same(self, name, mark): return self.marks.get(name) == mark
    def keep(self, name, mark, good):
        self.marks.pop(name, None)
        if good: self.marks[name] = mark
        self.file.write_text(json.dumps(self.marks, indent=1), encoding="utf8")
known = {}
def one(f):
    f = pathlib.Path(f)
    if f not in known:
        with open(f, "rb") as h: known[f] = hashlib.file_digest(h, "sha256").hexdigest()
    return known[f]
def mark(*paths):
    h = hashlib.sha256()
    for p in map(pathlib.Path, paths):
        for f in sorted(x for x in p.rglob("*") if x.is_file()) if p.is_dir() else [p] if p.exists() else []: h.update(f"{f.as_posix()} {one(f)}\n".encode())
    return h.hexdigest()
