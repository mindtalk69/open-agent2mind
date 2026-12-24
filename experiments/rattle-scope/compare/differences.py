#!/usr/bin/env python3
"""differences.py CASES RUST MODEL: counts where the two accept or list differently, and prints what has no known cause."""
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
    accepts = {"00": "both accept", "01": "Rust accepts, the model does not", "10": "the model accepts, Rust does not", "11": "neither accepts"}[
        f"{int(rust_says != '0')}{int(model_says != '0')}"]
    if rust_names == model_names:
        cause = "same names" if rust_names else "no names"
    elif text is None:
        cause = "the brief isn't UTF-8, and Rust reads no names from it"
    elif any(c.isspace() and ord(c) > 127 for c in text):
        cause = "a space outside ASCII beside a name, which only Rust trims"
    elif not model_names and "- Files:" in text:
        cause = "only a `- Files:` bullet names files, which the model doesn't read"
    else:
        cause = "UNKNOWN"
        unknown += 1
        print("unknown:", brief[:300], bytes.fromhex(diff), rust_says, rust_names, model_says, model_names)
    count[f"{accepts} ({cause})"] += 1
for cause, number in count.most_common():
    print(f"{number:6} {cause}")
sys.exit(unknown > 0)
