#!/usr/bin/env python3
"""program.py PROGRAM CASES MODEL: runs the compiled checker on each case, and checks its exit status against model.py's."""
import subprocess, sys

program, cases, model = sys.argv[1:4]
wrong = total = 0
for case, says in zip(open(cases), open(model), strict=True):
    brief, diff = (bytes.fromhex(it) for it in case.rstrip("\n").split(" "))
    expected = int(says.split(" ")[0])
    if 0 in brief:  # The input's format ends the brief there, so the rest counts as names.
        expected = None
    status = subprocess.run([program], input=brief + b"\0" + diff).returncode
    total += 1
    if status != expected and expected is not None:
        wrong += 1
        print("differs:", brief[:200], diff, "program", status, "model", expected)
    if expected is None:
        print("a brief with a zero byte: status", status)
print(f"{total} cases, {wrong} differ")
sys.exit(wrong > 0)
