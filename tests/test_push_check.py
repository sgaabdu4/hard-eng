"""Prove the push check reads the policy of the pushed commit and reuses a passed full check."""

import json
import os
import random
import re
import string
import subprocess
import sys
import time
from collections.abc import Callable
from contextlib import nullcontext
from io import StringIO
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import pytest
import ship_actions
from conftest import (
    commit,
    configure,
    default_policy,
    gate,
    git,
    hook_files,
    init,
    record_challenge,
)
from push_text import PUSH_TARGET
from shipping import ShippingError, ShippingPolicy
from test_push_text_checks import push_check, work_branch


def write_policy(root: Path, **changes: object) -> None:
    policy = default_policy() | changes
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shipping": policy})
    )


def project(tmp_path: Path, **changes: object) -> Path:
    root = tmp_path / "project"
    init(root)
    git(root, "branch", "-M", "main")
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng.py").write_text("")
    write_policy(root, **changes)
    commit(root, "start")
    return root


def push_input(monkeypatch: pytest.MonkeyPatch, *lines: str) -> None:
    monkeypatch.setattr("sys.stdin", StringIO("".join(f"{line}\n" for line in lines)))


def new_branch_line(branch: str, revision: str) -> str:
    return f"refs/heads/{branch} {revision} refs/heads/{branch} {'0' * 40}"


def update_line(branch: str, revision: str, old: str) -> str:
    return f"refs/heads/{branch} {revision} refs/heads/{branch} {old}"


def stub_snapshot(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, status: int = 0
) -> Mock:
    checkout = tmp_path / "snapshot"
    init(checkout)
    (checkout / ".hooks").mkdir()
    (checkout / ".hooks/hard-eng.py").write_text("")

    def snapshot(*_args: object) -> nullcontext[Path]:
        return nullcontext(checkout)

    monkeypatch.setattr(ship_actions, "snapshot", snapshot)
    hard_eng = Mock(return_value=status)
    monkeypatch.setattr(ship_actions, "run_hard_eng", hard_eng)
    return hard_eng


def no_snapshot(monkeypatch: pytest.MonkeyPatch) -> Mock:
    started = Mock(side_effect=AssertionError("no snapshot may start"))
    monkeypatch.setattr(ship_actions, "snapshot", started)
    monkeypatch.setattr(ship_actions, "run_hard_eng", started)
    return started


@pytest.mark.parametrize("row", ["dirty-checkout", "other-branch"])
def test_a_direct_push_to_the_base_named_by_the_pushed_commit_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, row: str
) -> None:
    root = project(tmp_path)
    if row == "dirty-checkout":
        write_policy(root, base="trunk")
        revision = commit(root, "name another base")
        write_policy(root, base="main")
    else:
        git(root, "switch", "-qc", "other")
        write_policy(root, base="trunk")
        revision = commit(root, "name another base")
        git(root, "switch", "-q", "main")
    started = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("trunk", revision, "1" * 40))
    with pytest.raises(ValueError, match="use a PR"):
        ship_actions.pre_push(root)
    started.assert_not_called()


def test_the_mutation_budget_comes_from_the_pushed_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path)
    parent = git(root, "rev-parse", "HEAD").strip()
    git(root, "switch", "-qc", "task")
    write_policy(root, pre_push_mutation_seconds=0.0)
    revision = commit(root, "turn the mutation budget off")
    git(root, "switch", "-q", "main")
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("task", revision, parent))
    assert ship_actions.pre_push(root) == 0
    assert [call.args[1][0] for call in hard_eng.call_args_list] == ["check"]


def narrow_options(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    script: str,
    module: str | None,
) -> list[str]:
    root = project(tmp_path)
    parent = git(root, "rev-parse", "HEAD").strip()
    (root / "change.txt").write_text("change")
    revision = commit(root, "change")
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    hooks = tmp_path / "snapshot/.hooks"
    (hooks / "hard-eng.py").write_text(script)
    if module is not None:
        (hooks / "gate_runner.py").write_text(module)
    push_input(monkeypatch, update_line("task", revision, parent))
    assert ship_actions.pre_push(root) == 0
    return hard_eng.call_args_list[0].args[1][3:]


def test_a_pushed_revision_with_the_runner_module_gets_the_narrow_options(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    options = narrow_options(
        tmp_path, monkeypatch, "", "--without-dependents --related-tests"
    )
    assert options == ["--without-dependents", "--related-tests"]


@pytest.mark.parametrize(
    ("script", "expected"),
    [
        (
            "--without-dependents --related-tests",
            ["--without-dependents", "--related-tests"],
        ),
        ("--without-dependents", ["--without-dependents"]),
        ("", []),
    ],
)
def test_an_older_pushed_revision_keeps_its_own_options(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, script: str, expected: list[str]
) -> None:
    assert narrow_options(tmp_path, monkeypatch, script, None) == expected


@pytest.mark.parametrize("row", ["no-block", "no-file", "invalid-json"])
def test_a_pushed_commit_without_a_shipping_policy_is_refused_with_the_step(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, row: str
) -> None:
    root = project(tmp_path)
    git(root, "switch", "-qc", "task")
    gates = root / "hard-eng.gates.json"
    if row == "no-file":
        gates.unlink()
        (root / "other.txt").write_text("x")
    else:
        gates.write_text('{"packages": []}' if row == "no-block" else "{")
    revision = commit(root, "commit without a policy")
    write_policy(root)
    started = no_snapshot(monkeypatch)
    push_input(monkeypatch, new_branch_line("task", revision))
    with pytest.raises(
        ShippingError, match=rf"Pushed commit {revision[:12]} has"
    ) as refused:
        ship_actions.pre_push(root)
    assert "commit it and push again" in str(refused.value)
    started.assert_not_called()


def test_a_pushed_commit_with_a_policy_passes_from_a_checkout_without_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path)
    parent = git(root, "rev-parse", "HEAD").strip()
    (root / "change.txt").write_text("change")
    revision = commit(root, "change")
    git(root, "switch", "-q", "--detach", parent)
    (root / "hard-eng.gates.json").unlink()
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("task", revision, parent))
    assert ship_actions.pre_push(root) == 0
    assert hard_eng.call_args_list[0].args[1][0] == "check"


@pytest.mark.parametrize("key", ["local", "ci"])
def test_a_direct_base_push_is_refused_before_any_snapshot(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, key: str
) -> None:
    root = project(tmp_path, pre_push_checks=key)
    revision = git(root, "rev-parse", "HEAD").strip()
    started = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("main", revision, "2" * 40))
    with pytest.raises(ValueError, match="use a PR"):
        ship_actions.pre_push(root)
    started.assert_not_called()


GATE_CODE = (
    "import os, pathlib, sys\n"
    "pathlib.Path({counter!r}).open('a').write('x')\n"
    "if os.environ.get('PASS_FAILS'):\n"
    "    sys.exit(1)\n"
    "if os.environ.get('PASS_LEAKS'):\n"
    "    pathlib.Path('leak.txt').write_text('x')\n"
    "if os.environ.get('PASS_EDITS'):\n"
    "    pathlib.Path('task.txt').write_text('edited by a gate')\n"
)


class Pushed:
    def __init__(
        self,
        runner: ModuleType,
        tmp_path: Path,
        policy: ShippingPolicy,
        extra: list[dict[str, object]] | None = None,
        files: dict[str, str] | None = None,
    ) -> None:
        self.extra = extra or []
        self.root = tmp_path
        self.counter = tmp_path.parent / f"{tmp_path.name}-counter"
        self.bare = tmp_path.parent / f"{tmp_path.name}-origin.git"
        self.policy = policy
        git(self.root, "init", "--bare", "-q", str(self.bare))
        git(self.root, "config", "user.name", "Pass Fixture")
        git(self.root, "config", "user.email", "pass@example.invalid")
        git(self.root, "branch", "-M", "main")
        hooks = self.root / ".hooks"
        hooks.mkdir()
        for source in hook_files():
            (hooks / source.name).write_bytes(source.read_bytes())
        (self.root / ".gitignore").write_text("__pycache__/\ninstalled.flag\n")
        self.write_config()
        for name, text in (files or {}).items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)
        git(self.root, "add", ".")
        git(self.root, "commit", "-qm", "initial base")
        self.base = git(self.root, "rev-parse", "HEAD").strip()
        git(self.root, "remote", "add", "origin", str(self.bare))
        git(self.root, "push", "-q", "origin", "main")
        git(self.root, "switch", "-qc", "feature/pass")

    def write_config(self, **changes: object) -> None:
        config: dict[str, object] = {
            "packages": [],
            "shipping": self.policy,
            "shared": [
                {
                    "name": "counted-check",
                    "command": [
                        sys.executable,
                        "-c",
                        GATE_CODE.format(counter=str(self.counter)),
                    ],
                },
                *self.extra,
            ],
        } | changes
        (self.root / "hard-eng.gates.json").write_text(json.dumps(config))

    def task(self, text: str = "committed") -> str:
        plan = self.root / "PLAN.md"
        plan.write_text(plan.read_text() + f"\nTask change {text}.\n")
        (self.root / "task.txt").write_text(text)
        git(self.root, "add", ".")
        git(self.root, "commit", "-qm", f"task {text}")
        revision = git(self.root, "rev-parse", "HEAD").strip()
        record_challenge(self.root, revision, self.base)
        return revision

    def check(
        self,
        *arguments: str,
        base: str | None = None,
        env: dict[str, str] | None = None,
        cwd: Path | None = None,
    ) -> int:
        base = self.base if base is None else base
        command = [sys.executable, ".hooks/hard-eng.py", "check", *arguments]
        if base:
            command += ["--base", base]
        return subprocess.run(
            command, cwd=cwd or self.root, env=os.environ | (env or {}), check=False
        ).returncode

    def add_submodule(self, tmp_path: Path) -> Path:
        library = tmp_path.parent / f"{tmp_path.name}-library"
        init(library)
        (library / "lib.txt").write_text("library")
        commit(library, "library")
        git(
            self.root,
            *("-c", "protocol.file.allow=always"),
            *("submodule", "add", "-q", library.as_uri(), "component"),
        )
        return self.root / "component"

    def runs(self) -> int:
        return len(self.counter.read_text()) if self.counter.exists() else 0

    def record(self) -> Path:
        return self.root / ".git/hard-eng-passed"

    def push(
        self, monkeypatch: pytest.MonkeyPatch, revision: str, old: str | None = None
    ) -> int:
        line = update_line("feature/pass", revision, old or "0" * 40)
        push_input(monkeypatch, line)
        return ship_actions.pre_push(self.root)


def prepared(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    files: dict[str, str] | None = None,
    mutation_seconds: float = 0.0,
) -> Pushed:
    monkeypatch.delenv("CI", raising=False)
    shipping_policy["pre_push_mutation_seconds"] = mutation_seconds
    return Pushed(runner, tmp_path, shipping_policy, files=files)


@pytest.fixture
def pushed(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> Pushed:
    return prepared(runner, tmp_path, shipping_policy, monkeypatch)


def test_a_full_check_that_passed_on_the_pushed_commit_spares_the_push_check(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    revision = pushed.task()
    assert pushed.check() == 0
    assert pushed.runs() == 1
    capsys.readouterr()
    starts = git_starts(lambda: pushed.push(monkeypatch, revision))
    output = capsys.readouterr().out
    assert earlier_base_checks(starts) == 0
    assert pushed.runs() == 1
    assert re.search(
        r"Hard Eng: the full check passed on this exact commit and base \d+ min ago; "
        r"not repeating it\.\n",
        output,
    )
    assert len(ship_actions.worktrees(pushed.root)) == 1


MISSES = [
    "tracked-edit",
    "untracked-file",
    "untracked-hidden",
    "gate-leaves-file",
    "submodule-moved",
    "submodule-edited",
    "amended",
    "quick",
    "only-language",
    "stage-ready",
    "old-record",
    "future-record",
    "unreadable-record",
]


def rewrite_record(pushed: Pushed, row: str) -> None:
    saved = json.loads(pushed.record().read_text())
    if row == "old-record":
        saved["time"] = time.time() - 1860
    elif row == "future-record":
        saved["time"] = time.time() + 3600
    else:
        pushed.record().write_text("{")
        return
    pushed.record().write_text(json.dumps(saved))


@pytest.mark.parametrize("row", MISSES)
def test_the_push_check_runs_when_the_pass_does_not_cover_the_pushed_commit(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch, tmp_path: Path, row: str
) -> None:
    component = pushed.add_submodule(tmp_path) if row.startswith("submodule") else None
    revision = pushed.task()
    env: dict[str, str] = {}
    if row == "tracked-edit":
        (pushed.root / "task.txt").write_text("edited after the commit")
    if row == "untracked-hidden":
        git(pushed.root, "config", "status.showUntrackedFiles", "no")
    if row in {"untracked-file", "untracked-hidden"}:
        (pushed.root / "scratch.txt").write_text("scratch")
    if row == "submodule-moved":
        assert component
        git(component, "config", "user.name", "Pass Fixture")
        git(component, "config", "user.email", "pass@example.invalid")
        (component / "next.txt").write_text("next")
        commit(component, "move the submodule")
    if row == "submodule-edited":
        assert component
        (component / "lib.txt").write_text("edited")
    if row == "gate-leaves-file":
        env = {"PASS_LEAKS": "1"}
    arguments = {
        "quick": ["--quick"],
        "only-language": ["--only-language", "python"],
        "stage-ready": ["--plan-stage", "Ready"],
    }.get(row, [])
    assert pushed.check(*arguments, base=pushed.base, env=env) == 0
    before = pushed.runs()
    covers = row == "amended" or row.endswith("-record")
    assert pushed.record().is_file() is covers
    if row.endswith("-record"):
        rewrite_record(pushed, row)
    if row == "amended":
        git(pushed.root, "commit", "--amend", "-qm", "task amended")
        revision = git(pushed.root, "rev-parse", "HEAD").strip()
        record_challenge(pushed.root, revision, pushed.base)
    assert pushed.push(monkeypatch, revision) == 0
    assert pushed.runs() == before + 1


def earlier_base_checks(starts: list[list[str]]) -> int:
    return len([command for command in starts if "--end-of-options" in command])


def test_a_push_to_an_existing_branch_reuses_a_pass_from_its_earlier_branch_point(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0
    assert pushed.runs() == 1
    capsys.readouterr()
    starts = git_starts(lambda: pushed.push(monkeypatch, second, first))
    assert pushed.runs() == 1
    assert "the full check passed on this exact commit from an earlier base" in (
        capsys.readouterr().out
    )
    assert earlier_base_checks(starts) == 1


@pytest.mark.parametrize("mutation_seconds", [0.0, 30.0])
def test_a_reused_push_still_checks_debt_against_the_push_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    mutation_seconds: float,
) -> None:
    def debt(count: int) -> str:
        return json.dumps({"version": 1, "gates": {"./lint": {"a": count}}})

    pushed = prepared(
        runner,
        tmp_path,
        shipping_policy,
        monkeypatch,
        {"hard-eng.debt.json": debt(2)},
        mutation_seconds,
    )
    (pushed.root / "hard-eng.debt.json").write_text(debt(1))
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    (pushed.root / "hard-eng.debt.json").write_text(debt(2))
    second = pushed.task("second")
    assert pushed.check() == 0
    capfd.readouterr()
    assert pushed.push(monkeypatch, second, first) != 0
    assert "HE-DEBT-SHRINK-ONLY: hard-eng.debt.json grew for ./lint" in (
        capfd.readouterr().err
    )


@pytest.mark.parametrize("mutation_seconds", [0.0, 30.0])
def test_a_reused_push_still_runs_the_comment_rules_against_the_push_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    mutation_seconds: float,
) -> None:
    pushed = prepared(
        runner, tmp_path, shipping_policy, monkeypatch, None, mutation_seconds
    )
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0
    calls = recorded_runs(monkeypatch)
    runs = pushed.runs()
    assert pushed.push(monkeypatch, second, first) == 0
    assert pushed.runs() == runs
    assert calls[0] == ["check", "--base", first, "--quick"]


def test_a_pass_whose_base_is_not_an_ancestor_of_the_push_base_runs_the_full_check(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    side = git(
        pushed.root,
        "commit-tree",
        f"{pushed.base}^{{tree}}",
        "-p",
        pushed.base,
        "-m",
        "side",
    )
    assert pushed.check(base=side) == 0
    assert pushed.runs() == 1
    starts = git_starts(lambda: pushed.push(monkeypatch, second, first))
    assert pushed.runs() == 2
    assert earlier_base_checks(starts) == 1


def test_a_failed_full_check_removes_the_earlier_pass(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    revision = pushed.task()
    assert pushed.check() == 0
    assert pushed.record().is_file()
    assert pushed.check(env={"PASS_FAILS": "1"}) == 1
    assert not pushed.record().exists()
    before = pushed.runs()
    assert pushed.push(monkeypatch, revision) == 0
    assert pushed.runs() == before + 1


def test_a_push_from_a_linked_worktree_uses_only_that_worktree_pass(
    pushed: Pushed, tmp_path: Path
) -> None:
    revision = pushed.task()
    hook = pushed.root / ".git/hooks/pre-push"
    hook.write_text(f"#!/bin/sh\nexec {sys.executable} .hooks/hard-eng.py pre-push\n")
    hook.chmod(0o755)
    linked = tmp_path.parent / f"{tmp_path.name}-linked"
    git(pushed.root, "worktree", "add", "-q", "--detach", str(linked), revision)
    assert pushed.check() == 0
    assert pushed.record().is_file()
    git(linked, "push", "-q", "origin", "HEAD:refs/heads/feature/one")
    assert pushed.runs() == 2
    assert pushed.check(cwd=linked) == 0
    git(linked, "push", "-q", "origin", "HEAD:refs/heads/feature/two")
    assert pushed.runs() == 3


STARTED: list[list[str]] = []
COUNTING: list[bool] = []


def record_start(event: str, arguments: tuple[object, ...]) -> None:
    if COUNTING and event == "subprocess.Popen":
        command = arguments[1]
        assert isinstance(command, list)
        if Path(str(arguments[0])).name == "git":
            STARTED.append([str(part) for part in command])


sys.addaudithook(record_start)


def git_starts(run: Callable[[], int]) -> list[list[str]]:
    STARTED.clear()
    COUNTING.append(True)
    try:
        assert run() == 0
    finally:
        COUNTING.clear()
    return list(STARTED)


def test_the_quick_check_starts_no_git_for_the_pass_record(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("CI", raising=False)
    configure(tmp_path, [gate("suite", "pass")])
    (tmp_path / ".gitignore").write_text("__pycache__/\n")
    git(tmp_path, "config", "user.name", "Pass Fixture")
    git(tmp_path, "config", "user.email", "pass@example.invalid")
    base = commit(tmp_path, "start")
    resolve = ["rev-parse", "--verify", "-q", f"{base}^{{commit}}"]
    old = tmp_path / ".git/hard-eng-passed"

    def starts(kept: bool = True, **options: bool) -> tuple[int, int]:
        old.write_text("{}")
        found = git_starts(lambda: runner.check(base=base, **options))
        assert (old.read_text() == "{}") is kept
        return (
            len([c for c in found if "--porcelain=v2" in c]),
            [c[1:] for c in found].count(resolve),
        )

    quick = starts(quick=True)
    assert quick[0] == 0
    assert starts(dependents=False) == quick
    assert starts(related_tests=True) == quick
    monkeypatch.setenv("CI", "true")
    assert starts() == quick
    monkeypatch.delenv("CI")
    statuses, resolves = starts(kept=False)
    assert statuses == 2
    assert resolves - quick[1] == 1


def test_after_a_spared_check_the_mutation_report_runs_on_installed_dependencies(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    install: dict[str, object] = {
        "name": "install",
        "role": "lockfiles",
        "command": [sys.executable, "-c", "open('installed.flag', 'w').write('x')"],
    }
    monkeypatch.delenv("CI", raising=False)
    pushed = Pushed(runner, tmp_path, shipping_policy, [install])
    revision = pushed.task()
    assert pushed.check() == 0
    assert pushed.record().is_file()
    calls: list[list[str]] = []
    installed: list[bool] = []
    run_check = ship_actions.run_hard_eng

    def run(checkout: Path, arguments: list[str], environment: dict[str, str]) -> int:
        calls.append(arguments)
        if arguments[0] == "check":
            return run_check(checkout, arguments, environment)
        installed.append((checkout / "installed.flag").is_file())
        return 0

    monkeypatch.setattr(ship_actions, "run_hard_eng", run)
    runs = pushed.runs()
    assert pushed.push(monkeypatch, revision) == 0
    assert calls[0] == ["check", "--base", pushed.base, "--quick"]
    assert [call[0] for call in calls] == ["check", "mutation"]
    assert installed == [True]
    assert pushed.runs() == runs


CI_WORKFLOW = {
    ".github/workflows/hard-eng.yml": (
        "name: hard-eng\non: [pull_request]\njobs:\n  check:\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: python3 .hooks/hard-eng.py check --base origin/main\n"
    )
}
FILES_SCAN: dict[str, object] = {
    "name": "secrets-files",
    "role": "secrets-files",
    "command": [
        *("gitleaks", "dir", ".", "--redact=100", "--no-banner"),
        *("--report-format", "sarif"),
        *("--report-path", "coverage/gitleaks-files.sarif"),
    ],
    "report": {"type": "gitleaks", "path": "coverage/gitleaks-files.sarif"},
}
HISTORY_SCAN: dict[str, object] = {
    "name": "secrets-history",
    "role": "secrets-history",
    "command": [
        "gitleaks",
        "git",
        ".",
        "--redact=100",
        "--no-banner",
        "--log-opts=--all",
        "--report-format",
        "sarif",
        "--report-path",
        "coverage/gitleaks-history.sarif",
    ],
    "report": {"type": "gitleaks", "path": "coverage/gitleaks-history.sarif"},
}


WORKFLOW_GATES: list[dict[str, object]] = [
    {"name": "workflows", "role": "workflows", "command": ["actionlint", "-no-color"]},
    {
        "name": "ci-security",
        "role": "ci-security",
        "command": [
            *("zizmor", "--strict-collection", "--persona=auditor"),
            *("--format=plain", "."),
        ],
    },
]


def recorded_runs(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    calls: list[list[str]] = []

    def run(_checkout: Path, arguments: list[str], _environment: object) -> int:
        calls.append(arguments)
        return 0

    monkeypatch.setattr(ship_actions, "run_hard_eng", run)
    return calls


def leaves_checks_to_ci(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    mutation: float = 0.0,
    key: str = "ci",
) -> Pushed:
    """A project whose base commit holds the key, with the gates and the workflow that the key needs."""
    shipping_policy["pre_push_checks"] = key
    shipping_policy["pre_push_mutation_seconds"] = mutation
    monkeypatch.delenv("CI", raising=False)
    return Pushed(
        runner,
        tmp_path,
        shipping_policy,
        [FILES_SCAN, HISTORY_SCAN, *WORKFLOW_GATES],
        CI_WORKFLOW,
    )


def test_a_follow_up_ci_push_names_the_base_tip_for_the_commit_warning(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    first = pushed.task("first")
    second = pushed.task("second")
    run = Mock(return_value=0)
    monkeypatch.setattr(ship_actions, "run_hard_eng", run)
    assert pushed.push(monkeypatch, second, first) == 0
    assert run.call_args.args[2].get(PUSH_TARGET) == pushed.base


def turn_key_on(pushed: Pushed, message: str = "turn the key on") -> str:
    pushed.policy["pre_push_checks"] = "ci"
    pushed.write_config()
    return pushed.task(message)


def test_a_policy_without_the_key_runs_the_same_commands_as_before(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    revision = pushed.task()
    calls = recorded_runs(monkeypatch)
    starts = git_starts(lambda: pushed.push(monkeypatch, revision, pushed.base))
    assert calls == [
        ["check", "--base", pushed.base, "--without-dependents", "--related-tests"]
    ]
    assert not [c for c in starts if c[1] in {"ls-remote", "fetch"}]


def test_a_base_that_leaves_checks_to_ci_runs_one_cheap_check_and_no_full_gate_when_mutation_is_off(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    revision = pushed.task()
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert calls == [["check", "--commit-secrets", "--base", pushed.base]]
    output = capsys.readouterr().out
    assert 'the full check is left to CI (shipping pre_push_checks "ci")' in output


def test_a_base_that_leaves_checks_to_ci_still_runs_the_secret_scan_and_the_mutation_report(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = leaves_checks_to_ci(
        runner, tmp_path, shipping_policy, monkeypatch, mutation=30.0
    )
    revision = pushed.task()
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert calls == [
        ["check", "--commit-secrets", "--base", pushed.base],
        ["check", "--base", pushed.base, "--quick"],
        ["mutation", "--base", pushed.base, "--in-place", "--seconds", "30.0"],
    ]


def test_a_pushed_commit_that_turns_the_key_on_still_runs_the_full_check(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    revision = turn_key_on(pushed)
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert [call[0] for call in calls] == ["check"]
    assert "--commit-secrets" not in calls[0]


def test_a_second_push_after_a_commit_that_turned_the_key_on_runs_the_full_check(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    first = turn_key_on(pushed)
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, second, first) == 0
    assert [call[0] for call in calls] == ["check"]
    assert "--commit-secrets" not in calls[0]


def test_a_pushed_policy_naming_a_base_the_remote_does_not_name_runs_the_full_check(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    git(pushed.root, "push", "-q", "origin", "main:refs/heads/release")
    pushed.policy["base"] = "release"
    pushed.write_config()
    revision = pushed.task("name a base that the remote does not name")
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert "--commit-secrets" not in calls[0]


def a_secret() -> str:
    letters = string.ascii_letters + string.digits
    return "ghp_" + "".join(random.Random(7).choices(letters, k=36))


@pytest.mark.parametrize("leaks", [True, False])
def test_the_commit_secret_scan_blocks_a_leaked_secret_when_checks_are_left_to_ci(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    leaks: bool,
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    (pushed.root / "token.txt").write_text(f"token = {a_secret()}\n" if leaks else "x")
    pushed.task("add a token")
    (pushed.root / "token.txt").unlink()
    revision = pushed.task("remove the token again")
    git(pushed.root, "switch", "-q", "main")
    assert (pushed.push(monkeypatch, revision, pushed.base) != 0) is leaks


def watch_checkout_setup(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Mock]:
    """A post-checkout hook that leaves a marker, and a spy on the setup of the pushed copy."""
    pushed.add_submodule(pushed.root)
    git(pushed.root, "commit", "-qm", "add a component")
    record_challenge(
        pushed.root, git(pushed.root, "rev-parse", "HEAD").strip(), pushed.base
    )
    marker = pushed.root / ".git/post-checkout-ran"
    hook = pushed.root / ".git/hooks/post-checkout"
    hook.write_text(f"#!/bin/sh\ntouch '{marker}'\n")
    hook.chmod(0o755)
    prepare = Mock(wraps=ship_actions.prepare_checkout)
    monkeypatch.setattr(ship_actions, "prepare_checkout", prepare)
    return marker, prepare


def push_expecting_setup(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    revision: str,
    marker: Path,
    prepare: Mock,
) -> None:
    recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    prepare.assert_called_once()
    assert marker.exists()


def test_a_base_that_leaves_checks_to_ci_sets_up_no_copy_for_the_secret_scan(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    pushed.task()
    marker, prepare = watch_checkout_setup(pushed, monkeypatch)
    revision = git(pushed.root, "rev-parse", "HEAD").strip()
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert calls == [["check", "--commit-secrets", "--base", pushed.base]]
    prepare.assert_not_called()
    assert not marker.exists()


def test_a_base_that_leaves_checks_to_ci_sets_up_the_copy_when_mutation_will_run(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = leaves_checks_to_ci(
        runner, tmp_path, shipping_policy, monkeypatch, mutation=30.0
    )
    pushed.task()
    marker, prepare = watch_checkout_setup(pushed, monkeypatch)
    revision = git(pushed.root, "rev-parse", "HEAD").strip()
    push_expecting_setup(pushed, monkeypatch, revision, marker, prepare)


@pytest.mark.parametrize(
    "path", ["component/inner", "packages/../component/inner", "packages/../other"]
)
def test_a_base_that_leaves_checks_to_ci_sets_up_the_copy_for_a_package_in_a_submodule(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    path: str,
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    pushed.task()
    marker, prepare = watch_checkout_setup(pushed, monkeypatch)
    pushed.write_config(packages=[{"path": path, "checks": []}])
    revision = pushed.task("a package in the component")
    push_expecting_setup(pushed, monkeypatch, revision, marker, prepare)


def test_a_push_that_runs_the_full_check_still_sets_up_the_copy(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    pushed.task()
    marker, prepare = watch_checkout_setup(pushed, monkeypatch)
    revision = git(pushed.root, "rev-parse", "HEAD").strip()
    push_expecting_setup(pushed, monkeypatch, revision, marker, prepare)


def test_a_changed_working_tree_gitleaks_config_does_not_hide_a_pushed_secret(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = leaves_checks_to_ci(runner, tmp_path, shipping_policy, monkeypatch)
    (pushed.root / "token.txt").write_text(f"token = {a_secret()}\n")
    pushed.task("add a token")
    (pushed.root / "token.txt").unlink()
    revision = pushed.task("remove the token again")
    (pushed.root / ".gitleaks.toml").write_text(
        '[extend]\nuseDefault = false\n[allowlist]\nregexes = [".*"]\n'
    )
    (pushed.root / ".gitleaksignore").write_text("*\n")
    assert pushed.push(monkeypatch, revision, pushed.base) != 0


@pytest.mark.parametrize(
    ("key", "edits", "fails"),
    [("ci", True, True), ("local", True, False), ("ci", False, False)],
)
def test_under_ci_a_gate_that_edits_a_tracked_file_fails_only_when_the_base_leaves_checks_to_ci(
    pushed: Pushed,
    capfd: pytest.CaptureFixture[str],
    key: str,
    edits: bool,
    fails: bool,
) -> None:
    pushed.policy["pre_push_checks"] = key
    pushed.write_config()
    git(pushed.root, "commit", "-qam", "base policy", "--allow-empty")
    git(pushed.root, "push", "-q", "origin", "feature/pass:main")
    pushed.base = git(pushed.root, "rev-parse", "HEAD").strip()
    pushed.policy["pre_push_checks"] = "local"
    pushed.write_config()
    pushed.task()
    env = {"CI": "true"} | ({"PASS_EDITS": "1"} if edits else {})
    assert pushed.check(env=env) == int(fails)
    assert ("a gate changed pushed files: task.txt" in capfd.readouterr().out) is fails


@pytest.mark.parametrize(
    "row", ["no-base", "no-gates-file", "invalid-gates", "no-block", "absent-sha"]
)
def test_a_failed_base_lookup_in_ci_leaves_the_check_unchanged(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, row: str
) -> None:
    from process_group import ci_edits, ci_owns_checks

    root = project(tmp_path)
    (root / "task.txt").write_text("edited")
    base = {
        "no-base": None,
        "absent-sha": "f" * 40,
        "no-gates-file": None,
        "invalid-gates": None,
        "no-block": None,
    }[row]
    if row in {"no-gates-file", "invalid-gates", "no-block"}:
        gates = root / "hard-eng.gates.json"
        if row == "no-gates-file":
            gates.unlink()
            (root / "other.txt").write_text("x")
        else:
            gates.write_text("{" if row == "invalid-gates" else '{"packages": []}')
        base = commit(root, "base without a usable policy")
    monkeypatch.setenv("CI", "true")
    assert ci_owns_checks(root, base) is False
    assert ci_edits(root, base) is False


def test_left_to_ci_push_lists_every_failed_record_in_one_refusal(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    work_branch(
        repository,
        completed_plan,
        "changed 0\n" + "line 1\n" * 29,
        "// eslint-disable-next-line\nf();\n",
    )
    (repository / "docs/adr").mkdir(parents=True)
    (repository / "docs/adr/0002-new.md").write_text("# 0002\n\nStatus: Accepted\n")
    commit(repository, "record a decision")
    assert push_check(runner, repository, monkeypatch) == 1
    shown = capsys.readouterr().out
    assert "0002-new.md needs an 'Applies to:'" in shown
    assert "eslint-disable" in shown


def test_a_ci_push_warns_when_the_branch_nears_the_commit_cap(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    work_branch(repository, completed_plan, "x = 1\n" + "line 1\n" * 29)
    for number in range(80):
        git(repository, "commit", "--allow-empty", "-qm", f"step {number}")
    assert push_check(runner, repository, monkeypatch) == 0
    assert "this branch has 81 commits" in capsys.readouterr().out


def test_a_full_check_prints_the_commit_warning_near_the_cap(
    runner: ModuleType,
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    for number in range(80):
        git(repository, "commit", "--allow-empty", "-qm", f"step {number}")
    monkeypatch.setattr(runner, "ROOT", repository)
    runner.before_gates([], False, None)
    assert "this branch has 80 commits" in capsys.readouterr().out
