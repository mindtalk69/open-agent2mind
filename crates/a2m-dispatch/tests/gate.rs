use std::collections::BTreeSet;
use std::fs;
use std::io::Read as _;
use std::io::Write as _;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use a2m_dispatch::gate::route::route;
use a2m_dispatch::gate::scope::{claimed_files, offline_failures};

// ---------- unit tests: claimed_files ----------

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn claimed_files_forms() {
    assert_eq!(claimed_files("Files: a.rs, b.rs\n"), set(&["a.rs", "b.rs"]));
    assert_eq!(
        claimed_files("Task: x\nFiles:\n- a.rs\n- b.rs\n"),
        set(&["a.rs", "b.rs"])
    );
    assert_eq!(
        claimed_files("Files: a.rs\n- b.rs\n"),
        set(&["a.rs", "b.rs"])
    );
    assert_eq!(claimed_files("Files:\n"), set(&[]));
    assert_eq!(claimed_files("Files:   \n"), set(&[]));
    assert_eq!(
        claimed_files("Files:\n- a.rs\n## Next\n- b.rs\n"),
        set(&["a.rs"])
    );
    // Indented lines neither end the list nor count as files.
    assert_eq!(
        claimed_files("Files:\n- a.rs\n  continued\n- b.rs\n"),
        set(&["a.rs", "b.rs"])
    );
    // A line starting with '-' but not '- ' does not end the list either.
    assert_eq!(
        claimed_files("Files:\n--not-a-file\n- a.rs\n"),
        set(&["a.rs"])
    );
}

#[test]
fn claimed_files_reads_a_bulleted_list() {
    assert_eq!(
        claimed_files(
            "## Constraints\n- Files: a.rs, `b.rs`,\n  c.rs\n- Do not touch x.rs, y.rs\n"
        ),
        set(&["a.rs", "b.rs", "c.rs"])
    );
    assert_eq!(
        claimed_files("- Files:\r\n  - `a.rs`\r\n  - b.rs\r\n- x.rs\r\n"),
        set(&["a.rs", "b.rs"])
    );
    // A bullet never widens a `Files:` list.
    assert_eq!(
        claimed_files("Files: a.rs\n\n## Context\n- Files: b.rs\n"),
        set(&["a.rs"])
    );
}

#[test]
fn offline_failures_order_and_extra() {
    let changed = vec!["a.rs".to_owned(), "b.rs".to_owned()];
    let (failed, extra) = offline_failures(&changed, &set(&["a.rs"]), &[], "");
    assert_eq!(failed, vec!["scope"]);
    assert_eq!(extra, vec!["b.rs".to_owned()]);
    // Empty claims allow nothing; the reference skips the scope check instead.
    let (failed, extra) = offline_failures(&changed, &set(&[]), &[], "");
    assert_eq!(failed, vec!["scope"]);
    assert_eq!(extra, changed);
    let (failed, _) = offline_failures(
        &["a.rs".to_owned()],
        &set(&["a.rs"]),
        &["old.test.js".to_owned()],
        "+it.skip(\"x\", () => {});\n",
    );
    assert_eq!(failed, vec!["test_deleted", "test_skipped"]);
}

#[test]
fn route_overrides() {
    let code = vec!["src/main.rs".to_owned()];
    let routing = route(&code, false, false);
    assert!(!routing.access && !routing.tests && !routing.docs_only);
    let routing = route(&code, false, true);
    assert!(routing.access && routing.tests && !routing.docs_only);
    let tests = vec!["tests/x_test.rs".to_owned()];
    let routing = route(&tests, true, false);
    assert!(!routing.tests);
    let docs = vec!["README.md".to_owned(), "docs/a.txt".to_owned()];
    let routing = route(&docs, false, false);
    assert!(routing.docs_only && !routing.access && !routing.tests);
    let routing = route(&docs, false, true);
    assert!(routing.access && routing.tests);
}

// ---------- helpers: temp git repos ----------

fn git_output(repo: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn git(repo: &Path, args: &[&str]) {
    git_output(repo, args);
}

fn fresh_repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    git(dir.path(), &["config", "user.email", "t@example.com"]);
    git(dir.path(), &["config", "user.name", "T"]);
    let repo = dir.path().to_owned();
    (dir, repo)
}

fn write(repo: &Path, rel: &str, content: &str) {
    let path = repo.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn commit(repo: &Path, msg: &str) {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", msg]);
}

fn rev(repo: &Path, name: &str) -> String {
    let output = Command::new("git")
        .current_dir(repo)
        .args(["rev-parse", name])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

// ---------- helpers: running the binary ----------

struct Outcome {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_gate(
    repo: &Path,
    brief: &Path,
    base: &str,
    head: &str,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> Outcome {
    let auto_state = if extra_env.iter().any(|(key, _)| *key == "AGENT2MIND_STATE") {
        None
    } else {
        Some(tempfile::tempdir().unwrap())
    };
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gate-push"));
    cmd.arg("-C").arg(repo).arg(brief).arg(base).arg(head);
    cmd.args(args);
    if let Some(dir) = &auto_state {
        cmd.env("AGENT2MIND_STATE", dir.path());
    }
    for (key, value) in extra_env {
        cmd.env(key, value);
    }
    for key in [
        "TYPESAFE_API_KEY",
        "JEV_KEY_FILE",
        "JEV_LOG",
        "JEV_THRESHOLD",
        "JEV_URL",
    ] {
        if !extra_env.iter().any(|(env_key, _)| *env_key == key) {
            cmd.env_remove(key);
        }
    }
    let output = cmd.output().unwrap();
    Outcome {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Replace only the `ts` value on the result line with `<ts>`.
fn mask_ts(line: &str) -> String {
    let marker = ",\"ts\":\"";
    let start = line
        .rfind(marker)
        .unwrap_or_else(|| panic!("no ts field in {line:?}"));
    let rest = &line[start + marker.len()..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("unterminated ts field in {line:?}"));
    let ts = &rest[..end];
    assert_eq!(ts.len(), 20, "unexpected timestamp {ts:?}");
    format!("{},\"ts\":\"<ts>\"{}", &line[..start], &rest[end..])
}

// ---------- helpers: mock JEV ----------

fn request_complete(buf: &[u8]) -> bool {
    let Some(end) = buf.windows(4).position(|window| window == b"\r\n\r\n") else {
        return false;
    };
    let headers = String::from_utf8_lossy(&buf[..end]);
    let mut length = 0;
    for line in headers.split("\r\n").skip(1) {
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    buf.len() >= end + 4 + length
}

fn handle_mock(mut stream: TcpStream, status: u16, body: &str, tx: &mpsc::Sender<String>) {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if request_complete(&buf) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
    let reason = if status == 200 { "OK" } else { "Error" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

/// A mock JEV that answers one canned response per connection. Returns the
/// URL to point `JEV_URL` at, the received raw requests, and a hit counter.
fn start_mock(
    status: u16,
    body: &'static str,
) -> (String, mpsc::Receiver<String>, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/systemone", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    let hits = Arc::new(AtomicUsize::new(0));
    let thread_hits = hits.clone();
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    // Windows hands the listener's non-blocking mode to accepted sockets.
                    stream.set_nonblocking(false).unwrap();
                    thread_hits.fetch_add(1, Ordering::SeqCst);
                    handle_mock(stream, status, body, &tx);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() > deadline {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    (url, rx, hits)
}

fn request_body(raw: &str) -> serde_json::Value {
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
    serde_json::from_str(body).unwrap()
}

// ---------- scope escalations ----------

fn brief_file(scratch: &Path, text: &str) -> PathBuf {
    let path = scratch.join("brief.md");
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn scope_escalates() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    write(&repo, "c.js", "var c = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "a.rs", "fn a() { 1 }\n");
    write(&repo, "b.rs", "fn b() {}\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: a.rs\n- c.js\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"scope\",\"extra\":\"b.rs\"}\n"
    );
}

#[test]
fn scope_several_extra_files_match_bash() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "a.rs", "fn a() { 1 }\n");
    write(&repo, "b.rs", "fn b() {}\n");
    write(&repo, "d.rs", "fn d() {}\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: a.rs\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"scope\",\"extra\":\"b.rs d.rs\"}\n"
    );
}

#[test]
fn deleted_test_file_escalates() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    write(&repo, "foo.test.js", "test('x', () => {});\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    fs::remove_file(repo.join("foo.test.js")).unwrap();
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: a.rs, foo.test.js\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"test_deleted\",\"extra\":\"\"}\n"
    );
}

#[test]
fn added_skip_escalates() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "c.js", "var c = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "c.js", "var c = 1;\nit.skip(\"x\", () => {});\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: c.js\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"test_skipped\",\"extra\":\"\"}\n"
    );
}

#[test]
fn all_three_failures_combine_in_order() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    write(&repo, "c.js", "var c = 1;\n");
    write(&repo, "foo.test.js", "test('x', () => {});\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "a.rs", "fn a() { 1 }\n");
    write(&repo, "b.rs", "fn b() {}\n");
    write(
        &repo,
        "c.js",
        "var c = 1;\ndescribe.only(\"y\", () => {});\n",
    );
    fs::remove_file(repo.join("foo.test.js")).unwrap();
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: a.rs, c.js, foo.test.js\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"scope,test_deleted,test_skipped\",\"extra\":\"b.rs\"}\n"
    );
}

#[test]
fn exit_call_is_not_a_skip() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "lib.rs", "fn lib() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(
        &repo,
        "lib.rs",
        "fn lib() {}\nfn run() {\n    std::process::exit(1);\n}\nfn exit(code: i32) {}\n",
    );
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: lib.rs\n");
    // Plain code with no skip marker: the offline gate accepts.
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"verdict\":\"accept\""));
    // A word-start xit( call is a skip marker.
    write(
        &repo,
        "lib.rs",
        "fn lib() {}\nfn run() {\n    std::process::exit(1);\n}\nfn exit(code: i32) {}\n  xit(\"x\", function() {});\n",
    );
    commit(&repo, "head2");
    let head2 = rev(&repo, "HEAD");
    let outcome = run_gate(&repo, &brief, &base, &head2, &[], &[]);
    assert_eq!(outcome.code, 1);
    assert!(outcome.stdout.contains("\"failed\":\"test_skipped\""));
}

// ---------- errors exit 2 ----------

#[test]
fn missing_brief_exits_2() {
    let (_dir, repo) = fresh_repo();
    write(&repo, "a.rs", "fn a() {}\n");
    commit(&repo, "base");
    let sha = rev(&repo, "HEAD");
    let missing = repo.join("nope.md");
    let outcome = run_gate(&repo, &missing, &sha, &sha, &[], &[]);
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        format!(
            "{{\"verdict\":\"error\",\"reason\":\"no_brief: {}\"}}\n",
            // A JSON string: Windows path separators are escaped.
            missing.display().to_string().replace('\\', "\\\\")
        )
    );
}

#[test]
fn bad_ref_exits_2() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    commit(&repo, "base");
    let brief = brief_file(scratch.path(), "Files: a.rs\n");
    let outcome = run_gate(&repo, &brief, "does-not-exist", "HEAD", &[], &[]);
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"bad_ref: does-not-exist\"}\n"
    );
}

#[test]
fn empty_diff_exits_2() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    commit(&repo, "base");
    let sha = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: a.rs\n");
    let outcome = run_gate(&repo, &brief, &sha, &sha, &[], &[]);
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"empty_diff\"}\n"
    );
}

#[test]
fn missing_key_exits_2_when_a_question_is_needed() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/auth/x.ts", "export const x = 2;\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/auth/x.ts\n");
    let (url, _rx, hits) = start_mock(200, "{\"answers\":{\"access\":{\"noul\":1}}}");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[("JEV_URL", &url)]);
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"no_api_key\"}\n"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[test]
fn api_error_exits_2() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/auth/x.ts", "export const x = 2;\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/auth/x.ts\n");
    let (url, _rx, _hits) = start_mock(500, "{\"error\":\"down\"}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[("JEV_URL", &url), ("TYPESAFE_API_KEY", "key")],
    );
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"api_error\"}\n"
    );
}

// ---------- routing ----------

#[test]
fn docs_only_diff_accepts_without_a_request() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "README.md", "# hi\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "README.md", "# hi!\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: README.md\n");
    let log = scratch.path().join("gate.jsonl");
    let (url, rx, hits) = start_mock(200, "{\"answers\":{\"access\":{\"noul\":1}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[("JEV_URL", &url), ("JEV_LOG", log.to_str().unwrap())],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"mode\":\"docs-only\""));
    assert!(outcome.stdout.contains("\"asked\":\"none\""));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    assert!(rx.try_recv().is_err());
}

#[test]
fn plain_code_diff_is_offline_only() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/main.rs", "fn main() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/main.rs", "fn main() { 1; }\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/main.rs\n");
    let (url, _rx, hits) = start_mock(200, "{\"answers\":{\"access\":{\"noul\":1}}}");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[("JEV_URL", &url)]);
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"mode\":\"offline-only\""));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[test]
fn auth_change_asks_access() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/auth/x.ts", "export const x = 2;\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/auth/x.ts\n");
    let (url, rx, _hits) = start_mock(
        200,
        "{\"answers\":{\"access\":{\"noul\":0.95}},\"usage\":{\"tokens\":5}}",
    );
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[("JEV_URL", &url), ("TYPESAFE_API_KEY", "key")],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert_eq!(line["verdict"], "accept");
    assert_eq!(line["asked"], "access");
    assert_eq!(line["criteria"]["access"], 0.95);
    assert_eq!(line["usage"], serde_json::json!({"tokens": 5}));
    assert!(outcome.stdout.starts_with(
        "{\"verdict\":\"accept\",\"failed\":\"\",\"asked\":\"access\",\"mode\":\"questions\","
    ));
    let raw = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(raw.to_lowercase().contains("authorization: bearer key\r\n"));
    let body = request_body(&raw);
    assert_eq!(body["model"], "jev-latest");
    assert_eq!(
        body["questions"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        vec!["access"]
    );
}

#[test]
fn test_change_asks_tests() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "tests/x_test.rs", "fn x() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "tests/x_test.rs", "fn x() { 1; }\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: tests/x_test.rs\n");
    let (url, rx, _hits) = start_mock(200, "{\"answers\":{\"tests\":{\"noul\":0.8}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[("JEV_URL", &url), ("TYPESAFE_API_KEY", "key")],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert_eq!(line["asked"], "tests");
    let raw = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let body = request_body(&raw);
    assert_eq!(
        body["questions"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        vec!["tests"]
    );
}

#[test]
fn no_tests_flag_skips_test_questions() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "tests/x_test.rs", "fn x() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "tests/x_test.rs", "fn x() { 1; }\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: tests/x_test.rs\n");
    let (url, _rx, hits) = start_mock(200, "{\"answers\":{\"tests\":{\"noul\":1}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &["--no-tests"],
        &[("JEV_URL", &url)],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"mode\":\"offline-only\""));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[test]
fn all_flag_asks_both_on_plain_code() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/main.rs", "fn main() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/main.rs", "fn main() { 1; }\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/main.rs\n");
    let (url, rx, _hits) = start_mock(
        200,
        "{\"answers\":{\"access\":{\"noul\":0.9},\"tests\":{\"noul\":0.8}}}",
    );
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &["--all"],
        &[("JEV_URL", &url), ("TYPESAFE_API_KEY", "key")],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert_eq!(line["asked"], "access,tests");
    let raw = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let body = request_body(&raw);
    assert_eq!(body["questions"].as_object().unwrap().len(), 2);
}

// ---------- dry and payload ----------

#[test]
fn dry_run_prints_questions_without_sending() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/auth/x.ts", "export const x = 2;\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/auth/x.ts\n");
    let (url, _rx, hits) = start_mock(200, "{\"answers\":{\"access\":{\"noul\":1}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &["--dry"],
        &[("JEV_URL", &url)],
    );
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"dry-ok\",\"mode\":\"questions\",\"asked\":\"access\",\"files\":[\"src/auth/x.ts\"]}\n"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[test]
fn dry_run_docs_only() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "README.md", "# hi\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "README.md", "# hi!\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: README.md\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &["--dry"], &[]);
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"dry-ok\",\"mode\":\"docs-only\",\"asked\":\"none\",\"files\":[\"README.md\"]}\n"
    );
}

#[test]
fn payload_prints_request_with_capped_diff() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/auth/x.ts", "export const x = 2;\n");
    write(&repo, "big.txt", &"x".repeat(70_000));
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief_text = "Files: src/auth/x.ts, big.txt\nDo the thing.\n";
    let brief = brief_file(scratch.path(), brief_text);
    let outcome = run_gate(&repo, &brief, &base, &head, &["--payload"], &[]);
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert_eq!(line["mode"], "questions");
    assert_eq!(line["asked"], "access");
    assert_eq!(line["payload"]["model"], "jev-latest");
    assert_eq!(line["payload"]["state"]["brief"], brief_text);
    assert!(line["payload"]["questions"]["access"].is_object());
    let diff = line["payload"]["state"]["diff"].as_str().unwrap();
    assert!(!diff.is_empty());
    assert!(diff.len() <= 60_000, "diff is {} bytes", diff.len());
}

// ---------- threshold and logging ----------

fn threshold_repo() -> (
    tempfile::TempDir,
    tempfile::TempDir,
    PathBuf,
    PathBuf,
    String,
    String,
) {
    let (dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "tests/x_test.rs", "fn x() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "tests/x_test.rs", "fn x() { 1; }\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: tests/x_test.rs\n");
    (dir, scratch, repo, brief, base, head)
}

#[test]
fn threshold_below_escalates_and_logs() {
    let (_dir, _scratch, repo, brief, base, head) = threshold_repo();
    let logdir = tempfile::tempdir().unwrap();
    let log = logdir.path().join("gate.jsonl");
    let (url, _rx, _hits) = start_mock(200, "{\"answers\":{\"tests\":{\"noul\":0.69}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[
            ("JEV_URL", &url),
            ("TYPESAFE_API_KEY", "key"),
            ("JEV_LOG", log.to_str().unwrap()),
        ],
    );
    assert_eq!(outcome.code, 1, "stdout: {}", outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert_eq!(line["verdict"], "escalate");
    assert_eq!(line["failed"], "tests");
    assert_eq!(line["criteria"]["tests"], 0.69);
    assert!(outcome.stdout.starts_with(
        "{\"verdict\":\"escalate\",\"failed\":\"tests\",\"asked\":\"tests\",\"mode\":\"questions\","
    ));
    assert_eq!(fs::read_to_string(&log).unwrap(), outcome.stdout);
}

#[test]
fn threshold_at_boundary_accepts() {
    let (_dir, _scratch, repo, brief, base, head) = threshold_repo();
    let logdir = tempfile::tempdir().unwrap();
    let log = logdir.path().join("gate.jsonl");
    let (url, _rx, _hits) = start_mock(200, "{\"answers\":{\"tests\":{\"noul\":0.7}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[
            ("JEV_URL", &url),
            ("TYPESAFE_API_KEY", "key"),
            ("JEV_LOG", log.to_str().unwrap()),
        ],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"verdict\":\"accept\""));
    assert_eq!(fs::read_to_string(&log).unwrap(), outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert!(line["ts"].as_str().unwrap().ends_with('Z'));
    assert_eq!(line["repo"], repo.file_name().unwrap().to_str().unwrap());
    assert_eq!(line["base"], base);
    assert_eq!(line["head"], head);
}

#[test]
fn unwritable_log_still_prints_and_keeps_exit_code() {
    let (_dir, _scratch, repo, brief, base, head) = threshold_repo();
    let blocker = tempfile::NamedTempFile::new().unwrap();
    let bad_log = blocker.path().join("gate.jsonl");
    let (url, _rx, _hits) = start_mock(200, "{\"answers\":{\"tests\":{\"noul\":0.69}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[
            ("JEV_URL", &url),
            ("TYPESAFE_API_KEY", "key"),
            ("JEV_LOG", bad_log.to_str().unwrap()),
        ],
    );
    assert_eq!(outcome.code, 1);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    assert_eq!(line["verdict"], "escalate");
    assert_eq!(line["failed"], "tests");
}

// ---------- default key/log paths ----------

#[test]
fn default_paths_use_state_dir() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/auth/x.ts", "export const x = 2;\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/auth/x.ts\n");
    let keydir = state.path().join("jev");
    fs::create_dir_all(&keydir).unwrap();
    fs::write(keydir.join("api-key"), "state-key\r\n").unwrap();
    let (url, rx, _hits) = start_mock(200, "{\"answers\":{\"access\":{\"noul\":0.9}}}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[
            ("JEV_URL", &url),
            ("AGENT2MIND_STATE", state.path().to_str().unwrap()),
        ],
    );
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"verdict\":\"accept\""));
    let raw = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let auth = raw
        .split("\r\n")
        .find(|line| line.to_lowercase().starts_with("authorization:"))
        .unwrap();
    assert_eq!(auth, "authorization: Bearer state-key");
    let log = fs::read_to_string(state.path().join("jev/gate.jsonl")).unwrap();
    assert_eq!(log, outcome.stdout);
}

// ---------- review findings T4-R1 / T4-R2 ----------

#[test]
fn exact_question_result_preserves_answer_and_usage_order() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/main.rs", "fn main() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "src/main.rs", "fn main() { 1; }\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: src/main.rs\n");
    let (url, _rx, _hits) = start_mock(
        200,
        "{\n  \"answers\": {\n    \"tests\": { \"noul\": 1 },\n    \"access\": { \"noul\": 0.50 }\n  },\n  \"usage\": {\n    \"z\": 1,\n    \"a\": 2,\n    \"nested\": { \"y\": true, \"x\": [ \"s\", 0.50 ] }\n  }\n}",
    );
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &["--all"],
        &[("JEV_URL", &url), ("TYPESAFE_API_KEY", "key")],
    );
    assert_eq!(outcome.code, 1, "stdout: {}", outcome.stdout);
    let repo_name = repo.file_name().unwrap().to_str().unwrap();
    let expected = format!(
        "{{\"verdict\":\"escalate\",\"failed\":\"access\",\"asked\":\"access,tests\",\"mode\":\"questions\",\"criteria\":{{\"tests\":1,\"access\":0.50}},\"repo\":\"{repo_name}\",\"base\":\"{base}\",\"head\":\"{head}\",\"usage\":{{\"z\":1,\"a\":2,\"nested\":{{\"y\":true,\"x\":[\"s\",0.50]}}}},\"ts\":\"2000-01-01T00:00:00Z\"}}\n"
    );
    assert_eq!(mask_ts(&outcome.stdout), mask_ts(&expected));
    assert!(!outcome.stdout.trim_end().chars().any(char::is_whitespace));
}

#[test]
fn refused_connection_is_api_error() {
    let (_dir, _scratch, repo, brief, base, head) = threshold_repo();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let url = format!("http://{addr}/v1/systemone");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[
            ("JEV_URL", &url),
            ("TYPESAFE_API_KEY", "secret-refused-connection-key"),
        ],
    );
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"api_error\"}\n"
    );
}

#[test]
fn http_500_does_not_leak_the_key() {
    let (_dir, _scratch, repo, brief, base, head) = threshold_repo();
    let logdir = tempfile::tempdir().unwrap();
    let log = logdir.path().join("gate.jsonl");
    let secret = "sk-secret-http-500-key-do-not-leak";
    let (url, _rx, _hits) = start_mock(500, "{\"error\":\"down\"}");
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &[],
        &[
            ("JEV_URL", &url),
            ("TYPESAFE_API_KEY", secret),
            ("JEV_LOG", log.to_str().unwrap()),
        ],
    );
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"api_error\"}\n"
    );
    assert!(!outcome.stdout.contains(secret));
    assert!(!outcome.stderr.contains(secret));
    let logged = fs::read_to_string(&log).unwrap_or_default();
    assert!(!logged.contains(secret));
}

#[test]
fn payload_diff_cap_cuts_on_utf8_boundary() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "src/auth/x.ts", "export const x = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    let mut head = String::new();
    let mut straddles = false;
    for padding in 0..4 {
        write(
            &repo,
            "big.txt",
            &format!("{}{}\n", "a".repeat(padding), "😀".repeat(20_000)),
        );
        write(&repo, "src/auth/x.ts", "export const x = 2;\n");
        commit(&repo, &format!("head-{padding}"));
        head = rev(&repo, "HEAD");
        let diff = git_output(&repo, &["diff", "-U3", &base, &head]);
        let diff = String::from_utf8(diff).unwrap();
        if diff.len() > 60_000 && !diff.is_char_boundary(60_000) {
            straddles = true;
            break;
        }
    }
    assert!(straddles, "could not place a UTF-8 char across the cap");
    let brief = brief_file(scratch.path(), "Files: src/auth/x.ts, big.txt\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &["--payload"], &[]);
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
    let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
    let diff = line["payload"]["state"]["diff"].as_str().unwrap();
    assert!(!diff.is_empty());
    assert!(diff.len() <= 60_000, "diff is {} bytes", diff.len());
}

// ---------- checks that cannot run must not pass ----------

#[test]
fn brief_that_is_not_utf8_exits_2() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "b.rs", "fn b() {}\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = scratch.path().join("brief.md");
    // b.rs is outside the list; a Latin-1 byte elsewhere must not hide that.
    fs::write(&brief, b"Files: a.rs\n\nCaf\xe9\n").unwrap();
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 2, "stdout: {}", outcome.stdout);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"bad_brief: not valid UTF-8\"}\n"
    );
}

#[test]
fn unreadable_diff_exits_2() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "c.js", "var c = 1;\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "c.js", "var c = 1;\nit.skip(\"x\", () => {});\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    // Without the blob git still lists c.js as changed but cannot diff it.
    let blob = rev(&repo, "HEAD:c.js");
    fs::remove_file(repo.join(".git/objects").join(&blob[..2]).join(&blob[2..])).unwrap();
    let brief = brief_file(scratch.path(), "Files: c.js\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 2, "stdout: {}", outcome.stdout);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"git_failed: read diff\"}\n"
    );
}

/// Only the deleted-files call fails, which needs a stand-in `git` on `PATH`.
#[cfg(unix)]
#[test]
fn failed_deleted_files_listing_exits_2() {
    use std::os::unix::fs::PermissionsExt as _;

    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    write(&repo, "foo.test.js", "test('x', () => {});\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    fs::remove_file(repo.join("foo.test.js")).unwrap();
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), "Files: a.rs, foo.test.js\n");

    let path = std::env::var("PATH").unwrap();
    let bin = scratch.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let shim = bin.join("git");
    fs::write(
        &shim,
        "#!/bin/sh\ncase \" $* \" in *' --diff-filter=DR '*) exit 128 ;; esac\nPATH=\"$REAL_PATH\" exec git \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
    let shim_path = format!("{}:{path}", bin.display());
    let outcome = run_gate(
        &repo,
        &brief,
        &base,
        &head,
        &["--no-tests"],
        &[("PATH", &shim_path), ("REAL_PATH", &path)],
    );
    assert_eq!(outcome.code, 2, "stdout: {}", outcome.stdout);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"error\",\"reason\":\"git_failed: list deleted files\"}\n"
    );
}

#[test]
fn brief_without_a_files_list_exits_2() {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, "a.rs", "fn a() {}\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    write(&repo, "b.rs", "fn b() {}\n");
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    for text in ["# Task\n\nDo the thing.\n", "Files:\n\n## Goal\n"] {
        let brief = brief_file(scratch.path(), text);
        let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
        assert_eq!(outcome.code, 2, "stdout: {}", outcome.stdout);
        let line: serde_json::Value = serde_json::from_str(outcome.stdout.trim()).unwrap();
        assert_eq!(line["verdict"], "error");
        assert_eq!(
            line["reason"],
            format!("no_files_list: {}", brief.display())
        );
    }
    // The bulleted form is checked like any other list.
    let brief = brief_file(scratch.path(), "- Files: a.rs\n- Keep b.rs, c.rs as is\n");
    let outcome = run_gate(&repo, &brief, &base, &head, &[], &[]);
    assert_eq!(outcome.code, 1, "stdout: {}", outcome.stdout);
    assert!(outcome.stdout.contains("\"extra\":\"b.rs\""));
}

/// Move `from` to `to` in a fresh repo and gate it against `files`.
fn gate_a_move(from: &str, to: &str, files: &str) -> Outcome {
    let (_dir, repo) = fresh_repo();
    let scratch = tempfile::tempdir().unwrap();
    write(&repo, from, "one\ntwo\nthree\nfour\n");
    commit(&repo, "base");
    let base = rev(&repo, "HEAD");
    fs::create_dir_all(repo.join(to).parent().unwrap()).unwrap();
    fs::rename(repo.join(from), repo.join(to)).unwrap();
    commit(&repo, "head");
    let head = rev(&repo, "HEAD");
    let brief = brief_file(scratch.path(), &format!("Files: {files}\n"));
    run_gate(&repo, &brief, &base, &head, &["--no-tests"], &[])
}

#[test]
fn moved_files_are_checked_at_both_paths() {
    let outcome = gate_a_move("out/a.rs", "in/a.rs", "in/a.rs");
    assert_eq!(outcome.code, 1, "stdout: {}", outcome.stdout);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"scope\",\"extra\":\"out/a.rs\"}\n"
    );
    let outcome = gate_a_move("out/a.rs", "in/a.rs", "out/a.rs, in/a.rs");
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
}

#[test]
fn test_moved_to_a_non_test_path_is_deleted() {
    let outcome = gate_a_move("foo.test.js", "foo.js", "foo.test.js, foo.js");
    assert_eq!(outcome.code, 1, "stdout: {}", outcome.stdout);
    assert_eq!(
        outcome.stdout,
        "{\"verdict\":\"escalate\",\"failed\":\"test_deleted\",\"extra\":\"\"}\n"
    );
    let outcome = gate_a_move("foo.test.js", "bar.test.js", "foo.test.js, bar.test.js");
    assert_eq!(outcome.code, 0, "stdout: {}", outcome.stdout);
}
