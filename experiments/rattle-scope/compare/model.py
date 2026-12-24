#!/usr/bin/env python3
"""Has AnTT compute `listed` and `lines` of ../specs/Lib.antt for each case, and prints them as main.rs does.

model.py CASES: the verdict is worked out here from those two lists, as `Judges` states it.
"""
import concurrent.futures, json, pathlib, re, subprocess, sys, tempfile

here = pathlib.Path(__file__).resolve().parent
dev = here.parent / "dev"
cases = [line.rstrip("\n").split(" ") for line in open(sys.argv[1])]
SIZE = 60000  # bytes in a batch

def term(hexed):
    data = bytes.fromhex(hexed)
    return "[ " + ", ".join(map(str, data)) + " ]" if data else "[]"

batches, size = [[]], 0
for case in cases:
    if size > SIZE:
        batches.append([])
        size = 0
    batches[-1].append(case)
    size += len(case[0]) // 2 + 40

def value(tokens, at):
    """Reads a list as `antt nf` prints it, such as `(97 ∷ []) ∷ [] ∷ []`, and gives the place after it."""
    items = []
    while True:
        if tokens[at] == "(":
            item, at = value(tokens, at + 1)
            assert tokens[at] == ")"
        else:
            item = [] if tokens[at] == "[]" else int(tokens[at])
        at += 1
        if at == len(tokens) or tokens[at] == ")":
            assert item == []
            return items, at
        assert tokens[at] == "∷"
        items.append(item)
        at += 1

def run(job):
    batch = job
    body = ["from dev.Specs use Text, lines, listed", "from std.List use List, [], ◌∷◌"]
    for i, (brief, diff) in enumerate(batch):
        body += [f"b{i} : List Text", f"b{i} = listed {term(brief)}", f"d{i} : List Text", f"d{i} = lines {term(diff)}"]
    body += ["all : List (List Text)", "all = [ " + ", ".join(f"b{i}, d{i}" for i in range(len(batch))) + " ]"]
    with tempfile.TemporaryDirectory() as folder:
        root = pathlib.Path(folder)
        project = json.loads((dev / "antt-project.json").read_text())
        project["name"], project["mounts"]["dev"] = "cases", str(dev)
        (root / "antt-project.json").write_text(json.dumps(project))
        (root / "src").mkdir()
        (root / "src/Lib.antt").write_text("\n".join(body) + "\n")
        done = subprocess.run(["antt", "nf", "--whole", "--step-limit", "40000000000", "src/Lib.antt", "all"], capture_output=True, text=True, cwd=root)
    if done.returncode:
        sys.exit(done.stderr[:2000] + done.stdout[:2000])
    everything, _ = value(re.findall(r"\[\]|[()∷]|\d+", done.stdout), 0)
    assert len(everything) == 2 * len(batch)
    everything = [[bytes(text) for text in texts] for texts in everything]
    lines = []
    for listed, names in zip(everything[::2], everything[1::2]):
        names = [n for n in names if n]
        verdict = 2 if not names else int(any(n not in listed for n in names))
        lines.append(f"{verdict} " + ",".join(n.hex() for n in sorted({n for n in listed if n})))
    return lines

with concurrent.futures.ThreadPoolExecutor(2) as pool:
    for lines in pool.map(run, batches):
        print("\n".join(lines))
