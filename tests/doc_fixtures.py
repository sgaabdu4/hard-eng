"""Helpers of the doc check tests: a small committed project and the refusal each check raises."""

from pathlib import Path

import pytest
from comments import validate_rules
from conftest import commit, git, init
from whole_project import validate_whole_project


def project(tmp_path: Path, files: dict[str, str], name: str = "repo") -> Path:
    root = tmp_path / name
    tmp_path.mkdir(parents=True, exist_ok=True)
    init(root)
    for path, text in {"README.md": "fixture\n", **files}.items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    commit(root, "baseline")
    return root


def refusal(root: Path) -> str:
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    return str(error.value)


def git_branch(root: Path, *commands: list[str]) -> str:
    base = git(root, "rev-parse", "HEAD")
    for command in commands:
        git(root, *command)
    return base


def branch_refusal(root: Path, base: str) -> str:
    with pytest.raises(ValueError) as error:
        validate_rules(root, base, True, True)
    return str(error.value)
