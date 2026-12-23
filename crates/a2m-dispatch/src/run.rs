//! Task 2: Run lifecycle (foreground).

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::OnceLock,
    time::Duration,
};

use crate::{
    error::DispatchError,
    launch::Launcher,
    layout::Layout,
    recipes::{KNOWN_AGENTS, PRELUDE, probe_script, worker_script},
    status::{State, Status, now_is},
};

pub struct RunArgs {
    pub agent: String,
    pub branch: String,
    pub task: PathBuf,
    pub base: Option<String>,
    pub timeout: Duration,
    pub setup: bool,
}

pub const PROMPT_HEAD: &str = "You are working in a git worktree on branch '{branch}'. Complete the task below.\nRules: stay strictly within the described scope; run the project's tests/linters if available and make them pass; do not push, merge, rebase or switch branches; you may leave changes uncommitted (they are committed for you when you finish).";

/// Dependency setup in the worker environment, matching `setup_deps`.
pub fn setup_script() -> &'static str {
    static SCRIPT: OnceLock<String> = OnceLock::new();
    SCRIPT.get_or_init(|| {
        format!(
            r#"{PRELUDE}
setup_deps() {{
  if [[ -x .agent-setup.sh ]]; then ./.agent-setup.sh; return; fi
  if   [[ -f pnpm-lock.yaml ]];               then need pnpm; pnpm install --frozen-lockfile
  elif [[ -f yarn.lock ]];                    then need yarn; yarn install --frozen-lockfile
  elif [[ -f bun.lock || -f bun.lockb ]];     then need bun;  bun install --frozen-lockfile
  elif [[ -f package-lock.json ]];            then need npm;  npm ci
  elif [[ -f package.json ]];                 then need npm;  npm install
  else echo "no known dependency manifest; skipping setup"
  fi
}}
setup_deps
"#
        )
    })
}

fn git_output(dir: &Path, args: &[&str]) -> Result<Output, DispatchError> {
    Ok(Command::new("git").current_dir(dir).args(args).output()?)
}

/// Absolute worktree paths for filesystem and Git use. A relative
/// `AGENT_WT_ROOT` resolves against the main checkout, matching the reference
/// which changes directory there before resolving it. Displayed paths keep the
/// reference form (`layout.wt_path`), so only existence and file operations
/// use these helpers.
fn wt_root_abs(layout: &Layout) -> PathBuf {
    if layout.wt_root.is_absolute() {
        layout.wt_root.clone()
    } else {
        layout.main_root.join(&layout.wt_root)
    }
}

fn wt_path_abs(layout: &Layout, branch: &str) -> PathBuf {
    wt_root_abs(layout).join(Layout::slug(branch))
}

fn checked(output: Output) -> Result<String, DispatchError> {
    if !output.status.success() {
        return Err(DispatchError::Git(
            String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .to_owned(),
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| DispatchError::Git(e.to_string()))
}

fn git(dir: &Path, args: &[&str]) -> Result<String, DispatchError> {
    checked(git_output(dir, args)?)
}

fn write_status(worktree: &Path, status: &Status) -> Result<(), DispatchError> {
    Ok(fs::write(
        worktree.join(".agent-status"),
        format!("{}\n", status.to_line()),
    )?)
}

/// Validate without creating any run artifacts; return the absolute task and base.
pub fn validate(
    args: &RunArgs,
    layout: &Layout,
    launcher: &dyn Launcher,
) -> Result<(PathBuf, String), DispatchError> {
    let agent = &args.agent;
    let branch = &args.branch;
    let root = &layout.main_root;
    let null = if cfg!(windows) {
        Path::new("NUL")
    } else {
        Path::new("/dev/null")
    };
    if !KNOWN_AGENTS.contains(&agent.as_str())
        && launcher.run(
            root,
            &probe_script(agent),
            std::slice::from_ref(agent),
            None,
            null,
        )? != 0
    {
        return Err(DispatchError::Refused(format!("unknown agent '{agent}'")));
    }
    if !args.task.is_file() {
        return Err(DispatchError::Refused(format!(
            "task file not found: {}",
            args.task.display()
        )));
    }
    let task = fs::canonicalize(&args.task)?;
    let base = match args.base.as_deref().filter(|s| !s.is_empty()) {
        Some(base) => base.to_owned(),
        None => {
            let symbolic = git_output(root, &["symbolic-ref", "--short", "-q", "HEAD"])?;
            if symbolic.status.success() {
                checked(symbolic)?
            } else {
                git(root, &["rev-parse", "HEAD"])?
            }
            .trim_end()
            .to_owned()
        }
    };
    if !git_output(
        root,
        &["rev-parse", "--verify", "-q", &format!("{base}^{{commit}}")],
    )?
    .status
    .success()
    {
        return Err(DispatchError::Refused(format!("base '{base}' not found")));
    }
    let worktree_display = layout.wt_path(branch);
    if wt_path_abs(layout, branch).exists() {
        return Err(DispatchError::Refused(format!(
            "worktree already exists: {} (agent-dispatch clean {branch})",
            worktree_display.display()
        )));
    }
    if git_output(
        root,
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?
    .status
    .success()
    {
        return Err(DispatchError::Refused(format!(
            "branch '{branch}' already exists"
        )));
    }

    Ok((task, base))
}

pub fn run_foreground(
    args: &RunArgs,
    layout: &Layout,
    launcher: &dyn Launcher,
    out: &mut dyn Write,
) -> Result<State, DispatchError> {
    let (task, base) = validate(args, layout, launcher)?;
    let agent = &args.agent;
    let branch = &args.branch;
    let root = &layout.main_root;
    let worktree = wt_path_abs(layout, branch);
    let worktree_display = layout.wt_path(branch);
    fs::create_dir_all(wt_root_abs(layout))?;
    let mut lock = fd_lock::RwLock::new(
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(layout.common_dir.join("agent-dispatch.lock"))?,
    );
    {
        let _guard = lock.write()?;
        let exclude = layout.common_dir.join("info/exclude");
        fs::create_dir_all(exclude.parent().expect("exclude has parent"))?;
        let existing = match fs::read_to_string(&exclude) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        let mut file = OpenOptions::new().create(true).append(true).open(exclude)?;
        if !existing.is_empty() && !existing.ends_with('\n') {
            writeln!(file)?;
        }
        for name in [
            ".agent-task.md",
            ".agent.log",
            ".agent-status",
            ".agent-prompt",
        ] {
            if !existing.lines().any(|line| line == name) {
                writeln!(file, "{name}")?;
            }
        }
        checked(
            Command::new("git")
                .current_dir(root)
                .args(["worktree", "add", "-q", "-b", branch])
                .arg(&worktree)
                .arg(&base)
                .output()?,
        )?;
    }

    fs::copy(task, worktree.join(".agent-task.md"))?;
    let mut status = Status {
        state: State::Running,
        exit: None,
        agent: agent.clone(),
        base: base.clone(),
        started: now_is(),
        finished: None,
        commits: None,
    };
    write_status(&worktree, &status)?;
    let log = worktree.join(".agent.log");
    if args.setup {
        writeln!(
            OpenOptions::new().create(true).append(true).open(&log)?,
            "== setup ({}) ==",
            now_is()
        )?;
        if launcher.run(&worktree, setup_script(), &[], None, &log)? != 0 {
            status.state = State::SetupFailed;
            write_status(&worktree, &status)?;
            return Err(DispatchError::Refused(format!(
                "dependency setup failed, see {}",
                worktree_display.join(".agent.log").display()
            )));
        }
    }
    let task_text = fs::read_to_string(worktree.join(".agent-task.md"))?;
    fs::write(
        worktree.join(".agent-prompt"),
        format!(
            "{}\n\n{}",
            PROMPT_HEAD.replace("{branch}", branch),
            task_text.trim_end_matches('\n')
        ),
    )?;
    writeln!(
        OpenOptions::new().create(true).append(true).open(&log)?,
        "== {agent} ({}) ==",
        now_is()
    )?;
    let rc = launcher.run(
        &worktree,
        &worker_script(agent),
        std::slice::from_ref(agent),
        Some(args.timeout),
        &log,
    )?;
    status.state = match rc {
        124 | 137 => State::Timeout,
        0 => State::Done,
        _ => State::Failed,
    };
    git(&worktree, &["add", "-A"])?;
    let staged = git_output(&worktree, &["diff", "--cached", "--quiet"])?;
    if staged.status.code() == Some(1) {
        let email = git_output(&worktree, &["config", "user.email"])?;
        let mut commit = Command::new("git");
        commit.current_dir(&worktree);
        if email.stdout.iter().all(u8::is_ascii_whitespace) {
            commit.args([
                "-c",
                &format!("user.name=agent-{agent}"),
                "-c",
                &format!("user.email=agent-{agent}@localhost"),
            ]);
        }
        checked(
            commit
                .args([
                    "commit",
                    "-q",
                    "-m",
                    &format!("agent({agent}): {branch}"),
                    "-m",
                    &format!("Task: {}", task_text.split('\n').next().unwrap_or_default()),
                ])
                .output()?,
        )?;
    } else {
        checked(staged)?;
    }
    let count = git(
        &worktree,
        &["rev-list", "--count", &format!("{base}..HEAD")],
    )?;
    let ahead = count
        .trim()
        .parse()
        .map_err(|e: std::num::ParseIntError| DispatchError::Git(e.to_string()))?;
    status.exit = Some(rc);
    status.finished = Some(now_is());
    status.commits = Some(ahead);
    write_status(&worktree, &status)?;
    writeln!(
        out,
        "[{}] {agent} on '{branch}' (exit {rc}), {ahead} commit(s) ahead of {base}",
        status.state.as_str()
    )?;
    let stat = git(
        &worktree,
        &["--no-pager", "diff", "--stat", &format!("{base}...HEAD")],
    )?;
    let lines: Vec<_> = stat.split_inclusive('\n').collect();
    for line in &lines[lines.len().saturating_sub(20)..] {
        out.write_all(line.as_bytes())?;
    }
    writeln!(out, "worktree: {}", worktree_display.display())?;
    writeln!(out, "review:   git diff {base}...{branch}")?;
    Ok(status.state)
}
