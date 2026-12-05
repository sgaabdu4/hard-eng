"""The plans a branch changes, read at a revision, and the answers they hold: `Review declined:` and `Decision:` lines."""

import subprocess
from collections.abc import Sequence
from pathlib import Path

from plan_tests import plan_text_unchanged
from plans import is_plan_path


def _blob_text(root: Path, revision: str, name: str) -> str | None:
    spec = f"{revision}:{name}"
    result = subprocess.run(
        ["git", "cat-file", "blob", spec],
        cwd=root,
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )
    return result.stdout if result.returncode == 0 else None


def _plan_diff_entries(
    status: Sequence[str],
) -> tuple[list[tuple[str, str]], list[str]]:
    kept: list[tuple[str, str]] = []
    deleted: list[str] = []
    for kind, name in zip(status[0::2], status[1::2], strict=False):
        if not name or not is_plan_path(Path(name)):
            continue
        if kind[:1] == "D":
            deleted.append(name)
        else:
            kept.append((kind, name))
    return kept, deleted


def _deleted_plan_blobs(
    root: Path,
    point: str,
    changed: Sequence[tuple[str, str]],
    deleted: Sequence[str],
) -> list[str]:
    if not deleted or not any(kind[:1] == "A" for kind, _ in changed):
        return []
    return [
        blob for old in deleted if (blob := _blob_text(root, point, old)) is not None
    ]


def _is_unedited_plan(
    root: Path,
    point: str,
    kind: str,
    name: str,
    after: str,
    deleted_blobs: Sequence[str],
) -> bool:
    if kind[:1] == "A":
        return any(plan_text_unchanged(old, after) for old in deleted_blobs)
    return plan_text_unchanged(_blob_text(root, point, name), after)


def changed_plan_texts(root: Path, point: str, revision: str) -> list[tuple[str, str]]:
    """The name and text at `revision` of each plan that this branch edits."""
    raw = (
        subprocess.run(
            ["git", "diff", "--name-status", "--no-renames", "-z", point, revision],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
        )
        .stdout.strip()
        .split("\0")
    )
    changed, deleted = _plan_diff_entries(raw)
    deleted_blobs = _deleted_plan_blobs(root, point, changed, deleted)
    return [
        (name, text)
        for kind, name in changed
        if (text := _blob_text(root, revision, name)) is not None
        and not _is_unedited_plan(root, point, kind, name, text, deleted_blobs)
    ]


def declined_in(texts: list[tuple[str, str]]) -> list[str]:
    """The `finding :: reason` part of each `Review declined:` line in these plan texts."""
    prefix = "Review declined:"
    lines = [
        line.strip().lstrip("-* ").strip()
        for _, text in texts
        for line in text.splitlines()
    ]
    return [
        line.removeprefix(prefix).strip()
        for line in lines
        if line.startswith(prefix) and " :: " in line
    ]


def decided_in(texts: list[tuple[str, str]]) -> list[str]:
    """Each valid `Decision:` line in these plan texts as `<plan>:<line> owner decision :: <line>`, the form that the reviewer reads beside the declined findings."""
    from decision_lines import scan_decisions

    return [
        f"{name}:{number} owner decision :: {line}"
        for name, text in texts
        for number, line, match in scan_decisions(text)
        if match
    ]


def decided_places(texts: list[tuple[str, str]]) -> list[str]:
    """The `file:line` of each valid `Decision:` line in these plan texts: a finding answers only by citing the line itself."""
    if not texts:
        return []
    from decision_lines import scan_decisions

    return [
        f"{name}:{number}"
        for name, text in texts
        for number, _, match in scan_decisions(text)
        if match
    ]
