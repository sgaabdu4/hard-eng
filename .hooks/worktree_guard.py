"""#992: run the guard of the worktree a command acts in, after the session checkout's guard allowed it, in the same process."""

import os
import sys

FLAGS = ("-P ", "-L ")
ENDS = ("&&", ";", "")
FAULTS = (
    ImportError,
    AttributeError,
    NameError,
    SyntaxError,
    LookupError,
    OSError,
    ValueError,
    TypeError,
    RuntimeError,
    EOFError,
    ArithmeticError,
    AssertionError,
)


def _leading_cd(command: str) -> tuple[str, str] | None:
    """The folder and the rest of a command that starts with a plain, quoted or `-P` `cd`; None for any other form."""
    rest = command[3:].lstrip()
    for flag in FLAGS:
        if rest.startswith(flag):
            rest = rest[len(flag) :].lstrip()
    if rest[:1] in ("'", '"'):
        end = rest.find(rest[0], 1)
        if end < 0:
            return None
        folder, rest = rest[1:end], rest[end + 1 :]
    else:
        word = rest.split(maxsplit=1)
        if not word:
            return None
        folder = word[0]
        rest = rest[len(folder) :]
    rest = rest.lstrip()
    end = next((mark for mark in ENDS if rest.startswith(mark)), None)
    if not folder or any(mark in folder for mark in "$`\\") or end is None:
        return None
    if end == "" and rest:
        return None
    return os.path.expanduser(folder), rest[len(end) :].strip()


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
        if (found := _leading_cd(command)) is None:
            return None
        folder, tail = os.path.join(cwd, found[0]), found[1]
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
    try:
        answer = _run(script, _payload(payload, tail, folder))
    except FAULTS as error:
        from command_guard import deny

        return deny(
            f"Worktree guard in {root} failed: {type(error).__name__}: {error}. "
            "Repair that worktree's .hooks with file edits, then run the command again.",
            agy,
        )
    return answer if isinstance(answer, dict) else None
