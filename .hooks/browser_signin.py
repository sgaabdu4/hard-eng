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
    output_folder,
    require,
    run_tool,
)
from browser_indexed_db import COPY_KEY, IndexedDB, login_place, safe_step
from gate_config import parse_config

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
    from browser_indexed_db import nonempty_stores, restore_indexed_db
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
    if copy:
        wanted = [
            [db["name"], store["name"]]
            for db in copy.databases
            for store in db["stores"]
        ]
        copy.kept.extend(
            nonempty_stores(
                step, copy.origin, wanted, "the browser could not check IndexedDB", GAP
            )
        )
    return not at_login


def save_page_state(
    step: Callable[..., str], pending: Path, landing: str
) -> tuple[IndexedDB | None, str]:
    from browser_indexed_db import CopyRefused, dump_indexed_db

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
    if copy.origin != f"{parts.scheme}://{parts.netloc}":
        raise ValueError("the page moved before the browser could save its IndexedDB")
    return (copy if copy.databases else None), ""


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
        if copy and not copy.kept:
            skipped = (
                "IndexedDB: the app emptied every saved IndexedDB store when it loaded, so no copy is kept. "
                "If this app keeps its sign-in in IndexedDB, its captures will be signed out"
            )
            safe_step(
                step, "the browser could not close the verification session", "close"
            )
            verified = check_saved(step, state, landing, login_url, None)
    except ValueError:
        if skipped:
            raise ValueError(f"{skipped}. {GAP}") from None
        raise
    if copy and copy.kept:
        saved = json.loads(state.read_text())
        saved[COPY_KEY] = {**copy.payload(), "kept": copy.kept}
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
