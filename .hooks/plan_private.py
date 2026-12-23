"""What an added plan line must not hold: a temp-folder path, an agent ID or a commit ID that a rebase replaced; a pull request body must not hold the first two."""

import os
import re
import subprocess
from collections.abc import Iterable
from pathlib import Path

PRIVATE_MARKS = (
    (
        re.compile(
            r"(?<![\w.~-])(?:/private)?(?:(?:/var)?/tmp|/var/folders)/[A-Za-z0-9_]"
        ),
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


def marked_lines(name: str, lines: Iterable[tuple[int, str]]) -> list[str]:
    return [
        f"{name}:{number} {words}"
        for number, line in lines
        for pattern, words in PRIVATE_MARKS
        if pattern.search(line)
    ]


def unreached(root: Path, words: list[str], point: str) -> list[str]:
    """The commits that Git finds from `words` and that HEAD, the base and the release branch of a `shipping` block do not reach; empty when Git cannot resolve one of these. It asks Git not to fetch a missing object."""
    from shipping import ShippingError, load_policy

    try:
        policy = load_policy(root, required=False, nightly=False)
    except ShippingError:
        return []
    known = ["HEAD", point]
    optional: list[str] = []
    if policy:
        known.append(f"origin/{policy['base']}")
        optional.append(policy["base"])
    listed = subprocess.run(
        ["git", "rev-list", "--not", *known, "--ignore-missing", *optional]
        + ["--not", *words, "--"],
        cwd=root,
        env={**os.environ, "GIT_NO_LAZY_FETCH": "1"},
        capture_output=True,
        text=True,
        check=False,
    )
    return [] if listed.returncode else listed.stdout.split()


def replaced_commits(root: Path, plans: Plans, point: str) -> list[str]:
    """The refusal of each plan word that names a commit of `unreached`; one Git call, and none without a hex word."""
    cited = [
        (name, number, word)
        for name, lines in plans.items()
        for number, line in lines
        for word in COMMIT_WORD_RE.findall(line)
    ]
    if not cited:
        return []
    words = sorted({word for _, _, word in cited})
    listed = unreached(root, words, point)
    lost = {word for word in words if any(c.startswith(word) for c in listed)}
    return [
        f"{name}:{number} names commit {word}, which HEAD and the base do not reach; "
        "cite a commit that one of them holds, or name the change in words"
        for name, number, word in cited
        if word in lost
    ]


def plan_refusals(root: Path, plans: Plans, point: str) -> list[str]:
    marked = [
        problem
        for name, lines in plans.items()
        for problem in marked_lines(name, lines)
    ]
    return marked + replaced_commits(root, plans, point)
