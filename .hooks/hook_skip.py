"""Refuse an agent command that skips a Git hook: `--no-verify` or `commit -n` on a push or commit, a `core.hooksPath` override on one, or a saved `core.hooksPath` change, unless that change names a folder in the checkout whose pre-push runs Hard Eng's."""

import os
from collections.abc import Callable
from functools import partial

from command_guard import (
    CONFIG_SECTION_REMOVALS,
    CONFIG_UNSETS,
    GIT_VALUE_OPTIONS,
    shell_segments,
)
from merge_guard import (
    SHELLS,
    _code_end,
    _substitution,
    command_segments,
    effective_command,
)

HOOKS_PATH = "core.hookspath"
NO_VERIFY = "--no-verify"
LONG_VALUES = {
    "push": frozenset(("--repo", "--receive-pack", "--exec", "--push-option")),
    "commit": frozenset(
        ("--message", "--file", "--reuse-message", "--reedit-message", "--fixup")
        + ("--squash", "--author", "--date", "--template", "--cleanup", "--trailer")
        + ("--pathspec-from-file",)
    ),
}
SHORT_VALUES = {"push": "o", "commit": "mfct"}
SHORT_ATTACHED = {"push": "", "commit": "u"}
SHORT_NO_VERIFY = {"push": "", "commit": "n"}
SKIPPED = {
    "push": "the pre-push hook",
    "commit": "the pre-commit and commit-msg hooks",
}
STEP = (
    "Run the command without it and fix the finding the hook reports; "
    "urgency is not a waiver of a gate."
)
CONFIG_VALUES = frozenset(
    ("-f", "--file", "--blob", "-t", "--type", "--default", "--comment", "--value")
    + ("--url",)
)
CONFIG_ACTIONS = frozenset(
    ("set", "get", "unset", "list", "edit", "rename-section", "remove-section")
)
CONFIG_READS = frozenset(
    ("--get", "--get-all", "--get-regexp", "--get-urlmatch", "-l", "--list")
)
CONFIG_STEP = (
    "A hooks path may name only a folder in this checkout whose pre-push runs Hard Eng's; "
    "leave any other core.hooksPath change to Hard Eng's setup and fix the finding the hook "
    "reports. Urgency is not a waiver of a gate."
)
KEEPING_FLAGS = frozenset(("--local", "--worktree"))
SHELL_MARKS = frozenset("$~'\"`")
MULTI_LINE_MARKS = ("\n", "#", "<<", "\\")
MOVES = frozenset(("cd", "pushd", "popd"))


def _overrides(setting: str) -> bool:
    return setting.partition("=")[0] == HOOKS_PATH


def _subcommand(arguments: list[str]) -> tuple[str, list[str], bool]:
    """The git subcommand, its own words, and whether a global option sets core.hooksPath."""
    index, overridden = 0, False
    while index < len(arguments):
        word = arguments[index]
        if word in GIT_VALUE_OPTIONS and index + 1 < len(arguments):
            overridden = overridden or _overrides(arguments[index + 1])
            index += 2
        elif word.startswith("--config-env="):
            overridden = overridden or _overrides(word.partition("=")[2])
            index += 1
        elif word.startswith("-"):
            index += 1
        else:
            return word, arguments[index + 1 :], overridden
    return "", [], overridden


def _short_group(word: str, subcommand: str) -> tuple[bool, bool]:
    """Whether a group of short flags sets no-verify, and whether its last flag takes the next word as its value."""
    for at, letter in enumerate(word[1:], 2):
        if letter == SHORT_NO_VERIFY[subcommand]:
            return True, False
        if letter in SHORT_VALUES[subcommand]:
            return False, at == len(word)
        if letter in SHORT_ATTACHED[subcommand]:
            return False, False
    return False, False


def _skips(subcommand: str, arguments: list[str]) -> bool:
    index = 0
    while index < len(arguments):
        word = arguments[index]
        if word == "--":
            return False
        if word.startswith("--no-veri") and NO_VERIFY.startswith(word):
            return True
        if word in LONG_VALUES[subcommand]:
            index += 1
        elif word[:1] == "-" and word[1:2] != "-":
            skips, takes_next = _short_group(word, subcommand)
            if skips:
                return True
            index += takes_next
        index += 1
    return False


def _config_words(arguments: list[str]) -> tuple[set[str], list[int]]:
    """The flags of a `git config` call and where its other words sit. As in git, options end at `--` or at the first word that is not one, except after a subcommand such as `set`."""
    flags, positions, index, options = set[str](), list[int](), 0, True
    while index < len(arguments):
        word = arguments[index]
        if options and word == "--":
            options = False
        elif options and word[:1] == "-" and word != "-":
            flags.add(word)
            index += word in CONFIG_VALUES
        else:
            positions.append(index)
            options = len(positions) == 1 and word in CONFIG_ACTIONS
        index += 1
    return flags, positions


def _config_changes_hooks(flags: set[str], positionals: list[str]) -> bool:
    """Whether a `git config` call sets, adds, replaces or removes core.hooksPath, or removes or renames the core section; a read passes."""
    action, key = positionals[:1], positionals[1:2]
    if action == ["set"] or not CONFIG_UNSETS.isdisjoint(action):
        return key == [HOOKS_PATH]
    if not CONFIG_SECTION_REMOVALS.isdisjoint(action):
        return key == ["core"]
    if action in (["get"], ["list"]) or flags & CONFIG_READS:
        return False
    if flags & CONFIG_SECTION_REMOVALS:
        return action == ["core"]
    if flags & CONFIG_UNSETS:
        return action == [HOOKS_PATH]
    return action == [HOOKS_PATH] and len(positionals) > 1


def flattened(command: str) -> str:
    """The command with each command substitution as one `$` word, so the words after it stay with the command it sits in."""
    kept, at = list[str](), 0
    while at < len(command):
        if command.startswith(("$(", "<("), at):
            at = _code_end(command, at + 2) + 1
            kept.append("$")
        elif command[at] == "`":
            at = _substitution(command, at)[1]
            kept.append("$")
        else:
            step = 2 if command[at] == "\\" else 1
            kept.append(command[at : at + step])
            at += step
    return "".join(kept)


def _exact_words(text: str, number: int, segment: list[str], size: int) -> list[str]:
    """The last `size` words of segment `number` exactly as bash reads them, or none when the two reads do not line up."""
    try:
        segments = shell_segments(text)
    except ValueError:
        return []
    if number >= len(segments) or len(segments[number]) != len(segment):
        return []
    return segments[number][len(segment) - size :]


def _checkout_top(folder: str) -> str | None:
    """The work tree top Git finds from `folder`: the nearest folder that holds `.git`, a repository folder or a file whose `gitdir:` line names one."""
    while True:
        marker = os.path.join(folder, ".git")
        if os.path.isfile(marker):
            with open(marker, errors="replace") as text:
                line = text.readline().rstrip("\n")
            gitdir = os.path.join(folder, line.removeprefix("gitdir: "))
            found = line.startswith("gitdir: ") and os.path.isfile(
                os.path.join(gitdir, "HEAD")
            )
            return folder if found else None
        if os.path.isdir(marker):
            return folder if os.path.isfile(os.path.join(marker, "HEAD")) else None
        parent = os.path.dirname(folder)
        if parent == folder:
            return None
        folder = parent


def _keeps_hard_eng(options: list[str], value: str, cwd: str) -> bool:
    """Whether a saved core.hooksPath names a folder in the command's checkout whose pre-push is one Hard Eng's setup chains."""
    folders = options[1::2]
    if (
        not value
        or not SHELL_MARKS.isdisjoint(value)
        or os.path.isabs(value)
        or ".." in value.split("/")
        or options[::2] != ["-C"] * len(folders)
    ):
        return False
    directory = cwd
    if not any("$" in folder for folder in folders):
        if any(not SHELL_MARKS.isdisjoint(folder) for folder in folders):
            return False
        directory = os.path.join(cwd, *folders)
    from hook_launchers import is_own, project_hook

    try:
        if not os.path.isdir(directory):
            return False
        top = _checkout_top(os.path.realpath(directory, strict=True))
        hook = os.path.join(top or "", value, "pre-push")
        return (
            top is not None
            and os.access(hook, os.X_OK)
            and is_own(top, project_hook(top, top, hook))
        )
    except (OSError, ValueError):
        return False


def _moves_checkout(segments: list[list[str]]) -> bool:
    """Whether the command changes folder or names another Git folder, so its own folder may not be the checkout Git writes to."""
    return any(
        not MOVES.isdisjoint(segment)
        or any(word.startswith("git_") and "=" in word for word in segment)
        for segment in segments
    )


def _config_problem(
    arguments: list[str],
    unfolded: Callable[[], list[str]],
    cwd: str | None,
    segments: list[list[str]],
) -> str | None:
    flags, positions = _config_words(arguments)
    words = [arguments[at] for at in positions]
    if not _config_changes_hooks(flags, words):
        return None
    if (
        cwd is not None
        and flags <= KEEPING_FLAGS
        and words[:-1] in ([HOOKS_PATH], ["set", HOOKS_PATH])
        and not _moves_checkout(segments)
        and (raw := unfolded())
        and _keeps_hard_eng(
            raw[1 : len(raw) - len(arguments) - 1],
            raw[len(raw) - len(arguments) + positions[-1]],
            cwd,
        )
    ):
        return None
    return (
        "a saved core.hooksPath change moves where Git looks for hooks, "
        f"so it can skip the pre-push hook. {CONFIG_STEP}"
    )


def segment_problem(
    segments: list[list[str]], text: str, cwd: str | None
) -> str | None:
    from_environment = any(
        word.startswith("git_config_") and HOOKS_PATH in word
        for segment in segments
        for word in segment
    )
    for number, segment in enumerate(segments):
        name, rest = effective_command(segment, "git")
        if name in SHELLS:
            for code in rest[1:]:
                if not code.startswith("-") and (
                    problem := hook_skip_problem(code, None)
                ):
                    return problem
            continue
        if name != "git":
            continue
        subcommand, arguments, overridden = _subcommand(rest[1:])
        if subcommand == "config" and (
            problem := _config_problem(
                arguments,
                partial(_exact_words, text, number, segment, len(rest)),
                cwd if len(rest) == len(segment) else None,
                segments,
            )
        ):
            return problem
        if subcommand not in SKIPPED:
            continue
        if overridden or from_environment:
            return (
                f"a core.hooksPath override on `git {subcommand}` skips every Git hook, "
                f"including {SKIPPED[subcommand]}. {STEP}"
            )
        if _skips(subcommand, arguments):
            return f"`git {subcommand}` with --no-verify skips {SKIPPED[subcommand]}. {STEP}"
    return None


def hook_skip_problem(command: str, cwd: str | None) -> str | None:
    """The reason a command skips a Git hook, or None; each command is read as bash splits it and again with its command substitutions as single words. With no folder, as for code a shell runs, or when the command is more than one plain line, no saved core.hooksPath change passes."""
    if cwd is not None and any(mark in command for mark in MULTI_LINE_MARKS):
        cwd = None
    views = list[tuple[str, list[list[str]]]]()
    for view in (lambda: command, lambda: flattened(command)):
        try:
            text = view()
            if all(text != seen for seen, _ in views):
                views.append((text, command_segments(text)))
        except ValueError:
            continue
    return next(
        (
            problem
            for text, segments in views
            if (problem := segment_problem(segments, text, cwd))
        ),
        None,
    )
