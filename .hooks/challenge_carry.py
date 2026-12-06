"""Carry a clean `challenge` review across proven safe commits or rebases, or settle answered findings in code."""

from __future__ import annotations

import json
import posixpath
import subprocess
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING
from urllib.parse import unquote

from challenge import RESETS, git_text, store
from change_size import configured_packages
from dependency_graph import owner_language
from plans import default_branch_point, is_documentation, is_plan_path
from rule_files import is_rule_file

if TYPE_CHECKING:
    from gate_config import Group

REVIEW_INPUTS = frozenset(
    {
        "docs/requirements.md",
        ".agents/models.json",
        ".hooks/challenge.py",
        ".hooks/challenge_carry.py",
        ".hooks/challenge_host.py",
        ".hooks/models.py",
        ".gitlab-ci.yml",
        ".husky/pre-push",
    }
)
REVIEW_FOLDERS = (
    ".agents/skills/code-review/",
    ".claude/skills/code-review/",
    ".claude/rules/",
    ".github/workflows/",
)
REVIEW_REFERENCES = ".agents/skills/code-review/references/*.md"
HARD_ENG_ENTRY = ".hooks/hard-eng.py"
MESSAGES = "--format=%B%x00"
SUBMODULES = "--ignore-submodules=none"
RAW_DIFF = ("diff", "--raw", "--no-abbrev", "--no-renames", "--no-ext-diff", SUBMODULES)
REGULAR_MODES = frozenset({"000000", "100644", "100755"})
SPEC_DOCS = frozenset({"design.md", "ui-library.md"})
CARRIED_MESSAGES = {
    "hard-eng-update": "the base gained only Hard Eng files.",
    "plan-only": "only plan or docs files changed.",
    "disjoint-rebase": "the branch change is unchanged and the base changes are disjoint.",
}


def linked_files(root: Path, point: str) -> set[str]:
    """The files that the rule files and the code-review references link to, read at the branch point."""
    import rule_files
    import update

    try:
        listing = git_text(
            root,
            "grep",
            "-I",
            "--no-color",
            "-n",
            "-e",
            "",
            point,
            "--",
            *sorted(update.RULE_FILES),
            REVIEW_REFERENCES,
        )
    except subprocess.CalledProcessError:
        return set()
    texts: dict[str, list[str]] = {}
    for row in listing.splitlines():
        name, _, text = row[len(point) + 1 :].split(":", 2)
        texts.setdefault(name, []).append(text)
    linked: set[str] = set()
    for name, lines in texts.items():
        for _, line in rule_files.prose_lines("\n".join(lines)):
            for target in rule_files.link_targets(line):
                if not rule_files.ELSEWHERE.match(target):
                    path = unquote(target).partition("#")[0]
                    linked.add(
                        posixpath.normpath(
                            posixpath.join(posixpath.dirname(name), path)
                        )
                    )
    return linked


def reads_review(name: str, linked: set[str]) -> bool:
    import agent_hooks
    import update

    kept = {*agent_hooks.HOOK_FILES.values(), agent_hooks.CODEX_RULES_FILE}
    return (
        name in REVIEW_INPUTS | update.RULE_FILES | kept | {HARD_ENG_ENTRY}
        or name.startswith(REVIEW_FOLDERS)
        or any(
            name == target or name.startswith(target.rstrip("/") + "/")
            for target in linked
        )
    )


def last_completed_review(root: Path, revision: str) -> tuple[str, dict[str, str]]:
    """The newest completed review of this branch since it was made, as its commit and record; empty when none exists."""
    try:
        branch = git_text(root, "symbolic-ref", "--short", "-q", "HEAD")
        entries = git_text(
            root, "reflog", "--format=%H%x00%gs", f"refs/heads/{branch}"
        ).splitlines()
    except subprocess.CalledProcessError:
        return "", {}
    for entry in entries:
        commit, _, subject = entry.partition("\0")
        if subject.startswith(RESETS):
            break
        done = store(root, commit).with_suffix(".json")
        record = json.loads(done.read_text()) if done.is_file() else {}
        if record and not record["outcome"].startswith("not done"):
            return (commit, record) if commit != revision else ("", {})
    return "", {}


def carry_source(root: Path, revision: str) -> tuple[str, dict[str, str]]:
    """The newest completed review of this branch since it was made, when it is clean and of an earlier head; else nothing."""
    commit, record = last_completed_review(root, revision)
    return (commit, record) if commit and record["outcome"] == "clean" else ("", {})


def change_of(root: Path, point: str, head: str) -> tuple[str, str]:
    """The change from a point to a head, file for file and blob for blob, and its commit messages."""
    return git_text(root, *RAW_DIFF, point, head), git_text(
        root, "log", MESSAGES, f"{point}..{head}"
    )


def same_change(root: Path, old: tuple[str, str], new: tuple[str, str]) -> bool:
    """Whether the change from one point to one head is, file for file and blob for blob, the change from the other, with the same commit messages."""
    return change_of(root, *old) == change_of(root, *new)


def rebased_head(
    root: Path, old: tuple[str, str], point: str, revision: str
) -> str | None:
    """The commit below `revision` that holds the change from `old`, after a rebase onto `point`; None when no commit does."""
    wanted = change_of(root, *old)
    for commit in git_text(root, "rev-list", f"{point}..{revision}").split()[1:]:
        if change_of(root, point, commit) == wanted:
            return commit
    return None


def carry_to(
    root: Path,
    record: dict[str, str],
    revision: str,
    point: str,
    source: str,
    *,
    reason: str = "hard-eng-update",
) -> dict[str, str]:
    """A clean review of the commit `source`, written as the review of `revision`, which covers the branch from `point`."""
    found = {
        **record,
        "revision": revision,
        "covers": point,
        "carried_from": source,
        "carried_reason": reason,
    }
    found.pop("settled_from", None)
    store(root, revision).with_suffix(".json").write_text(json.dumps(found))
    return found


def clean_start(
    root: Path,
    point: str,
    revision: str | None = None,
    common: Path | None = None,
) -> tuple[str | None, str]:
    """Where a plain `challenge` starts: the newest clean review of this branch when it covers the branch from `point`, or, after a rebase, its commit that holds the same change; else the branch point."""
    if not any(store(root, "", common=common).glob("*.json")):
        return None, point
    revision = revision or git_text(root, "rev-parse", "HEAD")
    head, record = carry_source(root, revision)
    covers = record.get("covers")
    if not (head and isinstance(covers, str)):
        return None, point
    try:
        if covers == point:
            git_text(root, "merge-base", "--is-ancestor", head, revision)
            return head, point
        git_text(root, "merge-base", "--is-ancestor", covers, point)
        start = rebased_head(root, (covers, head), point, revision)
    except subprocess.CalledProcessError:
        return None, point
    if start is None:
        return None, point
    carry_to(root, record, start, point, head)
    return start, point


def _raw_diff_entries(root: Path, start: str, end: str) -> list[tuple[str, str, str]]:
    """Each changed path between `start` and `end` as `(old_mode, new_mode, path)`."""
    raw = subprocess.run(
        ["git", *RAW_DIFF, "-z", start, end],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    parts = raw.split("\0")
    entries: list[tuple[str, str, str]] = []
    index = 0
    while index + 1 < len(parts) and parts[index].startswith(":"):
        fields = parts[index][1:].split(" ")
        entries.append((fields[0], fields[1], parts[index + 1]))
        index += 2
    return entries


def is_safe_plan_or_doc(
    name: str, linked: set[str], packages: dict[str, Group]
) -> bool:
    """Whether `name` is a plan file or plain documentation Markdown that code gates already cover, never rule text, config, or JS site content."""
    if is_plan_path(Path(name)):
        return True
    posix = PurePosixPath(name)
    if posix.suffix.lower() != ".md" or is_rule_file(name):
        return False
    if posix.name.startswith(".") or any(
        part.startswith(".") for part in posix.parts[:-1]
    ):
        return False
    if posix.name.lower() in SPEC_DOCS or reads_review(name, linked):
        return False
    return is_documentation(Path(name), owner_language(packages, name))


def _plan_or_doc_only(root: Path, start: str, revision: str, point: str) -> bool:
    """Whether every change between `start` and `revision` is a regular-file plan or safe documentation edit."""
    entries = _raw_diff_entries(root, start, revision)
    if not entries or any(
        old_mode not in REGULAR_MODES or new_mode not in REGULAR_MODES
        for old_mode, new_mode, _ in entries
    ):
        return False
    names = [name for _, _, name in entries]
    if all(is_plan_path(Path(name)) for name in names):
        return True
    linked = linked_files(root, point)
    packages = configured_packages(root, revision=revision)
    return all(is_safe_plan_or_doc(name, linked, packages) for name in names)


def only_hard_eng_files(root: Path, old: str, point: str) -> bool:
    """Whether a verified Hard Eng update, and nothing else, brought in what the base gained since `old`, with no file among it that the review read, and no CI or hook file."""
    import update

    listing = git_text(
        root, "diff", "--name-only", "--no-renames", SUBMODULES, "-z", old, point
    )
    names = {name for name in listing.split("\0") if name}
    found = update.recorded_revisions(root, old)
    if not names or found is None or found[0] == found[1]:
        return False
    linked = linked_files(root, point)
    if any(reads_review(name, linked) for name in names):
        return False
    return update.proven_installed(root, old, names, *found) == names


def carried(root: Path, revision: str) -> dict[str, str]:
    """A clean review of an earlier head carried to `revision` when only safe plan/docs files changed or the base gained only Hard Eng files."""
    head, record = carry_source(root, revision)
    point = default_branch_point(root)
    old = record.get("covers")
    if not (head and point and isinstance(old, str)):
        return {}
    if git_text(root, "status", "--porcelain", "--untracked-files=all"):
        return {}
    try:
        if old == point:
            git_text(root, "merge-base", "--is-ancestor", head, revision)
            if _plan_or_doc_only(root, head, revision, point):
                return carry_to(root, record, revision, point, head, reason="plan-only")
            return {}
        git_text(root, "merge-base", "--is-ancestor", old, point)
        if same_change(root, (old, head), (point, revision)) and only_hard_eng_files(
            root, old, point
        ):
            return carry_to(
                root, record, revision, point, head, reason="hard-eng-update"
            )
    except subprocess.CalledProcessError:
        return {}
    return {}


def carry_note(record: dict[str, str]) -> str:
    """The carry explanation line for `shown()`, or empty when `record` was not carried."""
    if source := record.get("carried_from"):
        reason = record.get("carried_reason", "hard-eng-update")
        why = CARRIED_MESSAGES.get(reason, CARRIED_MESSAGES["hard-eng-update"])
        return f"Carried from the clean review at {source}: {why}"
    return ""
