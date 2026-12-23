#!/usr/bin/env bash
# Black-box T0-T4 parity. Requires cargo, Python 3, git, bash, jq and coreutils.
# No source/reference edits, credentials, network calls or real agents.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
python3 - "$repo" <<'PY'
import difflib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time

SOURCE = Path(sys.argv[1])
CRATE = SOURCE / 'crates/a2m-dispatch'
START = time.monotonic()
DIFFERENCES = 0
CHECKS = 0
EXPECTED = 0
CHILDREN = []
HELP_PREAMBLE = (b'agent2mind: shared CLI dir (kimi lives in .agents/bin)\n'
                 b'export PATH="/home/mlk/projects/agent2mind/.agents/bin:$PATH"\n')


def execute(argv, cwd, env, seconds=20):
    """Bound every command and kill its process group on a harness failure."""
    remaining = 570 - (time.monotonic() - START)
    if remaining <= 0:
        raise RuntimeError('parity exceeded its 570 second budget')
    child = subprocess.Popen([str(a) for a in argv], cwd=cwd, env=env,
                             stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, start_new_session=True)
    CHILDREN.append(child)
    try:
        out, err = child.communicate(timeout=min(seconds, remaining))
    except subprocess.TimeoutExpired:
        os.killpg(child.pid, signal.SIGKILL)
        child.communicate()
        raise RuntimeError('harness command timed out: ' + str(argv))
    return child.returncode, out, err


def checked(argv, cwd, env):
    rc, out, err = execute(argv, cwd, env)
    if rc:
        raise RuntimeError(f'fixture command failed: {argv}\n{out!r}\n{err!r}')
    return out


def normalized(value):
    if value is None:
        return b'<absent>\n'
    for root in ROOTS:
        value = value.replace(os.fsencode(root), b'<ROOT>')
    value = re.sub(rb'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:[+-]\d\d:\d\d|Z)',
                   b'<TIMESTAMP>', value)
    return re.sub(rb'\bpid [0-9]+\b', b'pid <PID>', value)


def expected_reason(case, field, a, b, expected):
    if expected and expected.get(field) == (a, b):
        return 'Rust matches xit( only at a word start'
    if field == 'info/exclude' and b == a + b'.agent-prompt\n':
        return 'Rust port also ignores .agent-prompt'
    if field == 'stdout' and a == HELP_PREAMBLE + b:
        return 'bash help prints the two PATH preamble lines'
    return None


def compare(case, left, right, expected=None):
    global DIFFERENCES, CHECKS, EXPECTED
    for field in sorted(left.keys() | right.keys()):
        CHECKS += 1
        a, b = normalized(left.get(field)), normalized(right.get(field))
        if a == b:
            continue
        reason = expected_reason(case, field, a, b, expected)
        if reason is not None:
            EXPECTED += 1
            label = f'EXPECTED ({reason})'
        else:
            DIFFERENCES += 1
            label = f'DIFFERENCE {DIFFERENCES}'
        print(f'\n{label}: {case}: {field}', flush=True)
        # Keep whitespace and final-newline differences visible without changing
        # the bytes used for comparison. NULs in fake-agent records are escaped.
        a = a.decode('utf-8', 'backslashreplace').replace('\0', r'\0')
        b = b.decode('utf-8', 'backslashreplace').replace('\0', r'\0')
        for line in difflib.unified_diff(a.splitlines(keepends=True),
                                       b.splitlines(keepends=True),
                                       fromfile='bash', tofile='rust'):
            sys.stdout.write(line if line.endswith('\n') else line + '\n\\ No newline at end of file\n')


class Side:
    def __init__(self, root, binaries, label):
        self.root = root
        self.binaries = binaries
        self.label = label
        self.env = {
            'PATH': '/usr/bin:/bin', 'HOME': str(root / 'home'),
            'XDG_CONFIG_HOME': str(root / 'home/.config'),
            'AGENT2MIND_STATE': str(root / 'home/.config/agent2mind'),
            'GIT_CONFIG_NOSYSTEM': '1', 'GIT_CONFIG_SYSTEM': '/dev/null',
            'GIT_CONFIG_GLOBAL': str(root / 'gitconfig'),
            'GIT_TERMINAL_PROMPT': '0', 'GIT_PAGER': 'cat',
            'GIT_AUTHOR_DATE': '2026-01-01T00:00:00+00:00',
            'GIT_COMMITTER_DATE': '2026-01-01T00:00:00+00:00',
            'LC_ALL': 'C', 'TZ': 'UTC',
            'AGENT_TEMPLATE': str(CRATE / 'reference/TEMPLATE.md'),
            'A2M_RUN_FAKE': str(root / 'fake'),
            'AGENT_TIMEOUT': '5s', 'FAKE_OUT': str(root / 'fake-argv'),
            'JEV_KEY_FILE': str(root / 'missing-key'),
            'JEV_LOG': str(root / 'gate.jsonl'),
            'JEV_URL': 'http://127.0.0.1:1',
        }
        Path(self.env['AGENT2MIND_STATE']).mkdir(parents=True)
        (root / 'gitconfig').write_text('')
        # Export for the reference's bash -c worker as well as Rust's worker.
        Path(self.env['AGENT2MIND_STATE'], 'env.sh').write_text(
            'export A2M_RUN_FAKE\n')
        shutil.copyfile(CRATE / 'tests/fixtures/fake-agent', root / 'fake-agent')
        (root / 'fake-agent').chmod(0o755)
        (root / 'fake').write_text('''#!/usr/bin/env bash
set -eu
case "$FAKE_MODE" in
  done|failed|timeout) printf 'agent change\\n' > result.txt ;;
esac
if [[ $FAKE_MODE == timeout ]]; then sleep 20; fi
exec "${A2M_RUN_FAKE%/*}/fake-agent" "$@"
''')
        (root / 'fake').chmod(0o755)

    def git(self, *args):
        return checked(['git', *args], self.repo, self.env)

    def fixture(self, name, setup=False):
        self.repo = self.root / name / 'repo'
        self.repo.mkdir(parents=True)
        self.env['AGENT_WT_ROOT'] = str(self.root / name / 'worktrees')
        self.env['FAKE_MODE'] = 'done'
        self.env['FAKE_EXIT'] = '0'
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.name', 'Parity')
        self.git('config', 'user.email', 'parity@localhost')
        self.git('config', 'core.hooksPath', '/dev/null')
        self.git('config', 'core.autocrlf', 'false')
        self.git('config', 'commit.gpgSign', 'false')
        (self.repo / 'seed.txt').write_text('seed\n')
        (self.repo / 'sample.test.js').write_text('test("baseline", () => {});\n')
        if setup:
            hook = self.repo / '.agent-setup.sh'
            hook.write_text('#!/bin/bash\necho setup rejected >&2\nexit 7\n')
            hook.chmod(0o755)
        self.git('add', '.')
        self.git('commit', '-qm', 'fixture')
        self.git('tag', 'base')
        self.task = self.repo.parent / 'task.md'
        self.task.write_text('Parity task: "quotes" $HOME `id` 100% ü\n\nFiles: result.txt\n')
        self.branch = 'agent/fake/parity'

    def invoke(self, tool, *args):
        rc, out, err = execute([self.binaries[tool], *args], self.repo, self.env)
        return {'exit': f'{rc}\n'.encode(), 'stdout': out, 'stderr': err}

    def artifacts(self):
        wt = Path(self.env['AGENT_WT_ROOT']) / self.branch.replace('/', '-')
        result = {}
        for name, path in [('.agent-status', wt / '.agent-status'),
                           ('.agent-task.md', wt / '.agent-task.md'),
                           ('.agent.log', wt / '.agent.log'),
                           ('info/exclude', self.repo / '.git/info/exclude')]:
            result[name] = path.read_bytes() if path.exists() else None
        rc, _, _ = execute(['git', 'show-ref', '--verify', '--quiet',
                            'refs/heads/' + self.branch], self.repo, self.env)
        if rc == 0:
            result['commit messages'] = self.git('log', '--reverse', '--format=%B', 'base..' + self.branch)
            result['committed files'] = self.git('diff', '--name-status', 'base', self.branch)
            result['committed contents'] = self.git('diff', '--binary', 'base', self.branch)
        return result


RUN_EXPECTATIONS = {
    'done': dict(state='done', agent_exit=0, commits=1, cli=0, fake='invoked',
                 changed=True),
    'failed': dict(state='failed', agent_exit=3, commits=1, cli=1, fake='invoked',
                   changed=True),
    'timeout': dict(state='timeout', agent_exit=124, commits=1, cli=1,
                    fake='started', changed=True),
    'setup-failed': dict(state='setup-failed', agent_exit=None, commits=0, cli=1,
                         fake='not-run', changed=False),
    'setup-errexit': dict(state='setup-failed', agent_exit=None, commits=0, cli=1,
                          fake='not-run', changed=False),
    'diff-cached-error': dict(state='done', agent_exit=0, commits=1, cli=0,
                              fake='invoked', changed=True),
    'no-change': dict(state='done', agent_exit=0, commits=0, cli=0,
                      fake='invoked', changed=False),
    'no-setup': dict(state='done', agent_exit=0, commits=1, cli=0,
                     fake='invoked', changed=True),
    'base': dict(state='done', agent_exit=0, commits=1, cli=0,
                 fake='invoked', changed=True, base='base'),
    'bg': dict(state='done', agent_exit=0, commits=1, cli=0,
               fake='invoked', changed=True),
}


def assert_run_case(case, side, result, fired):
    spec = RUN_EXPECTATIONS[case]

    def fail(message):
        raise RuntimeError(
            f'parity harness expectation missed: run {case} [{side.label}]: {message}')

    if result.get('exit') != f"{spec['cli']}\n".encode():
        fail(f"CLI exit {result.get('exit')!r}, expected {spec['cli']}")
    status_text = result.get('.agent-status')
    if status_text is None:
        fail('missing required artifact .agent-status')
    status = {}
    for token in status_text.decode('utf-8', 'replace').split():
        if '=' in token:
            key, value = token.split('=', 1)
            status[key] = value
    if status.get('state') != spec['state']:
        fail(f"state {status.get('state')!r}, expected {spec['state']!r}")
    if status.get('agent') != 'fake':
        fail(f"status agent {status.get('agent')!r}, expected 'fake'")
    expected_base = spec.get('base', 'main')
    if status.get('base') != expected_base:
        fail(f"status base {status.get('base')!r}, expected {expected_base!r}")
    if spec['agent_exit'] is None:
        if 'exit' in status or 'commits' in status:
            fail(f'setup failure status has unexpected exit/commits: {status_text!r}')
    else:
        if status.get('exit') != str(spec['agent_exit']):
            fail(f"agent exit {status.get('exit')!r}, expected {spec['agent_exit']}")
        if status.get('commits') != str(spec['commits']):
            fail(f"status commits {status.get('commits')!r}, expected {spec['commits']}")
        if 'finished' not in status:
            fail(f'finished timestamp missing from status: {status_text!r}')

    for artifact in ('.agent-task.md', '.agent.log', '.agent-status', 'info/exclude'):
        if result.get(artifact) is None:
            fail(f'required artifact missing: {artifact}')
    if 'commit messages' not in result:
        fail(f'branch {side.branch} was not created')

    ahead = int(side.git('rev-list', '--count', 'base..' + side.branch).strip())
    if ahead != spec['commits']:
        fail(f'branch has {ahead} commit(s) ahead of base, expected {spec["commits"]}')
    if spec['commits']:
        if result.get('committed files') != b'A\tresult.txt\n':
            fail(f"committed files {result.get('committed files')!r}, expected result.txt only")
        contents = result.get('committed contents') or b''
        if (b'diff --git a/result.txt b/result.txt\n' not in contents
                or b'+++ b/result.txt\n' not in contents
                or b'+agent change\n' not in contents):
            fail('committed result.txt content does not match the fake agent change')
    else:
        if result.get('committed files') != b'' or result.get('commit messages') != b'':
            fail('expected no commits, but the branch differs from base')

    log = result['.agent.log']
    if case in ('setup-failed', 'setup-errexit'):
        if b'setup rejected\n' not in log:
            fail('.agent.log does not record the failing setup hook')
        if b'== fake (' in log:
            fail('.agent.log shows the agent launched after setup failure')
    if case == 'setup-errexit' and b'exit:1\n' not in log:
        fail(f'exit trap did not observe setup exit 1: {log!r}')
    if case == 'no-setup' and b'== setup (' in log:
        fail('.agent.log shows setup ran despite --no-setup')
    if case not in ('setup-failed', 'setup-errexit') and b'== fake (' not in log:
        fail('.agent.log does not record the fake agent launch')

    wt = Path(side.env['AGENT_WT_ROOT']) / side.branch.replace('/', '-')
    changed = (wt / 'result.txt').exists()
    if changed != spec['changed']:
        fail(f'worktree result.txt present={changed}, expected {spec["changed"]}')

    argv = result.get('fake-argv')
    argv_env = result.get('fake-argv.env')
    if spec['fake'] == 'invoked':
        if not argv:
            fail('fake agent was not invoked (fake-argv missing or empty)')
        if not argv_env or b'stdin=closed\n' not in argv_env:
            fail(f'fake agent invocation record invalid: {argv_env!r}')
    elif spec['fake'] == 'not-run':
        if argv is not None or argv_env is not None:
            fail('fake agent was invoked during a setup failure')
    elif spec['fake'] == 'started':
        if argv is not None or argv_env is not None:
            fail('fake agent unexpectedly completed during a timeout')

    if case == 'diff-cached-error':
        if fired is None or not fired.exists():
            fail('injected cached-diff error did not fire')
        marker = fired.read_text().splitlines()
        if marker[0:3] != ['diff', '--cached', '--quiet']:
            fail(f'injected cached-diff marker unexpected: {marker!r}')

    if case == 'bg':
        dlog = result.get('dispatch log')
        if dlog is None:
            fail('background dispatch log is missing')
        if b'[done] fake on ' not in dlog:
            fail(f'background dispatch log lacks done summary: {dlog[:200]!r}')
        if b'started fake on ' not in result.get('stdout', b''):
            fail('background CLI did not report the started run')

    if case != 'bg' and spec['agent_exit'] is not None:
        summary = f"[{spec['state']}] fake on ".encode()
        if summary not in result.get('stdout', b''):
            fail(f"CLI stdout lacks {spec['state']} summary")


def run_cases(sides):
    for name in ('done', 'failed', 'timeout', 'setup-failed', 'setup-errexit',
                 'diff-cached-error', 'no-change', 'no-setup', 'base', 'bg'):
        results = []
        for side in sides:
            side.fixture(name, setup=name in ('setup-failed', 'no-setup', 'setup-errexit'))
            side.env['FAKE_MODE'] = name if name in ('failed', 'timeout', 'no-change') else 'done'
            side.env['FAKE_EXIT'] = '3' if name == 'failed' else '0'
            args = ['run', 'fake', side.branch, str(side.task)]
            if name == 'timeout':
                args += ['--timeout', '1s']
            if name == 'no-setup':
                args += ['--no-setup']
            if name == 'base':
                # Explicit base must win over the main checkout's current HEAD.
                (side.repo / 'later.txt').write_text('not in explicit base\n')
                side.git('add', '.')
                side.git('commit', '-qm', 'later main')
                args += ['--base', 'base']
            if name == 'bg':
                args += ['--bg']
            for extra in ('fake-argv', 'fake-argv.env'):
                stale = side.root / extra
                if stale.exists():
                    stale.unlink()
            env_sh = Path(side.env['AGENT2MIND_STATE'], 'env.sh')
            original_env = env_sh.read_text()
            original_path = side.env['PATH']
            fired = None
            try:
                if name == 'setup-errexit':
                    # A failing hook distinguishes set -e (exit 7 before the
                    # conditional returns) from the reference's exit 1.
                    env_sh.write_text(
                        'export A2M_RUN_FAKE\n'
                        "trap 'printf \"exit:%s\\n\" \"$?\" >> .agent.log' EXIT\n"
                    )
                if name == 'diff-cached-error':
                    wrapper = side.root / 'git-wrapper'
                    wrapper.mkdir()
                    git_bin = wrapper / 'git'
                    real_git = shutil.which('git')
                    fired = side.root / name / 'cached-diff-error-fired'
                    if fired.exists():
                        fired.unlink()
                    git_bin.write_text(
                        '#!/bin/sh\n'
                        'if [ "$#" -eq 3 ] && [ "$1" = diff ] && [ "$2" = --cached ] '
                        '&& [ "$3" = --quiet ]; then\n'
                        f'  printf "%s\\n" "$@" >> {shlex.quote(str(fired))}\n'
                        '  exit 2\n'
                        'fi\n'
                        f'exec {shlex.quote(real_git)} "$@"\n'
                    )
                    git_bin.chmod(0o755)
                    side.env['PATH'] = f'{wrapper}:{original_path}'
                result = side.invoke('agent-dispatch', *args)
            finally:
                env_sh.write_text(original_env)
                side.env['PATH'] = original_path
            if name == 'bg':
                wt = Path(side.env['AGENT_WT_ROOT']) / side.branch.replace('/', '-')
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    status = wt / '.agent-status'
                    if status.exists() and b'state=running ' not in status.read_bytes():
                        break
                    time.sleep(0.05)
                else:
                    raise RuntimeError('background run never reached a terminal status')
                # Terminal status precedes summary output. Poll for the final
                # review line too, rather than relying on a scheduler delay.
                log = Path(str(wt) + '.dispatch.log')
                while time.monotonic() < deadline:
                    if log.exists() and b'review:   git diff ' in log.read_bytes():
                        break
                    time.sleep(0.05)
                else:
                    raise RuntimeError('background summary never finished')
                result['dispatch log'] = log.read_bytes()
            for extra in ('fake-argv', 'fake-argv.env'):
                path = side.root / extra
                result[extra] = path.read_bytes() if path.exists() else None
            result.update(side.artifacts())
            assert_run_case(name, side, result, fired)
            results.append(result)
        compare('run ' + name, *results)
        for args in [('list',), ('log', sides[0].branch), ('log', sides[0].branch, '1')]:
            compare(name + ' ' + ' '.join(args),
                    *(side.invoke('agent-dispatch', *args) for side in sides))


def cli_cases(sides):
    for side in sides:
        side.fixture('cli')
    for attempt in range(2):
        results = []
        for side in sides:
            result = side.invoke('agent-dispatch', 'init')
            for name in ('tasks/TEMPLATE.md', '.gitignore'):
                path = side.repo / name
                result[name] = path.read_bytes() if path.exists() else None
            results.append(result)
        compare(f'init attempt {attempt + 1}', *results)
    for args in [(), ('help',), ('--help',), ('-h',), ('bogus',),
                 ('run',), ('run', 'fake', 'branch'),
                 ('run', 'fake', 'branch', 'absent.md'),
                 ('run', 'unknown', 'branch', 'absent.md'),
                 ('run', 'fake', 'branch', 'absent.md', '--bogus'),
                 ('run', 'fake', 'branch', 'absent.md', '--base'),
                 ('run', 'fake', 'branch', 'absent.md', '--timeout'),
                 ('log',), ('clean',), ('log', 'missing'), ('list',)]:
        compare('CLI ' + ' '.join(args),
                *(side.invoke('agent-dispatch', *args) for side in sides))
    # Validation with a real brief, plus repeated worktree/branch refusals.
    for side in sides:
        side.fixture('refusals')
    for case in ('bad-base', 'existing-branch', 'existing-worktree'):
        results = []
        for side in sides:
            args = ['run', 'fake', side.branch, str(side.task)]
            if case == 'bad-base':
                args += ['--base', 'missing-ref']
            elif case == 'existing-branch':
                side.git('branch', side.branch)
            else:
                Path(side.env['AGENT_WT_ROOT'], side.branch.replace('/', '-')).mkdir(parents=True)
            result = side.invoke('agent-dispatch', *args)
            result.update(side.artifacts())
            results.append(result)
        compare(case, *results)
    for side in sides:
        side.fixture('orphan-log')
        root = Path(side.env['AGENT_WT_ROOT'])
        root.mkdir()
        (root / 'orphan.dispatch.log').write_text(''.join(f'line {i}\n' for i in range(75)))
    for args in [('list',), ('log', 'orphan'), ('log', 'orphan', '2'),
                 ('clean', 'orphan'), ('clean', 'missing', '--force')]:
        compare('orphan ' + ' '.join(args),
                *(side.invoke('agent-dispatch', *args) for side in sides))


def clean_cases(sides):
    for name in ('merged', 'unmerged', 'dirty'):
        for side in sides:
            side.fixture('clean-' + name)
            side.env['FAKE_MODE'] = 'no-change' if name == 'merged' else 'done'
        compare('prepare clean ' + name,
                *(side.invoke('agent-dispatch', 'run', 'fake', side.branch,
                              str(side.task)) for side in sides))
        if name == 'dirty':
            for side in sides:
                wt = Path(side.env['AGENT_WT_ROOT'], side.branch.replace('/', '-'))
                (wt / 'seed.txt').write_text('uncommitted\n')
        for force in (False, True):
            results = []
            for side in sides:
                args = ['clean', side.branch] + (['--force'] if force else [])
                result = side.invoke('agent-dispatch', *args)
                result.update(side.artifacts())
                wt = Path(side.env['AGENT_WT_ROOT'], side.branch.replace('/', '-'))
                result['worktree exists'] = f'{wt.exists()}\n'.encode()
                log = Path(str(wt) + '.dispatch.log')
                result['dispatch log exists'] = f'{log.exists()}\n'.encode()
                results.append(result)
            compare(f'clean {name} force={force}', *results)


def gate_cases(sides):
    for name in ('in-scope', 'out-of-scope', 'deleted-test', 'added-skip',
                 'bad-base', 'bad-head', 'missing-brief', 'empty-diff',
                 'docs', 'tests', 'access', 'word-xit', 'substring-xit'):
        results = []
        for side in sides:
            side.fixture('gate-' + name)
            file = 'change.rs'
            if name == 'deleted-test':
                file = 'sample.test.js'
                (side.repo / file).unlink()
            else:
                file = {'docs': 'change.md', 'tests': 'change.test.js',
                        'access': 'change.controller.ts'}.get(name, file)
                text = {'added-skip': 'it.skip("later", () => {});\n',
                        'word-xit': 'xit("later", () => {});\n',
                        'substring-xit': 'process::exit(0);\n'}.get(name, 'change\n')
                (side.repo / file).write_text(text)
            side.git('add', '-A')
            side.git('commit', '-qm', 'gate change')
            side.task.write_text('Gate fixture\n\nFiles: ' +
                                 ('other.rs' if name == 'out-of-scope' else file) + '\n')
            brief = side.task if name != 'missing-brief' else side.task.with_name('missing.md')
            base = 'missing-ref' if name == 'bad-base' else 'base'
            head = {'bad-head': 'missing-ref', 'empty-diff': 'base'}.get(name, 'HEAD')
            results.append(side.invoke('gate-push', '-C', str(side.repo),
                                       str(brief), base, head, '--dry'))
        # Exempt only the exact known pair. Any other output/exit/stderr change
        # in this case still counts, including a change to the expected result.
        expected = None
        if name == 'substring-xit':
            expected = {
                'exit': (b'1\n', b'0\n'),
                'stdout': (b'{"verdict":"escalate","failed":"test_skipped","extra":""}\n',
                           b'{"verdict":"dry-ok","mode":"offline-only","asked":"none","files":["change.rs"]}\n'),
            }
        compare('gate --dry ' + name, *results, expected=expected)


try:
    with tempfile.TemporaryDirectory(prefix='a2m-parity-bash-') as bash_root, \
         tempfile.TemporaryDirectory(prefix='a2m-parity-rust-') as rust_root:
        ROOTS = [Path(bash_root), Path(rust_root)]
        for program in ('git', 'bash', 'jq', 'timeout', 'flock', 'cargo'):
            if shutil.which(program) is None:
                raise RuntimeError('required program missing: ' + program)
        print('Building a2m-dispatch (offline)...', flush=True)
        rc, out, err = execute(['cargo', 'build', '--offline', '-p', 'a2m-dispatch',
                                '--bins', '--message-format=json'], SOURCE, os.environ, 240)
        if rc:
            raise RuntimeError('cargo build failed:\n' + out.decode(errors='replace') + err.decode(errors='replace'))
        rust_bins = {}
        for line in out.splitlines():
            item = json.loads(line)
            if item.get('reason') == 'compiler-artifact' and item.get('executable'):
                rust_bins[item['target']['name']] = item['executable']
        bash_bins = {}
        for tool in ('agent-dispatch', 'gate-push'):
            path = ROOTS[0] / tool
            shutil.copyfile(CRATE / 'reference' / (tool + '.sh'), path)
            # The reference background command re-executes $0 directly.
            path.chmod(0o755)
            bash_bins[tool] = str(path)
            if tool not in rust_bins:
                raise RuntimeError('cargo did not report executable: ' + tool)
        sides = [Side(ROOTS[0], bash_bins, 'bash'),
                 Side(ROOTS[1], rust_bins, 'rust')]
        run_cases(sides)
        cli_cases(sides)
        clean_cases(sides)
        gate_cases(sides)
        print(f'\nCompared {CHECKS} fields; {EXPECTED} expected differences excluded.')
        print(f'parity: {DIFFERENCES} differences', flush=True)
except Exception as error:
    print(f'parity harness error: {error}', file=sys.stderr)
    sys.exit(2)
finally:
    for child in CHILDREN:
        # Include detached grandchildren of an already-exited foreground CLI.
        try:
            os.killpg(child.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
sys.exit(1 if DIFFERENCES else 0)
PY
