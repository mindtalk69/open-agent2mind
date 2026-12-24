//! Prints what the Rust gate's scope stage says of each case, one line per case.
//! 0 accepts, 1 rejects and 2 is an error. With `--fail-closed`, it stops where the patched `gate/mod.rs` does.
//! A case is a line of two hex strings: the brief and the output of `git diff --name-only`.

// The gate's own file, which compare.sh copies here.
#[allow(dead_code)]
#[path = "../gate/scope.rs"]
mod scope;

use scope::{claimed_files, offline_failures};
use std::io::BufRead;

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn hex(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let fails_closed = std::env::args().any(|word| word == "--fail-closed");
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (brief, diff) = line.split_once(' ').unwrap();
        // On main, the gate reads the brief with `read_to_string(..).unwrap_or_default()`.
        let brief = String::from_utf8(bytes(brief));
        let is_text = brief.is_ok();
        let brief = brief.unwrap_or_default();
        let diff = String::from_utf8_lossy(&bytes(diff)).into_owned();
        // As `gate/mod.rs` does.
        let changed: Vec<String> = diff
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
            .filter(|line| !line.is_empty())
            .collect();
        let claimed = claimed_files(&brief);
        let (failed, _) = offline_failures(&changed, &claimed, &[], "");
        let stops = fails_closed && (!is_text || claimed.is_empty());
        let verdict = if changed.is_empty() || stops { 2 } else { u8::from(failed.contains(&"scope")) };
        let names: Vec<String> = claimed.iter().map(|name| hex(name)).collect();
        println!("{verdict} {}", names.join(","));
    }
}
