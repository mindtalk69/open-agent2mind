#!/bin/bash
# compare.sh CASES MODEL SCOPE_RS [--fail-closed]: compares a version of the gate's scope.rs with what model.py printed.
set -euo pipefail
cases=$(realpath "$1") model=$(realpath "$2") source=$(realpath "$3")
cd "$(dirname "$0")"
mkdir -p gate
cp "$source" gate/scope.rs
cargo build --release --quiet
target/release/scope-compare "${@:4}" < "$cases" > "$cases.rust"
python3 differences.py "$cases" "$cases.rust" "$model"
