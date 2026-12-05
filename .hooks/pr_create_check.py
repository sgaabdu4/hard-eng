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
SWITCHES = ("--draft", "-d", "--fill", "-f", "--fill-first", "--fill-verbose", "--web")
SWITCHES += (
    "-w",
    "--editor",
    "-e",
    "--dry-run",
    "--no-maintainer-edit",
    "--remove-milestone",
)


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


def _repository(arguments: list[str], flags: list[int]) -> str | None:
    for index in flags:
        word = arguments[index]
        if word in ("--repo", "-R") and index + 1 < len(arguments):
            return arguments[index + 1]
        if (flag := _flag(word, ("--repo", "-R"))) is not None:
            return word.removeprefix(flag).removeprefix("=")
    return None


def _body_file(arguments: list[str], flags: list[int], create: bool) -> str | None:
    """The one `--body-file` path, or None when the body comes from anywhere else or twice."""
    body = CREATE_BODY if create else EDIT_BODY
    found = [
        (index, arguments[index]) for index in flags if _flag(arguments[index], body)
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
    """Whether the command holds text that bash and shlex can read apart: a shell mark or `#` outside quotes, `$` or a backtick inside double quotes, or any backslash but a line end outside quotes."""
    if set(command).isdisjoint("'\"\\#"):
        return SHELL_MARKS.search(command) is not None
    quote = ""
    for index, letter in enumerate(command):
        if letter == "\\":
            if quote or command[index + 1 : index + 2] != "\n":
                return True
        elif quote:
            if quote == '"' and letter in "$`":
                return True
            quote = "" if letter == quote else quote
        elif letter in "'\"":
            quote = letter
        elif letter == "#" or (
            SHELL_MARKS.match(letter) and command[index - 1 : index] != "\\"
        ):
            return True
    return False


def _flag_positions(arguments: list[str]) -> list[int]:
    """Where gh reads a flag: a flag that is not a switch takes the next word whole, even one that starts with `-`."""
    found, index = list[int](), 0
    while index < len(arguments):
        word = arguments[index]
        index += 1
        if word.startswith("-"):
            found.append(index - 1)
            spaced = len(word) == 2 or (word.startswith("--") and "=" not in word)
            index += spaced and word not in SWITCHES
    return found


def _bash_view(command: str) -> str:
    """The command as bash reads its words, in a form that shlex reads the same: a line join and a comment dropped; a `#` inside a word kept as a letter that shlex does not read as a comment; an ANSI-C quote `$'...'` as a plain quote of its text; a command substitution inside double quotes as its own command; and each heredoc body as one quoted word of its command, double-quoted with its substitutions as commands when bash expands it."""
    if (
        "#" not in command
        and "$'" not in command
        and "<<" not in command
        and ('"' not in command or ("$(" not in command and "`" not in command))
    ):
        return command
    return _BashReader(command).read()


class _BashReader:
    """One pass over a command that keeps what bash reads as words; `start` says whether the next letter starts a word."""

    def __init__(self, command: str) -> None:
        self.command, self.index, self.quote, self.start = command, 0, "", True
        self.kept: list[str] = []
        self.bodies: list[tuple[str, bool, bool]] = []

    def read(self) -> str:
        command = self.command
        while self.index < len(command):
            letter, pair = command[self.index], command[self.index : self.index + 2]
            self.index += 1
            if pair == "\\\n" and self.quote != "'":
                self.index += 1
            elif self.quote == "'":
                self.quote = "" if letter == "'" else "'"
                self.kept.append(letter)
            elif letter == "\\":
                self.kept.append(pair)
                self.index, self.start = self.index + 1, False
            elif self.quote:
                self.in_double_quotes(letter, pair)
            else:
                self.bare(letter, pair)
        if self.quote:
            raise ValueError("an open quote")
        return "".join(self.kept)

    def in_double_quotes(self, letter: str, pair: str) -> None:
        if pair == "$(" or letter == "`":
            inner, self.index = _substitution(self.command, self.index - 1)
            self.kept.append(f'" ; ( {inner} ) ; "')
            return
        self.quote = "" if letter == '"' else '"'
        self.kept.append(letter)

    def bare(self, letter: str, pair: str) -> None:
        command, index = self.command, self.index
        if pair == "$'":
            text, self.index = _ansi_c(command, index + 1)
            self.kept.append("'" + text.replace("'", "'\\''") + "'")
            self.start = False
        elif letter == "#" and self.start:
            end = command.find("\n", index)
            self.index = len(command) if end < 0 else end
        elif (
            pair == "<<"
            and command[index + 1 : index + 2] != "<" != command[index - 2 : index - 1]
        ):
            word, self.index = _heredoc(command, index + 1, self.bodies)
            self.kept.append(word)
            self.start = False
        elif letter == "\n" and self.bodies:
            words, self.index = _heredoc_bodies(command, index, self.bodies)
            self.kept.append(words + "\n")
            self.bodies, self.start = [], True
        else:
            self.quote = letter if letter in "'\"" else ""
            self.start = not self.quote and letter in " \t\n;&|()"
            self.kept.append("_" if letter == "#" else letter)


def _substitution(command: str, index: int) -> tuple[str, int]:
    """The text of the command substitution that starts at `index` (`$(` or a backtick) and the index after it."""
    if command[index] == "`":
        end = command.find("`", index + 1)
        if end < 0:
            raise ValueError("an open backtick")
        return command[index + 1 : end], end + 1
    depth, quote, at = 1, "", index + 2
    while at < len(command):
        letter = command[at]
        if quote:
            quote = "" if letter == quote else quote
        elif letter in "'\"":
            quote = letter
        elif letter == "(":
            depth += 1
        elif letter == ")":
            depth -= 1
            if not depth:
                return command[index + 2 : at], at + 1
        at += 1
    raise ValueError("an open command substitution")


ANSI_C = {"n": "\n", "t": "\t", "\\": "\\", "'": "'", '"': '"', "?": "?"}


def _ansi_c(command: str, index: int) -> tuple[str, int]:
    """The text of the ANSI-C quote whose text starts at `index`, and the index after its closing quote; a backslash escapes the next letter."""
    text: list[str] = []
    while index < len(command):
        letter = command[index]
        if letter == "'":
            return "".join(text), index + 1
        if letter == "\\" and index + 1 < len(command):
            index += 1
            letter = ANSI_C.get(command[index], "\\" + command[index])
        text.append(letter)
        index += 1
    raise ValueError("an open ANSI-C quote")


def _heredoc(
    command: str, index: int, bodies: list[tuple[str, bool, bool]]
) -> tuple[str, int]:
    """The `<<` word that starts the heredoc whose operator ends before `index`, and the index after its delimiter; adds the delimiter, whether `<<-` strips tabs, and whether bash expands the body, to `bodies`."""
    strip = command[index : index + 1] == "-"
    at = index + strip
    while command[at : at + 1] in (" ", "\t"):
        at += 1
    end = at
    while end < len(command) and command[end] not in " \t\n;&|()<>":
        end += 1
    raw = command[at:end]
    delimiter = raw.replace("'", "").replace('"', "").replace("\\", "")
    if not delimiter:
        raise ValueError("a heredoc with no delimiter")
    bodies.append((delimiter, strip, raw == delimiter))
    return command[index - 2 : end], end


def _heredoc_bodies(
    command: str, index: int, bodies: list[tuple[str, bool, bool]]
) -> tuple[str, int]:
    """The heredoc bodies that start at `index`, each as one quoted word, and the index after the last delimiter line."""
    words: list[str] = []
    for delimiter, strip, expands in bodies:
        lines: list[str] = []
        while index < len(command):
            end = len(command) if (found := command.find("\n", index)) < 0 else found
            line = command[index:end]
            index = end + 1
            line = line.lstrip("\t") if strip else line
            if line == delimiter:
                break
            lines.append(line)
        body = "\n".join(lines)
        if expands:
            words.append(_bash_view('"' + body.replace('"', '\\"') + '"'))
        else:
            words.append("'" + body.replace("'", "'\\''") + "'")
    return " " + " ".join(words), min(index, len(command))


def _dry_run(segment: list[str]) -> bool:
    """Whether gh reads `--dry-run` as a flag of this command, not as the value of a flag before it."""
    words = segment[3:]
    return any(words[index] == "--dry-run" for index in _flag_positions(words))


def pr_write_problem(command: str, cwd: str, root: Path) -> str | None:
    """Why a Bash command that opens a PR or sets its body is refused; None for any other command."""
    try:
        segments = command_segments(_bash_view(command))
    except ValueError:
        return f"a command that opens or edits a PR must be readable. {PASS_FORM}"
    if not any(_writes(segment) for segment in segments):
        return None
    plain = len(segments) == 1 and segments[0][:2] == ["gh", "pr"]
    if not plain or _runs_shell_text(command):
        return f"this command opens or edits a PR inside other shell text. {PASS_FORM}"
    if _dry_run(segments[0]):
        return None
    arguments = shlex.split(command.replace("\\\n", ""))[3:]
    flags = _flag_positions(arguments)
    named = _repository(arguments, flags)
    if named is not None and not _this_repository(root, named):
        return None
    path = _body_file(arguments, flags, segments[0][2] == "create")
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
