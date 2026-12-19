import json
import subprocess
import uuid
from collections.abc import Callable
from pathlib import Path
from typing import TypedDict, cast
from urllib.parse import urlsplit

COPY_KEY = "hardEngIndexedDB"
TRANSPORT_BYTES = 1_000_000
RESTORE_FAILED = "the browser could not restore saved IndexedDB before opening the page"
REQUEST_JS = """const request = (operation) => new Promise((resolve, reject) => {
  operation.onsuccess = () => resolve(operation.result);
  operation.onerror = () => reject(operation.error);
});"""
DUMP_JS = """(async () => {
REQUEST_JS
const jsonValue = (value, seen) => {
  if (value === null || typeof value === "string" || typeof value === "boolean") return true;
  if (typeof value === "number") return Number.isFinite(value) && !Object.is(value, -0);
  if (typeof value !== "object" || seen.has(value)) return false;
  seen.add(value);
  const keys = Object.keys(value);
  if (Array.isArray(value)) {
    if (keys.length !== value.length || keys.some((key, i) => key !== String(i))) return false;
  } else if (Object.getPrototypeOf(value) !== Object.prototype) return false;
  return keys.every((key) => jsonValue(value[key], seen));
};
const nextKey = (db, name) => new Promise((resolve, reject) => {
  const transaction = db.transaction(name, "readwrite");
  const added = transaction.objectStore(name).add({});
  added.onsuccess = () => {
    const next = added.result;
    transaction.onabort = () => resolve(next);
    transaction.abort();
  };
  added.onerror = () => reject(added.error);
});
const readStore = async (db, name) => {
  const store = db.transaction(name).objectStore(name);
  const { keyPath, autoIncrement } = store;
  const indexes = Array.from(store.indexNames, (indexName) => {
    const { name, keyPath, unique, multiEntry } = store.index(indexName);
    return { name, keyPath, unique, multiEntry };
  });
  const [keys, values] = await Promise.all([request(store.getAllKeys()), request(store.getAll())]);
  const rows = keys.map((key, index) => [key, values[index]]);
  if (!rows.every((row) => jsonValue(row, new WeakSet()))) throw new Error();
  return { name, keyPath, autoIncrement, next: autoIncrement ? await nextKey(db, name) : null, indexes, rows };
};
const databases = [];
const encoder = new TextEncoder();
let bytes = encoder.encode(location.origin).length;
for (const { name, version } of await indexedDB.databases()) {
  bytes += encoder.encode(JSON.stringify({ name, version, stores: [] })).length;
  if (bytes > SIZE_LIMIT) return JSON.stringify({ tooLarge: [name] });
  let db;
  try {
    db = await request(indexedDB.open(name, version));
    const stores = [];
    for (const storeName of db.objectStoreNames) {
      try {
        const store = await readStore(db, storeName);
        bytes += encoder.encode(JSON.stringify(store)).length;
        if (bytes > SIZE_LIMIT) return JSON.stringify({ tooLarge: [name, storeName] });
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
if ((await indexedDB.databases()).length) return false;
const saved = JSON.parse(SAVED);
const putRows = (store, keyPath, next, rows) => {
  if (next > 1) {
    const prior = next - 1;
    if (keyPath === null) store.add({}, prior);
    else store.add(keyPath.split(".").reduceRight((value, field) => ({[field]: value}), prior));
    store.delete(prior);
  }
  for (const [key, value] of rows) {
    if (keyPath === null) store.add(value, key);
    else store.add(value);
  }
};
const results = await Promise.all(saved.databases.map(({ name, version, stores }) => {
  let place = [name];
  const opening = indexedDB.open(name, version);
  opening.onupgradeneeded = () => {
    for (const { name: storeName, keyPath, autoIncrement, next, indexes, rows } of stores) {
      place = [name, storeName];
      const store = opening.result.createObjectStore(storeName, { keyPath, autoIncrement });
      for (const index of indexes) store.createIndex(index.name, index.keyPath, index);
      putRows(store, keyPath, next, rows);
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
for (const [name, stores] of wanted) {
  if (!present.has(name)) return JSON.stringify([name]);
  if (!stores.length) continue;
  const opening = indexedDB.open(name);
  opening.onupgradeneeded = () => opening.transaction.abort();
  let db;
  try {
    db = await request(opening);
    const transaction = db.transaction(stores);
    const counts = await Promise.all(stores.map((store) => request(transaction.objectStore(store).count())));
    const empty = counts.indexOf(0);
    if (empty !== -1) return JSON.stringify([name, stores[empty]]);
  } catch {
    return JSON.stringify([name, stores.find((store) => !db?.objectStoreNames.contains(store)) || stores[0]]);
  } finally {
    db?.close();
  }
}
return JSON.stringify(true);
})(ORIGIN, WANTED)""".replace("REQUEST_JS", REQUEST_JS)


class Store(TypedDict):
    name: str
    rows: list[object]


class Database(TypedDict):
    name: str
    stores: list[Store]


class IndexedDB(TypedDict):
    origin: str
    databases: list[Database]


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
    problem = "the browser could not read IndexedDB for the signed-in origin"
    copy = _reply(step, DUMP_JS, problem)
    if not isinstance(copy, dict):
        raise ValueError(problem)
    if "error" in copy:
        raise ValueError(
            f"IndexedDB {_place(copy['error'])} could not be saved faithfully"
        )
    if "tooLarge" in copy:
        raise ValueError(
            f"IndexedDB {_place(copy['tooLarge'])} exceeds the "
            f"{TRANSPORT_BYTES}-byte browser transfer limit"
        )
    return cast(IndexedDB, copy)


def saved_indexed_db(state: str | Path) -> IndexedDB | None:
    try:
        saved = json.loads(Path(state).read_text())
    except (ValueError, OSError):
        return None
    if not isinstance(saved, dict) or COPY_KEY not in saved:
        return None
    copy = saved[COPY_KEY]
    try:
        origin = urlsplit(copy["origin"])
        if (
            origin.scheme not in ("http", "https")
            or not origin.hostname
            or origin.username is not None
            or origin.path
            or origin.query
            or origin.fragment
            or not copy["databases"]
        ):
            raise ValueError
    except (KeyError, TypeError, ValueError):
        raise ValueError(f"{RESTORE_FAILED}: the saved copy is invalid") from None
    return copy


def restore_indexed_db(step: Callable[..., str], state: str, copy: IndexedDB) -> None:
    marker = uuid.uuid4().hex
    origin = copy["origin"]
    route = f"{origin}/.hard-eng-state-{uuid.uuid4().hex}"
    safe_step(
        step,
        RESTORE_FAILED,
        "--state",
        state,
        "network",
        "route",
        route,
        "--body",
        marker,
    )
    safe_step(step, RESTORE_FAILED, "open", route)
    script = (
        RESTORE_JS.replace("ORIGIN", json.dumps(origin))
        .replace("MARKER", json.dumps(marker))
        .replace("SAVED", json.dumps(json.dumps(copy)))
    )
    result = _reply(step, script, RESTORE_FAILED)
    if result is not True:
        place = f": IndexedDB {_place(result)}" if isinstance(result, list) else ""
        raise ValueError(RESTORE_FAILED + place)
    safe_step(step, RESTORE_FAILED, "network", "unroute", route)


def start_with_state(
    step: Callable[..., str], state: str | None, *command: str, close: bool = False
) -> None:
    copy = saved_indexed_db(state) if state else None
    if close or copy is not None:
        step("close")
    if state and copy is not None:
        restore_indexed_db(step, state, copy)
    elif state:
        command = ("--state", state, *command)
    step(*command)


def prepare_plain_state(
    step: Callable[..., str], folder: Path, arguments: list[str], reused: bool
) -> list[str]:
    from browser_notes import _session_command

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
        except ValueError:
            try:
                step("close")
            except ValueError:
                pass
            raise
        return remaining
    return arguments


def check_restored(step: Callable[..., str], state: str | None, landed: str) -> None:
    if not state or (copy := saved_indexed_db(state)) is None:
        return
    parts = urlsplit(landed)
    origin = f"{parts.scheme}://{parts.netloc}"
    if copy["origin"] != origin:
        return
    expected = [
        [db["name"], [store["name"] for store in db["stores"] if store["rows"]]]
        for db in copy["databases"]
    ]
    problem = "the saved IndexedDB could not be verified after the page opened; no image was kept"
    result = _reply(
        step,
        CHECK_JS.replace("ORIGIN", json.dumps(origin)).replace(
            "WANTED", json.dumps(expected)
        ),
        problem,
    )
    if result is not True:
        place = (
            f": IndexedDB {_place(result)} is missing or empty"
            if isinstance(result, list)
            else ""
        )
        raise ValueError(problem + place)
