"""Refuse an agent command that skips a Git hook: `--no-verify` or `commit -n` on a push or commit, a `core.hooksPath` override on one, or a saved `core.hooksPath` change."""

from command_guard import CONFIG_SECTION_REMOVALS, CONFIG_UNSETS, GIT_VALUE_OPTIONS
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
    "Leave core.hooksPath to Hard Eng's setup and fix the finding the hook reports; "
    "urgency is not a waiver of a gate."
)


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


def _config_changes_hooks(arguments: list[str]) -> bool:
    """Whether a `git config` call sets, adds, replaces or removes core.hooksPath, or removes or renames the core section; a read passes. As in git, options end at `--` or at the first word that is not one, except after a subcommand such as `set`."""
    flags, positionals, index, options = set[str](), list[str](), 0, True
    while index < len(arguments):
        word = arguments[index]
        if options and word == "--":
            options = False
        elif options and word in CONFIG_VALUES:
            index += 1
        elif options and word[:1] == "-" and word != "-":
            flags.add(word)
        else:
            positionals.append(word)
            options = positionals == [word] and word in CONFIG_ACTIONS
        index += 1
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


def segment_problem(segments: list[list[str]]) -> str | None:
    from_environment = any(
        word.startswith("git_config_") and HOOKS_PATH in word
        for segment in segments
        for word in segment
    )
    for segment in segments:
        name, rest = effective_command(segment, "git")
        if name in SHELLS:
            for code in rest[1:]:
                if not code.startswith("-") and (problem := hook_skip_problem(code)):
                    return problem
            continue
        if name != "git":
            continue
        subcommand, arguments, overridden = _subcommand(rest[1:])
        if subcommand == "config" and _config_changes_hooks(arguments):
            return (
                "a saved core.hooksPath change moves where Git looks for hooks, "
                f"so it can skip the pre-push hook. {CONFIG_STEP}"
            )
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


def hook_skip_problem(command: str) -> str | None:
    """The reason a command skips a Git hook, or None; each command is read as bash splits it and again with its command substitutions as single words."""
    views = list[list[list[str]]]()
    for view in (lambda: command, lambda: flattened(command)):
        try:
            views.append(command_segments(view()))
        except ValueError:
            continue
    return next(
        (problem for segments in views if (problem := segment_problem(segments))), None
    )
