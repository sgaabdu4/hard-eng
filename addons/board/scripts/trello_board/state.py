import fcntl
import json
import os
import tempfile
import uuid
from collections.abc import Generator
from contextlib import contextmanager
from datetime import UTC, datetime, timedelta
from pathlib import Path

from .api import TrelloError
from .shapes import Obj, obj, objs, parse_time, stamp, text

STATE_FILE = "state.json"
POSTED_FILE = "posted.log"
INTENT_FILE = "posting.json"
SETTLED_FILE = "settled.json"


def utc_now() -> datetime:
    return datetime.now(UTC)


def write_atomic(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, name = tempfile.mkstemp(dir=path.parent, prefix=path.name + ".")
    try:
        with os.fdopen(handle, "w") as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
    except BaseException:
        Path(name).unlink(missing_ok=True)
        raise


def unreadable(name: str) -> TrelloError:
    without = ", or delete it if there is no copy" if name == STATE_FILE else ""
    return TrelloError(
        f"{name} in the state folder cannot be read; repair or restore it{without}, then run again"
    )


def load_state(directory: Path) -> Obj:
    """Only a file that is not there is a first run."""
    try:
        saved = json.loads((directory / STATE_FILE).read_text())
    except FileNotFoundError:
        return {}
    except (OSError, ValueError) as error:
        raise unreadable(STATE_FILE) from error
    if not isinstance(saved, dict):
        raise unreadable(STATE_FILE)
    return obj(saved)


def save_state(directory: Path, state: Obj) -> None:
    write_atomic(directory / STATE_FILE, json.dumps(state, indent=2))


def posted_rows(directory: Path) -> list[list[str]]:
    """Each line of the log: an id, and for a comment the time of the read that it answers."""
    try:
        lines = (directory / POSTED_FILE).read_text().splitlines()
    except FileNotFoundError:
        return []
    except (OSError, ValueError) as error:
        raise unreadable(POSTED_FILE) from error
    return [words for line in lines if (words := line.split())]


def posted_ids(directory: Path) -> set[str]:
    return {words[0] for words in posted_rows(directory)}


def posted_reads(directory: Path) -> dict[str, str]:
    return {words[0]: words[1] for words in posted_rows(directory) if len(words) > 1}


def require_history(directory: Path) -> None:
    load_state(directory)
    posted_ids(directory)


def log_posted(directory: Path, action_id: str, read_at: str = "") -> None:
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / POSTED_FILE).open("a") as log:
        log.write(f"{action_id} {read_at}".rstrip() + "\n")


def read_rows(directory: Path, name: str) -> list[Obj]:
    try:
        rows = objs(json.loads((directory / name).read_text()))
        for row in rows:
            parse_time(text(row.get("at")))
    except FileNotFoundError:
        return []
    except ValueError as error:
        raise TrelloError(f"{name} in the state folder cannot be read") from error
    return rows


def save_rows(directory: Path, name: str, rows: list[Obj]) -> None:
    if rows:
        write_atomic(directory / name, json.dumps(rows, ensure_ascii=False))
    else:
        (directory / name).unlink(missing_ok=True)


def intents(directory: Path) -> list[Obj]:
    """Each comment that was sent and not yet seen as ours."""
    return read_rows(directory, INTENT_FILE)


def save_intents(directory: Path, rows: list[Obj]) -> None:
    save_rows(directory, INTENT_FILE, rows)


def drop_intent(directory: Path, row: Obj) -> None:
    rows = intents(directory)
    if row in rows:
        rows.remove(row)
        save_intents(directory, rows)


def settled(directory: Path) -> list[Obj]:
    """Each comment that is on its card while the step that posted it did not end well."""
    return read_rows(directory, SETTLED_FILE)


def save_settled(directory: Path, rows: list[Obj]) -> None:
    save_rows(directory, SETTLED_FILE, rows)


def keep_posted(directory: Path, row: Obj, action_id: str) -> None:
    """The record comes before the log: a stop between the two leaves the comment to be found again."""
    rows = [kept for kept in settled(directory) if text(kept.get("id")) != action_id]
    save_settled(directory, [*rows, {**row, "id": action_id}])
    log_posted(directory, action_id, text(row.get("read")))


def note_refusal(directory: Path, cause: str) -> bool:
    """Whether this cause is new since the last request that went through."""
    marker = directory / "refused"
    told = marker.read_text().splitlines() if marker.exists() else []
    if cause in told:
        return False
    write_atomic(marker, "\n".join([*told, cause]))
    return True


def clear_refusal(directory: Path) -> None:
    (directory / "refused").unlink(missing_ok=True)


@contextmanager
def lease_lock(directory: Path) -> Generator[None]:
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / "lease.lock").open("a") as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(handle, fcntl.LOCK_UN)


def lease_holder(directory: Path) -> tuple[str, datetime] | None:
    try:
        held = obj(json.loads((directory / "lease").read_text()))
        return text(held["runId"]), parse_time(text(held["startedAt"]))
    except (OSError, ValueError, KeyError):
        return None


def live_lease(directory: Path, every_minutes: float) -> str:
    held = lease_holder(directory)
    if held is None or utc_now() - held[1] >= timedelta(minutes=2 * every_minutes):
        return ""
    return held[0]


def lease_is_live(directory: Path, every_minutes: float) -> bool:
    return bool(live_lease(directory, every_minutes))


def take_lease(directory: Path, every_minutes: float) -> str | None:
    with lease_lock(directory):
        now = utc_now()
        if lease_is_live(directory, every_minutes):
            return None
        run_id = uuid.uuid4().hex
        lease = {"runId": run_id, "startedAt": stamp(now)}
        write_atomic(directory / "lease", json.dumps(lease))
        return run_id


def end_lease(directory: Path, run_id: str) -> bool:
    with lease_lock(directory):
        held = lease_holder(directory)
        if held is None or held[0] != run_id:
            return False
        (directory / "lease").unlink(missing_ok=True)
        return True
