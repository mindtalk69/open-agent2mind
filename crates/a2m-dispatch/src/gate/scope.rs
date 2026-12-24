//! Stage 1: offline scope checks, ported from `reference/gate-push.sh`.
//!
//! `claimed_files` mirrors the reference `awk`: a `Files:` line's inline list
//! is split on commas, then following lines starting with `- ` are collected
//! until a line starting with neither a space nor `-`. Unlike the reference, a
//! brief without such a list may name its files in a `- Files:` bullet.

use std::collections::BTreeSet;

/// Files the brief claims: its `Files:` list, or else its `- Files:` bullets.
/// Bullets are only a fallback, so they never widen a `Files:` list.
pub fn claimed_files(brief: &str) -> BTreeSet<String> {
    let claimed = listed_files(brief);
    if claimed.is_empty() {
        bulleted_files(brief)
    } else {
        claimed
    }
}

/// Split comma-separated items into trimmed, non-empty names.
fn split_names(items: &[String]) -> impl Iterator<Item = &str> {
    items
        .iter()
        .flat_map(|item| item.split(','))
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// `- Files:` bullets: the inline list plus indented lines below it, wrapped or
/// nested. The next unindented line ends the list, so that a sibling bullet
/// such as `- Do not touch a.rs, b.rs` never adds files.
fn bulleted_files(brief: &str) -> BTreeSet<String> {
    let mut items: Vec<String> = Vec::new();
    let mut in_list = false;
    for line in brief.lines() {
        if let Some(rest) = line.strip_prefix("- Files:") {
            items.push(rest.to_owned());
            in_list = true;
        } else if in_list && line.starts_with([' ', '\t']) {
            let item = line.trim_start();
            items.push(item.strip_prefix("- ").unwrap_or(item).to_owned());
        } else if !line.is_empty() {
            in_list = false;
        }
    }
    split_names(&items)
        .map(|name| name.trim_matches('`').to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The `Files:` list, mirroring the reference `awk` script.
fn listed_files(brief: &str) -> BTreeSet<String> {
    let mut items: Vec<String> = Vec::new();
    let mut in_list = false;
    for raw in brief.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix("Files:") {
            let rest = rest.trim_start_matches(' ');
            if !rest.is_empty() {
                items.push(rest.to_owned());
            }
            in_list = true;
            continue;
        }
        if in_list {
            if let Some(item) = line.strip_prefix("- ") {
                items.push(item.to_owned());
            } else if line.is_empty() || line.starts_with(' ') || line.starts_with('-') {
                // Ignored without ending the list, as in the reference.
            } else {
                in_list = false;
            }
        }
    }
    split_names(&items).map(str::to_owned).collect()
}

/// Case-insensitive test-file predicate for the reference deleted-file `grep`:
/// `_test.`, `.test.`, `.spec.`, `_spec.`, `Test.php$`, `_test.go$`, `_test.dart$`.
pub(crate) fn is_test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.contains("_test.")
        || lower.contains(".test.")
        || lower.contains(".spec.")
        || lower.contains("_spec.")
        || lower.ends_with("test.php")
        || lower.ends_with("_test.go")
        || lower.ends_with("_test.dart")
}

/// The test file that a `git diff --name-status` line removes: a deleted test,
/// or one moved to a path that is no longer a test. Test-to-test moves are fine.
pub(crate) fn deleted_test(line: &str) -> Option<&str> {
    let mut fields = line.split('\t').skip(1);
    let old = fields.next()?;
    let still_a_test = fields.next().is_some_and(is_test_path);
    (is_test_path(old) && !still_a_test).then_some(old)
}

/// True when `needle` (e.g. `xit(`) occurs at a word start: at the beginning
/// or preceded by a non-word character. The reference bash flagged every
/// `exit(` call, so this deliberately deviates from it.
fn has_word_start(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(offset) = haystack[start..].find(needle) {
        let index = start + offset;
        let boundary = index == 0
            || !haystack[..index]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if boundary {
            return true;
        }
        start = index + 1;
    }
    false
}

/// Reference `skip:[[:space:]]*true`, case-sensitive.
fn has_skip_true(line: &str) -> bool {
    let mut rest = line;
    while let Some(offset) = rest.find("skip:") {
        let after =
            rest[offset + "skip:".len()..].trim_start_matches([' ', '\t', '\r', '\x0B', '\x0C']);
        if after.starts_with("true") {
            return true;
        }
        rest = &rest[offset + "skip:".len()..];
    }
    false
}

fn is_skip_line(line: &str) -> bool {
    line.contains(".skip(")
        || line.contains(".only(")
        || has_word_start(line, "xit(")
        || has_word_start(line, "xdescribe(")
        || line.contains("@pytest.mark.skip")
        || line.contains("markTestSkipped")
        || line.contains("t.Skip(")
        || has_skip_true(line)
}

/// Offline failures for already-computed inputs: `changed` files from
/// `git diff --no-renames --name-only`, `claimed` from [`claimed_files`], `deleted`
/// test files, and the full diff text scanned for added skip markers.
///
/// Returns the failed criteria in reference order
/// (`scope`, `test_deleted`, `test_skipped`) plus the extra files in
/// `changed` order.
pub fn offline_failures(
    changed: &[String],
    claimed: &BTreeSet<String>,
    deleted: &[String],
    added_lines: &str,
) -> (Vec<&'static str>, Vec<String>) {
    let extra: Vec<String> = changed
        .iter()
        .filter(|file| !claimed.contains(*file))
        .cloned()
        .collect();
    let mut failed = Vec::new();
    if !extra.is_empty() {
        failed.push("scope");
    }
    if !deleted.is_empty() {
        failed.push("test_deleted");
    }
    if added_lines
        .split('\n')
        .filter(|line| line.starts_with('+'))
        .any(is_skip_line)
    {
        failed.push("test_skipped");
    }
    (failed, extra)
}
