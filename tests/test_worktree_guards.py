import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from agent_hooks import POLL_COMMAND
from conftest import SOURCE, default_policy
from test_pr_create_check import PASSING

import hook_work

RULE = "worktree-rule"
RECORD_CONTEXT = (
    "import json\nimport command_guard\n"
    "_decide = command_guard.decision\n"
    "def _record_context(payload, root=None):\n"
    "    context = [payload['tool_input']['command'], payload['cwd'], root]\n"
    "    sys.stderr.write(json.dumps(context) + '\\n')\n"
    "    return _decide(payload, root)\n"
    "command_guard.decision = _record_context\n"
)


def git(folder: Path, *words: str) -> str:
    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *words],
        cwd=folder,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()


@pytest.fixture(scope="module")
def session(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The session checkout, on a task branch, with the guard under test as its own `.hooks`."""
    root = tmp_path_factory.mktemp("guards") / "session"
    root.mkdir()
    git(root, "init", "-q", "-b", "main")
    (root / "README.md").write_text("session\n")
    git(root, "add", "README.md")
    git(root, "commit", "-q", "-m", "start")
    git(root, "checkout", "-q", "-b", "task")
    shutil.copytree(
        SOURCE / ".hooks",
        root / ".hooks",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    return root


def worktree(session: Path, name: str, guard: str | None = None) -> Path:
    folder = session.parent / name
    if not folder.exists():
        git(session, "worktree", "add", "-q", "-b", name, str(folder))
    if guard is not None:
        (folder / ".hooks").mkdir(exist_ok=True)
        (folder / ".hooks/polling.py").write_text(guard)
    return folder


def run_guard(
    session: Path, command: str, cwd: Path, before: str = ""
) -> subprocess.CompletedProcess[str]:
    """The managed guard command as the host runs it, with `before` run first in the guard's own process when given."""
    payload = {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": str(cwd)}
    shell = POLL_COMMAND
    if before:
        script = session / ".hooks/polling.py"
        wrapper = (
            "import sys\nsys.path[0] = sys.argv[1].rpartition('/')[0]\n"
            + before
            + "exec(compile(open(sys.argv[1]).read(), sys.argv[1], 'exec'), "
            "{'__name__': '__main__', '__file__': sys.argv[1]})\n"
        )
        shell = f"{sys.executable} -c {shlex.quote(wrapper)} {script} || true"
    return subprocess.run(
        ["/bin/sh", "-c", shell],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        env={**os.environ, "CLAUDE_PROJECT_DIR": str(session)},
        check=True,
    )


def reason(done: subprocess.CompletedProcess[str]) -> str:
    if not done.stdout.strip():
        return ""
    said = json.loads(done.stdout)
    return str(said["hookSpecificOutput"]["permissionDecisionReason"])


@pytest.mark.parametrize("leading_cd", [False, True], ids=["direct", "leading-cd"])
def test_a_sibling_command_does_not_load_its_hook(
    session: Path, leading_cd: bool
) -> None:
    sibling = worktree(
        session, "sibling-audit", "def decision(payload):\n    return None\n"
    )
    hooks = str(sibling / ".hooks") + "/"
    audit = (
        "import os\n"
        "def _audit(event, args):\n"
        "    if event == 'exec':\n"
        "        path = args[0].co_filename\n"
        "    elif event == 'open' and isinstance(args[0], str):\n"
        "        path = args[0]\n"
        "    elif event == 'subprocess.Popen':\n"
        f"        if args[2] == {str(sibling)!r} or {hooks!r} in repr(args[:3]):\n"
        f"            path = {hooks + 'subprocess'!r}\n"
        "        else:\n"
        "            return\n"
        "    else:\n"
        "        return\n"
        f"    if os.path.abspath(path).startswith({hooks!r}):\n"
        "        sys.stderr.write('sibling hook accessed\\n')\n"
        "        raise RuntimeError('sibling hook accessed')\n"
        "sys.addaudithook(_audit)\n"
    )
    command = "git log -1"
    if leading_cd:
        command = f"cd {shlex.quote(str(sibling))} && {command}"
    cwd = session if leading_cd else sibling
    done = run_guard(session, command, cwd, audit + RECORD_CONTEXT)
    assert reason(done) == ""
    expected: list[list[str | None]] = [[command, str(cwd), None]]
    if leading_cd:
        expected.append(["git log -1", str(sibling), str(sibling)])
    assert [json.loads(line) for line in done.stderr.splitlines()] == expected


def test_a_sibling_pr_refuses_a_patch_read_failure(session: Path) -> None:
    sibling = worktree(session, "encoded")
    unreadable = (
        "import pr_create_check\n"
        "def _unreadable(*args, **kwargs):\n"
        "    b'\\xff'.decode()\n"
        "pr_create_check.pr_write_problem = _unreadable\n"
    )
    command = "gh pr create --body-file body.md"
    assert reason(run_guard(session, command, session, unreadable)) == ""
    assert reason(run_guard(session, command, sibling, unreadable)).startswith(
        "PR text refused:"
    )


def test_a_sibling_pr_leaves_the_index_alone_after_a_timestamp_change(
    session: Path,
) -> None:
    sibling = worktree(session, "touched")
    policy = {**default_policy(), "base": "main", "ui_paths": ["src/**"]}
    (sibling / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    app = sibling / "src/App.ts"
    app.parent.mkdir()
    app.write_text("export const view = '<p>Hello</p>';\n")
    git(sibling, "add", ".")
    git(sibling, "commit", "-qm", "Record the view")
    index = Path(
        git(sibling, "rev-parse", "--path-format=absolute", "--git-path", "index")
    )
    before = index.read_bytes(), index.stat().st_mtime_ns
    stamp = app.stat().st_mtime + 5
    os.utime(app, (stamp, stamp))
    (sibling / "body.md").write_text(PASSING)

    assert (
        reason(
            run_guard(session, "gh pr create --base HEAD --body-file body.md", sibling)
        )
        == ""
    )
    assert before == (index.read_bytes(), index.stat().st_mtime_ns)


@pytest.mark.parametrize(
    ("form", "tail", "at_session"),
    [
        ("{folder}", f"echo {RULE}", False),
        ("{folder}", "notes --body-file body.md", False),
        ("cd {folder} && ", f"echo {RULE}", True),
        ('cd "{folder}" && ', f"echo {RULE}", True),
        ("cd -P {folder} && ", f"echo {RULE}", True),
        ("cd {folder}; ", f"echo {RULE}", True),
        ("cd {folder}&& ", f"echo {RULE}", True),
        ("cd {folder}\n", f"echo {RULE}", True),
        ("cd {folder} # from the task worktree\n", f"echo {RULE}", True),
        ("cd {folder} && ", "notes --body-file body.md", True),
    ],
)
def test_the_session_guard_receives_the_sibling_command_context(
    session: Path, form: str, tail: str, at_session: bool
) -> None:
    newer = worktree(session, "newer")
    command = form.format(folder=newer) + tail if at_session else tail
    cwd = session if at_session else newer
    done = run_guard(session, command, cwd, RECORD_CONTEXT)
    assert reason(done) == ""
    expected = [[command, str(cwd), None]]
    if at_session:
        expected.append([tail, str(newer), str(newer)])
    assert [json.loads(line) for line in done.stderr.splitlines()] == expected


def test_a_cd_is_judged_where_the_rest_runs(session: Path) -> None:
    newer = worktree(session, "newer")
    (newer / "sub").mkdir(exist_ok=True)
    link = session / "link"
    if not link.is_symlink():
        link.symlink_to(newer / "sub")
    runs_in_newer = (
        (f"cd {session}/missing ; echo {RULE}", newer),
        (f"cd -P {link}/.. && echo {RULE}", session),
    )
    for command, cwd in runs_in_newer:
        done = run_guard(session, command, cwd, RECORD_CONTEXT)
        assert json.loads(done.stderr.splitlines()[-1]) == [
            f"echo {RULE}",
            str(newer),
            str(newer),
        ]
    for command, cwd in (
        (f"cd {newer}/missing && echo {RULE}", session),
        (f"cd {link}/.. && echo {RULE}", session),
        (f"cd {newer}", session),
    ):
        done = run_guard(session, command, cwd, RECORD_CONTEXT)
        assert json.loads(done.stderr) == [command, str(cwd), None]


@pytest.mark.parametrize(
    ("command", "refusal"),
    [
        (f"echo {RULE}", ""),
        ("gh pr edit --body-file body.md", ""),
        (
            "node report.mjs --env-file .env.production",
            "Production data change refused:",
        ),
    ],
)
def test_a_command_in_the_session_checkout_loads_no_hand_over(
    session: Path, command: str, refusal: str
) -> None:
    report = (
        "import atexit\natexit.register(lambda: sys.stderr.write("
        "'loaded' if 'worktree_guard' in sys.modules else 'none'))\n"
    )
    sub = session / "sub"
    sub.mkdir(exist_ok=True)
    for cwd in (session, sub):
        body = cwd / "body.md"
        body.write_text(PASSING)
        done = run_guard(session, command, cwd, report)
        body.unlink()
        message = reason(done)
        assert message.startswith(refusal) if refusal else message == ""
        assert done.stderr.endswith("none")


def test_a_new_session_keeps_its_refusals_in_an_old_worktree(session: Path) -> None:
    older = worktree(session, "older", "def decision(payload):\n    return None\n")
    (older / "body.md").write_text("hello\n")
    for command, cwd, refusal in (
        ("git push --no-verify", older, "Hook skip refused"),
        (f"cd {older} && git push --no-verify", session, "Hook skip refused"),
        (f"cd {older} && gh pr create --body-file body.md", session, "PR text refused"),
    ):
        assert reason(run_guard(session, command, cwd)).startswith(refusal), command


def test_a_sibling_pr_accepts_newer_shipping_keys(session: Path) -> None:
    sibling = worktree(session, "newer-policy")
    policy = {**default_policy(), "ui_paths": ["src/**"], "newer_option": True}
    (sibling / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    (sibling / "body.md").write_text(PASSING)
    for command in (
        "gh pr edit --body-file body.md",
        "gh pr create --base main --body-file body.md",
    ):
        assert reason(run_guard(session, command, sibling)) == ""


def test_a_sibling_pr_is_checked_against_its_own_project_files(session: Path) -> None:
    sibling = worktree(session, "sibling-pr")
    (sibling / "hard-eng.gates.json").write_text(
        json.dumps(
            {"shipping": {**default_policy(), "base": "main", "ui_paths": ["src/**"]}}
        )
    )
    (sibling / "src").mkdir()
    (sibling / "src/App.ts").write_text("export const visible = true;\n")
    (sibling / "body.md").write_text(PASSING)
    command = "gh pr create --base main --head sibling-pr --body-file body.md"

    assert reason(run_guard(session, command, sibling)).startswith(
        "PR text refused: UI changes require distinct Before and After"
    )
    inspect = (
        "import worktree_guard\n"
        "_run = worktree_guard.guarded_run\n"
        "def _checked(args, cwd, env, *rest, **kwargs):\n"
        "    if args[0] == 'git' and 'diff' in args and '--no-textconv' in args:\n"
        "        keys = dict((env[k], env.get(k.replace('_KEY_', '_VALUE_'))) for k in env if k.startswith('GIT_CONFIG_KEY_'))\n"
        "        protected = ('--submodule=short' in args, env.get('GIT_OPTIONAL_LOCKS'), keys.get('core.hooksPath'), keys.get('diff.autoRefreshIndex'))\n"
        "        sys.stderr.write(str(protected) + '\\n')\n"
        "    return _run(args, cwd, env, *rest, **kwargs)\n"
        "worktree_guard.guarded_run = _checked\n"
    )
    checked = run_guard(session, command, sibling, inspect)
    assert set(checked.stderr.splitlines()) == {"(True, '0', '/dev/null', 'false')"}
    unfetched = "gh pr create --base unfetched --body-file body.md"
    assert reason(run_guard(session, unfetched, sibling)) == ""

    gates = sibling / "hard-eng.gates.json"
    config = json.loads(gates.read_text())
    invalid_cases: tuple[dict[str, object], ...] = (
        {"shipping": {**config["shipping"], "base": None}},
        {"shipping": {**config["shipping"], "ui_paths": None}},
    )
    for invalid in invalid_cases:
        gates.write_text(json.dumps({**config, **invalid}))
        assert reason(
            run_guard(session, "gh pr create --body-file body.md", sibling)
        ).startswith("PR text refused:")
    retarget = "gh pr edit sibling-pr --base unfetched --body-file body.md"
    gates.write_text(json.dumps(config))
    assert reason(run_guard(session, retarget, sibling)) == ""
    gates.write_text(
        json.dumps(
            {
                **config,
                "nightly_e2e": None,
                "shipping": default_policy(),
            }
        )
    )
    assert reason(run_guard(session, retarget, sibling)) == ""
    gates.write_text(
        json.dumps(
            {**config, "shipping": {**default_policy(), "ci_seconds": "invalid"}}
        )
    )
    assert "shipping ci_seconds" in reason(run_guard(session, retarget, sibling))
    gates.write_text(
        json.dumps({**config, "shipping": {**default_policy(), "ui_paths": None}})
    )
    assert reason(run_guard(session, retarget, sibling)).startswith("PR text refused:")
    gates.write_text("{")
    assert reason(run_guard(session, retarget, sibling)).startswith("PR text refused:")


@pytest.mark.parametrize(
    "dirty_file",
    [
        None,
        "report.mjs",
        "features/demo/PLAN.md",
        "bin/helper",
        "ignored-report.mjs",
        "dirty-report.mjs",
        "all-report.mjs",
        "staged-report.mjs",
        "encoded-name",
        "embedded",
    ],
)
def test_the_sibling_production_guard_uses_protected_git_reads(
    session: Path, tmp_path: Path, dirty_file: str | None
) -> None:
    branch = (
        f"production-{Path(dirty_file).stem.lower()}"
        if dirty_file
        else "production-flat"
    )
    sibling = worktree(session, branch)
    (sibling / "package.json").write_text(
        json.dumps(
            {"scripts": {"report": "node report.mjs --env-file .env.production"}}
        )
    )
    if dirty_file:
        (sibling / "hard-eng.gates.json").write_text(
            json.dumps({"shipping": {**default_policy(), "base": branch}})
        )
        library = tmp_path / "library"
        library.mkdir()
        git(library, "init", "-q", "-b", "main")
        original = (
            "report.mjs"
            if dirty_file
            in (
                "bin/helper",
                "ignored-report.mjs",
                "dirty-report.mjs",
                "all-report.mjs",
                "staged-report.mjs",
                "encoded-name",
            )
            else dirty_file
        )
        (library / original).parent.mkdir(parents=True, exist_ok=True)
        (library / original).write_text("Original content\n")
        git(library, "add", original)
        git(library, "commit", "-qm", "Add the report")
        git(
            sibling,
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            str(library),
            "component",
        )
        if dirty_file == "embedded":
            (sibling / ".gitmodules").unlink()
        ignore = {
            "ignored-report.mjs": "untracked",
            "dirty-report.mjs": "dirty",
            "all-report.mjs": "all",
        }
        if dirty_file in ignore:
            git(
                sibling,
                "config",
                "--file",
                ".gitmodules",
                "submodule.component.ignore",
                ignore[dirty_file],
            )
        git(sibling, "add", ".")
        git(sibling, "commit", "-qm", "Record the report package")
        if dirty_file != "encoded-name":
            edit = (
                sibling
                / "component"
                / (
                    "report.mjs"
                    if dirty_file in ("all-report.mjs", "staged-report.mjs")
                    else dirty_file
                )
            )
            edit.parent.mkdir(parents=True, exist_ok=True)
            edit.write_text("Local edit\n")
            if dirty_file == "bin/helper":
                edit.chmod(0o755)
            if dirty_file == "all-report.mjs":
                git(edit.parent, "commit", "-qam", "Advance the report")
                edit.write_text("Another local edit\n")
            if dirty_file == "staged-report.mjs":
                git(edit.parent, "add", edit.name)
                edit.write_text("Original content\n")
    inspect = (
        "import worktree_guard\n"
        "_run = worktree_guard.guarded_run\n"
        "def _checked(args, cwd, env, *rest, **kwargs):\n"
        "    if 'merge-base' in args and list(args[-2:]) == ['HEAD', 'HEAD']:\n"
        "        sys.stderr.write('nested history query\\n')\n"
        f"    if {dirty_file == 'encoded-name'} and 'ls-files' in args and '--stage' in args:\n"
        "        code, out, err = _run(args, cwd, env, *rest, **kwargs)\n"
        "        return code, out + b'100644 0\\tname-\\xff.txt\\0'.decode(errors=kwargs.get('errors') or 'strict'), err\n"
        "    if args[0] == 'git' and 'diff' in args:\n"
        "        protected = ('--no-ext-diff' in args, 'core.fsmonitor=' in args, env.get('GIT_ALLOW_PROTOCOL'))\n"
        "        sys.stderr.write(str(protected) + '\\n')\n"
        "    return _run(args, cwd, env, *rest, **kwargs)\n"
        "worktree_guard.guarded_run = _checked\n"
    )
    command, folder = (
        ("npm run report", sibling)
        if dirty_file == "encoded-name"
        else (f"cd {shlex.quote(str(sibling))} && npm run report", session)
    )
    done = run_guard(session, command, folder, inspect)
    assert reason(done).startswith("Production data change refused:")
    if dirty_file in (
        "ignored-report.mjs",
        "dirty-report.mjs",
        "all-report.mjs",
        "encoded-name",
    ):
        assert "submodule component" not in reason(done)
        assert "no Ready plan line" in reason(done)
    elif dirty_file:
        assert "submodule component" in reason(done)
    assert done.stderr.splitlines() == ["(True, True, '')"] * (
        3
        if dirty_file in ("encoded-name", "ignored-report.mjs", "staged-report.mjs")
        else 2
        if dirty_file and dirty_file not in ("dirty-report.mjs", "all-report.mjs")
        else 1
    )


def test_a_sibling_pr_checks_the_checkout_that_holds_its_head(session: Path) -> None:
    sibling = worktree(session, "sibling-docs")
    (session / "hard-eng.gates.json").write_text(
        json.dumps(
            {"shipping": {**default_policy(), "base": "main", "ui_paths": ["src/**"]}}
        )
    )
    (session / "src").mkdir()
    (session / "src/App.ts").write_text("export const visible = true;\n")
    (sibling / "body.md").write_text(PASSING)

    assert (
        reason(
            run_guard(session, "gh pr create --base main --body-file body.md", sibling)
        )
        == ""
    )
    assert reason(run_guard(session, "gh pr edit --body-file body.md", sibling)) == ""
    for explicit in (
        "gh pr create --base main --head task --body-file body.md",
        "gh pr edit task --body-file body.md",
        "gh pr edit 12 --body-file body.md",
        "gh pr edit https://github.com/owner/repo/pull/12 --body-file body.md",
    ):
        assert reason(run_guard(session, explicit, sibling)).startswith(
            "PR text refused: UI changes require distinct Before and After"
        )


def test_the_guard_does_not_pass_unregistered_folders_to_the_sibling_check(
    session: Path, tmp_path: Path
) -> None:
    other = tmp_path / "other"
    other.mkdir()
    git(other, "init", "-q")
    posing = tmp_path / "posing"
    posing.mkdir()
    named = worktree(session, "named")
    (posing / ".git").write_text((named / ".git").read_text())
    pointers = []
    for name, target in (("to-file", named / ".git"), ("to-common", session / ".git")):
        pointer = tmp_path / name
        pointer.mkdir()
        (pointer / ".git").symlink_to(target)
        pointers.append(pointer)
    for folder in (other, posing, *pointers):
        command = f"cd {shlex.quote(str(folder))} && git log -1"
        done = run_guard(session, command, session, RECORD_CONTEXT)
        assert json.loads(done.stderr) == [command, str(session), None]


def test_a_failure_while_judging_sibling_context_refuses_the_command(
    session: Path,
) -> None:
    sibling = worktree(session, "sibling")
    fail = (
        "import command_guard\n"
        "def _judge(payload, root=None):\n"
        "    if payload['tool_input']['command'] == 'git log -1':\n"
        "        raise RuntimeError('cannot read worktree data')\n"
        "    return command_guard._parse_command(payload) and None\n"
        "command_guard.decision = _judge\n"
    )
    done = run_guard(session, f'cd "{sibling}" && git log -1', session, fail)
    assert (
        reason(done) == "Worktree guard failed: RuntimeError: cannot read worktree data"
    )


def test_the_known_misses_keep_the_session_s_answer(session: Path) -> None:
    newer = worktree(session, "newer")
    for command in (
        f"(cd {newer} && echo {RULE})",
        f"pushd {newer} && echo {RULE}",
        f"X=1 cd {newer} && echo {RULE}",
        f"true && cd {newer} && echo {RULE}",
        f"git -C {newer} log --grep {RULE}",
    ):
        done = run_guard(session, command, session, RECORD_CONTEXT)
        assert json.loads(done.stderr) == [command, str(session), None]


def test_hook_work_tells_a_guard_refusal_from_an_allow() -> None:
    refused = json.dumps({"hookSpecificOutput": {"permissionDecision": "deny"}})
    assert hook_work.outcome_of(0, refused, "") == "0 deny"
    assert hook_work.outcome_of(0, "", "") == "0"
