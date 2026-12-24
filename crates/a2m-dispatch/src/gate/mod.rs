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

use serde::de::{self, MapAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

use crate::env::Env;
use crate::layout::state_dir;

const JEV_URL_DEFAULT: &str = "https://api.typesafe.ai/v1/systemone";
const DIFF_CAP_BYTES: usize = 60000;

/// A JSON value that preserves object entry order and the server's exact
/// scalar tokens. `serde_json`'s own `Map` sorts keys and has no
/// `preserve_order` feature here; scalars stay as `RawValue` so numbers such
/// as `0.50` are rendered verbatim, as `jq` does in the reference gate.
#[derive(Debug, Clone)]
enum Ordered {
    Raw(Box<RawValue>),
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
            Ordered::Raw(raw) => raw.serialize(serializer),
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

struct OrderedObject(Vec<(String, Ordered)>);

impl<'de> Deserialize<'de> for OrderedObject {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct OrderedObjectVisitor;

        impl<'de> Visitor<'de> for OrderedObjectVisitor {
            type Value = OrderedObject;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut entries = Vec::new();
                while let Some(key) = map.next_key::<String>()? {
                    let value = map.next_value::<Box<RawValue>>()?;
                    entries.push((key, parse_ordered(&value).map_err(de::Error::custom)?));
                }
                Ok(OrderedObject(entries))
            }
        }

        deserializer.deserialize_map(OrderedObjectVisitor)
    }
}

fn parse_ordered(raw: &RawValue) -> Result<Ordered, serde_json::Error> {
    let text = raw.get();
    match text.as_bytes().first() {
        Some(b'{') => Ok(Ordered::Object(
            serde_json::from_str::<OrderedObject>(text)?.0,
        )),
        Some(b'[') => {
            let items: Vec<Box<RawValue>> = serde_json::from_str(text)?;
            let items = items
                .iter()
                .map(|item| parse_ordered(item))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Ordered::Array(items))
        }
        _ => Ok(Ordered::Raw(raw.to_owned())),
    }
}

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = Box::<RawValue>::deserialize(deserializer)?;
        parse_ordered(&raw).map_err(de::Error::custom)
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
    // `--no-renames` lists a moved file's old path too, so scope covers both.
    let Some(actual) = git_text(
        repo_path,
        &["diff", "--no-renames", "--name-only", &base, &head],
    ) else {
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
    // Every input below must be read in full: a check that saw nothing would pass.
    let brief_text = match fs::read_to_string(&brief) {
        Ok(text) => text,
        Err(cause) if cause.kind() == std::io::ErrorKind::InvalidData => {
            return error("bad_brief: not valid UTF-8");
        }
        Err(_) => return error(&format!("no_brief: {brief}")),
    };
    let claimed = scope::claimed_files(&brief_text);
    if claimed.is_empty() {
        return error(&format!("no_files_list: {brief}"));
    }
    let Some(deleted_all) = git_text(
        repo_path,
        &[
            "diff",
            "-M",
            "--diff-filter=DR",
            "--name-status",
            &base,
            &head,
        ],
    ) else {
        return error("git_failed: list deleted files");
    };
    let deleted: Vec<String> = deleted_all
        .split('\n')
        .filter_map(|line| scope::deleted_test(line.strip_suffix('\r').unwrap_or(line)))
        .map(str::to_owned)
        .collect();
    let Some(full_diff) = git_text(repo_path, &["diff", "-U3", &base, &head]) else {
        return error("git_failed: read diff");
    };
    let (failed, extra) = scope::offline_failures(&changed, &claimed, &deleted, &full_diff);
    if !failed.is_empty() {
        let extra_text = extra.join(" ");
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
    let mut nouls: Vec<(&str, &RawValue, f64)> = Vec::with_capacity(answers.len());
    for (name, answer) in answers {
        let noul = match answer {
            Ordered::Object(fields) => fields
                .iter()
                .find_map(|(key, value)| (key == "noul").then_some(value)),
            _ => None,
        };
        let Some(Ordered::Raw(raw)) = noul else {
            return error("bad_response");
        };
        let Some(value) = raw
            .get()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
        else {
            return error("bad_response");
        };
        nouls.push((name.as_str(), raw.as_ref(), value));
    }
    let accept = nouls.iter().all(|(_, _, noul)| *noul >= threshold);
    let failed_names: Vec<&str> = nouls
        .iter()
        .filter(|(_, _, noul)| *noul < threshold)
        .map(|(name, _, _)| *name)
        .collect();
    let criteria_entries: Vec<(String, Ordered)> = nouls
        .iter()
        .map(|(name, raw, _)| ((*name).to_owned(), Ordered::Raw((*raw).to_owned())))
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
