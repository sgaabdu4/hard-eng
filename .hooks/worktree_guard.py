"""#992: run the guard of the worktree a command acts in, after the session checkout's guard allowed it, in the same process."""

import os
import sys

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


def _top(folder: str) -> str | None:
    folder = os.path.realpath(folder)
    while not os.path.lexists(os.path.join(folder, ".git")):
        parent = os.path.dirname(folder)
        if parent == folder:
            return None
        folder = parent
    return folder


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


def _run(script: str, payload: dict[str, object]) -> object:
    """Call the worktree's `decision` with only its own hook modules loaded, then put the session's back."""
    import runpy

    own = os.path.dirname(os.path.realpath(__file__)) + os.sep
    theirs = os.path.dirname(script) + os.sep
    saved = {
        name: module
        for name, module in sys.modules.items()
        if os.path.realpath(getattr(module, "__file__", None) or os.sep).startswith(own)
    }
    path = list(sys.path)
    for name in saved:
        del sys.modules[name]
    sys.path[:] = [
        theirs[:-1],
        *(entry for entry in path if entry and os.path.realpath(entry) + os.sep != own),
    ]
    try:
        found = runpy.run_path(script, run_name="worktree_polling")
        return found["decision"](payload)
    finally:
        for name, module in list(sys.modules.items()):
            if (getattr(module, "__file__", None) or "").startswith(theirs):
                del sys.modules[name]
        sys.modules.update(saved)
        sys.path[:] = path


def judge(
    payload: dict[str, object], command: str, cwd: str, agy: bool
) -> dict[str, object] | None:
    """The answer of the guard of the worktree the command acts in, when that is another worktree of the session's repository; None otherwise."""
    folder, tail = cwd, command
    if command[:3] == "cd ":
        if (found := _leading_cd(command, cwd)) is None:
            return None
        folder, tail = found
    own_root = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
    root = _top(folder)
    if root is None or root == own_root:
        return None
    common = _common(own_root)
    if common is None or not _member(root, common):
        return None
    script = os.path.realpath(os.path.join(root, ".hooks", "polling.py"))
    if not script.startswith(root + os.sep) or not os.path.isfile(script):
        return None
    import json

    from command_guard import deny

    def refusal(error: BaseException) -> dict[str, object]:
        return deny(
            f"Worktree guard in {root} failed: {type(error).__name__}: {error}. "
            "Repair that worktree's .hooks with file edits, then run the command again.",
            agy,
        )

    previous = sys.excepthook
    sys.excepthook = lambda _kind, error, _trace: print(json.dumps(refusal(error)))
    try:
        answer = _run(script, _payload(payload, tail, folder))
    except SystemExit as error:
        return refusal(error)
    sys.excepthook = previous
    return answer if isinstance(answer, dict) else None
