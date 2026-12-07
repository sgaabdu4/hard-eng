"""Exercise Husky shell dispatch, canonical migration and custom-hook safety."""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import hook_launchers
import pytest
import update
import update_runner
from conftest import add_origin, commit, git, init
from gate_config import GateConfig, parse_config, validate_required_checks
from test_setup import repository as plain_repository
from test_updates import select_release


def load_config(root: Path) -> GateConfig:
    return parse_config((root / "hard-eng.gates.json").read_text())


def test_husky_update_preserves_shim_and_runs_shell_launcher(
    installer: ModuleType, tmp_path: Path
) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    _, old_launcher = installer.prepare_hook(tmp_path)
    shim = tmp_path / ".husky/_/pre-push"
    shim.parent.mkdir(parents=True)
    shim.write_text('#!/usr/bin/env sh\n. "$(dirname "$0")/h"')
    dispatcher = shim.parent / "h"
    dispatcher.write_text(
        'n=$(basename "$0")\ns=$(dirname "$(dirname "$0")")/$n\nsh -e "$s" "$@"\n'
    )
    target = tmp_path / ".husky/pre-push"
    target.write_text(old_launcher)
    subprocess.run(
        ["git", "config", "core.hooksPath", ".husky/_"], cwd=tmp_path, check=True
    )
    hook, launcher = installer.prepare_hook(tmp_path)
    assert hook == target
    hook.write_text(launcher)
    assert installer.prepare_hook(tmp_path) == (hook, launcher)
    verifier = tmp_path / ".hooks/hard-eng.py"
    verifier.parent.mkdir()
    verifier.write_text(
        "import sys\nassert sys.argv[1:] == ['pre-push']\n"
        "assert sys.stdin.read() == 'native push input\\n'\nsys.exit(17)\n"
    )
    result = subprocess.run(
        ["sh", str(shim)],
        cwd=tmp_path,
        input="native push input\n",
        text=True,
        check=False,
    )
    assert result.returncode == 17
    assert shim.read_text() == '#!/usr/bin/env sh\n. "$(dirname "$0")/h"'
    assert (
        subprocess.check_output(
            ["git", "config", "core.hooksPath"], cwd=tmp_path, text=True
        ).strip()
        == ".husky/_"
    )
    target.write_text("#!/bin/sh\necho custom\n")
    assert installer.prepare_hook(tmp_path) == (
        target,
        hook_launchers.HUSKY_CHAINED_LAUNCHER,
    )
    target.unlink()
    shim.write_text("#!/bin/sh\necho custom shim\n")
    assert installer.prepare_hook(tmp_path) == (shim, hook_launchers.CHAINED_LAUNCHER)


def write_own_workflow(target: Path) -> None:
    (target / ".github/workflows").mkdir(parents=True, exist_ok=True)
    (target / ".github/workflows/quality.yml").write_text(
        "on: pull_request\njobs:\n  quality:\n    runs-on: ubuntu-latest\n"
    )


@pytest.mark.parametrize(
    ("installed", "own_workflow"),
    [(False, False), (True, False), (False, True), (True, True)],
)
def test_shell_bootstrap_installs_verified_main(
    release: tuple[Path, Path, str], installed: bool, own_workflow: bool
) -> None:
    source, target, _ = release
    git(source, "branch", "-M", "main")
    module = source / ".hooks/update.py"
    module.write_text(
        module.read_text()
        + '\nlatest_verified = lambda previous: subprocess.check_output(["git", "-C", str(Path(__file__).resolve().parents[1]), "rev-parse", "HEAD"], text=True).strip()\n'
    )
    revision = commit(source, "verified fixture update")
    module.write_text(
        module.read_text()
        + f'\nlatest_verified = lambda previous: "{revision}"\ndef update(root): raise AssertionError("Unverified updater executed")\n'
    )
    commit(source, "unverified newer source")
    if installed:
        (target / "project.txt").write_text("preserved local work\n")
        if own_workflow:
            for name in ("hard-eng.yml", "pr-text.yml"):
                (target / ".github/workflows" / name).unlink()
            write_own_workflow(target)
            commit(target, "own workflow only")
        add_origin(target)
    else:
        target = target.parent / "fresh"
        init(target)
        (target / "package.json").write_text('{"private":true}')
        (target / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    if own_workflow and not installed:
        write_own_workflow(target)
    result = subprocess.run(
        ["sh", str(source / "setup.sh")],
        cwd=target,
        check=True,
        capture_output=True,
        text=True,
    )
    marker = (
        f"{update_runner.UPDATE_BRANCH}:{update.SOURCE_FILE}" if installed else None
    )
    if installed and marker:
        assert f"update {revision} ready on" in result.stdout
        assert (target / "project.txt").read_text() == "preserved local work\n"
        metadata = json.loads(git(target, "show", marker))
        branch_files = git(
            target, "ls-tree", "-r", "--name-only", update_runner.UPDATE_BRANCH
        ).split()
        assert (".github/workflows/hard-eng.yml" in branch_files) is not own_workflow
        workflow = ".github/workflows/pr-text.yml"
        assert git(target, "show", f"{update_runner.UPDATE_BRANCH}:{workflow}") == (
            (source / workflow).read_text().strip()
        )
    else:
        assert "Installed Hard Eng" in result.stdout
        metadata = json.loads((target / update.SOURCE_FILE).read_text())
        assert not (target / ".github/workflows/hard-eng.yml").exists()
        pr_text = target / ".github/workflows/pr-text.yml"
        assert pr_text.is_file() is own_workflow
        if own_workflow:
            assert (
                pr_text.read_text()
                == (source / ".github/workflows/pr-text.yml").read_text()
            )
        else:
            assert "CI setup pending" in result.stderr
    assert metadata["revision"] == revision
    assert (target / ".git/hooks/pre-push").stat().st_mode & 0o111


def test_shell_bootstrap_current_clone_installs_missing_pre_push(
    release: tuple[Path, Path, str],
) -> None:
    source, target, _ = release
    git(source, "branch", "-M", "main")
    module = source / ".hooks/update.py"
    module.write_text(
        module.read_text()
        + "\ndef latest_verified(previous):\n"
        + "    if previous:\n"
        + "        return None\n"
        + "    return subprocess.check_output(\n"
        + "        ['git', 'rev-parse', 'HEAD'],\n"
        + "        cwd=Path(__file__).resolve().parents[1],\n"
        + "        text=True,\n"
        + "    ).strip()\n"
    )
    revision = commit(source, "current verified source")
    shutil.copyfile(module, target / ".hooks/update.py")
    shutil.copyfile(
        source / ".agents/skills/he/references/workflow.md",
        target / ".agents/skills/he/references/workflow.md",
    )
    (target / update.SOURCE_FILE).write_text(json.dumps({"revision": revision}) + "\n")
    commit(target, "current installed source")
    git(target, "branch", "-M", "main")
    fresh = target.parent / "fresh"
    subprocess.run(["git", "clone", "--quiet", str(target), str(fresh)], check=True)
    hook = fresh / ".git/hooks/pre-push"
    assert not hook.exists()

    result = subprocess.run(
        ["sh", str(source / "setup.sh")],
        cwd=fresh,
        check=False,
        capture_output=True,
        text=True,
    )

    assert result.returncode == 0, result.stderr
    assert "No newer CI-verified Hard Eng revision is available" in result.stdout
    assert "installed the missing pre-push hook" in result.stdout
    assert hook.stat().st_mode & 0o111
    assert 'hard-eng.py", "pre-push"' in hook.read_text()
    assert git(fresh, "rev-parse", "HEAD") == git(target, "rev-parse", "HEAD")


def husky_project(target: Path) -> tuple[Path, str]:
    shim = target / ".husky/_/pre-push"
    shim.parent.mkdir(parents=True)
    shim.write_text('#!/usr/bin/env sh\n. "$(dirname "$0")/h"')
    (shim.parent / "h").write_text(
        'n=$(basename "$0")\ns=$(dirname "$(dirname "$0")")/$n\nsh -e "$s" "$@"\n'
    )
    (shim.parent / ".gitignore").write_text("*\n")
    git(target, "config", "core.hooksPath", ".husky/_")
    config_path = target / "hard-eng.gates.json"
    config = json.loads(config_path.read_text())
    config["shared"].append(
        {"name": "shell", "role": "shell", "command": ["shellcheck"]}
    )
    config_path.write_text(json.dumps(config))
    return shim, commit(target, "Husky hooks")


def test_linked_worktree_may_use_the_common_checkout_hooks(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    shim, base = husky_project(target)
    select_release(source, monkeypatch)
    update.update(target)
    assert (target / ".husky/pre-push").is_file()

    def verified(_revision: str) -> bool:
        return True

    monkeypatch.setattr(update, "verified_revision", verified)
    git(target, "config", "extensions.worktreeConfig", "true")
    linked = target / ".claude/worktrees/task"
    git(target, "worktree", "add", "--detach", str(linked), "HEAD")
    revision = json.loads((target / update.SOURCE_FILE).read_text())["revision"]
    try:
        git(linked, "config", "--worktree", "core.hooksPath", str(shim.parent))
        assert not update.pre_push_missing(linked)
        repaired = update.repair_current_hook(linked, revision)
        assert repaired.endswith("available; installed the worktree hook.")
        assert update.check_scaffold_update(linked, base)
        git(linked, "config", "--worktree", "core.hooksPath", str(target.parent))
        with pytest.raises(ValueError, match=f"{target.parent} is not under {linked}"):
            update.pre_push_missing(linked)
        assert not update.check_scaffold_update(linked, base)
        git(linked, "config", "--worktree", "core.hooksPath", str(shim.parent))
        (linked / ".husky/pre-push").write_text("#!/bin/sh\nexit 0\n")
        commit(linked, "replace the pre-push launcher")
        with pytest.raises(ValueError, match="pre-push hook must be preserved"):
            update.check_scaffold_update(linked, base)
    finally:
        git(target, "worktree", "remove", "--force", str(linked))


def test_own_launchers_alone_need_no_shell_gate(
    installer: ModuleType, tmp_path: Path
) -> None:
    plain_repository(tmp_path)
    shim = tmp_path / ".husky/_/pre-push"
    shim.parent.mkdir(parents=True)
    shim.write_text('#!/usr/bin/env sh\n. "$(dirname "$0")/h"')
    (shim.parent / "h").write_text(
        'n=$(basename "$0")\ns=$(dirname "$(dirname "$0")")/$n\nsh -e "$s" "$@"\n'
    )
    (shim.parent / ".gitignore").write_text("*\n")
    git(tmp_path, "config", "core.hooksPath", ".husky/_")
    installer.install(tmp_path)
    assert (tmp_path / ".husky/pre-push").is_file()
    config = load_config(tmp_path)
    assert not any(gate.get("role") == "shell" for gate in config["shared"])
    validate_required_checks(tmp_path, config)
    installer.install(tmp_path)
    assert load_config(tmp_path) == config
    (tmp_path / "deploy.sh").write_text("#!/bin/sh\necho deploy\n")
    with pytest.raises(ValueError, match="missing mandatory checks: shell"):
        validate_required_checks(tmp_path, load_config(tmp_path))


def test_husky_update_succeeds_when_the_temporary_directory_is_a_symlink(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    own_temporary: Path,
) -> None:
    _, target, _ = release
    husky_project(target)
    add_origin(target)
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    symlinked = tmp_path / "symlinked-tmp"
    symlinked.symlink_to(own_temporary)
    monkeypatch.setenv("TMPDIR", str(symlinked))
    monkeypatch.setattr(tempfile, "tempdir", None)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    assert update_runner.apply_update(target) == 0
    result = (target / update_runner.RESULT_FILE).read_text()
    assert "failed" not in result, result
