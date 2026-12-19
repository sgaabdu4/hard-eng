import argparse
import json
import os
import subprocess
import sys
import time
import uuid
from collections.abc import Callable
from pathlib import Path
from tempfile import NamedTemporaryFile
from urllib.parse import urlsplit

from browser import (
    browser_roles,
    ensure_tool,
    limit_sessions,
    login_place,
    output_folder,
    require,
    run_tool,
)
from browser_indexed_db import (
    COPY_KEY,
    REQUEST_JS,
    RESTORE_JS,
    TRANSPORT_BYTES,
    IndexedDB,
    _place,
    _reply,
    restore_indexed_db,
    safe_step,
)
from gate_config import parse_config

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
    const counts = await Promise.all(found.map(async (store) => {
      try { return await request(transaction.objectStore(store).count()); }
      catch { return null; }
    }));
    const failed = counts.indexOf(null);
    if (failed !== -1) return JSON.stringify({ error: [name, found[failed]] });
    found.forEach((store, i) => { if (counts[i]) kept.push([name, store]); });
  } catch {
    return JSON.stringify({ error: [name] });
  } finally {
    db?.close();
  }
}
return JSON.stringify(kept);
})(ORIGIN, WANTED)""".replace("REQUEST_JS", REQUEST_JS)
LOGIN_FORM = """[...document.querySelectorAll('input[type="password"]')]
  .some((input) => input.checkVisibility())"""
GAP = (
    "Hard Eng cannot keep this sign-in. Prove the signed-in pages with the project's own browser "
    "tests, report the signed-in captures as not checked, and report this as a Hard Eng gap "
    "with the facts in this message."
)


def environment_value(name: str, env_file: Path | None) -> str:
    if name in os.environ:
        return os.environ[name]
    if env_file is not None and env_file.is_file():
        for line in env_file.read_text().splitlines():
            key, _, value = line.removeprefix("export ").partition("=")
            if key.strip() == name:
                return value.strip().strip("'\"")
    raise ValueError(f"{name} is not set in the environment or the role's env_file")


def landing_page(step: Callable[..., str], login_url: str, incomplete: str) -> str:
    from ui_load_frames import settled_after_moves

    login = login_place(login_url)
    deadline = time.monotonic() + 6
    try:
        while time.monotonic() < deadline:
            status, _, landed, _ = settled_after_moves(step)
            parts = urlsplit(landed)
            if status >= 400:
                incomplete = (
                    f"The landing page answered HTTP {status}. Check the role URL."
                )
                break
            if parts.scheme not in ("http", "https") or not parts.hostname:
                break
            if login_place(landed) != login or not json.loads(step("eval", LOGIN_FORM)):
                return parts._replace(
                    netloc=parts.netloc.rsplit("@", 1)[-1], query="", fragment=""
                ).geturl()
            step("wait", "200")
    except (ValueError, TypeError):
        raise ValueError(incomplete) from None
    raise ValueError(incomplete)


def check_saved(
    step: Callable[..., str],
    state: Path,
    landing: str,
    login_url: str,
    copy: IndexedDB | None,
) -> bool:
    from ui_load_frames import settled_after_moves

    problem = f"the browser could not reopen the page to check the saved sign-in. {GAP}"

    def verify_step(*arguments: str, text: str | None = None) -> str:
        return safe_step(step, problem, *arguments, text=text)

    if copy:
        restore_indexed_db(verify_step, str(state), copy, recovery=GAP)
        verify_step("open", landing)
    else:
        verify_step("--state", str(state), "open", landing)
    try:
        verify_step("wait", "--load", "load")
        status, _, where, _ = settled_after_moves(step)
    except (OSError, ValueError, TypeError, subprocess.SubprocessError):
        raise ValueError(problem) from None
    if status >= 400:
        raise ValueError(
            f"The landing page answered HTTP {status}. Check the role URL. {GAP}"
        )
    at_login = login_place(where) == login_place(login_url)
    if at_login and login_place(landing) != login_place(login_url):
        raise ValueError(
            "the saved state can hold cookies, localStorage, sessionStorage and supported IndexedDB; "
            f"this app keeps its sign-in in a place that could not be saved. {GAP}"
        )
    return not at_login


def filter_stores(step: Callable[..., str], copy: IndexedDB) -> bool:
    wanted = [
        [db["name"], [store["name"] for store in db["stores"]]]
        for db in copy["databases"]
    ]
    script = CHECK_JS.replace("ORIGIN", json.dumps(copy["origin"])).replace(
        "WANTED", json.dumps(wanted)
    )
    problem = "the browser could not check IndexedDB"
    result = _reply(step, script, problem)
    if isinstance(result, dict) and "error" in result:
        raise ValueError(f"{problem}: {_place(result['error'])}")
    if not isinstance(result, list):
        raise ValueError(problem)
    present = {tuple(pair) for pair in result}
    for db in copy["databases"]:
        for store in db["stores"]:
            if (db["name"], store["name"]) not in present:
                store["rows"].clear()
    return bool(present)


class CopyRefused(ValueError):
    pass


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
    return IndexedDB(origin=copy["origin"], databases=copy["databases"])


def save_page_state(
    step: Callable[..., str], pending: Path, landing: str
) -> tuple[IndexedDB | None, str]:
    safe_step(
        step,
        "the browser could not save the sign-in state",
        "state",
        "save",
        str(pending),
    )
    pending.chmod(0o600)
    try:
        copy = dump_indexed_db(step)
    except CopyRefused as error:
        return None, str(error)
    parts = urlsplit(landing)
    if copy["origin"] != f"{parts.scheme}://{parts.netloc}":
        raise ValueError("the page moved before the browser could save its IndexedDB")
    return (copy if copy["databases"] else None), ""


def verify_page_state(
    step: Callable[..., str],
    state: Path,
    landing: str,
    login_url: str,
    copy: IndexedDB | None,
    skipped: str,
) -> None:
    try:
        verified = check_saved(step, state, landing, login_url, copy)
        if copy and not filter_stores(step, copy):
            skipped = "IndexedDB because no IndexedDB store held rows after a test load"
            copy = None
            safe_step(
                step, "the browser could not close the verification session", "close"
            )
            verified = check_saved(step, state, landing, login_url, None)
    except ValueError:
        if skipped:
            raise ValueError(f"{skipped}. {GAP}") from None
        raise
    if copy:
        saved = json.loads(state.read_text())
        saved[COPY_KEY] = copy
        state.write_text(json.dumps(saved) + "\n")
    if skipped:
        if not verified:
            raise ValueError(f"{skipped}. {GAP}")
        print(
            f"browser: skipped {skipped}; the sign-in worked without it",
            file=sys.stderr,
        )
    elif not verified:
        print(
            "browser: the saved sign-in check cannot tell whether the app signed in at its login URL",
            file=sys.stderr,
        )


def signin(root: Path, argv: list[str]) -> int:
    from process_group import exit_when_stopped

    exit_when_stopped()
    parser = argparse.ArgumentParser(prog="hard-eng.py browser signin")
    parser.add_argument("role")
    parser.add_argument("--session", required=True)
    args = parser.parse_args(argv)
    roles = browser_roles(
        parse_config(
            (root / "hard-eng.gates.json").read_text(), require_impact_review=False
        )
    )
    if args.role not in roles:
        raise ValueError(f"browser.roles has no role {args.role}")
    role = roles[args.role]
    folder = output_folder(root)
    state = folder / "state" / f"{args.role}.json"
    state.parent.mkdir(exist_ok=True)
    state.unlink(missing_ok=True)
    env_file = root / role["env_file"] if "env_file" in role else None
    username = environment_value(role["username_env"], env_file)
    password = environment_value(role["password_env"], env_file)
    tool = ensure_tool()
    limit_sessions(tool, folder, args.session)
    login = f"{args.role}-{uuid.uuid4().hex[:12]}"
    incomplete = (
        "the sign-in did not complete within the wait limit. Check the role URL and credential "
        f"names {role['username_env']} and {role['password_env']}, then run "
        f"`browser signin {args.role}` again."
    )

    def step(*arguments: str, text: str | None = None) -> str:
        return require(
            run_tool(tool, folder, args.session, *arguments, text=text), password
        )

    with NamedTemporaryFile(
        dir=state.parent, prefix=".signin-", delete_on_close=False
    ) as temporary:
        pending = Path(temporary.name)
        temporary.close()
        try:
            safe_step(
                step,
                incomplete,
                "auth",
                "save",
                login,
                "--url",
                role["url"],
                "--username",
                username,
                "--password-stdin",
                text=password,
            )
            safe_step(step, incomplete, "auth", "login", login)
            landing = landing_page(step, role["url"], incomplete)
            copy, skipped = save_page_state(step, pending, landing)
        finally:
            run_tool(tool, folder, args.session, "auth", "delete", login)
            closed = run_tool(tool, folder, args.session, "close")
        if closed.returncode:
            raise ValueError(
                "the browser could not close the sign-in session to check its saved state"
            )
        try:
            verify_page_state(step, pending, landing, role["url"], copy, skipped)
        finally:
            run_tool(tool, folder, args.session, "close")
        pending.replace(state)
    print(state)
    return 0
