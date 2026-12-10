"""Regenerable caches, files Hard Eng placed and byte-equal copies of the main checkout's files never keep a worktree; any other ignored file does, and the plan names it."""

from __future__ import annotations

import json
import os
import shutil
from pathlib import Path

import pytest
from conftest import git
from ship_actions import link_local_files
from worktree_repos import (
    idle,
    plan_for,
    project,
    removed,
    why_kept,
    worktree,
)

GATES = json.dumps(
    {
        "version": 1,
        "shipping": {
            "base": "main",
            "checks": ["lint"],
            "ui_paths": [],
            "ci_seconds": 180,
            "pre_push_seconds": 180,
            "delivery": [],
        },
        "packages": [
            {
                "name": "app",
                "path": ".",
                "checks": [
                    {
                        "name": "lint",
                        "command": ["true"],
                        "report": {"type": "junit", "path": "reports/out.xml"},
                    }
                ],
            }
        ],
    }
)

FORMS = {
    "node": ("package.json", "node_modules/", "node_modules/pkg/index.js"),
    "python-venv": ("", ".venv/", ".venv/pyvenv.cfg"),
    "python-bytecode": ("", "__pycache__/", "__pycache__/mod.pyc"),
    "dart-tool": ("pubspec.yaml", ".dart_tool/", ".dart_tool/package_config.json"),
    "flutter-build": ("pubspec.yaml", "build/", "build/app/output.txt"),
    "gradle": ("build.gradle", ".gradle/", ".gradle/caches/state.bin"),
    "rust-target": ("Cargo.toml", "target/", "target/debug/app"),
    "pods": ("Podfile", "Pods/", "Pods/Manifest.lock"),
    "composer-vendor": ("composer.json", "vendor/", "vendor/autoload.php"),
    "cache-tag": ("", "tool-cache/", "tool-cache/CACHEDIR.TAG"),
    "gate-report": ("hard-eng.gates.json", "reports/", "reports/out.xml"),
    "next-build": ("package.json", ".next/", ".next/BUILD_ID"),
}


def candidate(
    tmp_path: Path, manifest: str, ignore: str, extra: dict[str, str]
) -> tuple[Path, Path]:
    files = {manifest: GATES if manifest == "hard-eng.gates.json" else "{}\n"}
    main = project(tmp_path, files={k: v for k, v in files.items() if k}, ignore=ignore)
    task = worktree(main, "task", change=None)
    for name, text in extra.items():
        (task / name).parent.mkdir(parents=True, exist_ok=True)
        (task / name).write_text(text)
    idle(task)
    return main, task


@pytest.mark.parametrize("form", FORMS, ids=list(FORMS))
def test_a_worktree_with_only_regenerable_folders_is_removed(
    tmp_path: Path, form: str
) -> None:
    manifest, ignore, member = FORMS[form]
    main, task = candidate(tmp_path, manifest, ignore, {member: "x\n"})
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_cache_named_folder_without_its_manifest_stays(tmp_path: Path) -> None:
    main, task = candidate(
        tmp_path, "", "node_modules/\n", {"node_modules/pkg/index.js": "x\n"}
    )
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert "node_modules" in why_kept(plan, task)


def test_an_unknown_ignored_file_keeps_the_worktree_and_is_named(
    tmp_path: Path,
) -> None:
    main, task = candidate(tmp_path, "", "*.secret\n", {"notes.secret": "x\n"})
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert why_kept(plan, task) == (
        "it holds uncommitted or ignored work: notes.secret"
    )


def test_an_env_copy_equal_to_the_main_checkout_is_removed(tmp_path: Path) -> None:
    main, task = candidate(tmp_path, "", ".env\n", {})
    (main / ".env").write_text("KEY=1\n")
    shutil.copy(main / ".env", task / ".env")
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == [f"merged worktree {task}"]


def test_an_env_copy_that_differs_from_the_main_checkout_keeps_the_worktree(
    tmp_path: Path,
) -> None:
    main, task = candidate(tmp_path, "", ".env\n", {})
    (main / ".env").write_text("KEY=1\n")
    (task / ".env").write_text("KEY=2\n")
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert why_kept(plan, task) == "it holds uncommitted or ignored work: .env"


def test_a_file_hard_eng_placed_does_not_keep_the_worktree(tmp_path: Path) -> None:
    main, task = candidate(tmp_path, "", ".env.local\n", {})
    (main / ".env.local").write_text("KEY=1\n")
    link_local_files(main, task)
    assert (task / ".env.local").is_symlink()
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == [f"merged worktree {task}"]


def test_an_equal_copy_whose_name_git_quotes_is_removed(tmp_path: Path) -> None:
    main, task = candidate(tmp_path, "", "*.env\n", {})
    (main / "Local Settings \u00e9.env").write_text("KEY=1\n")
    shutil.copy(main / "Local Settings \u00e9.env", task / "Local Settings \u00e9.env")
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == [f"merged worktree {task}"]


def test_reading_the_plan_does_not_rewrite_the_index_of_a_kept_worktree(
    tmp_path: Path,
) -> None:
    main, task = candidate(tmp_path, "", "*.secret\n", {"notes.secret": "x\n"})
    index = Path(git(task, "rev-parse", "--absolute-git-dir")) / "index"
    long_ago = 1_700_000_000
    os.utime(index, (long_ago, long_ago))
    os.utime(task / "app.txt", (long_ago + 3600, long_ago + 3600))
    plan_for(main, git(main, "rev-parse", "HEAD"))
    assert index.stat().st_mtime == long_ago
