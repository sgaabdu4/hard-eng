"""Refuse a `gh pr create` or `gh pr edit` whose body breaks the PR text rules, before the PR opens."""

import shlex
from pathlib import Path

SHELL_BREAKS = frozenset({"&&", "||", ";", "|", "&", "<", ">"})
BODY_FILE = ("--body-file", "-F")
BODY_TEXT = ("--body", "-b")
OTHER_REPO = ("--repo", "-R")
BASE = ("--base", "-B")


def _pr_arguments(words: list[str]) -> list[str] | None:
    """The arguments of the first `gh pr create` or `gh pr edit`, up to the next shell operator."""
    for start in range(len(words) - 2):
        if words[start].rsplit("/", 1)[-1] == "gh" and words[start + 1] == "pr":
            if words[start + 2] not in {"create", "edit"}:
                return None
            rest = words[start + 3 :]
            end = next(
                (i for i, word in enumerate(rest) if word in SHELL_BREAKS), len(rest)
            )
            return rest[:end]
    return None


def _options(arguments: list[str]) -> dict[str, str]:
    """Each watched flag's first value, as `--flag value`, `--flag=value` or `-F value`."""
    found: dict[str, str] = {}
    for index, word in enumerate(arguments):
        name, equals, value = word.partition("=")
        if not equals:
            value = arguments[index + 1] if index + 1 < len(arguments) else ""
        for names in (BODY_FILE, BODY_TEXT, OTHER_REPO, BASE):
            if name in names:
                found.setdefault(names[0], value)
    return found


def _body(options: dict[str, str], cwd: Path, command: str) -> str | None:
    """The body as gh gets it; None when the shell fills it in or no file holds it."""
    if "--body" in options:
        text = options["--body"]
        literal = not ("$" in text or "`" in text) or shlex.quote(text) in command
        return text if literal else None
    path = options.get("--body-file")
    if not path or path == "-":
        return None
    try:
        return (cwd / path).read_text()
    except (OSError, UnicodeDecodeError):
        return None


def pr_body_problem(command: str, cwd: str, root: Path) -> str | None:
    """Every PR text rule the body breaks; None for a body CI's `pr text` would not check or this cannot read."""
    try:
        words = shlex.split(command, posix=True)
    except ValueError:
        return None
    arguments = _pr_arguments(words)
    if arguments is None:
        return None
    options = _options(arguments)
    if "--repo" in options:
        return None
    if base := options.get("--base"):
        from shipping import ShippingError, load_policy

        try:
            policy = load_policy(root, required=False)
        except ShippingError:
            policy = None
        if policy is not None and base != policy["base"]:
            return None
    body = _body(options, Path(cwd), command)
    if body is None:
        return None
    from pr_text import body_problems

    problems = body_problems(body)
    return "\n".join(problems) if problems else None
