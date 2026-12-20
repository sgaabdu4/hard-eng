"""A closing word before an issue reference acts only in a pull request into the default branch."""

import re
from collections.abc import Callable
from pathlib import Path

from gate_config import JsonObject

CLOSING = re.compile(
    r"\b(close[sd]?|fix(?:e[sd])?|resolve[sd]?):?[ \t]+((?:[\w.-]+/[\w.-]+)?#\d+)\b",
    re.IGNORECASE,
)
INLINE_CODE = re.compile(r"(`+)[^\n]*?\1")


def closing_problems(body: str, base: str, default: Callable[[], str]) -> list[str]:
    """Each closing word before an issue reference in a pull request into `base`; `default` gives the default branch and runs only after a match; empty when either branch is unknown."""
    from pr_text import CODE_FENCE, HTML_COMMENT

    text = INLINE_CODE.sub("", HTML_COMMENT.sub("", CODE_FENCE.sub("", body)))
    found = list(CLOSING.finditer(text))
    for prefix in ("refs/", "heads/", "remotes/", "origin/"):
        base = base.removeprefix(prefix)
    if not found or base in ("", "HEAD"):
        return []
    branch = default()
    if branch in ("", base):
        return []
    return [
        f"PR body says `{match[0]}`, but GitHub acts on a closing word only in a "
        f"PR into the default branch ({branch}), and this PR goes into {base}. "
        f"Write `Refs {match[2]}` instead, and close the issue after the release"
        for match in found
    ]


def pull_closing_problems(pull: JsonObject, body: str, root: Path) -> list[str]:
    """The closing word problems of a pull request as GitHub gives it; its own record names the default branch, else this clone does."""
    from forge import release_branch
    from pr_text import _at

    return closing_problems(
        body,
        str(_at(pull, "base", "ref") or ""),
        lambda: (
            str(_at(pull, "base", "repo", "default_branch") or "")
            or release_branch(root)
        ),
    )


def local_closing_problems(root: Path, body: str, base: str | None) -> list[str]:
    """The closing word problems of a body that is not sent yet: the pull request goes into `base`, else into the shipping base."""
    from forge import release_branch
    from pr_text import load_pr_policy
    from shipping import ShippingError

    if base is None:
        try:
            policy = load_pr_policy(root, guarded=False)
        except ShippingError:
            policy = None
        base = policy["base"] if policy else ""
    return closing_problems(body, base, lambda: release_branch(root))
