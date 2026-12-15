import json
import os
import re
import subprocess
import time
import uuid
from dataclasses import dataclass
from pathlib import Path

from .api import Secrets, TrelloError
from .secrets import Place, git
from .shapes import Obj, obj, stamp, text
from .state import MEMORY_FILES, lease_is_live, lease_lock, utc_now, write_atomic

REF = "refs/trello-coordinator/claim"
MACHINE_FILE = "machine"
RECORD_FILE = "claim-record"
HOLDER_FILE = "holder"
OPEN_CLAIM_WAITS = (0.25, 0.5, 1.0)
SECONDS = 60
NO_PROMPT = {"GIT_TERMINAL_PROMPT": "0"}
IDENTITY = {
    "GIT_AUTHOR_NAME": "trello-coordinator",
    "GIT_AUTHOR_EMAIL": "trello-coordinator@invalid",
    "GIT_COMMITTER_NAME": "trello-coordinator",
    "GIT_COMMITTER_EMAIL": "trello-coordinator@invalid",
}
GITHUB = re.compile(r"https://github\.com/([^/\s]+/[^/\s]+?)(?:\.git)?/?")
NOT_HELD = (
    "This machine does not hold the coordinator claim; "
    "the user must order takeover here to move it"
)


@dataclass(frozen=True)
class Record:
    sha: str
    since: str


def load_record(state: Path) -> Record | None:
    try:
        saved = obj(json.loads((state / RECORD_FILE).read_text()))
    except (OSError, ValueError):
        return None
    sha = text(saved.get("sha"))
    return Record(sha, text(saved.get("since"))) if sha else None


def write_record(state: Path, record: Record) -> None:
    saved = {"sha": record.sha, "since": record.since}
    write_atomic(state / RECORD_FILE, json.dumps(saved))


def machine_id(state: Path) -> str:
    path = state / MACHINE_FILE
    with lease_lock(state):
        try:
            found = path.read_text().strip()
        except OSError:
            found = ""
        if not found:
            found = uuid.uuid4().hex
            write_atomic(path, found)
        return found


def memory_files(state: Path) -> list[Path]:
    return [
        path
        for name in MEMORY_FILES
        if (path := state / name).is_file() and not path.is_symlink()
    ]


def refuse_keys(files: list[Path], secrets: Secrets) -> None:
    values = [value for value in (secrets.key, secrets.token) if value]
    for path in files:
        content = path.read_text(errors="replace")
        if any(value in content for value in values):
            raise TrelloError(f"{path.name} holds a key or token; no memory was sent")


def network(place: Place, *arguments: str) -> subprocess.CompletedProcess[str]:
    return git(place.main, *arguments, timeout=SECONDS, env=NO_PROMPT)


def plumbing(
    place: Place,
    *arguments: str,
    stdin: str | None = None,
    env: dict[str, str] | None = None,
) -> str:
    done = git(place.main, *arguments, stdin=stdin, env=env)
    if done.returncode:
        reason = done.stderr.strip()
        raise TrelloError(f"git could not build or read the claim commit: {reason}")
    return done.stdout


def is_private(place: Place) -> bool:
    urls = git(place.main, "remote", "get-url", "--push", "--all", "origin").stdout
    url = urls.strip()
    found = GITHUB.fullmatch(url)
    if not found:
        return False
    repository = f"github.com/{found.group(1)}"
    command = ["gh", "repo", "view", repository, "--json", "visibility"]
    try:
        answer = subprocess.run(
            [*command, "-q", ".visibility"],
            cwd=place.main,
            capture_output=True,
            text=True,
            check=False,
            timeout=SECONDS,
            env={**os.environ, "GH_PROMPT_DISABLED": "1"},
        )
    except (OSError, subprocess.TimeoutExpired):
        return False
    return answer.returncode == 0 and answer.stdout.strip() == "PRIVATE"


def remote_sha(place: Place) -> str:
    found = network(place, "ls-remote", "origin", REF)
    if found.returncode:
        raise TrelloError(f"origin could not be reached: {found.stderr.strip()}")
    words = found.stdout.split()
    return words[0] if words else ""


def fetch_commit(place: Place, sha: str) -> None:
    def present() -> bool:
        return git(place.main, "cat-file", "-e", f"{sha}^{{commit}}").returncode == 0

    if present():
        return
    fetched = network(place, "fetch", "--no-tags", "origin", REF)
    if not present():
        reason = f": {fetched.stderr.strip()}" if fetched.returncode else ""
        raise TrelloError(
            f"The claim could not be read from origin; run it again{reason}"
        )


def holder_of(place: Place, sha: str) -> Obj:
    fetch_commit(place, sha)
    shown = git(place.main, "cat-file", "blob", f"{sha}:{HOLDER_FILE}")
    try:
        return obj(json.loads(shown.stdout))
    except ValueError:
        return {}


def shared_memory(place: Place) -> list[Path]:
    return memory_files(place.state) if is_private(place) else []


def build_tree(
    place: Place, secrets: Secrets, me: str, since: str, memory: list[Path]
) -> str:
    refuse_keys(memory, secrets)
    holder = json.dumps({"machine": me, "since": since})
    rows = [
        (HOLDER_FILE, plumbing(place, "hash-object", "-w", "--stdin", stdin=holder))
    ]
    for path in memory:
        stored = plumbing(place, "hash-object", "-w", "--no-filters", "--", str(path))
        rows.append((path.name, stored))
    listing = "".join(f"100644 blob {sha.strip()}\t{name}\n" for name, sha in rows)
    return plumbing(place, "mktree", stdin=listing).strip()


def push(place: Place, sha: str, expected: str) -> str | None:
    lease = f"--force-with-lease={REF}:{expected}"
    done = network(place, "push", "--no-verify", lease, "origin", f"{sha}:{REF}")
    return done.stderr.strip() if done.returncode else None


def publish(place: Place, tree: str, since: str, expected: str) -> str | None:
    message = f"Coordinator claim since {since}"
    options = ("-c", "commit.gpgsign=false", "commit-tree", tree, "-m", message)
    sha = plumbing(place, *options, env=IDENTITY).strip()
    if (refusal := push(place, sha, expected)) is not None:
        return refusal
    write_record(place.state, Record(sha, since))
    return None


def rejected(place: Place, expected: str, refusal: str) -> TrelloError:
    if remote_sha(place) == expected:
        return TrelloError(f"origin refused the claim push: {refusal}")
    return TrelloError("Another machine holds the coordinator claim now")


def take(place: Place, secrets: Secrets, expected: str) -> str | None:
    since = stamp(utc_now())
    memory = shared_memory(place)
    tree = build_tree(place, secrets, machine_id(place.state), since, memory)
    return publish(place, tree, since, expected)


def hold(place: Place, secrets: Secrets) -> Obj | None:
    remote = remote_sha(place)
    record = load_record(place.state)
    if remote and record and record.sha == remote:
        return None
    refusal: str | None = None
    for wait in OPEN_CLAIM_WAITS:
        if remote:
            break
        if (refusal := take(place, secrets, "")) is None:
            return None
        # A push that lost the ref lock fails before the winner's ref shows.
        time.sleep(wait)
        remote = remote_sha(place)
    if not remote:
        raise TrelloError(f"The coordinator claim could not be taken: {refusal}")
    holder = holder_of(place, remote)
    since = text(holder.get("since"))
    if text(holder.get("machine")) == machine_id(place.state):
        write_record(place.state, Record(remote, since))
        return None
    return {"skipped": True, "heldElsewhere": True, "heldSince": since}


def require(place: Place) -> None:
    record = load_record(place.state)
    if record is None or remote_sha(place) != record.sha:
        raise TrelloError(NOT_HELD)


def save(place: Place, secrets: Secrets) -> None:
    record = load_record(place.state)
    memory: list[Path] = shared_memory(place) if record else []
    if record is None or not memory:
        return
    tree = build_tree(place, secrets, machine_id(place.state), record.since, memory)
    saved = git(place.main, "rev-parse", "--verify", "-q", f"{record.sha}^{{tree}}")
    if saved.stdout.strip() == tree:
        return
    if (refusal := publish(place, tree, record.since, record.sha)) is not None:
        raise rejected(place, record.sha, refusal)


def restore(place: Place, sha: str) -> bool:
    rows = [
        row.partition("\t") for row in plumbing(place, "ls-tree", "-z", sha).split("\0")
    ]
    kept = {
        name: meta.split()[2]
        for meta, _, name in rows
        if name in MEMORY_FILES and meta.split()[1] == "blob"
    }
    if not kept:
        return False
    for old in memory_files(place.state):
        old.unlink()
    for name, blob in kept.items():
        write_atomic(place.state / name, plumbing(place, "cat-file", "blob", blob))
    return True


def takeover(place: Place, secrets: Secrets, every_minutes: float) -> Obj:
    me = machine_id(place.state)
    with lease_lock(place.state):
        if lease_is_live(place.state, every_minutes):
            raise TrelloError("A run is going on this machine; take over after it ends")
        remote = remote_sha(place)
        previous = saved = ""
        restored = False
        if remote:
            previous = text(holder_of(place, remote).get("since"))
            saved = plumbing(place, "log", "-1", "--format=%cI", remote).strip()
            restored = restore(place, remote)
        since = stamp(utc_now())
        tree = build_tree(place, secrets, me, since, shared_memory(place))
        if (refusal := publish(place, tree, since, remote)) is not None:
            raise rejected(place, remote, refusal)
    return {
        "tookOver": True,
        "previousSince": previous,
        "previousSaved": saved,
        "memoryRestored": restored,
    }
