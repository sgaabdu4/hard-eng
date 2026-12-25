import json
import re
from collections.abc import Iterable, Iterator
from dataclasses import dataclass, field, replace
from pathlib import Path, PurePosixPath

from .api import TrelloError
from .shapes import Json, Obj, obj

FIELDS = (
    "board",
    "account",
    "allowed",
    "lists",
    "needsLabels",
    "schedule",
    "timing",
    "roles",
    "privacy",
    "clientPattern",
    "checkedLabel",
    "errorTracker",
    "keyFiles",
    "base",
    "factCommands",
)
SCHEDULES = ("timer", "manual")
TRIGGER_DESCRIPTOR = Path(".config") / "trello-coordinator" / "trigger.json"
TRACKER_FIELDS = ("url", "organization", "project")
REQUIRED_LISTS = ("todo", "doing", "testing", "done")
OPTIONAL_LISTS = ("urgent", "discuss")
LIST_NAMES = {
    "todo": ("to do", "todo", "to-do", "backlog"),
    "doing": ("doing", "in progress"),
    "testing": ("testing", "review", "in review", "qa"),
    "done": ("done", "complete", "completed"),
    "urgent": ("urgent",),
    "discuss": ("discuss", "discussion", "questions"),
}
BOARD_LINK = re.compile(r"trello\.com/b/([A-Za-z0-9]+)")
REQUIRED_ROLES = ("coordinator", "builder", "planner", "reviewer", "lookup")
OPTIONAL_ROLES = ("computerUse",)
ROLE_FIELDS = ("model", "why", "provider")
TIMING_HOURS = {
    "everyMinutes": 15,
    "chaseHours": 24,
    "promiseHours": 6,
    "doneGraceHours": 72,
}
TIMING_FIELDS = tuple(TIMING_HOURS)
SECRET = re.compile(r"\b(?:[0-9a-f]{32,}|ATTA[0-9A-Za-z]{20,})\b", re.IGNORECASE)
EMAIL = re.compile(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+")
PHONE = re.compile(r"(?<![\w#])\+?\d(?:[\s().-]?\d){8,}(?![\d:])")
SKIP_LINE = re.compile(r"^(?:!\[|```|https?://)")
LINK = re.compile(r"https?://\S+")
BOLD_LEAD = re.compile(r"^(?:#+\s+)?(?:@\w+\s+)*\*\*.+\*\*")
SENTENCE_END = re.compile(r"(?<=[.!?])\s+")
PARAGRAPH_BREAK = re.compile(r"\n\s*\n")
BULLET_BREAK = re.compile(r"\n\s*(?:[-*]|\d+\.)\s+")
JARGON = re.compile(
    r"\b(?:PR|PRs|CI|API|repo|(?i:pull request|repository|worktree|merged?|deploy(?:ed|s)?|staging|backend|frontend|endpoint|refactor(?:ed)?))\b"
)


@dataclass(frozen=True)
class Config:
    board: str
    account: str
    allowed: frozenset[str] | None
    lists: dict[str, str]
    needs: dict[str, str]
    every_minutes: float
    chase_hours: float
    promise_hours: float
    done_grace_hours: float
    privacy: tuple[re.Pattern[str], ...]
    client: re.Pattern[str] | None = None
    checked_label: str = ""
    error_tracker: dict[str, str] = field(default_factory=dict[str, str])
    key_files: tuple[str, ...] = ()
    schedule: str = "timer"
    schedule_configured: bool = False
    base: str = ""
    fact_commands: tuple[tuple[str, ...], ...] = ()

    def refuse_private(self, body: str, file_name: bool = False) -> None:
        if EMAIL.search(body):
            raise TrelloError("The comment holds an email address")
        # The name of a screenshot holds its date and time.
        if not file_name and PHONE.search(body):
            raise TrelloError("The comment holds a phone number")
        if any(pattern.search(body) for pattern in self.privacy):
            raise TrelloError("The comment matches a privacy pattern in trello.json")


def refuse_wall(body: str) -> None:
    lines = [line.strip() for line in body.splitlines()]
    prose = [line for line in lines if line and not SKIP_LINE.match(line)]
    plain = LINK.sub("", "\n".join(prose))
    if "`" in plain:
        raise TrelloError("Card text has code formatting; say it in plain words")
    if word := JARGON.search(plain):
        raise TrelloError(
            f"Card text uses the technical word {word[0]}; "
            "say what the person sees and does"
        )
    if len(prose) > 2 and not BOLD_LEAD.match(prose[0]):
        raise TrelloError("Start a comment of more than two lines with a bold line")
    for block in PARAGRAPH_BREAK.split(body):
        kept = [
            line for line in block.splitlines() if not SKIP_LINE.match(line.strip())
        ]
        items = BULLET_BREAK.split("\n" + "\n".join(kept))
        for item in items:
            sentences = [s for s in SENTENCE_END.split(" ".join(item.split())) if s]
            if len(sentences) > 3:
                raise TrelloError(
                    f"A paragraph has {len(sentences)} sentences; use bullets"
                )
            for sentence in sentences:
                if (words := len(sentence.replace("**", "").split())) > 25:
                    raise TrelloError(
                        f"A sentence has {words} words; keep each to 25 or fewer: "
                        + " ".join(sentence.split()[:6])
                    )


def strings_in(value: Json) -> Iterator[str]:
    if isinstance(value, str):
        yield value
    elif isinstance(value, list):
        for item in value:
            yield from strings_in(item)
    elif isinstance(value, dict):
        for key, item in value.items():
            yield key
            yield from strings_in(item)


def name_field(data: Obj, name: str) -> str:
    value = data.get(name)
    if not isinstance(value, str) or not value.strip():
        raise TrelloError(f"trello.json: {name} must be a nonempty string")
    return value


def string_map(value: Json, name: str, keys: tuple[str, ...] = ()) -> dict[str, str]:
    if not isinstance(value, dict) or not all(
        isinstance(v, str) and v for v in value.values()
    ):
        raise TrelloError(f"trello.json: {name} must map names to nonempty strings")
    unknown: list[str] = sorted(set(value) - set(keys)) if keys else []
    if unknown:
        raise TrelloError(f"trello.json: unknown {name} entry: {', '.join(unknown)}")
    return {k: v for k, v in value.items() if isinstance(v, str)}


def check_key_file_path(value: str) -> str:
    if not value or not value.strip():
        raise ValueError("must be a repo-relative path")
    parsed = PurePosixPath(value)
    if parsed.is_absolute() or not parsed.parts or ".." in parsed.parts:
        raise ValueError("must be a repo-relative path")
    return parsed.as_posix()


def check_key_files(value: Json) -> tuple[str, ...]:
    if not isinstance(value, list) or not all(isinstance(i, str) for i in value):
        raise TrelloError("trello.json: keyFiles must be a list of file paths")
    found: list[str] = []
    for item in value:
        assert isinstance(item, str)
        try:
            found.append(check_key_file_path(item))
        except ValueError as error:
            raise TrelloError(
                f"trello.json: keyFiles entry {item!r} {error}"
            ) from error
    return tuple(found)


def check_commands(value: Json) -> list[list[str]]:
    rows = value if isinstance(value, list) else None
    if rows is None or not all(
        isinstance(row, list) and row and all(isinstance(word, str) for word in row)
        for row in rows
    ):
        raise TrelloError("trello.json: factCommands must be a list of command word lists")
    return [[word for word in row if isinstance(word, str)] for row in rows if isinstance(row, list)]


def check_tracker(value: Json) -> dict[str, str]:
    if value is None:
        return {}
    tracker = string_map(value, "errorTracker", TRACKER_FIELDS)
    if sorted(tracker) != sorted(TRACKER_FIELDS) or not tracker["url"].startswith(
        "https://"
    ):
        raise TrelloError(
            "trello.json: errorTracker needs url (https), organization and project"
        )
    return tracker


def check_lists(lists: dict[str, str]) -> None:
    missing = [role for role in REQUIRED_LISTS if role not in lists]
    if missing:
        raise TrelloError(f"trello.json: lists is missing {', '.join(missing)}")


def resolve_lists(config: "Config", names: Iterable[str]) -> "Config":
    if config.lists:
        return config
    board = {name.strip().lower(): name for name in names}
    found = {
        role: next(board[n] for n in options if n in board)
        for role, options in LIST_NAMES.items()
        if any(n in board for n in options)
    }
    missing = [role for role in REQUIRED_LISTS if role not in found]
    if missing:
        raise TrelloError(
            f"The board has no list for {', '.join(missing)}; "
            "name them To do, Doing, Testing and Done, or set lists in trello.json"
        )
    return replace(config, lists=found)


def board_id(data: Obj) -> str:
    value = name_field(data, "board")
    link = BOARD_LINK.search(value)
    return link.group(1) if link else value.strip()


def check_roles(value: Json) -> None:
    if value is None:
        return
    roles = obj(value)
    missing = [role for role in REQUIRED_ROLES if role not in roles]
    unknown = sorted(set(roles) - {*REQUIRED_ROLES, *OPTIONAL_ROLES})
    if not isinstance(value, dict) or missing or unknown:
        raise TrelloError(f"trello.json: roles needs {', '.join(REQUIRED_ROLES)}")
    for role, entry in roles.items():
        fields = obj(entry)
        bad = [
            k
            for k in ("model", "why")
            if not isinstance(fields.get(k), str) or not fields[k]
        ]
        if (
            bad
            or any(name not in ROLE_FIELDS for name in fields)
            or not isinstance(fields.get("provider", ""), str)
        ):
            raise TrelloError(
                f"trello.json: roles.{role} needs model and why, optional provider"
            )


def timing_value(timing: Obj, name: str) -> float:
    value = timing.get(name, TIMING_HOURS[name])
    if isinstance(value, bool) or not isinstance(value, (int, float)) or value <= 0:
        raise TrelloError(f"trello.json: timing.{name} must be a positive number")
    return float(value)


def check_timing(value: Json) -> dict[str, float]:
    timing = obj(value)
    unknown = sorted(set(timing) - set(TIMING_FIELDS))
    if not isinstance(value, (dict, type(None))) or unknown:
        raise TrelloError(f"trello.json: timing takes only {', '.join(TIMING_FIELDS)}")
    return {name: timing_value(timing, name) for name in TIMING_HOURS}


def compile_privacy(value: Json) -> tuple[re.Pattern[str], ...]:
    if value is None:
        return ()
    if not isinstance(value, list) or not all(isinstance(item, str) for item in value):
        raise TrelloError("trello.json: privacy must be a list of regex strings")
    try:
        return tuple(re.compile(item) for item in value if isinstance(item, str))
    except re.error as error:
        raise TrelloError(f"trello.json: privacy holds a bad regex: {error}") from error


def compile_client(value: Json) -> re.Pattern[str] | None:
    if value is None:
        return None
    try:
        pattern = re.compile(value) if isinstance(value, str) else None
    except re.error as error:
        raise TrelloError(
            f"trello.json: clientPattern is a bad regex: {error}"
        ) from error
    if pattern is None or pattern.groups != 1:
        raise TrelloError(
            "trello.json: clientPattern must be a regex with one group, "
            "the client number in a card name"
        )
    return pattern


def check_schedule(value: Json) -> str:
    if isinstance(value, str) and value in SCHEDULES:
        return value
    raise TrelloError("trello.json: schedule must be 'timer' or 'manual'")


def _matches_target_project(targets_file: Path, target_main: Path) -> bool:
    try:
        entries = json.loads(targets_file.read_text())
    except (OSError, ValueError):
        return False
    if not isinstance(entries, list):
        return False
    for item in entries:
        raw_path = obj(item).get("projectPath")
        if not isinstance(raw_path, str) or not raw_path.strip():
            continue
        if Path(raw_path).expanduser().resolve() == target_main:
            return True
    return False


def inspect_trigger(main: Path) -> Obj:
    descriptor = Path.home() / TRIGGER_DESCRIPTOR
    try:
        raw = json.loads(descriptor.read_text())
    except (OSError, ValueError):
        return {"installed": False}
    if not isinstance(raw, dict):
        return {"installed": False}
    app_dir = raw.get("appDir")
    register_cmd = raw.get("register")
    if (
        not isinstance(app_dir, str)
        or not app_dir.strip()
        or not isinstance(register_cmd, str)
        or not register_cmd.strip()
    ):
        return {"installed": False}
    registered = _matches_target_project(
        Path(app_dir.strip()).expanduser() / "targets.json", main.resolve()
    )
    result: Obj = {
        "installed": True,
        "registered": registered,
        "register": register_cmd.strip(),
    }
    app_url = raw.get("appUrl")
    if isinstance(app_url, str) and app_url.strip():
        result["appUrl"] = app_url.strip()
    return result


def read_json(path: Path) -> Obj:
    if not path.is_file():
        raise TrelloError("trello.json is missing at the repository root")
    try:
        data = json.loads(path.read_text())
    except ValueError as error:
        raise TrelloError("trello.json is not valid JSON") from error
    if not isinstance(data, dict):
        raise TrelloError("trello.json must hold an object")
    return data


def load_config(root: Path) -> Config:
    data = read_json(root / "trello.json")
    if any(SECRET.search(item) for item in strings_in(data)):
        raise TrelloError("trello.json holds a value that looks like a key or token")
    unknown = sorted(set(data) - set(FIELDS))
    if unknown:
        raise TrelloError(f"trello.json: unknown field: {', '.join(unknown)}")
    lists: dict[str, str] = {}
    if data.get("lists") is not None:
        lists = string_map(data["lists"], "lists", (*REQUIRED_LISTS, *OPTIONAL_LISTS))
        check_lists(lists)
    check_roles(data.get("roles"))
    schedule_configured = "schedule" in data
    schedule = check_schedule(data["schedule"]) if schedule_configured else "timer"
    hours = check_timing(data.get("timing"))
    allowed = data.get("allowed")
    if allowed is not None and (
        not isinstance(allowed, list) or not all(isinstance(n, str) for n in allowed)
    ):
        raise TrelloError("trello.json: allowed must be a list of usernames")
    return Config(
        board=board_id(data),
        account=name_field(data, "account") if "account" in data else "",
        allowed=None
        if allowed is None
        else frozenset(n.lower() for n in allowed if isinstance(n, str)),
        lists=lists,
        needs=string_map(data.get("needsLabels", {}), "needsLabels"),
        every_minutes=hours["everyMinutes"],
        chase_hours=hours["chaseHours"],
        promise_hours=hours["promiseHours"],
        done_grace_hours=hours["doneGraceHours"],
        privacy=compile_privacy(data.get("privacy")),
        client=compile_client(data.get("clientPattern")),
        checked_label=name_field(data, "checkedLabel")
        if "checkedLabel" in data
        else "",
        error_tracker=check_tracker(data.get("errorTracker")),
        key_files=check_key_files(data["keyFiles"]) if "keyFiles" in data else (),
        schedule=schedule,
        schedule_configured=schedule_configured,
        base=name_field(data, "base") if "base" in data else "",
        fact_commands=tuple(
            tuple(row) for row in check_commands(data.get("factCommands", []))
        ),
    )
