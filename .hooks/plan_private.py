"""Added plan lines that a published plan must not hold: a temp-folder path, an agent ID or a commit ID that a rebase replaced."""

import re
import subprocess
from pathlib import Path

from plans import release_references

PLAN_MARKS = (
    (
        re.compile(r"(?<![\w.~-])(?:/private)?(?:/tmp|/var/folders)/[A-Za-z0-9_]"),
        "holds a temp-folder path; write the path relative to the project, or as `$TMPDIR/…`",
    ),
    (
        re.compile(
            r"(?<![a-z0-9])(?:(?:session|cse)_01[a-z0-9]{20,}|task_[a-z]_[0-9a-f]{32})"
            r"|(?<![a-z])(?:task|thread|session)s?(?:[ _-]?id)?[\s:=#\"'`(\[/_-]{1,4}"
            r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}",
            re.IGNORECASE,
        ),
        "holds an agent task, thread or session ID; remove it, or name the work in words",
    ),
)
COMMIT_WORD_RE = re.compile(r"(?<![\w-])[0-9a-f]{7,40}(?![\w-])")

type Plans = dict[str, list[tuple[int, str]]]


def replaced_commits(root: Path, plans: Plans, point: str) -> list[str]:
    """The refusal of each plan word that Git resolves to a commit which neither HEAD nor the base reaches; one `rev-list` call, and none without a hex word."""
    cited = [
        (name, number, word)
        for name, lines in plans.items()
        for number, line in lines
        for word in COMMIT_WORD_RE.findall(line)
    ]
    if not cited:
        return []
    words = sorted({word for _, _, word in cited})
    listed = subprocess.check_output(
        ["git", "rev-list", "--ignore-missing", *words]
        + ["--not", "HEAD", point, *release_references(root)],
        cwd=root,
        text=True,
    ).split()
    lost = {word for word in words if any(c.startswith(word) for c in listed)}
    return [
        f"{name}:{number} names commit {word}, which HEAD and the base do not reach; "
        "cite a commit that one of them holds, or name the change in words"
        for name, number, word in cited
        if word in lost
    ]


def plan_refusals(root: Path, plans: Plans, point: str) -> list[str]:
    marked = [
        f"{name}:{number} {words}"
        for name, lines in plans.items()
        for number, line in lines
        for pattern, words in PLAN_MARKS
        if pattern.search(line)
    ]
    return marked + replaced_commits(root, plans, point)
