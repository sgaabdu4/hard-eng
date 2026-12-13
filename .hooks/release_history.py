"""Place an installed Hard Eng release in upstream history, rewrites included."""

import re
import subprocess
import sys
from collections.abc import Callable, Iterator
from datetime import datetime
from pathlib import Path

from gate_config import SOURCE_FILE

COMMIT_ID = re.compile(r"[0-9a-f]{40}")


class StaleRelease(ValueError):
    """The recorded release cannot be placed in upstream history."""


def earlier(first: str, second: str) -> str:
    """The earlier of two commit times; an unknown time wins, so its check refuses."""
    if not (first and second):
        return ""
    return min(first, second, key=datetime.fromisoformat)


def reached_main(
    previous: str, listed: Callable[[int], object]
) -> Iterator[tuple[str, str]]:
    """Each commit of main after `previous` in GitHub's pages from `listed`, newest first, as its id and the time it reached main: the commit time of main's first-parent commit that first holds it."""
    page, line = 1, None
    landed: dict[str, str] = {}
    while True:
        commits = listed(page)
        if not isinstance(commits, list):
            raise TypeError("GitHub commits response must be a list")
        if not commits:
            return
        for commit in commits:
            if not isinstance(commit, dict):
                raise TypeError("GitHub commit must be an object")
            revision = commit["sha"]
            if revision == previous:
                return
            if not isinstance(revision, str) or not COMMIT_ID.fullmatch(revision):
                raise ValueError("GitHub returned an invalid commit")
            committed = commit.get("commit")
            own = str(committed["committer"]["date"]) if committed else ""
            parents = [str(parent["sha"]) for parent in commit.get("parents", [])]
            if line in (None, revision):
                reached, line, merged = own, next(iter(parents), ""), parents[1:]
            else:
                reached, merged = landed.get(revision, own), parents
            for parent in merged:
                landed[parent] = earlier(landed.get(parent, reached), reached)
            yield revision, reached
        page += 1


def _git(source: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", *args],
        cwd=source,
        check=False,
        timeout=120,
        capture_output=True,
        text=True,
    )


def ordered(source: Path, revision: str, previous: str) -> None:
    """A history rewrite leaves the recorded release off main; GitHub still serves it by ID."""
    if (
        _git(source, "cat-file", "-e", previous + "^{commit}").returncode
        and _git(
            source, "fetch", "--quiet", "--filter=blob:none", "origin", previous
        ).returncode
    ):
        raise StaleRelease(
            f"Recorded Hard Eng release {previous} in {SOURCE_FILE} is "
            "not in upstream history; rerun the Hard Eng installer from the README "
            "to refresh the record"
        )
    if _git(source, "merge-base", "--is-ancestor", previous, revision).returncode:
        times = [
            int(_git(source, "log", "-1", "--format=%ct", name).stdout)
            for name in (previous, revision)
        ]
        if times[0] >= times[1]:
            raise StaleRelease(
                f"Recorded Hard Eng release {previous} is not older than {revision}"
            )
        print(
            f"Hard Eng: recorded release {previous} left upstream history (a "
            "rewrite); updating from its own tree.",
            file=sys.stderr,
        )


def revision_follows(revision: str, reference: str) -> bool:
    """Whether upstream's history puts revision after reference."""
    import tempfile

    from update import REPOSITORY

    with tempfile.TemporaryDirectory(prefix="hard-eng-update-") as temporary:
        subprocess.run(
            [
                "git",
                "clone",
                "--quiet",
                "--bare",
                "--filter=blob:none",
                REPOSITORY,
                temporary,
            ],
            check=True,
            timeout=120,
        )
        ordered_check = subprocess.run(
            ["git", "merge-base", "--is-ancestor", reference, revision],
            cwd=temporary,
            check=False,
            timeout=30,
        )
    return revision != reference and ordered_check.returncode == 0
