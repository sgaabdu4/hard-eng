"""A guarded check in another checkout starts Git only through the guarded runner, reads only, and ends within its time budget (#1440)."""

import json
import os
import shlex
import shutil
import signal
import subprocess
import sys
import time
from collections.abc import Callable
from pathlib import Path
from typing import cast
from unittest.mock import Mock

import pytest
from conftest import SOURCE, commit, default_policy, git
from test_pr_create_check import PASSING
from test_pr_text import _VALID, _project
from test_pr_text_local import guarded_retry_check, repository_state
from test_worktree_guards import git as signed_git
from test_worktree_guards import reason, session, worktree

__all__ = ["session"]
REAL_GIT = shutil.which("git") or "git"
SCREEN_PLAN = "features/a/PLAN.md"
SCREEN = 'export const App = () => <p className="note">Orders</p>;\n'
BUDGET_SENTENCE = "ran out of time after"
NOTHING = "so nothing was judged"
EARLY = "stopped early"
FAILED_SENTENCE = "Git failed while checking the other checkout"
STARTLESS = "Git could not start for the check of the other checkout"
BROKEN = "echo 'fatal: bad config line 1 in file .git/config' >&2; exit 128"
PR_SUBCOMMANDS = (
    "merge-base",
    "ls-tree",
    "cat-file",
    "status",
    "ls-files",
    "config",
    "diff",
    "rev-parse",
)
RUN_SUBCOMMANDS = ("merge-base", "ls-files", "config", "diff", "rev-parse")


def signed_commit(folder: Path, message: str) -> None:
    signed_git(folder, "add", ".")
    signed_git(folder, "commit", "-qm", message)


def program(tmp_path: Path, name: str, body: str = "") -> tuple[Path, Path]:
    marker = tmp_path / f"{name}.ran"
    script = tmp_path / f"{name}.sh"
    script.write_text(f"#!/bin/sh\ntouch '{marker}'\n{body}\n")
    script.chmod(0o755)
    return script, marker


def git_starts(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    """The words of each Git start in this process."""
    real = cast(Callable[..., subprocess.Popen[str]], subprocess.Popen)
    seen: list[list[str]] = []

    def spy(args: object, *rest: object, **kwargs: object) -> subprocess.Popen[str]:
        words = (
            [str(word) for word in cast(list[object], args)]
            if type(args) in (list, tuple)
            else []
        )
        if words[:1] == ["git"]:
            seen.append(words)
        return real(args, *rest, **kwargs)

    monkeypatch.setattr(subprocess, "Popen", spy)
    return seen


def subcommands(starts: list[list[str]]) -> list[str]:
    found: list[str] = []
    for words in starts:
        rest = iter(words[1:])
        for word in rest:
            if word in ("-c", "-C"):
                next(rest)
            elif not word.startswith("-"):
                found.append(word)
                break
    return found


def recording_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, body: str = ""
) -> Path:
    """A `git` first on PATH that logs each start's real folder and words, runs `body` with `$real` and `$sub` set, then runs the real Git."""
    folder = tmp_path / "recording-bin"
    folder.mkdir()
    log = tmp_path / "git-starts.log"
    (folder / "git").write_text(
        "#!/bin/sh\n"
        'where="$PWD"\n'
        'if [ "$1" = "-C" ]; then where="$2"; fi\n'
        'real="$(cd "$where" 2>/dev/null && pwd -P)"\n'
        'sub=""; skip=""\n'
        'for word in "$@"; do\n'
        '  if [ -n "$skip" ]; then skip=""; continue; fi\n'
        '  case "$word" in -c|-C) skip=1;; -*) ;; *) sub="$word"; break;; esac\n'
        "done\n"
        f'printf \'%s\\t%s\\n\' "$real" "$*" >> {shlex.quote(str(log))}\n'
        f"{body}\n"
        f'exec {shlex.quote(REAL_GIT)} "$@"\n'
    )
    (folder / "git").chmod(0o755)
    monkeypatch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")
    return log


def in_sibling(
    sibling: Path, action: str, subcommand: str = "", words: str = ""
) -> str:
    """Shell code for the recording `git` that runs `action` for a start in the sibling, for one subcommand and for words that match a shell pattern when given."""
    place = shlex.quote(str(sibling.resolve()))
    tests = [f'[ "$sub" = {shlex.quote(subcommand)} ]'] if subcommand else []
    if words:
        tests.append(f'case "$*" in {words}) true;; *) false;; esac')
    condition = " && ".join(tests) or "true"
    return (
        f'case "$real" in {place}|{place}/*) if {condition}; then {action}; fi;; esac'
    )


def started_in(log: Path, sibling: Path) -> list[str]:
    """The subcommand of each start in the sibling."""
    return subcommands(
        [["git", *line.split()] for line in sibling_starts(log, sibling)]
    )


def sibling_starts(log: Path, sibling: Path) -> list[str]:
    place = str(sibling.resolve())
    return [
        line.split("\t", 1)[1]
        for line in log.read_text().splitlines()
        if line.split("\t", 1)[0] == place
        or line.split("\t", 1)[0].startswith(place + "/")
    ]


def plan_link_project(tmp_path: Path) -> tuple[Path, Path]:
    """A branch whose plan path held another kind of entry before, beside a screen change; the marker shows more than a read."""
    root = _project(tmp_path, ui_paths=["src/**"])
    git(root, "switch", "--quiet", "main")
    (root / "notes.txt").write_text("one\n")
    commit(root, "Add notes")
    (root / "notes.txt").write_text("two\n")
    target = commit(root, "Change notes")
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{target},{SCREEN_PLAN}")
    git(root, "commit", "-qm", "Link a commit at the plan path")
    git(root, "switch", "--quiet", "--create", "topic")
    git(root, "rm", "-q", "--cached", SCREEN_PLAN)
    (root / SCREEN_PLAN).parent.mkdir(parents=True)
    (root / SCREEN_PLAN).write_text("# Plan\n\nStatus: Complete\n")
    (root / "src").mkdir()
    (root / "src/App.tsx").write_text(SCREEN)
    commit(root, "Write the plan and a screen change")
    script, marker = program(tmp_path, "read", 'cat "$1"')
    (root / ".git/info/attributes").write_text("*.txt diff=one\n")
    git(root, "config", "diff.one.textconv", str(script))
    return root, marker


def test_a_guarded_plan_read_gives_only_a_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plans import held_text
    from pr_text import local_body_problems
    from worktree_guard import guarded_diff_env

    root, marker = plan_link_project(tmp_path)
    starts = git_starts(monkeypatch)
    local_body_problems(root, _VALID, "main", None, guarded=True)
    assert not marker.exists()
    assert "show" not in subcommands(starts)

    env = guarded_diff_env(root)
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{'1' * 40},gone")
    git(root, "commit", "-qm", "Link a missing commit")
    cases = (
        ("HEAD", SCREEN_PLAN, "# Plan\n\nStatus: Complete\n"),
        ("HEAD", "absent.md", None),
        ("HEAD", "src", None),
        ("HEAD", "gone", None),
        ("main", SCREEN_PLAN, None),
    )
    for reference, entry, text in cases:
        starts.clear()
        assert held_text(root, reference, entry, env=env) == text
        assert len(starts) <= 2
    assert not marker.exists()

    local_body_problems(root, _VALID, "main", None)
    assert marker.exists(), "the control must leave its marker"


def test_the_guarded_object_batch_gives_each_file_its_own_bytes(
    tmp_path: Path,
) -> None:
    from local_ui_proof import blob_texts
    from worktree_guard import guarded_git_env

    root = tmp_path / "line-ends"
    root.mkdir()
    git(root, "init", "-q", "-b", "main")
    files = {"lone.css": b"c\rd\r", "one.css": b"a\r\nb\r\n", "two.css": b"x\ny\n"}
    for name, data in files.items():
        (root / name).write_bytes(data)
    signed_commit(root, "Add files with three kinds of line ends")

    assert blob_texts(root, "HEAD", list(files)) == files
    assert blob_texts(root, "HEAD", list(files), guarded_git_env()) == files


def test_a_guarded_format_only_retry_makes_no_checkout(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from pr_text import local_body_problems
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    hook, first_mark = program(tmp_path, "first")
    for event in ("post-checkout", "reference-transaction"):
        git(root, "config", "--add", "hook.one.event", event)
    git(root, "config", "hook.one.command", str(hook))
    plain = tmp_path / "plain-checkout"
    git(root, "worktree", "add", "--quiet", "--detach", str(plain))
    git(root, "worktree", "remove", str(plain))
    plain_marks = first_mark.exists()
    first_mark.unlink(missing_ok=True)
    smudge, second_mark = program(tmp_path, "second", "cat")
    included = tmp_path / "extra.config"
    included.write_text(f'[filter "inside"]\n\tsmudge = {smudge}\n\tclean = cat\n')
    pattern = "includeIf.gitdir:**/.git/worktrees/candidate.path"
    git(root, "config", pattern, str(included))
    (root / ".git/info/attributes").write_text("*.tsx filter=inside\n")
    before = repository_state(root)
    starts = git_starts(monkeypatch)

    assert guarded_retry_check(root, calls) == []
    assert not first_mark.exists()
    assert not second_mark.exists()
    assert "worktree" not in subcommands(starts)
    assert repository_state(root) == before

    local_ui_proof.FORMATTED.clear()
    assert local_body_problems(root, _VALID, "origin/main", None) == []
    assert first_mark.exists() is plain_marks, "an unguarded retry acts as Git does"
    assert second_mark.exists(), "the control must leave its marker"


def submodule_project(tmp_path: Path) -> tuple[Path, Path]:
    """A branch that moves a submodule at a screen path; the marker shows a read that leaves the checkout."""
    library = tmp_path / "library"
    library.mkdir()
    git(library, "init", "-q", "-b", "main")
    (library / "part.txt").write_text("part\n")
    signed_commit(library, "Add the part")
    root = _project(tmp_path, ui_paths=["src/**"])
    git(root, "switch", "--quiet", "main")
    allow = ("-c", "protocol.file.allow=always")
    git(root, *allow, "submodule", "add", "-q", str(library), "src/lib")
    commit(root, "Add the library")
    git(root, "switch", "--quiet", "--create", "topic")
    (root / "src/lib/part.txt").write_text("part two\n")
    signed_commit(root / "src/lib", "Advance the part")
    (root / "src/App.tsx").write_text(SCREEN)
    commit(root, "Advance the library and change a screen")
    module = root / ".git/modules/src/lib"
    (module / "info").mkdir(exist_ok=True)
    (module / "info/attributes").write_text("*.txt filter=own\n")
    script, marker = program(tmp_path, "status", "cat")
    git(root / "src/lib", "config", "filter.own.clean", str(script))
    return root, marker


def touch_later(path: Path) -> None:
    later = path.stat().st_mtime + 100
    os.utime(path, (later, later))


def test_a_guarded_status_read_stays_in_the_checkout(
    tmp_path: Path,
) -> None:
    import local_ui_proof
    from pr_text import local_body_problems

    root, marker = submodule_project(tmp_path)
    touch_later(root / "src/lib/part.txt")

    assert local_body_problems(root, _VALID, "main", None, guarded=True)
    assert not marker.exists()

    local_ui_proof.FORMATTED.clear()
    touch_later(root / "src/lib/part.txt")
    local_body_problems(root, _VALID, "main", None)
    assert marker.exists(), "the control must leave its marker"


def test_a_changed_submodule_path_keeps_its_finding_in_a_guarded_check(
    tmp_path: Path,
) -> None:
    import local_ui_proof
    from pr_text import local_body_problems

    root, _ = submodule_project(tmp_path)
    git(root / "src/lib", "config", "--unset", "filter.own.clean")
    (root / "src/App.tsx").unlink()
    commit(root, "Keep only the library move")
    local_ui_proof.FORMATTED.clear()
    plain = local_body_problems(root, _VALID, "main", None)
    local_ui_proof.FORMATTED.clear()
    guarded = local_body_problems(root, _VALID, "main", None, guarded=True)

    assert plain
    assert guarded == plain


@pytest.mark.parametrize(
    ("extended", "hidden"),
    [("shared/base.json", True), ("shared/base.cfg", False)],
    ids=["json-extends", "other-extends"],
)
def test_the_guarded_retry_finds_the_files_of_the_unguarded_retry(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, extended: str, hidden: bool
) -> None:
    import local_ui_proof
    from pr_text import local_body_problems
    from test_format_only_ui import BASE_APP, reformat_repo
    from test_local_ui_proof import clear_ci
    from tool_setup import package_spec, provision_batch

    clear_ci(monkeypatch)
    monkeypatch.setenv("PATH", os.environ["PATH"])
    provision_batch([package_spec("biome")], 600)
    config = json.dumps(
        {
            "extends": [f"./{extended}"],
            "vcs": {"enabled": True, "clientKind": "git", "useIgnoreFile": True},
        }
    )
    root = reformat_repo(tmp_path, {"src/App.tsx": BASE_APP}, {}, config)
    quotes = {"quoteStyle": "single", "jsxQuoteStyle": "single"}
    (root / extended).parent.mkdir()
    settings = json.dumps({"javascript": {"formatter": quotes}}, indent=2)
    (root / extended).write_bytes(settings.replace("\n", "\r\n").encode() + b"\r\n")
    (root / "shared/z.json").write_text('{"after": true}\n')
    (root / ".gitignore").write_text("generated/\n")
    (root / "biome.json").write_text(config)
    formatted = subprocess.run(
        ["biome", "format", "--stdin-file-path=src/App.tsx"],
        cwd=root,
        input=BASE_APP,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    assert formatted != BASE_APP
    (root / "src/App.tsx").write_text(formatted)
    commit(root, "Reformat under the extended config")
    local_ui_proof.FORMATTED.clear()
    plain = local_body_problems(root, _VALID, "origin/main", None)
    local_ui_proof.FORMATTED.clear()
    guarded = local_body_problems(root, _VALID, "origin/main", None, guarded=True)

    assert plain == []
    assert (guarded == []) is hidden
    assert hidden or any("src/App.tsx" in problem for problem in guarded)


@pytest.mark.parametrize("case", ["missing", "short"])
def test_a_guarded_retry_without_a_ready_formatter_keeps_the_screen_finding(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    import local_ui_proof
    import tool_setup
    import worktree_guard
    from pr_text import local_body_problems
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    setup = cast(Mock, tool_setup.provision_batch)
    if case == "missing":
        monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(tmp_path / "empty-store"))
    else:
        monkeypatch.setattr(worktree_guard, "RETRY_FLOOR", 99.0, raising=False)
    local_ui_proof.FORMATTED.clear()
    problems = local_body_problems(root, _VALID, "origin/main", None, guarded=True)

    assert setup.call_count == 0, "the guarded retry ran the tool setup"
    assert not calls.exists(), "the guarded retry ran the formatter"
    assert any("src/App.tsx" in problem for problem in problems)


def fake_biome_folder(tmp_path: Path) -> tuple[Path, Path]:
    """The recorded Biome stand-in of the format-only tests for a hook process, and a tool store that holds it as the pinned Biome."""
    from test_format_only_ui import BASE_APP, FAKE_BIOME, FORMATTED_APP
    from tool_setup import TOOL_VERSIONS

    folder = tmp_path / "biome-bin"
    store = tmp_path / "biome-store"
    if not folder.exists():
        folder.mkdir()
        outputs = {"{}\n": {BASE_APP: FORMATTED_APP}}
        (folder / "outputs.json").write_text(json.dumps(outputs))
        (folder / "biome").write_text(f"#!{sys.executable}\n{FAKE_BIOME}")
        (folder / "biome").chmod(0o755)
        pinned = store / "installs/npm-biomejs-biome" / TOOL_VERSIONS["biome"]
        pinned.mkdir(parents=True)
        (pinned / "bin").symlink_to(folder)
    return folder, store


def pr_sibling(
    session_root: Path,
    tmp_path: Path,
    name: str,
    *,
    screen: bool = False,
    plan_edit: bool = True,
) -> tuple[Path, str]:
    """A sibling whose policy names screen paths and its own base, with a format-only change (or a screen change) and an edited Complete plan; the PR command into that base."""
    from test_format_only_ui import BASE_APP, FORMATTED_APP

    sibling = worktree(session_root, name)
    base = f"{name}-base"
    policy = {**default_policy(), "base": base, "ui_paths": ["src/**"]}
    gates = {
        "shipping": policy,
        "packages": [
            {
                "path": ".",
                "checks": [{"name": "format", "command": ["biome", "ci", "src"]}],
            }
        ],
        "shared": list[str](),
    }
    (sibling / "hard-eng.gates.json").write_text(json.dumps(gates))
    (sibling / "biome.json").write_text("{}\n")
    (sibling / "src").mkdir(exist_ok=True)
    (sibling / "src/App.tsx").write_text(BASE_APP)
    (sibling / SCREEN_PLAN).parent.mkdir(parents=True, exist_ok=True)
    (sibling / SCREEN_PLAN).write_text("# Plan\n\nStatus: Complete\n")
    signed_commit(sibling, "Add the screen and the plan")
    signed_git(sibling, "branch", base)
    (sibling / "src/App.tsx").write_text(SCREEN if screen else FORMATTED_APP)
    if plan_edit:
        (sibling / SCREEN_PLAN).write_text("# Plan\n\nStatus: Complete\n\nMore.\n")
    (sibling / "body.md").write_text(PASSING)
    return sibling, f"gh pr create --base {base} --body-file body.md"


def production_sibling(session_root: Path, tmp_path: Path, name: str) -> Path:
    sibling = worktree(session_root, name)
    script = {"report": "node report.mjs --env-file .env.production"}
    (sibling / "package.json").write_text(json.dumps({"scripts": script}))
    library = tmp_path / f"{name}-library"
    library.mkdir()
    git(library, "init", "-q", "-b", "main")
    (library / "report.mjs").write_text("Original content\n")
    signed_commit(library, "Add the report")
    allow = ("-c", "protocol.file.allow=always")
    signed_git(sibling, *allow, "submodule", "add", "-q", str(library), "component")
    signed_commit(sibling, "Record the report package")
    return sibling


def sibling_route(
    session_root: Path, tmp_path: Path, route: str, name: str
) -> tuple[Path, str]:
    if route == "pr-write":
        return pr_sibling(session_root, tmp_path, f"{name}-pr")
    return production_sibling(session_root, tmp_path, f"{name}-run"), "npm run report"


# A busy machine uses up the shipped clocks, and a check with no time left rightly keeps its finding: a test of what the check finds gets clocks that cannot run out.
WIDE_CLOCKS = (
    "import command_guard\nimport worktree_guard\n"
    "command_guard.TIME_LIMIT = worktree_guard.BUDGET = 100\n"
)


def hook_setup(
    tmp_path: Path, budget: float | None = None, clocks: str = WIDE_CLOCKS
) -> str:
    """Code run in the hook process first: the Biome stand-in on `PATH` and as the pinned Biome, a tool setup that only records its calls, and the budget when given, else `clocks`."""
    folder, store = fake_biome_folder(tmp_path)
    code = (
        "import os\n"
        f"os.environ['PATH'] = {str(folder)!r} + os.pathsep + os.environ['PATH']\n"
        f"os.environ['HARD_ENG_NATIVE_DATA_DIR'] = {str(store)!r}\n"
        + setup_log(tmp_path / "setup.log")
    )
    if budget is None:
        return code + clocks
    return code + f"import worktree_guard\nworktree_guard.BUDGET = {budget}\n"


def setup_log(log: Path) -> str:
    """Code run in the hook process first: a tool setup that only records its calls in `log`."""
    return (
        "import tool_setup\n"
        "def _setup(*_args, **_kwargs):\n"
        f"    with open({str(log)!r}, 'a') as handle:\n"
        "        handle.write('called\\n')\n"
        "tool_setup.provision_batch = _setup\n"
    )


def guard_run(
    session_root: Path,
    command: str,
    cwd: Path,
    before: str,
    limit: float = 120,
) -> subprocess.CompletedProcess[str]:
    """The real guard hook with `before` run first in its process, ended with its process group past `limit` seconds."""
    payload = {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": str(cwd)}
    script = session_root / ".hooks/polling.py"
    wrapper = (
        "import sys\nsys.path[0] = sys.argv[1].rpartition('/')[0]\n"
        + before
        + "exec(compile(open(sys.argv[1]).read(), sys.argv[1], 'exec'), "
        "{'__name__': '__main__', '__file__': sys.argv[1]})\n"
    )
    with subprocess.Popen(
        [sys.executable, "-c", wrapper, str(script)],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env={**os.environ, "CLAUDE_PROJECT_DIR": str(session_root)},
        start_new_session=True,
    ) as process:
        try:
            out, err = process.communicate(json.dumps(payload), timeout=limit)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()
            pytest.fail(f"the guard ran past {limit} seconds")
    return subprocess.CompletedProcess(wrapper, process.returncode, out, err)


def in_form(
    command: str, sibling: Path, session_root: Path, form: str
) -> tuple[str, Path]:
    if form == "leading-cd":
        return f"cd {shlex.quote(str(sibling))} && {command}", session_root
    return command, sibling


RUNNER_LOG = (
    "import worktree_guard\n"
    "_run = getattr(worktree_guard, 'guarded_bytes', None)\n"
    "def _logged(command, cwd, *rest, **kwargs):\n"
    "    with open(LOG, 'a') as handle:\n"
    "        handle.write(str(cwd) + '\\t' + ' '.join(command) + '\\n')\n"
    "    return _run(command, cwd, *rest, **kwargs)\n"
    "if _run is not None:\n"
    "    worktree_guard.guarded_bytes = _logged\n"
)


def live_data_sibling(session_root: Path, name: str) -> tuple[Path, Path, str]:
    """A clean sibling on the session's base with a Ready plan whose `Live data:` line names a script path; the shared exclude file and its text before."""
    sibling = worktree(session_root, name)
    script = {"report": "node scripts/report.mjs --env-file .env.production"}
    (sibling / "package.json").write_text(json.dumps({"scripts": script}))
    common = Path(signed_git(sibling, "rev-parse", "--git-common-dir"))
    exclude = (sibling / common).resolve() / "info/exclude"
    exclude.parent.mkdir(exist_ok=True)
    kept = exclude.read_text() if exclude.exists() else ""
    exclude.write_text(kept + "package.json\n")
    plan = sibling / "features/live/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text(
        "# Live\n\nStatus: Ready\n\nLive data: scripts/report.mjs; read only\n"
    )
    return sibling, exclude, kept


def reftable_session(tmp_path: Path) -> Path:
    root = tmp_path / "reftable" / "session"
    root.mkdir(parents=True)
    signed_git(root, "init", "-q", "-b", "main", "--ref-format=reftable")
    (root / "README.md").write_text("session\n")
    signed_commit(root, "start")
    shutil.copytree(
        SOURCE / ".hooks", root / ".hooks", ignore=shutil.ignore_patterns("__pycache__")
    )
    return root


def drop_references(sibling: Path, names: list[str]) -> None:
    for name in names:
        signed_git(sibling, "update-ref", "-d", name)


ORIGINS = {
    "repository": "https://github.com/acme/widget.git",
    "gitlab": "https://gitlab.com/acme/widget.git",
}


def variant_setup(
    sibling: Path, name: str, variant: str, command: str
) -> tuple[str, list[str]]:
    """The command of a variant after its own setup in the sibling, and the references that the setup added."""
    added: list[str] = []
    if variant in ORIGINS:
        signed_git(sibling, "remote", "add", "origin", ORIGINS[variant])
    if variant == "repository":
        command += " --repo acme/widget"
    if variant == "reftable":
        command = "gh pr create --body-file body.md"
    if variant == "other-base":
        added = ["refs/remotes/origin/main", f"refs/remotes/origin/{name}-base"]
        for reference in added:
            signed_git(sibling, "update-ref", reference, "HEAD")
        command = "gh pr create --base main --body-file body.md"
    if variant == "closing-word":
        gates = json.loads((sibling / "hard-eng.gates.json").read_text())
        gates["shipping"].pop("forge", None)
        (sibling / "hard-eng.gates.json").write_text(json.dumps(gates))
        (sibling / "body.md").write_text(f"{PASSING}\nCloses #12\n")
    if variant == "plan-read":
        (sibling / "src/App.tsx").write_text(SCREEN)
    return command, added


@pytest.mark.parametrize(
    ("variant", "own_call"),
    [
        ("retry-and-plan", "status --porcelain"),
        ("plan-read", "--full-tree"),
        ("repository", "remote get-url origin"),
        ("gitlab", "remote get-url origin"),
        ("reftable", "refs/remotes/origin/HEAD"),
        ("other-base", "diff --name-only"),
        ("live-data", "plan.md"),
        ("no-policy", "init.defaultBranch"),
        ("closing-word", "remote.origin.url"),
    ],
)
def test_every_guarded_git_start_goes_through_the_guarded_runner(
    session: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    variant: str,
    own_call: str,
) -> None:
    home = reftable_session(tmp_path) if variant == "reftable" else session
    name = f"only-{variant}"
    exclude, kept = None, ""
    if variant == "live-data":
        sibling, exclude, kept = live_data_sibling(home, name)
        command = "npm run report"
    elif variant == "no-policy":
        sibling, command = production_sibling(home, tmp_path, name), "npm run report"
    else:
        sibling, command = pr_sibling(home, tmp_path, name)
    command, added = variant_setup(sibling, name, variant, command)
    starts = recording_git(tmp_path, monkeypatch)
    runner = tmp_path / "runner.log"
    before = hook_setup(tmp_path) + f"LOG = {str(runner)!r}\n" + RUNNER_LOG
    try:
        guard_run(home, command, sibling, before)
        inside = sibling_starts(starts, sibling)
        through = runner.read_text().splitlines() if runner.exists() else list[str]()
    finally:
        if variant in ORIGINS:
            signed_git(sibling, "remote", "remove", "origin")
        drop_references(sibling, added)
        if exclude is not None:
            exclude.write_text(kept)

    assert any(own_call in line for line in inside), inside
    assert len(through) == len(inside)


def budget_cases() -> list[tuple[str, str, str]]:
    return [("pr-write", "working-folder", held) for held in PR_SUBCOMMANDS] + [
        ("production-run", form, held)
        for form in ("leading-cd", "working-folder")
        for held in RUN_SUBCOMMANDS
    ]


@pytest.mark.parametrize(("route", "form", "held"), budget_cases())
def test_a_guarded_check_past_its_budget_refuses_with_the_budget_sentence(
    session: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    route: str,
    form: str,
    held: str,
) -> None:
    sibling, command = sibling_route(session, tmp_path, route, f"slow-{form}-{held}")
    log = recording_git(tmp_path, monkeypatch, in_sibling(sibling, "sleep 8", held))
    command, cwd = in_form(command, sibling, session, form)
    done = guard_run(session, command, cwd, hook_setup(tmp_path, budget=3), limit=6)

    assert held in started_in(log, sibling)
    assert f"{BUDGET_SENTENCE} 3 seconds" in reason(done)


def test_the_first_pass_counts_against_the_budget(
    session: Path, tmp_path: Path
) -> None:
    sibling = production_sibling(session, tmp_path, "first-pass")
    command, cwd = in_form("npm run report", sibling, session, "leading-cd")
    slow = (
        "import command_guard, time\n"
        "_decide = command_guard.decision\n"
        "def _slow(*args, **kwargs):\n"
        "    time.sleep(2)\n"
        "    return _decide(*args, **kwargs)\n"
        "command_guard.decision = _slow\n"
    )
    done = guard_run(session, command, cwd, hook_setup(tmp_path, budget=1) + slow)

    assert f"{BUDGET_SENTENCE} 1 second" in reason(done)


def test_the_guarded_retry_finds_the_pinned_formatter_through_the_real_hook(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_local_ui_proof import clear_ci
    from tool_setup import package_spec, provision_batch

    clear_ci(monkeypatch)
    plain = os.environ["PATH"]
    monkeypatch.setenv("PATH", plain)
    provision_batch([package_spec("biome")], 600)
    monkeypatch.setenv("PATH", plain)
    sibling, command = pr_sibling(session, tmp_path, "pinned", plan_edit=False)
    log = tmp_path / "setup.log"
    done = guard_run(session, command, sibling, setup_log(log) + WIDE_CLOCKS)

    assert not log.exists(), "the guarded retry ran the tool setup"
    assert reason(done) == ""


@pytest.mark.parametrize("route", ["pr-write", "production-run"])
def test_a_plan_path_that_is_no_plain_file_is_judged_as_changed(
    session: Path, tmp_path: Path, route: str
) -> None:
    if route == "pr-write":
        sibling, command = pr_sibling(session, tmp_path, "pipe-pr", screen=True)
        plan = sibling / SCREEN_PLAN
    else:
        sibling, command = (
            production_sibling(session, tmp_path, "pipe-run"),
            "npm run report",
        )
        plan = sibling / "features/live/PLAN.md"
        plan.parent.mkdir(parents=True)
        plan.write_text("# Live\n\nStatus: Ready\n\nLive data: report.mjs; read only\n")
        signed_commit(sibling, "Add the live plan")
    plan.unlink()
    os.mkfifo(plan)
    piped = guard_run(session, command, sibling, hook_setup(tmp_path), limit=60)
    plan.unlink()
    plan.write_text("")
    empty = guard_run(session, command, sibling, hook_setup(tmp_path), limit=60)

    assert reason(piped)
    if route == "pr-write":
        assert reason(piped) == reason(empty)


def test_a_sibling_with_no_fetched_remote_branch_is_judged_as_today(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sibling, _ = pr_sibling(session, tmp_path, "no-remote", screen=True)
    point = signed_git(sibling, "merge-base", "HEAD", "no-remote-base")
    log = recording_git(tmp_path, monkeypatch)
    done = guard_run(
        session, "gh pr create --body-file body.md", sibling, hook_setup(tmp_path)
    )
    starts = sibling_starts(log, sibling)

    assert "UI changes require" in reason(done)
    assert FAILED_SENTENCE not in reason(done)
    for compare in ("--name-status", "--numstat", "-- src/App.tsx"):
        assert any(compare in line and point in line for line in starts), compare
    asked = [line for line in starts if "origin/no-remote-base" in line]
    assert len(asked) == 1, "a missing remote name is asked for once"


def test_a_reftable_clone_with_no_remote_default_passes_the_base_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    home = reftable_session(tmp_path)
    sibling, _ = pr_sibling(home, tmp_path, "reftable-default")
    log = recording_git(tmp_path, monkeypatch)
    done = guard_run(
        home, "gh pr create --body-file body.md", sibling, hook_setup(tmp_path)
    )

    assert "symbolic-ref" in started_in(log, sibling)
    assert reason(done) == ""


@pytest.mark.parametrize("call", ["point", "base-gap"])
def test_a_broken_checkout_ends_in_the_failed_git_refusal(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, call: str
) -> None:
    sibling, _ = pr_sibling(session, tmp_path, f"broken-{call}")
    added: list[str] = []
    if call == "point":
        command = "gh pr create --body-file body.md"
        words, held = "*merge-base*", "merge-base"
    else:
        added = ["refs/remotes/origin/main", f"refs/remotes/origin/broken-{call}-base"]
        for reference in added:
            signed_git(sibling, "update-ref", reference, "HEAD")
        command = "gh pr create --base main --body-file body.md"
        words, held = "*diff*--name-only*|*rev-parse*refs/remotes/origin/*", "diff"
    log = recording_git(tmp_path, monkeypatch, in_sibling(sibling, BROKEN, words=words))
    try:
        done = guard_run(session, command, sibling, hook_setup(tmp_path))
    finally:
        drop_references(sibling, added)

    assert held in started_in(log, sibling)
    assert FAILED_SENTENCE in reason(done)
    assert "bad config line 1" in reason(done)


@pytest.mark.parametrize(
    ("route", "held"),
    [("pr-write", held) for held in PR_SUBCOMMANDS]
    + [("production-run", held) for held in RUN_SUBCOMMANDS],
)
def test_a_failed_guarded_git_command_refuses_the_command(
    session: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    route: str,
    held: str,
) -> None:
    sibling, command = sibling_route(session, tmp_path, route, f"failed-{held}")
    long = "x" * 300
    failing = f"printf 'warning: first\\nfatal: \\033[31mbroken {long}\\n' >&2; exit 3"
    log = recording_git(tmp_path, monkeypatch, in_sibling(sibling, failing, held))
    done = guard_run(session, command, sibling, hook_setup(tmp_path))
    said = reason(done)

    assert held in started_in(log, sibling)
    assert FAILED_SENTENCE in said
    assert "broken xxx" in said
    assert "\033" not in said
    assert "warning: first" not in said
    assert "x" * 161 not in said


def test_a_failed_guarded_git_start_has_its_own_sentence(tmp_path: Path) -> None:
    import worktree_guard

    run = getattr(worktree_guard, "guarded_run", None)
    assert run is not None, "the guarded runner is missing"
    with pytest.raises(ValueError, match=STARTLESS):
        run([str(tmp_path / "no-such-git")], tmp_path, dict(os.environ))


def test_only_a_missing_origin_reads_as_another_repository(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sibling, command = pr_sibling(session, tmp_path, "origin")
    command += " --repo acme/widget"
    missing = guard_run(session, command, sibling, hook_setup(tmp_path))
    broken = in_sibling(sibling, BROKEN, "remote")
    recording_git(tmp_path, monkeypatch, broken)
    done = guard_run(session, command, sibling, hook_setup(tmp_path))

    assert reason(missing) == ""
    assert FAILED_SENTENCE in reason(done)


@pytest.mark.parametrize("case", ["first-call", "after-findings"])
def test_an_honest_budget_hit_gives_the_budget_sentence_only(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    sibling, command = pr_sibling(session, tmp_path, f"honest-{case}")
    if case == "first-call":
        done = guard_run(
            session, command, sibling, hook_setup(tmp_path, budget=0), limit=5
        )

        assert f"{BUDGET_SENTENCE} 0 seconds, {NOTHING}" in reason(done)
        assert "UI changes require" not in reason(done)
        return
    (sibling / "body.md").write_text("Fix the screen.\n")
    hold = in_sibling(sibling, "sleep 3", "diff", words="*--name-status*")
    log = recording_git(tmp_path, monkeypatch, hold)
    done = guard_run(
        session, command, sibling, hook_setup(tmp_path, budget=1), limit=10
    )

    assert "diff" in started_in(log, sibling)
    assert f"{BUDGET_SENTENCE} 1 second and {EARLY}" in reason(done)
    assert "found these problems so far" in reason(done)


def test_a_budget_hit_stops_the_whole_process_group(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sibling, command = pr_sibling(session, tmp_path, "group")
    late = tmp_path / "late-write"
    child = f"(sleep 2; touch {shlex.quote(str(late))}) & sleep 8"
    recording_git(tmp_path, monkeypatch, in_sibling(sibling, child, "merge-base"))
    done = guard_run(session, command, sibling, hook_setup(tmp_path, budget=1), limit=5)
    time.sleep(3)

    assert f"{BUDGET_SENTENCE} 1 second" in reason(done)
    assert not late.exists()


def test_a_guarded_git_command_reads_closed_input(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from pr_create_check import pr_write_problem
    from test_format_only_ui import fake_biome

    fake_biome(tmp_path, monkeypatch)
    sibling, command = pr_sibling(session, tmp_path, "reading")
    ended = tmp_path / "input-ended"
    reads = f"cat > /dev/null; touch {shlex.quote(str(ended))}"
    recording_git(tmp_path, monkeypatch, in_sibling(sibling, reads, "merge-base"))

    def stop(_signal: int, _frame: object) -> None:
        raise TimeoutError

    read_end, write_end = os.pipe()
    saved = os.dup(0)
    previous = signal.signal(signal.SIGALRM, stop)
    os.dup2(read_end, 0)
    signal.alarm(60)
    try:
        pr_write_problem(command, str(sibling), sibling, session=session)
    except TimeoutError:
        pytest.fail("a guarded Git command waited on the check's open input")
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, previous)
        os.dup2(saved, 0)
        for handle in (saved, read_end, write_end):
            os.close(handle)

    assert ended.exists()


def test_the_unguarded_paths_keep_their_behaviour(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from plans import held_text
    from pr_text import local_body_problems
    from test_format_only_ui import format_only_branch
    from update_runner import candidate_worktree

    root, _ = format_only_branch(tmp_path, monkeypatch)
    starts = git_starts(monkeypatch)
    local_ui_proof.FORMATTED.clear()
    assert local_body_problems(root, _VALID, "origin/main", None) == []
    assert "worktree" in subcommands(starts)

    with candidate_worktree(root, "HEAD", hooks=False) as tree:
        assert (tree / ".git").is_file()
        assert str(tree.resolve()) in git(root, "worktree", "list", "--porcelain")

    assert held_text(root, "HEAD", "src/App.tsx") == (root / "src/App.tsx").read_text()
