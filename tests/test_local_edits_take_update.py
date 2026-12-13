"""Opt-in `--take-update` resolves overlapping merged-skill conflicts without weakening defaults."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import ci_setup
import local_edits
import pytest
import update
import update_runner
from conftest import SOURCE, add_origin, commit, git, init
from test_updates import select_release

SKILL = ".agents/skills/trello-coordinator/SKILL.md"
RUN_REF = ".agents/skills/trello-coordinator/references/run.md"
TRELLO_SCRIPT = ".agents/skills/trello-coordinator/scripts/trello.py"
WORKFLOW_DOC = ".agents/skills/he/references/workflow.md"
SETUP_TAKE_CMD = (
    "curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh "
    "| sh -s -- --take-update"
)
CLI_TAKE_CMD = "python3 .hooks/hard-eng.py update --take-update"


def install_trello_skill(source: Path, target: Path, old: str) -> None:
    """Install `trello-coordinator` at `old` on `target` so 3-way merges apply."""
    (target / "trello.json").write_text("{}\n")
    skill_dir = target / ".agents/skills/trello-coordinator"
    shutil.copytree(source / ".agents/skills/trello-coordinator", skill_dir)
    for rel in (SKILL, RUN_REF, TRELLO_SCRIPT):
        (target / rel).write_text(git(source, "show", f"{old}:{rel}") + "\n")
    link = target / ".claude/skills/trello-coordinator"
    link.unlink(missing_ok=True)
    link.symlink_to("../../.agents/skills/trello-coordinator", target_is_directory=True)
    marker = target / update.SOURCE_FILE
    meta = json.loads(marker.read_text())
    meta["skills"] = sorted({*meta.get("skills", []), "trello-coordinator"})
    marker.write_text(json.dumps(meta, indent=2) + "\n")


def setup_conflicting_trello(
    release: tuple[Path, Path, str],
    *,
    local_lines: list[str] | None = None,
    upstream_lines: list[str] | None = None,
    extra_ref: bool = False,
) -> tuple[Path, Path, str]:
    """Create both non-conflicting and overlapping edits in `SKILL` on `target` and `source`."""
    source, target, old = release
    install_trello_skill(source, target, old)
    lines = (target / SKILL).read_text().splitlines(keepends=True)
    local_copy = lines.copy()
    local_copy[1] = "Local custom rule kept across updates.\n"
    local_copy[20:22] = local_lines or ["local conflicting wording\n"]
    (target / SKILL).write_text("".join(local_copy))

    source_copy = lines.copy()
    source_copy[20:22] = upstream_lines or ["upstream updated wording\n"]
    (source / SKILL).write_text("".join(source_copy))

    if extra_ref:
        ref_lines = (target / RUN_REF).read_text().splitlines(keepends=True)
        local_ref = ref_lines.copy()
        local_ref[1] = "Local run reference kept.\n"
        local_ref[15:17] = ["local run conflict line\n"]
        (target / RUN_REF).write_text("".join(local_ref))
        up_ref = ref_lines.copy()
        up_ref[15:17] = ["upstream run updated line\n"]
        (source / RUN_REF).write_text("".join(up_ref))

    commit(target, "customize trello-coordinator skill")
    return source, target, old


def patched_python_env(tmp_path: Path, revision: str) -> dict[str, str]:
    """Inject a `latest_verified` stub via `sitecustomize` so real `hard-eng.py update` runs offline."""
    stub_dir = tmp_path / "stub_site"
    stub_dir.mkdir(exist_ok=True)
    (stub_dir / "sitecustomize.py").write_text(
        "import importlib.abc, importlib.machinery, sys\n"
        f"REV = {revision!r}\n"
        "class _Hook(importlib.abc.MetaPathFinder):\n"
        "    def find_spec(self, name, path, target=None):\n"
        "        if name != 'update':\n"
        "            return None\n"
        "        sys.meta_path.remove(self)\n"
        "        spec = importlib.machinery.PathFinder.find_spec(name, path, target)\n"
        "        if spec and spec.loader:\n"
        "            orig = spec.loader.exec_module\n"
        "            def wrapped(mod):\n"
        "                orig(mod)\n"
        "                mod.latest_verified = lambda _prev: REV\n"
        "            spec.loader.exec_module = wrapped\n"
        "        return spec\n"
        "sys.meta_path.insert(0, _Hook())\n"
    )
    env = dict(os.environ)
    prior = env.get("PYTHONPATH", "")
    env["PYTHONPATH"] = f"{stub_dir}{os.pathsep}{prior}" if prior else str(stub_dir)
    return env


def test_default_update_still_refuses_merged_skill_conflict_and_names_take_update(
    release: tuple[Path, Path, str],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    source, target, _ = setup_conflicting_trello(release)
    add_origin(target)
    select_release(source, monkeypatch)
    revision = git(source, "rev-parse", "HEAD")
    monkeypatch.setattr(update_runner.signal, "signal", Mock())

    old_file = tmp_path / "old.md"
    local_file = tmp_path / "local.md"
    base_lines = [f"line {i}\n" for i in range(60)]
    old_file.write_text("".join(base_lines))
    local_file.write_text("".join(f"mine {i}\n" for i in range(60)))
    with pytest.raises(ValueError) as direct:
        local_edits.merge_local_edits(
            SKILL, local_file, old_file, "".join(f"theirs {i}\n" for i in range(60))
        )
    direct_msg = str(direct.value)
    assert SETUP_TAKE_CMD in direct_msg
    assert CLI_TAKE_CMD in direct_msg
    assert direct_msg.count("\n") <= 45

    assert update_runner.apply_update(target) == 0
    recorded = (target / update_runner.RESULT_FILE).read_text()
    assert "Hard Eng update failed" in recorded
    assert SETUP_TAKE_CMD in recorded
    assert CLI_TAKE_CMD in recorded
    assert (target / update_runner.FAILURE_FILE).is_file()
    assert not update_runner.update_branch_tip(target)

    with pytest.raises(ValueError) as manual:
        update_runner.locked_update(target, repair=True)
    assert SETUP_TAKE_CMD in str(manual.value)
    assert CLI_TAKE_CMD in str(manual.value)

    cli = subprocess.run(
        [sys.executable, str(target / ".hooks/hard-eng.py"), "update"],
        cwd=target,
        env=patched_python_env(tmp_path, revision),
        capture_output=True,
        text=True,
        check=False,
    )
    assert cli.returncode == 1
    assert SETUP_TAKE_CMD in cli.stdout
    assert CLI_TAKE_CMD in cli.stdout


def test_take_update_resolves_overlapping_hunks_preserves_other_local_edits_and_reports_replaced_lines(
    release: tuple[Path, Path, str],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    many_local = [f"local replaced line {i}\n" for i in range(50)]
    many_upstream = [f"upstream replacement line {i}\n" for i in range(50)]
    source, target, old = setup_conflicting_trello(
        release, local_lines=many_local, upstream_lines=many_upstream
    )
    add_origin(target)
    select_release(source, monkeypatch)
    revision = git(source, "rev-parse", "HEAD")
    monkeypatch.setattr(update_runner.signal, "signal", Mock())

    assert update_runner.apply_update(target) == 0
    assert (target / update_runner.FAILURE_FILE).is_file()
    assert not update_runner.update_branch_tip(target)

    cli = subprocess.run(
        [
            sys.executable,
            str(target / ".hooks/hard-eng.py"),
            "update",
            "--take-update",
        ],
        cwd=target,
        env=patched_python_env(tmp_path, revision),
        capture_output=True,
        text=True,
        check=False,
    )
    assert cli.returncode == 0, cli.stdout + cli.stderr
    assert (
        f"Hard Eng update {revision} ready on {update_runner.UPDATE_BRANCH}"
        in cli.stdout
    )
    assert SKILL in cli.stdout
    assert "local replaced line 0" in cli.stdout
    assert "local replaced line 49" in cli.stdout

    merged_skill = git(target, "show", f"{update_runner.UPDATE_BRANCH}:{SKILL}")
    assert "Local custom rule kept across updates." in merged_skill
    assert "upstream replacement line 0" in merged_skill
    assert "upstream replacement line 49" in merged_skill
    assert "local replaced line 0" not in merged_skill
    assert "<<<<<<<" not in merged_skill

    prev_tree = tmp_path / "prev_source"
    git(source, "worktree", "add", "-q", "--detach", str(prev_tree), old)
    try:
        plan_run = subprocess.run(
            [
                sys.executable,
                str(source / "setup.py"),
                str(target),
                "--plan",
                "--previous-source",
                str(prev_tree),
                "--take-update",
            ],
            cwd=target,
            capture_output=True,
            text=True,
            check=False,
        )
    finally:
        git(source, "worktree", "remove", "--force", str(prev_tree))
    assert plan_run.returncode == 0, plan_run.stderr
    plan_json = json.loads(plan_run.stdout)
    assert "local replaced line 49" in plan_json["replaced"][SKILL]

    git(target, "branch", "-D", update_runner.UPDATE_BRANCH)
    git(source, "branch", "-M", "main")
    module = source / ".hooks/update.py"
    module.write_text(
        module.read_text()
        + '\nlatest_verified = lambda previous: subprocess.check_output(["git", "-C", str(Path(__file__).resolve().parents[1]), "rev-parse", "HEAD"], text=True).strip()\n'
    )
    shell_rev = commit(source, "verified shell release")
    monkeypatch.setenv("UV_OFFLINE", "1")

    for argv in (
        ["sh", str(source / "setup.sh"), str(source), "--take-update"],
        ["sh", str(source / "setup.sh"), "--take-update"],
    ):
        run = subprocess.run(
            argv, cwd=target, capture_output=True, text=True, check=False
        )
        assert run.returncode == 0, run.stderr
        assert (
            f"Hard Eng update {shell_rev} ready on {update_runner.UPDATE_BRANCH}"
            in run.stdout
        )
        assert "local replaced line 49" in run.stdout
        git(target, "branch", "-D", update_runner.UPDATE_BRANCH)


def test_take_update_handles_multiple_merged_skill_files_and_validates_python_syntax(
    release: tuple[Path, Path, str],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    source, target, _ = setup_conflicting_trello(release, extra_ref=True)
    add_origin(target)
    select_release(source, monkeypatch)
    monkeypatch.setattr(update_runner.signal, "signal", Mock())

    outcome = update_runner.locked_update(target, repair=True, take_update=True)
    assert SKILL in outcome
    assert RUN_REF in outcome
    assert "local conflicting wording" in outcome
    assert "local run conflict line" in outcome

    skill_out = git(target, "show", f"{update_runner.UPDATE_BRANCH}:{SKILL}")
    ref_out = git(target, "show", f"{update_runner.UPDATE_BRANCH}:{RUN_REF}")
    assert "Local custom rule kept across updates." in skill_out
    assert "upstream updated wording" in skill_out
    assert "Local run reference kept." in ref_out
    assert "upstream run updated line" in ref_out

    old_py = tmp_path / "old.py"
    local_py = tmp_path / "local.py"
    old_py.write_text("a = 1\nb = 2\nc = 3\nd = 4\ne = 5\n")
    local_py.write_text("a = 10\nb = 2\nc = 30\nd = 4\ne = 5\n")
    replaced: dict[str, str] = {}
    ok_py = local_edits.merge_local_edits(
        TRELLO_SCRIPT,
        local_py,
        old_py,
        "a = 1\nb = 2\nc = 300\nd = 4\ne = 5\n",
        take_update=True,
        replaced=replaced,
    )
    assert "a = 10" in ok_py and "c = 300" in ok_py
    assert TRELLO_SCRIPT in replaced

    bad_local = tmp_path / "bad_local.py"
    bad_local.write_text("def broken(:\nb = 2\nc = 30\nd = 4\ne = 5\n")
    with pytest.raises(ValueError, match="does not compile"):
        local_edits.merge_local_edits(
            TRELLO_SCRIPT,
            bad_local,
            old_py,
            "a = 1\nb = 2\nc = 300\nd = 4\ne = 5\n",
            take_update=True,
        )

    missing_old = tmp_path / "missing.py"
    with pytest.raises(ValueError, match="could not resolve conflicts"):
        local_edits.merge_local_edits(
            TRELLO_SCRIPT,
            local_py,
            missing_old,
            "a = 1\n",
            take_update=True,
        )


def test_take_update_still_refuses_non_merged_skill_local_edits(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    source, target, _ = setup_conflicting_trello(release)
    (target / WORKFLOW_DOC).write_text("local edit on non-merged skill\n")
    commit(target, "edit non-merged skill file")
    add_origin(target)
    select_release(source, monkeypatch)
    monkeypatch.setattr(update_runner.signal, "signal", Mock())

    with pytest.raises(ValueError, match=r"workflow\.md already differs"):
        update_runner.locked_update(target, repair=True, take_update=True)

    git(target, "reset", "-q", "--hard", "HEAD^")
    new_merged = ".agents/skills/trello-coordinator/added.md"
    (target / new_merged).write_text("project file with no base\n")
    (source / new_merged).write_text("upstream new file\n")
    commit(target, "add file under trello-coordinator")
    git(target, "push", "-q", "--force", "--no-verify", "origin", "HEAD:main")
    select_release(source, monkeypatch)

    with pytest.raises(ValueError, match=r"added\.md already differs"):
        update_runner.locked_update(target, repair=True, take_update=True)


def test_take_update_branch_passes_release_installed_and_setup_installed_in_ci(
    release: tuple[Path, Path, str],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    source, target, old = setup_conflicting_trello(
        release,
        local_lines=[
            "When a step failed, stop.\n",
            f"{update_runner.NOT_PUBLISHED}\n",
        ],
    )
    settings_path = target / ".claude/settings.json"
    settings = json.loads(settings_path.read_text())
    settings["hooks"]["PreToolUse"] = [
        entry
        for entry in settings["hooks"]["PreToolUse"]
        if "polling.py" not in json.dumps(entry)
    ]
    settings_path.write_text(json.dumps(settings, indent=2) + "\n")
    base = commit(target, "older hook settings so update rewrites setup-owned file")
    add_origin(target)
    select_release(source, monkeypatch)
    revision = git(source, "rev-parse", "HEAD")
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    cli = subprocess.run(
        [
            sys.executable,
            str(target / ".hooks/hard-eng.py"),
            "update",
            "--take-update",
        ],
        cwd=target,
        env=patched_python_env(tmp_path, revision),
        capture_output=True,
        text=True,
        check=False,
    )
    assert cli.returncode == 0, cli.stdout + cli.stderr
    result_text = (target / update_runner.RESULT_FILE).read_text()
    assert "When a step failed, stop." in result_text
    assert update_runner.NOT_PUBLISHED in result_text

    worktree = tmp_path / "ci-checkout"
    git(
        target,
        "worktree",
        "add",
        "-q",
        "--detach",
        str(worktree),
        update_runner.UPDATE_BRANCH,
    )
    try:
        names = set(git(worktree, "diff", "--name-only", base).splitlines())
        assert SKILL in names
        assert ".claude/settings.json" in names

        base_plan_calls = 0
        real_base_plan = ci_setup.base_plan

        def spy_base_plan(
            root: Path,
            base_ref: str,
            sources: tuple[Path, Path],
            hooks_path: str | None = None,
        ) -> dict[str, str | None]:
            nonlocal base_plan_calls
            base_plan_calls += 1
            return real_base_plan(root, base_ref, sources, hooks_path)

        monkeypatch.setattr(ci_setup, "base_plan", spy_base_plan)
        monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))

        assert update.check_scaffold_update(worktree, base) is True
        assert base_plan_calls >= 1
        installed = {name for name in names if update.maybe_installed(name)}
        assert SKILL in installed
        assert (
            update.release_installed(worktree, base, installed, revision, old) is True
        )
        fetched = update.shared_sources(revision, old)
        assert ci_setup.setup_installed(worktree, base, installed, fetched) is True
    finally:
        git(target, "worktree", "remove", "--force", str(worktree))

    git(target, "merge", "--ff-only", "-q", update_runner.UPDATE_BRANCH)
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")
    assert update_runner.freshness_note(target) == ""


def test_setup_sh_rejects_invalid_take_update_invocations(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GIT_CONFIG_COUNT", "1")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", "url.file:///nonexistent-hard-eng.insteadOf")
    monkeypatch.setenv("GIT_CONFIG_VALUE_0", "https://github.com/")

    fresh = tmp_path / "fresh"
    init(fresh)
    (fresh / "package.json").write_text('{"private":true}\n')
    (fresh / "bun.lock").write_text('{"lockfileVersion": 1}\n')

    for args, expected in (
        ([str(SOURCE / "setup.sh"), "--take-update"], "--take-update"),
        ([str(SOURCE / "setup.sh"), str(SOURCE), "--take-update"], "--take-update"),
        (
            [str(SOURCE / "setup.sh"), "--take-update", "--new", "python"],
            "--take-update",
        ),
        (
            [str(SOURCE / "setup.sh"), "--new", "python", "--take-update"],
            "--take-update",
        ),
        ([str(SOURCE / "setup.sh"), "--unknown-flag"], "Unknown option"),
    ):
        res = subprocess.run(
            ["sh", *args], cwd=fresh, capture_output=True, text=True, check=False
        )
        assert res.returncode != 0, args
        assert expected in res.stderr, (args, res.stderr)

    direct_py = subprocess.run(
        [sys.executable, str(SOURCE / "setup.py"), str(fresh), "--take-update"],
        cwd=fresh,
        capture_output=True,
        text=True,
        check=False,
    )
    assert direct_py.returncode != 0
    assert "--take-update" in direct_py.stderr

    installed = tmp_path / "installed"
    init(installed)
    marker = installed / update.SOURCE_FILE
    marker.parent.mkdir(parents=True)
    marker.write_text(json.dumps({"revision": "a" * 40}) + "\n")
    for args in (
        [str(SOURCE / "setup.sh"), str(SOURCE), "--take-update", "--extra"],
        [str(SOURCE / "setup.sh"), str(SOURCE), "--new", "python"],
        [str(SOURCE / "setup.sh"), str(SOURCE), "--unknown-flag"],
    ):
        res = subprocess.run(
            ["sh", *args], cwd=installed, capture_output=True, text=True, check=False
        )
        assert res.returncode != 0, args
        assert "Unsupported option" in res.stderr, (args, res.stderr)
