"""What a browser session remembers between steps: the input steps it took, whether its pointer is still on the page, and the init scripts of its route."""

import re
import time
from pathlib import Path

ROUTE_FLAG = "--init-script"
SESSION_NAME = re.compile(r"[\w-]+")
INPUT_VERBS = frozenset(
    {
        "click",
        "dblclick",
        "type",
        "fill",
        "press",
        "tap",
        "key",
        "keydown",
        "keyup",
        "check",
        "uncheck",
        "select",
        "drag",
        "upload",
        "download",
    }
)
KEYBOARD_INPUT = frozenset({"type", "inserttext"})
MOUSE_INPUT = frozenset({"down", "up"})
FIND_LOCATORS = frozenset(
    {"role", "text", "label", "placeholder", "alt", "title", "testid", "first", "last"}
)
MAX_ACTIONS = 500
PLAIN_FLAGS = frozenset({"--json", "--headed", "--debug", "--annotate"})


def session_step(argv: list[str]) -> tuple[str, list[str]] | None:
    """The session and the step words of `--session S <step>`; nothing for any other form."""
    if argv[:1] == ["--session"]:
        session, steps = (argv[1] if len(argv) > 1 else ""), argv[2:]
    elif argv and argv[0].startswith("--session="):
        session, steps = argv[0].removeprefix("--session="), argv[1:]
    else:
        return None
    return (session, steps) if SESSION_NAME.fullmatch(session) else None


def pointer_mark(argv: list[str]) -> tuple[str, bool] | None:
    """The session and whether the pointer stays on the page after a step: a hover or a mouse move keeps it, a click, a tap, a drag, a mouse button or a new page moves it away; any other step leaves it as it was."""
    if (
        found := session_step([item for item in argv if item not in PLAIN_FLAGS])
    ) is None:
        return None
    session, steps = found
    verb = steps
    if steps[:1] == ["find"]:
        verb = steps[4:] if steps[1:2] == ["nth"] else steps[3:]
    match verb:
        case ["hover", *_] | ["mouse", "move", *_]:
            return session, True
        case [("click" | "dblclick" | "tap" | "drag" | "open"), *_]:
            return session, False
        case ["mouse", ("down" | "up"), *_]:
            return session, False
    return None


def action_mark(argv: list[str]) -> tuple[str, str] | None:
    """The session and the verb of a step that commits input, read from `--session S <step>` only."""
    if (found := session_step(argv)) is None:
        return None
    session, steps = found
    match steps:
        case [verb, *_] if verb in INPUT_VERBS:
            return session, verb
        case ["keyboard", kind, *_] if kind in KEYBOARD_INPUT:
            return session, f"keyboard {kind}"
        case ["mouse", kind, *_] if kind in MOUSE_INPUT:
            return session, f"mouse {kind}"
        case ["find", locator, _, verb, *_] if (
            locator in FIND_LOCATORS and verb in INPUT_VERBS
        ):
            return session, f"find {verb}"
        case ["find", "nth", _, _, verb, *_] if verb in INPUT_VERBS:
            return session, f"find {verb}"
    return None


def actions_file(folder: Path, session: str) -> Path:
    return folder / f"actions-{session}.log"


def record_action(folder: Path, argv: list[str]) -> None:
    """Note the time of a step that commits input; the page cannot write this file, and a failure here never touches the step."""
    mark = action_mark(argv)
    if mark is None:
        return
    try:
        with actions_file(folder, mark[0]).open("a") as handle:
            handle.write(f"{time.time_ns() // 1_000_000} {mark[1]}\n")
    except OSError:
        return


def pointer_file(folder: Path, session: str) -> Path:
    return folder / f"pointer-{session}.txt"


def record_pointer(folder: Path, argv: list[str]) -> None:
    """Note whether the last pointer step of the session left the pointer on the page; a failure here never touches the step."""
    mark = pointer_mark(argv)
    if mark is None:
        return
    try:
        pointer_file(folder, mark[0]).write_text("held\n" if mark[1] else "moved\n")
    except OSError:
        return


def forget_session(folder: Path, session: str) -> None:
    """Drop what a closed or unopened session left: its init scripts and its pointer note."""
    route_file(folder, session).unlink(missing_ok=True)
    pointer_file(folder, session).unlink(missing_ok=True)


def pointer_held(folder: Path, session: str) -> bool:
    """Whether the last hover or mouse move of the session still holds the pointer on the page."""
    if not SESSION_NAME.fullmatch(session):
        return False
    try:
        return pointer_file(folder, session).read_text() == "held\n"
    except OSError:
        return False


def session_actions(folder: Path, session: str) -> list[tuple[int, str]]:
    """Each recorded action of a session as (time in ms since 1970, verb); lines that do not read are skipped."""
    if not SESSION_NAME.fullmatch(session):
        return []
    try:
        lines = actions_file(folder, session).read_text().splitlines()
    except OSError:
        return []
    found: list[tuple[int, str]] = []
    for line in lines[-MAX_ACTIONS:]:
        stamp, _, verb = line.partition(" ")
        if stamp.isdigit() and verb:
            found.append((int(stamp), verb))
    return found


def route_file(folder: Path, session: str) -> Path:
    return folder / f"init-scripts-{session}.txt"


def route_scripts(folder: Path, session: str) -> list[str]:
    """The init scripts that the steps of this session named with `--init-script`; the browser tool keeps one set for a session and starts the page again when a later step names another set, so each step gets all of them."""
    if not SESSION_NAME.fullmatch(session):
        return []
    try:
        return route_file(folder, session).read_text().splitlines()
    except OSError:
        return []


def split_route_scripts(steps: list[str]) -> tuple[list[str], list[str]]:
    """The steps without their `--init-script` flags, and the script files that those flags named."""
    kept: list[str] = []
    files: list[str] = []
    steps_iter = iter(steps)
    for step in steps_iter:
        if step == ROUTE_FLAG:
            files.append(next(steps_iter, ""))
        elif step.startswith(f"{ROUTE_FLAG}="):
            files.append(step.removeprefix(f"{ROUTE_FLAG}="))
        else:
            kept.append(step)
    return kept, files


def keep_route_scripts(folder: Path, session: str, files: list[str]) -> None:
    """Save the init scripts of a session's route, as full paths, so every later step of the session runs them with the request delay."""
    missing = [name for name in files if not name or not Path(name).is_file()]
    if missing:
        raise ValueError(
            f"the init script {missing[0] or '(no file named)'} cannot run: it is not a file. "
            "Name an existing file after --init-script"
        )
    if not SESSION_NAME.fullmatch(session):
        raise ValueError("--init-script needs a valid --session name")
    saved = dict.fromkeys(
        [
            *route_scripts(folder, session),
            *(str(Path(name).resolve()) for name in files),
        ]
    )
    route_file(folder, session).write_text("\n".join(saved) + "\n")
