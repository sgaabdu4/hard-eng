"""#1455: the secret history scan reads the range that its caller's base gives, and names that range when it runs."""

import json
import sys
from collections.abc import Callable
from functools import partial
from pathlib import Path
from types import ModuleType

import gitleaks_scan
import pytest
from conftest import commit, git, init
from gate_config import Group


def test_history_scan_covers_only_commits_a_known_base_lacks(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """A based check must not rescan the whole history; an unknown base must; the base resolves when the scan runs."""
    base = git(repository, "rev-parse", "HEAD")
    full = ["gitleaks", "git", ".", "--log-opts=--all", "--report-path", "r.sarif"]
    named = gitleaks_scan.new_commits_command(full, "HEAD")
    assert gitleaks_scan.history_range("secrets-history", named, repository) == [
        *full[:3],
        f"--log-opts={base}..HEAD",
        *full[4:],
    ]
    assert capsys.readouterr().out == f"{SINCE}{base[:7]}.\n"
    pushable = [*full[:3], "--log-opts=--remotes --tags HEAD", *full[4:]]
    assert gitleaks_scan.new_commits_command(full, None) == pushable
    for unknown in (None, "0" * 40, "missing-reference", "--all"):
        command = gitleaks_scan.new_commits_command(full, unknown)
        assert (
            gitleaks_scan.history_range("secrets-history", command, repository)
            == pushable
        )
    assert capsys.readouterr().out == WIDE * 4
    custom = [*full[:3], "--log-opts=main..HEAD"]
    assert gitleaks_scan.new_commits_command(custom, "HEAD") == custom


SINCE = "Secret history scan covers commits since "
WIDE = (
    "Secret history scan covers every remote branch, every tag and HEAD, as no base "
    "resolved; `check --base <remote default branch>` scans only this branch's commits.\n"
)
EVERY_REF = "Secret history scan covers every commit of every ref.\n"
HISTORY = ["gitleaks", "git", ".", "--redact=100", "--no-banner", "--log-opts=--all"]
KEY = "AKIA" + "IOSFODNN7EXAMPLQ\n"


def history_project(
    root: Path, files: dict[str, str], packages: list[dict[str, object]] | None = None
) -> Path:
    """A repository on `main` with the product documents, whose gates hold the shared secret gates and `packages`, with `files` in one commit."""
    from conftest import copy_product_docs, secrets_gates

    project = root / "project"
    init(project)
    copy_product_docs(project)
    (project / ".gitignore").write_text("coverage/\n")
    (project / "hard-eng.gates.json").write_text(
        json.dumps({"packages": packages or [], "shared": secrets_gates()})
    )
    for name, text in files.items():
        (project / name).write_text(text)
    for package in packages or []:
        (project / str(package["path"]) / "coverage").mkdir(parents=True)
    commit(project, "base history")
    git(project, "branch", "-M", "main")
    (project / "coverage").mkdir()
    return project


def run_history(
    project: Path, load: Callable[[], list[Group]], capsys: pytest.CaptureFixture[str]
) -> tuple[list[str], str, str]:
    """Load the gates with the loader of the named command, then run the shared history gate: the files of its findings, what the load printed and what the run printed."""
    groups = load()
    loaded = capsys.readouterr().out
    [gate] = [
        gate
        for group in groups
        if group["path"] == "."
        for gate in group["checks"]
        if gate["role"] == "secrets-history"
    ]
    with (project.parent / "history.log").open("w+") as log:
        gitleaks_scan.run_gate_command(
            "secrets-history", gate["command"], project, 300, log, log
        )
    [run] = json.loads((project / gate["report"]["path"]).read_text())["runs"]
    found = sorted(
        location["physicalLocation"]["artifactLocation"]["uri"]
        for result in run["results"]
        for location in result["locations"]
    )
    return found, loaded, capsys.readouterr().out


def test_a_based_history_scan_names_its_range_as_it_runs_and_skips_an_old_secret_on_another_branch(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1455: adopt loads its gates with the update base it judges and every group, so the scan reads only the commits that base lacks; the load starts no Git process and prints nothing, and the scan names its range when it runs."""
    import gate_config
    from gitleaks_entries import ensure_gitleaks

    ensure_gitleaks(900)
    project = history_project(tmp_path, {"old.txt": KEY})
    base = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "other")
    (project / "other.txt").write_text(KEY)
    git(project, "add", ".")
    git(project, "commit", "-qm", "another task")
    git(project, "update-ref", "refs/remotes/origin/other", "HEAD")
    git(project, "switch", "-qc", "task", base)
    git(project, "branch", "-qD", "other")
    git(project, "commit", "-q", "--allow-empty", "-m", "task")
    capsys.readouterr()
    since = f"{SINCE}{base[:7]}.\n"
    adopted = partial(gate_config.load_groups, project, base, all_groups=True)
    assert run_history(project, adopted, capsys) == ([], "", since)
    (project / "new.txt").write_text(KEY)
    git(project, "add", ".")
    git(project, "commit", "-qm", "a secret in the adopted range")
    assert run_history(project, adopted, capsys) == (["new.txt"], "", since)


@pytest.mark.parametrize("branch", ["main", "task"])
def test_a_first_push_to_an_empty_remote_scans_the_whole_history(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], branch: str
) -> None:
    """#1455: a first push to an empty remote has no remote base and no remote tip, so it runs the ordinary check, whose loader keeps the scan wide; the scan finds a secret that a later commit removed and names its range and the `check --base` step."""
    import ci_jobs
    import gate_config
    import plans
    import ship_actions
    from gitleaks_entries import ensure_gitleaks

    ensure_gitleaks(900)
    project = history_project(tmp_path, {"old.txt": KEY})
    git(project, "rm", "-q", "old.txt")
    git(project, "commit", "-qm", "remove the secret")
    if branch == "task":
        git(project, "switch", "-qc", "task")
        git(project, "commit", "-q", "--allow-empty", "-m", "task")
    git(project, "init", "-q", "--bare", str(tmp_path / "remote.git"))
    git(project, "remote", "add", "origin", str(tmp_path / "remote.git"))
    head = git(project, "rev-parse", "HEAD")
    target = f"refs/heads/{branch}"
    base = ship_actions.push_base(project, "main", target, "0" * 40, head)
    assert base is None
    capsys.readouterr()
    checked = partial(
        gate_config.load_groups,
        project,
        plans.plan_base(project, base, None, False),
        dependents=True,
        workflow_checked=ci_jobs.merging_in_workflow(None),
        all_groups=False,
    )
    assert run_history(project, checked, capsys) == (["old.txt"], "", WIDE)


def test_a_package_history_scan_names_every_ref_beside_the_shared_scan_range(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1455: every history scan that runs prints one range line; a package scan keeps every commit of every ref, beside the shared scan of the commits its base lacks, on the commit-only push path."""
    from gitleaks_entries import ensure_gitleaks

    ensure_gitleaks(900)
    report = "coverage/package-history.sarif"
    package = {
        "name": "package-history",
        "role": "secrets-history",
        "command": [*HISTORY, "--report-format", "sarif", "--report-path", report],
        "report": {"type": "gitleaks", "path": report},
    }
    project = history_project(
        tmp_path, {}, [{"path": "packages/sub", "checks": [package]}]
    )
    base = git(project, "rev-parse", "HEAD")
    capsys.readouterr()
    groups = gitleaks_scan.secret_history_groups(project, base)
    commands = {}
    with (tmp_path / "history.log").open("w+") as log:
        for group in groups:
            [gate] = group["checks"]
            done = gitleaks_scan.run_gate_command(
                "secrets-history",
                gate["command"],
                project / group["path"],
                300,
                log,
                log,
            )
            commands[group["path"]] = done.args
    assert capsys.readouterr().out == EVERY_REF + f"{SINCE}{base[:7]}.\n"
    assert "--log-opts=--all" in commands["packages/sub"]


def test_a_quick_check_with_a_base_prints_no_history_range(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1455: a quick check runs no history scan, so it starts no Git process for one and prints no range."""
    from conftest import configure, gate, secrets_gates

    history = [check for check in secrets_gates() if check["role"] == "secrets-history"]
    configure(tmp_path, [gate("lint", "pass", role="lint", parallel=True), *history])
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "gates")
    base = git(tmp_path, "rev-parse", "HEAD")
    capsys.readouterr()
    assert runner.check(base=base, quick=True) == 0
    assert "Secret history scan" not in capsys.readouterr().out


def test_the_session_start_output_with_a_shared_history_gate_is_json(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1455: session start loads a shared history gate with no added line, so its answer stays one JSON object."""
    import io
    from unittest.mock import Mock

    import agent_hooks
    import update_runner
    from conftest import configure, copy_product_docs, secrets_gates

    copy_product_docs(repository)
    configure(repository, secrets_gates())
    monkeypatch.setattr(update_runner, "start_update", Mock(return_value="no update"))
    monkeypatch.setattr(sys, "stdin", io.StringIO('{"session_id":"start"}'))
    assert agent_hooks.handle_event(repository, "session", "claude") == 0
    output = json.loads(capsys.readouterr().out)
    assert "Gates: ok." in output["hookSpecificOutput"]["additionalContext"]
