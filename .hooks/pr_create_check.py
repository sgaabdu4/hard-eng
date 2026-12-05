"""Refuse a PR whose body breaks the PR text rules before it opens or its text changes; a Bash write must take one exact form."""

import re
import shlex
import subprocess
from pathlib import Path

from gate_config import JsonObject
from merge_guard import SHELL_MARKS, SHELLS, command_segments, effective_command

PASS_FORM = (
    "Open or edit a PR with one plain `gh pr create` or `gh pr edit` and one "
    "`--body-file <file>` that exists now; check the file first with "
    "`python3 .hooks/hard-eng.py pr-text --body-file <file> --base <base>`."
)
PR_TOOL = re.compile(r"pull_request_(?:create|update)$")
CREATE_BODY = ("--body", "-b", "--body-file", "-F", "--fill", "-f", "--fill-first")
CREATE_BODY += ("--fill-verbose", "--template", "-T", "--editor", "-e", "--web", "-w")
EDIT_BODY = ("--body", "-b", "--body-file", "-F")
EDIT_BODY_LOWER = ("--body", "-b", "--body-file", "-f")


def _flag(word: str, flags: tuple[str, ...]) -> str | None:
    """The flag a word sets, as `--flag`, `--flag=value` or a short `-Xvalue`."""
    for flag in flags:
        if word == flag or word.startswith(f"{flag}="):
            return flag
        if not flag.startswith("--") and word.startswith(flag) and len(word) > 2:
            return flag
    return None


def _pr_write(words: list[str]) -> bool:
    """Whether the words after `gh`, as the merge guard lowercases them, open a PR or set a PR's body."""
    positionals = [
        word
        for index, word in enumerate(words)
        if not word.startswith("-")
        and (index == 0 or words[index - 1] not in ("-r", "--repo"))
    ]
    if positionals[:2] == ["pr", "create"]:
        return True
    return positionals[:2] == ["pr", "edit"] and any(
        _flag(word, EDIT_BODY_LOWER) for word in words
    )


def _writes(segment: list[str]) -> bool:
    name, rest = effective_command(segment)
    if name == "gh":
        return _pr_write(rest[1:])
    code = set(" ".join(rest[1:]).split())
    return (name in SHELLS or name.startswith("python")) and {"gh", "pr"} <= code


def _this_repository(root: Path, named: str) -> bool:
    origin = subprocess.run(
        ["git", "-C", str(root), "remote", "get-url", "origin"],
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    slug = origin.removesuffix(".git").replace(":", "/").lower()
    return slug.endswith("/" + "/".join(named.lower().split("/")[-2:]))


def _repository(arguments: list[str]) -> str | None:
    for index, word in enumerate(arguments):
        if word in ("--repo", "-R") and index + 1 < len(arguments):
            return arguments[index + 1]
        if (flag := _flag(word, ("--repo", "-R"))) is not None:
            return word.removeprefix(flag).removeprefix("=")
    return None


def _body_file(arguments: list[str], create: bool) -> str | None:
    """The one `--body-file` path, or None when the body comes from anywhere else or twice."""
    flags = CREATE_BODY if create else EDIT_BODY
    found = [
        (index, word) for index, word in enumerate(arguments) if _flag(word, flags)
    ]
    if len(found) != 1:
        return None
    index, word = found[0]
    if word.startswith("--body-file="):
        return word.removeprefix("--body-file=") or None
    if word == "--body-file" and index + 1 < len(arguments):
        return arguments[index + 1]
    return None


def _runs_shell_text(command: str) -> bool:
    """Whether bash reads a shell mark or a comment: outside quotes, or `$` or a backtick inside double quotes, escaped too, because shlex keeps that backslash and bash drops it."""
    quote, escaped, word_start = "", False, True
    for letter in command:
        if quote == '"' and letter in "$`":
            return True
        if escaped:
            escaped = False
        elif letter == "\\" and quote != "'":
            escaped = True
        elif quote:
            quote = "" if letter == quote else quote
        elif letter in "'\"":
            quote = letter
        elif SHELL_MARKS.match(letter) or (letter == "#" and word_start):
            return True
        word_start = not quote and letter.isspace()
    return False


def pr_write_problem(command: str, cwd: str, root: Path) -> str | None:
    """Why a Bash command that opens a PR or sets its body is refused; None for any other command."""
    try:
        segments = command_segments(command)
    except ValueError:
        return f"a command that opens or edits a PR must be readable. {PASS_FORM}"
    writing = [segment for segment in segments if _writes(segment)]
    if all("--dry-run" in segment for segment in writing):
        return None
    joined = command.replace("\\\n", " ")
    plain = len(segments) == 1 and segments[0][:2] == ["gh", "pr"]
    if not plain or _runs_shell_text(joined):
        return f"this command opens or edits a PR inside other shell text. {PASS_FORM}"
    arguments = shlex.split(joined)[3:]
    named = _repository(arguments)
    if named is not None and not _this_repository(root, named):
        return None
    path = _body_file(arguments, segments[0][2] == "create")
    if path is None:
        return f"the body must come from one `--body-file`. {PASS_FORM}"
    try:
        body = (Path(cwd) / path).read_text()
    except (OSError, UnicodeDecodeError):
        return f"the body file {path} cannot be read now. {PASS_FORM}"
    return _body_problem(body)


def pr_tool_problem(tool: str, tool_input: JsonObject, root: Path) -> str | None:
    """Why a host's PR create or update tool call is refused; None when it sets no body or another repository."""
    body = tool_input.get("body")
    if not PR_TOOL.search(tool) or not isinstance(body, str):
        return None
    named = tool_input.get("repository")
    if isinstance(named, str) and named and not _this_repository(root, named):
        return None
    return _body_problem(body)


def _body_problem(body: str) -> str | None:
    from pr_text import body_problem

    problem = body_problem(body)
    return (
        None
        if problem is None
        else f"{problem}\nFix the body, then run the command again."
    )
