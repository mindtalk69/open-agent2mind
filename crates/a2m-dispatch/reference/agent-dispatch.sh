#!/usr/bin/env bash
# agent2mind: shared CLI dir (kimi lives in .agents/bin)
export PATH="/home/mlk/projects/agent2mind/.agents/bin:$PATH"
# agent-dispatch — hand a task to a headless coding agent in its own git worktree.
#
#   agent-dispatch init                                  set up tasks/ in the current repo
#   agent-dispatch run   <agent> <branch> <task-file> [options]
#   agent-dispatch list                                  show agent worktrees and their state
#   agent-dispatch log   <branch> [lines]                tail an agent's log
#   agent-dispatch clean <branch> [--force]              remove worktree + branch
#
# Agents: codex | opencode | pi | dsh | agy | muse | grok | claude | codebuddy | hermes | goose | kimi | cline | qwen
#
# run options:
#   --base <ref>      branch/commit to start from (default: current branch of the main checkout)
#   --timeout <dur>   kill the agent after this long (default: $AGENT_TIMEOUT or 30m)
#   --no-setup        skip dependency install / .agent-setup.sh
#   --bg              run detached and return immediately
#
# Environment overrides:
#   AGENT_WT_ROOT     where worktrees go (default: <repo>/../.worktrees/<repo-name>)
#   AGENT_TIMEOUT     default timeout (e.g. 45m)
#   AGENT_TEMPLATE    task template used by init (default: /usr/local/share/agent-dispatch/TEMPLATE.md)
#   CODEX_FLAGS OPENCODE_FLAGS PI_FLAGS DSH_FLAGS AGY_FLAGS MUSE_FLAGS GROK_FLAGS CLAUDE_FLAGS CODEBUDDY_FLAGS HERMES_FLAGS   per-agent CLI flags
#
# Per-project setup hook: if the repo has an executable .agent-setup.sh, it runs instead of
# the automatic npm/pnpm/yarn/bun install (use it for Python, Flutter, etc.).
[ -f "$HOME/.config/agent2mind/env.sh" ] && . "$HOME/.config/agent2mind/env.sh"
set -euo pipefail

die()  { echo "agent-dispatch: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "'$1' not found in PATH"; }

repo_root() { git rev-parse --show-toplevel 2>/dev/null || die "not inside a git repository"; }
# The main checkout, even when called from inside a worktree.
main_root() { dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null || die "not inside a git repository")"; }
wt_root() { local m; m=$(main_root); echo "${AGENT_WT_ROOT:-$(dirname "$m")/.worktrees/$(basename "$m")}"; }
slug()    { echo "${1//\//-}"; }
wt_path() { echo "$(wt_root)/$(slug "$1")"; }

ensure_excludes() {
  local ex; ex="$(git rev-parse --path-format=absolute --git-common-dir)/info/exclude"
  mkdir -p "$(dirname "$ex")"
  local p
  for p in .agent-task.md .agent.log .agent-status; do
    grep -qxF "$p" "$ex" 2>/dev/null || echo "$p" >> "$ex"
  done
}

setup_deps() {
  if [[ -x .agent-setup.sh ]]; then ./.agent-setup.sh; return; fi
  if   [[ -f pnpm-lock.yaml ]];               then need pnpm; pnpm install --frozen-lockfile
  elif [[ -f yarn.lock ]];                    then need yarn; yarn install --frozen-lockfile
  elif [[ -f bun.lock || -f bun.lockb ]];     then need bun;  bun install --frozen-lockfile
  elif [[ -f package-lock.json ]];            then need npm;  npm ci
  elif [[ -f package.json ]];                 then need npm;  npm install
  else echo "no known dependency manifest; skipping setup"
  fi
}

# agent2mind: an agent without its own branch runs the argv template A2M_RUN_<ID> from env.sh
# (written by agent2mind; word-split, never eval'd). Always returns 0 so set -e never trips on it.
run_template() {
  local id v
  [[ $1 =~ ^[a-z][a-z0-9_-]{1,24}$ ]] || return 0
  id=$(printf %s "$1" | tr 'a-z-' 'A-Z_'); v="A2M_RUN_$id"
  printf %s "${!v:-}"; return 0
}

# shellcheck disable=SC2086  # *_FLAGS are intentionally word-split
run_agent() {
  local agent=$1 prompt=$2
  declare -F a2m_agent_env >/dev/null && a2m_agent_env "$agent"
  case $agent in
    codex)    need codex;    codex exec ${CODEX_FLAGS:---approve-for-me} "$prompt" ;;
    opencode) need opencode; opencode run ${OPENCODE_FLAGS:--m opencode/deepseek-v4.1-flash-free} "$prompt" ;;
    pi)       need pi;       pi ${PI_FLAGS:-} -p "$prompt" ;;
    dsh)      need dsh;      dsh ${DSH_FLAGS:---profile headless} "$prompt" ;;
    agy)      need agy; need script
              # agy -p hangs / prints nothing without a TTY, so fake one with script(1).
              # Headless agy can't answer approval prompts: AGY_FLAGS must enable auto-approve
              # (check `agy --help` for your version's flag).
              SHELL=/bin/bash script -qec "agy -p $(printf %q "$prompt") ${AGY_FLAGS:---dangerously-skip-permissions}" /dev/null ;;
    muse)     need muse;     muse exec ${MUSE_FLAGS:---disable-approval --trust-workspace} "$prompt" ;;
    grok)     need grok;     grok ${GROK_FLAGS:---always-approve} -p "$prompt" </dev/null ;;
    claude)   need claude;   claude -p ${CLAUDE_FLAGS:---permission-mode acceptEdits} "$prompt" ;;
    codebuddy) need codebuddy; codebuddy -p ${CODEBUDDY_FLAGS:---dangerously-skip-permissions} "$prompt" ;;
    hermes)   need hermes;   hermes ${HERMES_FLAGS:-} --oneshot "$prompt" ;;
    goose)    need goose;    AZURE_OPENAI_ENDPOINT="${AZURE_OPENAI_ENDPOINT%/openai/v1}" goose run ${GOOSE_FLAGS:-} -t "$prompt" ;;
    kimi)     need kimi;     kimi ${KIMI_FLAGS:---auto} -p "$prompt" </dev/null ;;
    # cline/qwen: agent2mind's CLINE_FLAGS/QWEN_FLAGS carry only "--model ...", so the headless approval flag is
    # always passed here and the env flags are appended (unlike the agents whose *_FLAGS replace the default).
    # cline: positional prompt = act mode; -y auto-approves tools (unattended run in its own worktree).
    cline)    need cline;    cline -y ${CLINE_FLAGS:-} "$prompt" </dev/null ;;
    # qwen: -p/--print = non-interactive; bypass_permissions lets it edit files and run commands headless.
    copilot)   need copilot; copilot -s -p "$prompt" --yolo ${COPILOT_FLAGS:-} </dev/null ;;
    qwen)     need qwen;     qwen -p "$prompt" --permission-mode bypass_permissions ${QWEN_FLAGS:-} </dev/null ;;
    aider)    need aider;    aider --yes-always --no-auto-commits --no-pretty --no-stream ${AIDER_FLAGS:-} --message "$prompt" </dev/null ;;
    *) local tpl fv; tpl=$(run_template "$agent")
       [[ -n $tpl ]] || die "unknown agent '$agent' (no $agent) branch and no A2M_RUN_ template in env.sh)"
       fv="$(printf %s "$agent" | tr 'a-z-' 'A-Z_')_FLAGS"
       local -; set -f
       need "${tpl%% *}"; $tpl ${!fv:-} "$prompt" </dev/null ;;
  esac
}

cmd_init() {
  cd "$(repo_root)"
  local tpl=${AGENT_TEMPLATE:-/usr/local/share/agent-dispatch/TEMPLATE.md}
  mkdir -p tasks
  if   [[ -f tasks/TEMPLATE.md ]]; then echo "tasks/TEMPLATE.md already exists, kept"
  elif [[ -f $tpl ]];              then cp "$tpl" tasks/TEMPLATE.md; echo "created tasks/TEMPLATE.md"
  else die "template not found: $tpl"
  fi
  touch .gitignore
  if ! grep -qxF 'tasks/*' .gitignore; then
    printf '\n# agent-dispatch task files\ntasks/*\n!tasks/TEMPLATE.md\n' >> .gitignore
    echo "added tasks/ rules to .gitignore"
  fi
  echo "ready: write tasks/<branch>.md, then: agent-dispatch run <agent> <branch> tasks/<branch>.md --bg"
}

cmd_run() {
  local usage="usage: agent-dispatch run <agent> <branch> <task-file> [--base ref] [--timeout dur] [--no-setup] [--bg]"
  (( $# >= 3 )) || die "$usage"
  local agent=$1 branch=$2 task=$3; shift 3
  local base="" tmo="${AGENT_TIMEOUT:-30m}" setup=1 bg=0
  while (( $# )); do
    case $1 in
      --base)     [[ $# -ge 2 ]] || die "$usage"; base=$2; shift 2 ;;
      --timeout)  [[ $# -ge 2 ]] || die "$usage"; tmo=$2;  shift 2 ;;
      --no-setup) setup=0; shift ;;
      --bg)       bg=1; shift ;;
      *) die "unknown option '$1'" ;;
    esac
  done
  case $agent in codex|opencode|pi|dsh|agy|muse|grok|claude|codebuddy|hermes|goose|kimi|cline|qwen|copilot|aider) ;; *) [[ -n $(run_template "$agent") ]] || die "unknown agent '$agent'";; esac
  [[ -f $task ]] || die "task file not found: $task"
  task=$(realpath "$task")

  local root; root=$(main_root); cd "$root"
  [[ -n $base ]] || base=$(git symbolic-ref --short -q HEAD || git rev-parse HEAD)
  git rev-parse --verify -q "$base^{commit}" >/dev/null || die "base '$base' not found"
  local wt; wt=$(wt_path "$branch")
  [[ -e $wt ]] && die "worktree already exists: $wt (agent-dispatch clean $branch)"
  git show-ref --verify --quiet "refs/heads/$branch" && die "branch '$branch' already exists"

  mkdir -p "$(wt_root)"

  if (( bg )); then
    local args=(run "$agent" "$branch" "$task" --base "$base" --timeout "$tmo")
    (( setup )) || args+=(--no-setup)
    local dlog; dlog="$(wt_root)/$(slug "$branch").dispatch.log"
    nohup "$(realpath "$0")" "${args[@]}" > "$dlog" 2>&1 < /dev/null &
    echo "started $agent on '$branch' in background (pid $!)"
    echo "worktree: $wt"
    echo "check:    agent-dispatch list | agent-dispatch log $branch"
    return 0
  fi

  ensure_excludes
  # Serialize worktree creation so parallel dispatches don't collide on git locks.
  flock "$(git rev-parse --path-format=absolute --git-common-dir)/agent-dispatch.lock" \
    git worktree add -q -b "$branch" "$wt" "$base"
  cd "$wt"
  cp "$task" .agent-task.md
  local start; start=$(date -Is)
  echo "state=running agent=$agent base=$base started=$start" > .agent-status

  if (( setup )); then
    echo "== setup ($(date -Is)) ==" >> .agent.log
    if ! setup_deps >> .agent.log 2>&1; then
      echo "state=setup-failed agent=$agent base=$base started=$start" > .agent-status
      die "dependency setup failed, see $wt/.agent.log"
    fi
  fi

  local prompt
  prompt="You are working in a git worktree on branch '$branch'. Complete the task below.
Rules: stay strictly within the described scope; run the project's tests/linters if available and make them pass; do not push, merge, rebase or switch branches; you may leave changes uncommitted (they are committed for you when you finish).

$(cat .agent-task.md)"

  echo "== $agent ($(date -Is)) ==" >> .agent.log
  declare -F a2m_agent_env >/dev/null || a2m_agent_env() { :; }
  export -f run_agent need die run_template a2m_agent_env
  local rc=0
  timeout -k 30s "$tmo" bash -c 'run_agent "$@"' _ "$agent" "$prompt" >> .agent.log 2>&1 < /dev/null || rc=$?

  local state=done
  if   (( rc == 124 || rc == 137 )); then state=timeout
  elif (( rc != 0 ));                then state=failed
  fi

  git add -A
  if ! git diff --cached --quiet; then
    local id=()
    [[ -n $(git config user.email || true) ]] || id=(-c "user.name=agent-$agent" -c "user.email=agent-$agent@localhost")
    git "${id[@]}" commit -q -m "agent($agent): $branch" -m "Task: $(head -n1 .agent-task.md)"
  fi

  local ahead; ahead=$(git rev-list --count "$base"..HEAD)
  echo "state=$state exit=$rc agent=$agent base=$base started=$start finished=$(date -Is) commits=$ahead" > .agent-status
  echo "[$state] $agent on '$branch' (exit $rc), $ahead commit(s) ahead of $base"
  git --no-pager diff --stat "$base"...HEAD | tail -n 20
  echo "worktree: $wt"
  echo "review:   git diff $base...$branch"
  [[ $state == done ]]
}

cmd_list() {
  cd "$(main_root)"
  local found=0 path br
  while IFS= read -r path; do
    [[ -f $path/.agent-status ]] || continue
    found=1
    br=$(git -C "$path" branch --show-current)
    printf '%-36s %s\n' "$br" "$(cat "$path/.agent-status")"
  done < <(git worktree list --porcelain | sed -n 's/^worktree //p')
  # Background runs that haven't created their worktree yet (or failed before it).
  local d
  for d in "$(wt_root)"/*.dispatch.log; do
    [[ -e $d ]] || continue
    [[ -d ${d%.dispatch.log} ]] && continue
    found=1
    printf '%-36s %s\n' "$(basename "${d%.dispatch.log}")" "state=starting-or-failed (see $d)"
  done
  (( found )) || echo "no agent worktrees"
}

cmd_log() {
  [[ -n ${1:-} ]] || die "usage: agent-dispatch log <branch> [lines]"
  local wt; wt=$(wt_path "$1")
  local dlog; dlog="$(wt_root)/$(slug "$1").dispatch.log"
  if [[ -f $wt/.agent.log ]]; then tail -n "${2:-60}" "$wt/.agent.log"
  elif [[ -f $dlog ]];        then tail -n "${2:-60}" "$dlog"
  else die "no log for '$1'"
  fi
}

cmd_clean() {
  [[ -n ${1:-} ]] || die "usage: agent-dispatch clean <branch> [--force]"
  local branch=$1 force=${2:-}
  cd "$(main_root)"
  local wt; wt=$(wt_path "$branch")
  if [[ $force == --force ]]; then
    [[ -e $wt ]] && git worktree remove --force "$wt"
    git show-ref --verify --quiet "refs/heads/$branch" && git branch -D "$branch"
  else
    [[ -e $wt ]] && { git worktree remove "$wt" || die "worktree has uncommitted changes; use --force"; }
    git show-ref --verify --quiet "refs/heads/$branch" && { git branch -d "$branch" || die "'$branch' is not merged; use --force to delete anyway"; }
  fi
  rm -f "$(wt_root)/$(slug "$branch").dispatch.log"
  echo "cleaned $branch"
}

case ${1:-} in
  init)  shift; cmd_init "$@" ;;
  run)   shift; cmd_run "$@" ;;
  list)  shift; cmd_list ;;
  log)   shift; cmd_log "$@" ;;
  clean) shift; cmd_clean "$@" ;;
  -h|--help|help|"") sed -n '2,27p' "$0" | sed 's/^# \{0,1\}//' ;;
  *) die "unknown command '$1' (init|run|list|log|clean)" ;;
esac
