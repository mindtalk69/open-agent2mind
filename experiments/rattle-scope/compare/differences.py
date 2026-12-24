#!/usr/bin/env python3
"""differences.py CASES RUST MODEL: groups the cases where the two disagree by their known cause, and prints any other."""
import collections, sys

cases, rust, model = ([line.rstrip("\n").split(" ") for line in open(path)] for path in sys.argv[1:4])
assert len(cases) == len(rust) == len(model)
count, unknown = collections.Counter(), 0
for (brief, diff), (rust_says, rust_names), (model_says, model_names) in zip(cases, rust, model):
    brief = bytes.fromhex(brief)
    try:
        text = brief.decode()
    except UnicodeDecodeError:
        text = None
    if rust_says == model_says and rust_names == model_names:
        count["same"] += 1
    elif rust_names == model_names == "" and (rust_says, model_says) == ("0", "1"):
        count["the brief lists nothing: Rust accepts, the model rejects"] += 1
    elif text is None:
        count["the brief isn't UTF-8: Rust reads it as empty"] += 1
    elif any(c.isspace() and ord(c) > 127 for c in text):
        count["a space outside ASCII beside a name: only Rust trims it"] += 1
    else:
        unknown += 1
        print("unknown:", brief, bytes.fromhex(diff), rust_says, rust_names, model_says, model_names)
for cause, number in count.most_common():
    print(number, cause)
sys.exit(unknown > 0)
