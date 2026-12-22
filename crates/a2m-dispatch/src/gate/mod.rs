//! `gate-push`: pre-push gate, ported from `reference/gate-push.sh`.
//!
//! Same CLI, output lines, and exit codes (0 accept, 1 escalate, 2 error).

pub mod jev;
pub mod route;
pub mod scope;

use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::env::Env;
use crate::layout::state_dir;

const JEV_URL_DEFAULT: &str = "https://api.typesafe.ai/v1/systemone";
const DIFF_CAP_BYTES: usize = 60000;

/// A JSON value that preserves object entry order and the original integer
/// versus floating-point number representation. `serde_json`'s own `Map`
/// sorts keys and has no `preserve_order` feature here, while the reference
/// gate copies answer and usage objects through `jq` in server order.
#[derive(Debug, Clone)]
enum Ordered {
    Null,
    Bool(bool),
    Number(serde_json::Number),
    String(String),
    Array(Vec<Ordered>),
    Object(Vec<(String, Ordered)>),
}

impl Ordered {
    fn get(&self, key: &str) -> Option<&Ordered> {
        match self {
            Ordered::Object(entries) => entries
                .iter()
                .find_map(|(name, value)| (name == key).then_some(value)),
            _ => None,
        }
    }
}

impl Serialize for Ordered {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Ordered::Null => serializer.serialize_unit(),
            Ordered::Bool(value) => serializer.serialize_bool(*value),
            Ordered::Number(number) => number.serialize(serializer),
            Ordered::String(value) => serializer.serialize_str(value),
            Ordered::Array(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Ordered::Object(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

struct OrderedVisitor;

impl<'de> Visitor<'de> for OrderedVisitor {
    type Value = Ordered;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(Ordered::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(Ordered::Number(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(Ordered::Number(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        serde_json::Number::from_f64(value)
            .map(Ordered::Number)
            .ok_or_else(|| E::custom("non-finite number"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(Ordered::String(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(Ordered::String(value))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(Ordered::Null)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(Ordered::Null)
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ordered::deserialize(deserializer)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<Ordered>()? {
            items.push(item);
        }
        Ok(Ordered::Array(items))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entries = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value::<Ordered>()?;
            entries.push((key, value));
        }
        Ok(Ordered::Object(entries))
    }
}

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(OrderedVisitor)
    }
}

/// Render an object with the reference key order. `serde_json` maps sort
/// keys, so fields are joined by hand; values are pre-rendered JSON.
fn obj(fields: &[(&str, String)]) -> String {
    let mut out = String::from("{");
    for (index, (key, value)) in fields.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&serde_json::Value::String((*key).to_owned()).to_string());
        out.push(':');
        out.push_str(value);
    }
    out.push('}');
    out
}

fn strv(value: &str) -> String {
    serde_json::Value::String(value.to_owned()).to_string()
}

fn error(reason: &str) -> i32 {
    println!(
        "{}",
        obj(&[("verdict", strv("error")), ("reason", strv(reason))])
    );
    2
}

/// Print the verdict line, then append it to the log (creating the parent
/// directory). A log failure still leaves the printed line and exit code.
fn emit(line: &str, log: &Path) {
    println!("{line}");
    if let Some(parent) = log.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(file, "{line}");
    }
}

fn git(repo: &Path, args: &[String]) -> Option<Vec<u8>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

fn git_text(repo: &Path, args: &[&str]) -> Option<String> {
    git(
        repo,
        &args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>(),
    )
    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// First 60000 bytes of the diff, cut on a UTF-8 boundary.
fn cap_diff(diff: &str) -> &str {
    if diff.len() <= DIFF_CAP_BYTES {
        return diff;
    }
    let mut end = DIFF_CAP_BYTES;
    while !diff.is_char_boundary(end) {
        end -= 1;
    }
    &diff[..end]
}

fn read_key(env: &Env) -> String {
    if let Some(key) = env.get("TYPESAFE_API_KEY") {
        return key.to_owned();
    }
    let path = env
        .get("JEV_KEY_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| state_dir(env).join("jev/api-key"));
    let Ok(mut bytes) = fs::read(&path) else {
        return String::new();
    };
    bytes.retain(|byte| *byte != b'\r');
    while bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `gate-push -C <repo> <brief> <base> <head> [--dry] [--payload] [--no-tests] [--all]`.
pub fn main(argv: Vec<String>) -> i32 {
    let env = Env::from_process();
    let mut repo = ".".to_owned();
    let mut brief = String::new();
    let mut base = String::new();
    let mut head = String::new();
    let mut dry = false;
    let mut payload = false;
    let mut no_tests = false;
    let mut all = false;
    let mut args = argv.iter().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-C" => match args.next() {
                Some(value) => repo = value.clone(),
                None => {
                    return error("usage: gate-push -C <repo> <brief> <base> <head>");
                }
            },
            "--dry" => dry = true,
            "--payload" => {
                payload = true;
                dry = true;
            }
            "--no-tests" => no_tests = true,
            "--all" => all = true,
            _ => {
                if brief.is_empty() {
                    brief = arg.clone();
                } else if base.is_empty() {
                    base = arg.clone();
                } else {
                    head = arg.clone();
                }
            }
        }
    }

    if brief.is_empty() || base.is_empty() || head.is_empty() {
        return error("usage: gate-push -C <repo> <brief> <base> <head>");
    }
    if fs::File::open(&brief).is_err() {
        return error(&format!("no_brief: {brief}"));
    }
    for name in [&base, &head] {
        if git(
            Path::new(&repo),
            &[
                "rev-parse".to_owned(),
                "--verify".to_owned(),
                "-q".to_owned(),
                format!("{name}^{{commit}}"),
            ],
        )
        .is_none()
        {
            return error(&format!("bad_ref: {name}"));
        }
    }
    let Some(toplevel) = git_text(Path::new(&repo), &["rev-parse", "--show-toplevel"]) else {
        return error(&format!("bad_ref: {repo}"));
    };
    let toplevel = toplevel.trim_end_matches(['\r', '\n']).to_owned();
    let repo_path = Path::new(&toplevel);
    let repo_name = repo_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    // ---------- stage 1: offline checks ----------
    let Some(actual) = git_text(repo_path, &["diff", "--name-only", &base, &head]) else {
        return error(&format!("bad_ref: {base}"));
    };
    let changed: Vec<String> = actual
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    if changed.is_empty() {
        return error("empty_diff");
    }
    let brief_text = fs::read_to_string(&brief).unwrap_or_default();
    let claimed = scope::claimed_files(&brief_text);
    let deleted_all = git_text(
        repo_path,
        &["diff", "--diff-filter=D", "--name-only", &base, &head],
    )
    .unwrap_or_default();
    let deleted: Vec<String> = deleted_all
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty() && scope::is_test_path(line))
        .map(str::to_owned)
        .collect();
    let full_diff = git_text(repo_path, &["diff", "-U3", &base, &head]).unwrap_or_default();
    let (failed, extra) = scope::offline_failures(&changed, &claimed, &deleted, &full_diff);
    if !failed.is_empty() {
        let extra_text = if extra.is_empty() {
            String::new()
        } else {
            extra.join(" ") + " "
        };
        println!(
            "{}",
            obj(&[
                ("verdict", strv("escalate")),
                ("failed", strv(&failed.join(","))),
                ("extra", strv(&extra_text)),
            ])
        );
        return 1;
    }

    // ---------- stage 2: route the questions ----------
    let routing = route::route(&changed, no_tests, all);
    let mut asked = String::new();
    if routing.access {
        asked.push_str("access,");
    }
    if routing.tests {
        asked.push_str("tests,");
    }
    asked = asked.strip_suffix(',').unwrap_or("").to_owned();
    let mode_offline = if routing.docs_only {
        "docs-only"
    } else {
        "offline-only"
    };

    let log = env
        .get("JEV_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|| state_dir(&env).join("jev/gate.jsonl"));

    if dry && !payload {
        let files = serde_json::Value::Array(
            changed
                .iter()
                .map(|file| serde_json::Value::String(file.clone()))
                .collect(),
        );
        let mode = if asked.is_empty() {
            mode_offline
        } else {
            "questions"
        };
        println!(
            "{}",
            obj(&[
                ("verdict", strv("dry-ok")),
                ("mode", strv(mode)),
                (
                    "asked",
                    strv(if asked.is_empty() { "none" } else { &asked })
                ),
                ("files", files.to_string()),
            ])
        );
        return 0;
    }
    if asked.is_empty() && !payload {
        let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        emit(
            &obj(&[
                ("verdict", strv("accept")),
                ("failed", strv("")),
                ("asked", strv("none")),
                ("mode", strv(mode_offline)),
                ("criteria", "{}".to_owned()),
                ("repo", strv(&repo_name)),
                ("base", strv(&base)),
                ("head", strv(&head)),
                ("ts", strv(&ts)),
            ]),
            &log,
        );
        return 0;
    }

    // ---------- stage 3: ask ----------
    let mut question_fields: Vec<(&str, String)> = Vec::new();
    if routing.access {
        question_fields.push((
            "access",
            obj(&[
                ("type", strv("noul")),
                (
                    "instructions",
                    strv(
                        "Does this change reject unauthorised callers, with tests that assert the rejection?",
                    ),
                ),
            ]),
        ));
    }
    if routing.tests {
        question_fields.push((
            "tests",
            obj(&[
                ("type", strv("noul")),
                (
                    "instructions",
                    strv(
                        "Do the tests in this change meaningfully cover the behaviour the brief describes?",
                    ),
                ),
            ]),
        ));
    }
    let questions = obj(&question_fields);
    let state = obj(&[
        ("brief", strv(&brief_text)),
        ("diff", strv(cap_diff(&full_diff))),
    ]);
    let url = env.get("JEV_URL").unwrap_or(JEV_URL_DEFAULT);

    if payload {
        let payload_text = format!(
            "{{\"model\":{},\"state\":{},\"questions\":{questions}}}",
            strv("jev-latest"),
            state,
        );
        let mode = if routing.docs_only {
            "docs-only"
        } else {
            "questions"
        };
        println!(
            "{}",
            obj(&[
                ("mode", strv(mode)),
                ("asked", strv(&asked)),
                ("payload", payload_text),
            ])
        );
        return 0;
    }

    let key = read_key(&env);
    if key.is_empty() {
        return error("no_api_key");
    }
    let payload_value: serde_json::Value = serde_json::from_str(&format!(
        "{{\"model\":{},\"state\":{},\"questions\":{questions}}}",
        strv("jev-latest"),
        state,
    ))
    .unwrap_or(serde_json::Value::Null);
    let response_body = match jev::ask(url, &key, &payload_value) {
        Ok(body) => body,
        Err(reason) => return error(&reason),
    };
    let response: Ordered = match serde_json::from_str(&response_body) {
        Ok(response) => response,
        Err(_) => return error("bad_response"),
    };

    let threshold: f64 = match env.get("JEV_THRESHOLD").unwrap_or("0.7").parse() {
        Ok(threshold) => threshold,
        Err(_) => return error("bad_response"),
    };
    let Some(Ordered::Object(answers)) = response.get("answers") else {
        return error("bad_response");
    };
    if answers.is_empty() {
        return error("bad_response");
    }
    let mut nouls: Vec<(&str, &serde_json::Number, f64)> = Vec::with_capacity(answers.len());
    for (name, answer) in answers {
        let noul = match answer {
            Ordered::Object(fields) => fields
                .iter()
                .find_map(|(key, value)| (key == "noul").then_some(value)),
            _ => None,
        };
        let Some(Ordered::Number(number)) = noul else {
            return error("bad_response");
        };
        let Some(value) = number.as_f64() else {
            return error("bad_response");
        };
        nouls.push((name.as_str(), number, value));
    }
    let accept = nouls.iter().all(|(_, _, noul)| *noul >= threshold);
    let failed_names: Vec<&str> = nouls
        .iter()
        .filter(|(_, _, noul)| *noul < threshold)
        .map(|(name, _, _)| *name)
        .collect();
    let criteria_entries: Vec<(String, Ordered)> = nouls
        .iter()
        .map(|(name, number, _)| ((*name).to_owned(), Ordered::Number((*number).clone())))
        .collect();
    let criteria = serde_json::to_string(&Ordered::Object(criteria_entries))
        .unwrap_or_else(|_| "{}".to_owned());

    let mut fields: Vec<(&str, String)> = vec![
        ("verdict", strv(if accept { "accept" } else { "escalate" })),
        ("failed", strv(&failed_names.join(","))),
        ("asked", strv(&asked)),
        ("mode", strv("questions")),
        ("criteria", criteria),
        ("repo", strv(&repo_name)),
        ("base", strv(&base)),
        ("head", strv(&head)),
    ];
    if let Some(usage) = response.get("usage") {
        let rendered = serde_json::to_string(usage).unwrap_or_else(|_| "null".to_owned());
        fields.push(("usage", rendered));
    }
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    fields.push(("ts", strv(&ts)));
    emit(&obj(&fields), &log);
    i32::from(!accept)
}
