"""The commit author and message check for Claude attribution, which settings can turn off; the same read judges each unpublished message for a home-folder path."""

import re
import subprocess
from pathlib import Path

from gate_config import ALL_ZERO_OBJECT_ID

CLAUDE_EMAIL = re.compile(r"noreply@anthropic\.com", re.IGNORECASE)


def published_branches(root: Path) -> list[str]:
    """The names of the shipping base, when a `shipping` block declares one, and of the release branch."""
    from forge import release_branch
    from shipping import load_policy

    policy = load_policy(root, required=False, nightly=False)
    base = [policy["base"]] if policy else []
    return [*base, release_branch(root) or "main"]


def reached(rows: dict[str, list[str]], tips: list[str]) -> set[str]:
    """The `tips` and each of their parents among `rows`."""
    found: set[str] = set()
    while tips:
        if (commit := tips.pop()) in rows and commit not in found:
            found.add(commit)
            tips += rows[commit]
    return found


def read_log(
    log: str, published: set[str]
) -> tuple[list[tuple[list[str], str]], set[str], set[str]]:
    """The commits of the one log read: each with its text, then those that HEAD reaches and those that a `published` branch reaches."""
    entries: list[tuple[list[str], str]] = []
    rows: dict[str, list[str]] = {}
    heads: list[str] = []
    public: list[str] = []
    for entry in filter(None, log.split("\x1e")):
        header, _, text = entry.partition("\n")
        *fields, parents, names = header.split("\x1f")
        commit = fields[-1]
        entries.append((fields, text))
        rows[commit] = parents.split()
        decorations = names.split(", ")
        if "HEAD" in decorations:
            heads.append(commit)
        if not published.isdisjoint(decorations):
            public.append(commit)
    return entries, reached(rows, heads), reached(rows, public)


def validate_attribution(root: Path, base: str | None = None) -> None:
    import plans
    from agent_hooks import attribution_off, reject_attribution
    from shipping import ShippingError
    from source_scan import text_home_paths

    if (
        not attribution_off(root, "commit")
        or subprocess.run(
            ["git", "rev-parse", "--verify", "--quiet", "HEAD"],
            cwd=root,
            stdout=subprocess.DEVNULL,
            check=False,
        ).returncode
    ):
        return
    point = base or plans.default_branch_point(root) or "HEAD"
    since = [] if ALL_ZERO_OBJECT_ID.fullmatch(point) else [f"^{point}"]
    published: list[str]
    try:
        published = [f"origin/{name}" for name in published_branches(root)]
    except ShippingError:
        published = []
    try:
        log = plans._git_output(
            root,
            "log",
            "--format=%x1e%h%x1f%ae%x1f%ce%x1f%H%x1f%P%x1f%D%n%B",
            "--decorate=short",
            "--decorate-refs=HEAD",
            "--decorate-refs=refs/remotes/origin/",
            "HEAD",
            *since,
            "--ignore-missing",
            *published,
        )
    except subprocess.CalledProcessError as error:
        raise ValueError(
            "Cannot verify commit attribution; fetch or supply a valid Git --base"
        ) from error
    entries, branch, old = read_log(log, set(published))
    paths: list[str] = []
    for (revision, author, committer, commit), text in entries:
        if commit not in branch:
            continue
        if any(CLAUDE_EMAIL.fullmatch(email) for email in (author, committer)):
            raise ValueError(f"Commit {revision} has a Claude author or committer")
        reject_attribution(root, "commit", text, f"Commit {revision}")
        if commit not in old:
            paths += text_home_paths(f"Commit {revision} message", text, True)
    if paths:
        raise ValueError(
            "\n".join(f"{path}; reword the commit to fix it" for path in paths)
        )
