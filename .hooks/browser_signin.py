import argparse
import json
import os
import sys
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
from gate_config import parse_config

LOGIN_FORM = """[...document.querySelectorAll('input[type="password"]')]
  .some((input) => input.checkVisibility())"""
SIGNIN_INCOMPLETE = (
    "the sign-in did not complete; check the credentials or let the page finish"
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


def login_place(url: str) -> str:
    parts = urlsplit(url)
    return f"{parts.scheme}://{parts.netloc.rsplit('@', 1)[-1]}{parts.path.rstrip('/')}"


def landing_page(step: Callable[..., str], login_url: str) -> str:
    from browser_indexed_db import safe_step
    from ui_load_frames import settled_after_moves

    login = json.dumps(login_place(login_url))
    ready = (
        f"location.origin + location.pathname.replace(/\\/+$/, '') !== {login}"
        f" || !({LOGIN_FORM})"
    )
    safe_step(step, SIGNIN_INCOMPLETE, "wait", "--fn", ready, "--timeout", "6000")
    try:
        status, _, landed, _ = settled_after_moves(step)
        parts = urlsplit(landed)
        if status >= 400 or parts.scheme not in ("http", "https") or not parts.hostname:
            raise ValueError(SIGNIN_INCOMPLETE)
        if login_place(landed) == login_place(login_url) and json.loads(
            step("eval", LOGIN_FORM)
        ):
            raise ValueError(SIGNIN_INCOMPLETE)
        return parts._replace(
            netloc=parts.netloc.rsplit("@", 1)[-1], query="", fragment=""
        ).geturl()
    except (ValueError, TypeError):
        raise ValueError(SIGNIN_INCOMPLETE) from None


def check_saved(
    step: Callable[..., str], state: Path, landing: str, login_url: str
) -> None:
    from browser_indexed_db import check_restored, safe_step, start_with_state
    from ui_load_frames import settled_after_moves

    problem = "the browser could not reopen the page to check the saved sign-in"

    def verify_step(*arguments: str, text: str | None = None) -> str:
        return safe_step(step, problem, *arguments, text=text)

    start_with_state(verify_step, str(state), "open", landing)
    try:
        step("wait", "--load", "load")
        status, _, where, _ = settled_after_moves(step)
    except (ValueError, TypeError):
        raise ValueError(problem) from None
    if login_place(where) == login_place(login_url):
        if login_place(landing) == login_place(login_url):
            print(
                "browser: the saved sign-in check cannot tell whether the app signed in at its login URL",
                file=sys.stderr,
            )
            return
        raise ValueError(
            "the saved state can hold cookies, localStorage, sessionStorage and supported IndexedDB; "
            "this app keeps its sign-in in a place that could not be saved"
        )
    if status >= 400:
        raise ValueError(f"{problem}; the page answered HTTP {status}")
    check_restored(step, str(state), where)


def save_page_state(step: Callable[..., str], pending: Path, landing: str) -> None:
    from browser_indexed_db import COPY_KEY, dump_indexed_db, safe_step

    copy = dump_indexed_db(step)
    parts = urlsplit(landing)
    if copy["origin"] != f"{parts.scheme}://{parts.netloc}":
        raise ValueError("the page moved before the browser could save its IndexedDB")
    safe_step(
        step, "the browser could not save the sign-in state", "state", "save", str(pending)
    )
    pending.chmod(0o600)
    if copy["databases"]:
        saved = json.loads(pending.read_text())
        saved[COPY_KEY] = copy
        pending.write_text(json.dumps(saved) + "\n")


def signin(root: Path, argv: list[str]) -> int:
    from browser_indexed_db import safe_step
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
                SIGNIN_INCOMPLETE,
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
            safe_step(step, SIGNIN_INCOMPLETE, "auth", "login", login)
            landing = landing_page(step, role["url"])
            save_page_state(step, pending, landing)
        finally:
            run_tool(tool, folder, args.session, "auth", "delete", login)
            closed = run_tool(tool, folder, args.session, "close")
        if closed.returncode:
            raise ValueError(
                "the browser could not close the sign-in session to check its saved state"
            )
        try:
            check_saved(step, pending, landing, role["url"])
        finally:
            run_tool(tool, folder, args.session, "close")
        pending.replace(state)
    print(state)
    return 0
