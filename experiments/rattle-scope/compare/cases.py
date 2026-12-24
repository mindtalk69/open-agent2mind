#!/usr/bin/env python3
"""Writes the cases for compare.sh: every brief under the folders given, some by hand, and random ones."""
import pathlib, random, sys

seed, count, folders = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3:]
rng = random.Random(seed)

def show(brief, diff):
    print(brief.hex() or "", diff.hex())

HAND = [
    (b"Files: a.rs, b.rs\n", b"a.rs\n"), (b"Files: a.rs\n", b"b.rs\n"), (b"Files:\n", b"a.rs\n"),
    (b"no list at all\n", b"a.rs\n"), (b"", b"a.rs\n"), (b"Files: a.rs\n", b""), (b"Files: a.rs\n", b"\n\n"),
    (b"Files:\r\n- a.rs\r\n- b.rs\r\n", b"a.rs\r\nb.rs\r\n"), (b"Files:\n- a.rs\n## Next\n- b.rs\n", b"b.rs\n"),
    (b"Files:\n--x\n- a.rs\n", b"a.rs\n"), (b"Files:\n- a.rs\n  more\n- b.rs\n", b"b.rs\n"),
    (b" Files: a.rs\n", b"a.rs\n"), (b"files: a.rs\n", b"a.rs\n"), (b"Files: `a.rs`\n", b"a.rs\n"),
    (b"Files: ./a.rs\n", b"a.rs\n"), (b"Files: src/\n", b"src/a.rs\n"), (b"Files: src/*.rs\n", b"src/a.rs\n"),
    (b"Files: a b.rs\n", b"a b.rs\n"), (b"Files: a.rs (new)\n", b"a.rs\n"), (b"Files:a.rs\n", b"a.rs\n"),
    (b"Files: a.rs\nx\nFiles: b.rs\n", b"b.rs\na.rs"), (b"Files: a.rs\n\n\n- b.rs", b"b.rs"),
    (b"Files:\n\t- a.rs\n- b.rs\n", b"b.rs\n"), (b"Files: ,,a.rs,,\n", b"a.rs\n"), (b"Files: a.rs\r\r\n", b"a.rs\n"),
    ("Files: a.rs\u00a0, b.rs\u3000\n".encode(), b"a.rs\nb.rs\n"), ("Files: \u00e9.rs\n".encode(), "\u00e9.rs\n".encode()),
    ("Files: a.rs\u0085\n".encode(), b"a.rs\n"), (b"Files: a\xff.rs, b.rs\n", b"b.rs\n"),
    (b"Files: a.rs\x00, b.rs\n", b"b.rs\n"), (b"Files:\x0ba.rs\x0c\n", b"a.rs\n"), (b"Files: a.rs\x1c\n", b"a.rs\n"),
]
for case in HAND:
    show(*case)

for folder in folders:
    for path in sorted(pathlib.Path(folder).rglob("*.md")):
        brief = path.read_bytes()
        if b"\nFiles:" not in b"\n" + brief or len(brief) > 20000:
            continue
        words = [w.strip(b" \r`") for w in brief.replace(b",", b"\n").replace(b"- ", b"\n").split(b"\n")]
        paths = [w for w in words if w and b"/" in w and b" " not in w][:40] or [b"README.md"]
        show(brief, b"\n".join(rng.sample(paths, rng.randint(1, min(4, len(paths))))) + b"\n")

NAMES = [b"a", b"b", b"a.rs", b"src/b.rs", b"c d"]
PARTS = NAMES * 2 + [b"Files:", b"Files: ", b"\n- ", b"\nFiles: ", b"\n", b"\n", b"- ", b"-", b" ", b",", b", ", b"\r\n", b"\r", b"\t", b"#", b"x\n"]
for _ in range(count):
    brief = b"".join(rng.choice(PARTS) for _ in range(rng.randint(0, 14)))
    if rng.random() < 0.7:
        brief = b"Files: " + brief
    names = [rng.choice(NAMES + [b"", b"zz"]) for _ in range(rng.randint(0, 3))]
    show(brief, rng.choice([b"\n", b"\r\n"]).join(names) + rng.choice([b"", b"\n"]))
