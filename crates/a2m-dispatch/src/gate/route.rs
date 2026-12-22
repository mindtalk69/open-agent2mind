//! Stage 2: question routing, ported from `reference/gate-push.sh`.

/// Which questions (if any) a diff needs answered.
pub struct Route {
    /// True when every changed file is documentation.
    pub docs_only: bool,
    /// True when request-handling code changed.
    pub access: bool,
    /// True when test files changed.
    pub tests: bool,
}

fn is_docs_only(path: &str) -> bool {
    path.ends_with(".md")
        || path.ends_with(".mdx")
        || path.ends_with(".txt")
        || path.starts_with("docs/")
        || path.starts_with("reports/")
}

fn is_request_handling_basename(basename: &str) -> bool {
    [
        ".controller.ts",
        ".controllers.ts",
        ".route.ts",
        ".routes.ts",
        ".guard.ts",
        ".middleware.ts",
        ".policy.ts",
        ".proxy.ts",
    ]
    .iter()
    .any(|suffix| basename.ends_with(suffix))
}

fn is_request_handling_path(path: &str) -> bool {
    [
        "/auth/",
        "/guards/",
        "/middleware/",
        "/permissions/",
        "/policy/",
        "/proxy/",
    ]
    .iter()
    .any(|part| path.contains(part))
}

/// Reference `grep -qiE '(\.test\.|\.spec\.|_test\.|/test/|/tests/|__tests__)'`.
fn touches_tests(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.contains(".test.")
        || lower.contains(".spec.")
        || lower.contains("_test.")
        || lower.contains("/test/")
        || lower.contains("/tests/")
        || lower.contains("__tests__")
}

/// Route `files` to questions, applying the `--no-tests` (`no_tests`) and
/// `--all` (`all`) overrides exactly as the reference does.
pub fn route(files: &[String], no_tests: bool, all: bool) -> Route {
    let docs_only = files.iter().all(|file| is_docs_only(file));
    let mut access = false;
    let mut tests = false;
    for file in files {
        let basename = file.rsplit('/').next().unwrap_or(file);
        if is_request_handling_basename(basename) || is_request_handling_path(file) {
            access = true;
        }
        if touches_tests(file) {
            tests = true;
        }
    }
    if no_tests {
        tests = false;
    }
    if all {
        access = true;
        tests = !no_tests;
    }
    if docs_only && !all {
        access = false;
        tests = false;
    }
    Route {
        docs_only,
        access,
        tests,
    }
}
