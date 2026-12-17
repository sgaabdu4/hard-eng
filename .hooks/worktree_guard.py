import os
from collections.abc import Callable

ENDS = ("&&", ";", "\n")
SPACES = " \t"
WORD_ENDS = frozenset(" \t\n;&|<>()")


def _leading_cd(command: str, cwd: str) -> tuple[str, str] | None:
    """Where the rest of a command that starts with a plain, quoted or `-P` `cd` runs, and that rest; None for any other form, or when the rest does not run."""
    rest = command[3:].lstrip(SPACES)
    physical = rest[:3] == "-P "
    if physical:
        rest = rest[3:].lstrip(SPACES)
    if rest[:1] in ("'", '"'):
        end = rest.find(rest[0], 1)
        if end < 0:
            return None
        folder, rest = rest[1:end], rest[end + 1 :]
    else:
        size = next(
            (at for at, letter in enumerate(rest) if letter in WORD_ENDS), len(rest)
        )
        folder, rest = rest[:size], rest[size:]
    rest = rest.lstrip(SPACES)
    if rest[:1] == "#":
        rest = rest[rest.find("\n") :] if "\n" in rest else ""
    mark = next((mark for mark in ENDS if rest.startswith(mark)), "")
    tail = rest[len(mark) :].strip() if mark else ""
    if not folder or not tail or any(letter in folder for letter in "$`\\"):
        return None
    target = os.path.join(cwd, os.path.expanduser(folder))
    target = os.path.realpath(target) if physical else os.path.normpath(target)
    if os.path.isdir(target):
        return target, tail
    return None if mark == "&&" else (cwd, tail)


def _gitdir(root: str) -> str | None:
    """The Git folder that a linked worktree's `.git` file names."""
    try:
        with open(os.path.join(root, ".git")) as handle:
            line = handle.read().strip()
    except OSError:
        return None
    if not line.startswith("gitdir: "):
        return None
    return os.path.realpath(os.path.join(root, line.removeprefix("gitdir: ")))


def _common(root: str) -> str | None:
    marker = os.path.join(root, ".git")
    if os.path.isdir(marker):
        return os.path.realpath(marker)
    if (gitdir := _gitdir(root)) is None:
        return None
    try:
        with open(os.path.join(gitdir, "commondir")) as handle:
            return os.path.realpath(os.path.join(gitdir, handle.read().strip()))
    except OSError:
        return None


def _member(root: str, common: str) -> bool:
    """Whether `root` is a worktree that the session repository registers, read from files alone."""
    marker = os.path.join(root, ".git")
    if os.path.islink(marker):
        return False
    if os.path.isdir(marker):
        return os.path.realpath(marker) == common
    gitdir = _gitdir(root)
    if gitdir is None or os.path.dirname(gitdir) != os.path.join(common, "worktrees"):
        return False
    try:
        with open(os.path.join(gitdir, "gitdir")) as handle:
            back = handle.read().strip()
    except OSError:
        return False
    return os.path.realpath(os.path.join(gitdir, back)) == os.path.realpath(marker)


def _payload(
    payload: dict[str, object], command: str, folder: str
) -> dict[str, object]:
    """The same payload, acting in `folder` with `command`."""
    moved = dict(payload)
    call = payload.get("toolCall")
    if isinstance(call, dict) and isinstance(args := call.get("args"), dict):
        moved["toolCall"] = {
            **call,
            "args": {**args, "CommandLine": command, "Cwd": folder},
        }
    else:
        tool_input = payload.get("tool_input")
        moved["tool_input"] = {
            **(tool_input if isinstance(tool_input, dict) else {}),
            "command": command,
        }
    if "cwd" in payload or "toolCall" not in payload:
        moved["cwd"] = folder
    return moved


def judge(
    payload: dict[str, object],
    command: str,
    cwd: str,
    decide: Callable[[object, str], dict[str, object] | None],
) -> dict[str, object] | None:
    from command_guard import sibling_context

    if (found := _leading_cd(command, cwd)) is None:
        return None
    folder, tail = found
    root = sibling_context(folder)
    return decide(_payload(payload, tail, folder), root) if root is not None else None


def registered_sibling(root: str, session: str) -> bool:
    common = _common(session)
    return common is not None and _member(root, common)


def guarded_git_env() -> dict[str, str]:
    env = {
        **os.environ,
        "GIT_NO_LAZY_FETCH": "1",
        "GIT_ALLOW_PROTOCOL": "",
        "GIT_OPTIONAL_LOCKS": "0",
    }
    env.pop("GIT_CONFIG_PARAMETERS", None)
    count = int(env.get("GIT_CONFIG_COUNT", "0"))
    for key, value in (
        ("core.hooksPath", os.devnull),
        ("diff.autoRefreshIndex", "false"),
        ("core.fsmonitor", ""),
    ):
        env[f"GIT_CONFIG_KEY_{count}"] = key
        env[f"GIT_CONFIG_VALUE_{count}"] = value
        count += 1
    env["GIT_CONFIG_COUNT"] = str(count)
    return env


def guarded_diff_command() -> tuple[str, ...]:
    from project_files import GIT_LISTING

    return (
        *GIT_LISTING,
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--ignore-submodules=dirty",
    )


def guarded_diff_env(root: os.PathLike[str]) -> dict[str, str]:
    import subprocess

    configured = subprocess.run(
        [
            "git",
            "config",
            "--null",
            "--name-only",
            "--get-regexp",
            r"^filter\..*\.(clean|smudge|process|required)$",
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if configured.returncode not in (0, 1):
        raise ValueError(configured.stderr.strip() or "Cannot read Git filter settings")
    env = guarded_git_env()
    count = int(env.get("GIT_CONFIG_COUNT", "0"))
    for key in filter(None, configured.stdout.split("\0")):
        value = "false" if key.endswith(".required") else ""
        env[f"GIT_CONFIG_KEY_{count}"] = key
        env[f"GIT_CONFIG_VALUE_{count}"] = value
        count += 1
    env["GIT_CONFIG_COUNT"] = str(count)
    return env
