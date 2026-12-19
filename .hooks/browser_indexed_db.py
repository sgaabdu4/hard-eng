import json
import subprocess
import uuid
from collections.abc import Callable
from contextlib import ExitStack
from dataclasses import dataclass, field
from ipaddress import ip_address
from pathlib import Path
from typing import TypedDict, cast
from urllib.parse import urlsplit

COPY_KEY = "hardEngIndexedDB"
PLACEHOLDER = "/.hard-eng-state-"
TRANSPORT_BYTES = 1_000_000
RESTORE_FAILED = "the browser could not restore saved IndexedDB before opening the page"
REQUEST_JS = """const request = (operation) => new Promise((resolve, reject) => {
  operation.onsuccess = () => resolve(operation.result);
  operation.onerror = () => reject(operation.error);
});"""
DUMP_JS = """(async () => {
REQUEST_JS
const valueKind = (value, seen) => {
  if (value === null || typeof value === "string" || typeof value === "boolean") return "";
  if (typeof value === "number") {
    return Number.isFinite(value) && !Object.is(value, -0) ? "" : "a non-finite number or negative zero";
  }
  if (typeof value !== "object") return "a non-JSON primitive";
  if (seen.has(value)) return "a shared or cyclic reference";
  seen.add(value);
  const keys = Object.keys(value);
  if (Array.isArray(value)) {
    if (keys.length !== value.length || keys.some((key, i) => key !== String(i))) return "a non-JSON array";
  } else if (Object.getPrototypeOf(value) !== Object.prototype) {
    if (value instanceof Blob) return "a Blob";
    if (value instanceof Date) return "a Date";
    if (ArrayBuffer.isView(value) || value instanceof ArrayBuffer) return "binary data";
    return "a non-JSON object";
  }
  for (const key of keys) {
    const kind = valueKind(value[key], seen);
    if (kind) return kind;
  }
  return "";
};
const readStore = (db, name, preceding) => {
  const store = db.transaction(name).objectStore(name);
  const { keyPath, autoIncrement } = store;
  const indexes = Array.from(store.indexNames, (indexName) => {
    const { name, keyPath, unique, multiEntry } = store.index(indexName);
    return { name, keyPath, unique, multiEntry };
  });
  const saved = { name, keyPath, autoIncrement, indexes, rows: [] };
  if (exceedsLimit(saved, preceding)) return null;
  return new Promise((resolve, reject) => {
    const scan = store.openCursor();
    scan.onerror = () => reject(scan.error);
    scan.onsuccess = () => {
      try {
        const cursor = scan.result;
        if (!cursor) return resolve(saved);
        const row = [cursor.key, cursor.value];
        const kind = valueKind(row, new WeakSet());
        if (kind) return resolve({ kind });
        if (exceedsLimit(row, saved.rows.length)) return resolve(null);
        saved.rows.push(row);
        cursor.continue();
      } catch (error) {
        reject(error);
      }
    };
  });
};
const asciiJson = (value) => JSON.stringify(value).replace(/[^\\x20-\\x7e]/g,
  (character) => "\\\\u" + character.charCodeAt(0).toString(16).padStart(4, "0"));
const wireSize = (value) => asciiJson(asciiJson(value)).length;
const databases = [];
let bytes = wireSize({ origin: location.origin, databases }) + asciiJson(location.origin).length + RESTORE_OVERHEAD;
const exceedsLimit = (value, preceding) => {
  bytes += wireSize(value) - 2 + (preceding ? 1 : 0);
  return bytes > SIZE_LIMIT;
};
for (const { name, version } of await indexedDB.databases()) {
  const start = bytes + (databases.length ? 1 : 0);
  const tooLarge = (...place) => JSON.stringify({ tooLarge: place, bytes: bytes - start });
  if (exceedsLimit({ name, version, stores: [] }, databases.length)) return tooLarge(name);
  let db;
  try {
    db = await request(indexedDB.open(name, version));
    const stores = [];
    for (const storeName of db.objectStoreNames) {
      try {
        const store = await readStore(db, storeName, stores.length);
        if (!store) return tooLarge(name, storeName);
        if (store.kind) return JSON.stringify({ error: [name, storeName], kind: store.kind });
        stores.push(store);
      } catch {
        return JSON.stringify({ error: [name, storeName] });
      }
    }
    databases.push({ name, version, stores });
  } catch {
    return JSON.stringify({ error: [name] });
  } finally {
    db?.close();
  }
}
return JSON.stringify({ origin: location.origin, databases });
})()""".replace("REQUEST_JS", REQUEST_JS).replace("SIZE_LIMIT", str(TRANSPORT_BYTES))
RESTORE_JS = """(async (origin, marker) => {
REQUEST_JS
if (location.origin !== origin || document.body?.innerText !== marker) return false;
if ((await indexedDB.databases()).length) return JSON.stringify("already-open");
const saved = JSON.parse(SAVED);
const putRows = (store, keyPath, rows) => {
  for (const [key, value] of rows) {
    if (keyPath === null) store.add(value, key);
    else store.add(value);
  }
};
const results = await Promise.all(saved.databases.map(({ name, version, stores }) => {
  let place = [name];
  const opening = indexedDB.open(name, version);
  opening.onupgradeneeded = () => {
    for (const { name: storeName, keyPath, autoIncrement, indexes, rows } of stores) {
      place = [name, storeName];
      const store = opening.result.createObjectStore(storeName, { keyPath, autoIncrement });
      for (const index of indexes) store.createIndex(index.name, index.keyPath, index);
      putRows(store, keyPath, rows);
    }
  };
  return request(opening).then((db) => { db.close(); return null; }, () => place);
}));
return JSON.stringify(results.find(Boolean) || true);
})(ORIGIN, MARKER)""".replace("REQUEST_JS", REQUEST_JS)
CHECK_JS = """(async (origin, wanted) => {
REQUEST_JS
if (location.origin !== origin) return JSON.stringify(false);
const present = new Set((await indexedDB.databases()).map(({ name }) => name));
const kept = [];
for (const [name, stores] of wanted) {
  if (!present.has(name) || !stores.length) continue;
  const opening = indexedDB.open(name);
  opening.onupgradeneeded = () => opening.transaction.abort();
  let db;
  try {
    db = await request(opening);
    const found = stores.filter((store) => db.objectStoreNames.contains(store));
    if (!found.length) continue;
    const transaction = db.transaction(found);
    const counts = await Promise.all(found.map((store) => request(transaction.objectStore(store).count())));
    found.forEach((store, i) => { if (counts[i]) kept.push([name, store]); });
  } catch {
    return JSON.stringify({ error: [name] });
  } finally {
    db?.close();
  }
}
return JSON.stringify(kept);
})(ORIGIN, WANTED)""".replace("REQUEST_JS", REQUEST_JS)


class Store(TypedDict):
    name: str


class Database(TypedDict):
    name: str
    stores: list[Store]


@dataclass(frozen=True)
class IndexedDB:
    origin: str
    databases: list[Database]
    kept: list[list[str]] = field(default_factory=list)

    def payload(self) -> dict[str, object]:
        return {"origin": self.origin, "databases": self.databases}


class CopyRefused(ValueError):
    pass


def login_place(url: str) -> str:
    parts = urlsplit(url)
    return f"{parts.scheme}://{parts.netloc.rsplit('@', 1)[-1]}{parts.path.rstrip('/')}"


def safe_step(
    step: Callable[..., str], problem: str, *arguments: str, text: str | None = None
) -> str:
    try:
        return step(*arguments, text=text)
    except (OSError, ValueError, TypeError, subprocess.SubprocessError):
        raise ValueError(problem) from None


def _reply(step: Callable[..., str], script: str, problem: str) -> object:
    try:
        return json.loads(
            json.loads(safe_step(step, problem, "eval", "--stdin", text=script))
        )
    except (TypeError, ValueError):
        raise ValueError(problem) from None


def _place(names: list[str]) -> str:
    database, *stores = names
    place = f"database {json.dumps(database)}"
    return f"{place}, store {json.dumps(stores[0])}" if stores else place


def dump_indexed_db(step: Callable[..., str]) -> IndexedDB:
    parse_error = "IndexedDB because the browser reply could not be parsed"
    script = DUMP_JS.replace("RESTORE_OVERHEAD", str(len(RESTORE_JS) + 128))
    try:
        output = step("eval", "--stdin", text=script)
    except (TimeoutError, subprocess.TimeoutExpired):
        raise CopyRefused("IndexedDB due to a browser timeout") from None
    except (OSError, ValueError, TypeError, subprocess.SubprocessError):
        raise CopyRefused("IndexedDB due to a browser eval error") from None
    try:
        copy = json.loads(json.loads(output))
    except (TypeError, ValueError, RecursionError):
        raise CopyRefused(parse_error) from None
    if not isinstance(copy, dict):
        raise CopyRefused(parse_error)
    if "error" in copy:
        kind = copy.get("kind")
        reason = f" contains {kind} and" if isinstance(kind, str) else ""
        raise CopyRefused(
            f"IndexedDB {_place(copy['error'])}{reason} could not be saved faithfully"
        )
    if "tooLarge" in copy:
        raise CopyRefused(
            f"IndexedDB {_place(copy['tooLarge'])} needs at least {copy['bytes']} bytes. "
            f"The full copy exceeds the {TRANSPORT_BYTES}-byte browser transfer limit"
        )
    if not isinstance(copy.get("origin"), str) or not isinstance(
        copy.get("databases"), list
    ):
        raise CopyRefused(parse_error)
    return IndexedDB(copy["origin"], copy["databases"])


def _state_json(state: str | Path) -> dict[str, object] | None:
    try:
        saved = json.loads(Path(state).read_text())
    except (ValueError, OSError):
        return None
    return saved if isinstance(saved, dict) else None


def _valid_origin(address: str) -> bool:
    parts = urlsplit(address)
    return (
        parts.scheme in ("http", "https")
        and bool(parts.hostname)
        and parts.username is None
        and not parts.path
        and not parts.query
        and not parts.fragment
    )


def saved_indexed_db(state: str | Path) -> IndexedDB | None:
    saved = _state_json(state)
    if saved is None or COPY_KEY not in saved:
        return None
    copy = cast(dict[str, object], saved[COPY_KEY])
    try:
        origin = cast(str, copy["origin"])
        databases = cast(list[Database], copy["databases"])
        kept = cast(list[list[str]], copy["kept"])
        if not _valid_origin(origin) or not databases or not kept:
            raise ValueError
    except (KeyError, TypeError, ValueError):
        raise ValueError(
            f"{RESTORE_FAILED}: the saved copy is invalid. {_retry(str(state))}"
        ) from None
    return IndexedDB(origin, databases, kept)


def _retry(state: str) -> str:
    from browser import ROLE_NAME

    role = Path(state).stem
    name = role if ROLE_NAME.fullmatch(role) else "<role>"
    return (
        f"Run `browser signin {name} --session <new-name>` again, then capture again."
    )


def _entries(saved: dict[str, object], key: str) -> list[dict[str, object]]:
    entries = saved.get(key)
    return (
        [entry for entry in entries if isinstance(entry, dict)]
        if isinstance(entries, list)
        else []
    )


def _state_origins(saved: dict[str, object]) -> set[str]:
    return {
        entry["origin"]
        for entry in _entries(saved, "origins")
        if isinstance(entry.get("origin"), str)
    }


def _load_behind_routes(
    step: Callable[..., str],
    state: str,
    origin: str,
    marker: str,
    problem: str,
    routes: ExitStack,
) -> None:
    saved = _state_json(state)
    if saved is None:
        raise ValueError(problem)
    for address in sorted(_state_origins(saved) | {origin}):
        if not _valid_origin(address):
            raise ValueError(problem)
        route = address + "/**"
        routes.callback(safe_step, step, problem, "network", "unroute", route)
        safe_step(step, problem, "network", "route", route, "--body", marker)
    try:
        response = json.loads(
            safe_step(step, problem, "--json", "state", "load", state)
        )
        if not response["success"] or response["data"].get("skippedOrigins"):
            raise ValueError(problem)
    except (ValueError, KeyError, TypeError, AttributeError):
        raise ValueError(problem) from None


def restore_indexed_db(
    step: Callable[..., str],
    state: str,
    copy: IndexedDB,
    *,
    recovery: str | None = None,
) -> None:
    marker = uuid.uuid4().hex
    origin = copy.origin
    route = f"{origin}{PLACEHOLDER}{uuid.uuid4().hex}"
    recovery = recovery if recovery is not None else _retry(state)
    problem = f"{RESTORE_FAILED}. {recovery}"
    script = (
        RESTORE_JS.replace("ORIGIN", json.dumps(origin))
        .replace("MARKER", json.dumps(marker))
        .replace("SAVED", json.dumps(json.dumps(copy.payload(), separators=(",", ":"))))
    )
    if len(script.encode()) > TRANSPORT_BYTES:
        raise ValueError(problem)
    with ExitStack() as routes:
        _load_behind_routes(step, state, origin, marker, problem, routes)
        safe_step(step, problem, "open", route)
        result = _reply(step, script, problem)
    if result == "already-open":
        raise ValueError(
            f"{RESTORE_FAILED}: a start script or the page opened a database first. "
            f"Check the session's start scripts. {recovery}"
        )
    if result is not True:
        place = f": IndexedDB {_place(result)}" if isinstance(result, list) else ""
        raise ValueError(f"{RESTORE_FAILED}{place}. {recovery}")


def start_with_state(
    step: Callable[..., str], state: str | None, *command: str, close: bool = False
) -> bool:
    copy = saved_indexed_db(state) if state else None
    if close or copy is not None:
        step("close")
    if state and copy is not None:
        restore_indexed_db(step, state, copy)
    elif state:
        command = ("--state", state, *command)
    step(*command)
    return copy is not None


def prepare_plain_state(
    step: Callable[..., str], folder: Path, arguments: list[str], reused: bool
) -> list[str]:
    from browser_notes import _session_command, saved_state_note

    for index, argument in enumerate(arguments):
        if argument == "--":
            break
        option, inline, value = argument.partition("=")
        if option != "--state":
            continue
        end = index + (1 if inline else 2)
        if not inline:
            if end > len(arguments):
                return arguments
            value = arguments[index + 1]
        path = folder / value
        copy = saved_indexed_db(path)
        if copy is None:
            return arguments
        remaining = [*arguments[:index], *arguments[end:]]
        parsed = _session_command(remaining)
        replacing = any(
            word.partition("=")[0]
            in ("--relaunch", "--profile", "--cdp", "--auto-connect")
            for word in remaining
        )
        if reused or replacing or not parsed or parsed[1][:2] != ["set", "viewport"]:
            raise ValueError(
                "saved IndexedDB needs a fresh session: pass --state on its first "
                "`set viewport WIDTH HEIGHT` step, then open the page without --state"
            )
        try:
            restore_indexed_db(step, str(path), copy)
            saved_state_note(folder, parsed[0]).write_text(str(path))
        except BaseException:
            try:
                step("close")
            except ValueError:
                pass
            raise
        return remaining
    return arguments


def _host_group(host: str) -> str:
    host = host.strip(".").lower()
    try:
        return str(ip_address(host))
    except ValueError:
        return ".".join(host.rsplit(".", 2)[-2:])


def _check_origin(state: str, origin: str, host: str, copy: IndexedDB | None) -> None:
    saved = _state_json(state)
    if saved is None:
        return
    origins = _state_origins(saved)
    if copy is not None:
        origins.add(copy.origin)
    domains = {
        entry["domain"].lower()
        for entry in _entries(saved, "cookies")
        if isinstance(entry.get("domain"), str)
    }
    hosts = domains | {urlsplit(address).hostname or "" for address in origins}
    group = _host_group(host)
    if any(_host_group(domain) == group for domain in hosts):
        return
    addresses = ", ".join(
        sorted(
            {
                f"{parts.scheme}://{parts.hostname}"
                + (f":{parts.port}" if parts.port else "")
                for address in origins
                if (parts := urlsplit(address)).hostname
            }
            | {urlsplit(f"//{domain.lstrip('.')}").hostname or "" for domain in domains}
        )
    )
    raise ValueError(
        f"the page opened on {origin}, but the state was saved for {addresses or 'no origin'}. "
        "Use the same host in the role URL and the capture URL, or capture without --state."
    )


def nonempty_stores(
    step: Callable[..., str],
    origin: str,
    wanted: list[list[str]],
    problem: str,
    recovery: str,
) -> list[list[str]]:
    stores: dict[str, list[str]] = {}
    for database, store in wanted:
        stores.setdefault(database, []).append(store)
    result = _reply(
        step,
        CHECK_JS.replace("ORIGIN", json.dumps(origin)).replace(
            "WANTED", json.dumps(list(stores.items()))
        ),
        f"{problem}. {recovery}",
    )
    if isinstance(result, dict) and "error" in result:
        raise ValueError(f"{problem}: IndexedDB {_place(result['error'])}. {recovery}")
    if not isinstance(result, list):
        raise ValueError(f"{problem}. {recovery}")
    return result


def check_restored(
    step: Callable[..., str],
    state: str | None,
    landed: str,
) -> bool:
    if not state:
        return False
    copy = saved_indexed_db(state)
    parts = urlsplit(landed)
    origin = f"{parts.scheme}://{parts.netloc}"
    _check_origin(state, origin, parts.hostname or "", copy)
    if copy is None:
        return False
    if copy.origin != origin:
        return True
    problem = "the saved IndexedDB could not be verified after the page opened; no image was kept"
    present = nonempty_stores(step, origin, copy.kept, problem, _retry(state))
    remaining = {tuple(pair) for pair in present}
    for pair in copy.kept:
        if tuple(pair) not in remaining:
            raise ValueError(
                f"The app emptied IndexedDB {_place(pair)} that it kept at sign-in. "
                f"The saved sign-in may have ended. {_retry(state)}"
            )
    return True


def check_session_image(tool: str, root: Path, session: str) -> None:
    from browser import output_folder
    from browser_notes import saved_state_note
    from ui_load_frames import settled_after_moves, tool_steps

    note = saved_state_note(output_folder(root), session)
    if not note.is_file():
        return
    state = note.read_text()
    if saved_indexed_db(state) is None:
        raise ValueError(
            f"the session's saved IndexedDB is unavailable. {_retry(state)}"
        )
    step, _, _ = tool_steps(tool, root, session)
    _, _, landed, _ = settled_after_moves(step)
    if urlsplit(landed).path.startswith(PLACEHOLDER):
        raise ValueError(
            "The session is on the restore page. Please open the real page first."
        )
    check_restored(step, state, landed)
