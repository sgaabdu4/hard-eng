import argparse
import os
import uuid
from pathlib import Path

from browser import (
    browser_roles,
    ensure_tool,
    limit_sessions,
    output_folder,
    require,
    run_tool,
)
from gate_config import parse_config


def environment_value(name: str, env_file: Path | None) -> str:
    if name in os.environ:
        return os.environ[name]
    if env_file is not None and env_file.is_file():
        for line in env_file.read_text().splitlines():
            key, _, value = line.removeprefix("export ").partition("=")
            if key.strip() == name:
                return value.strip().strip("'\"")
    raise ValueError(f"{name} is not set in the environment or the role's env_file")


def signin(root: Path, argv: list[str]) -> int:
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
    env_file = root / role["env_file"] if "env_file" in role else None
    username = environment_value(role["username_env"], env_file)
    password = environment_value(role["password_env"], env_file)
    tool, folder = ensure_tool(), output_folder(root)
    limit_sessions(tool, folder, args.session)
    state = folder / "state" / f"{args.role}.json"
    login = f"{args.role}-{uuid.uuid4().hex[:12]}"
    state.parent.mkdir(exist_ok=True)

    def step(*arguments: str, text: str | None = None) -> str:
        return require(
            run_tool(tool, folder, args.session, *arguments, text=text), password
        )

    try:
        step(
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
        step("auth", "login", login)
        step("state", "save", str(state))
    finally:
        run_tool(tool, folder, args.session, "auth", "delete", login)
        run_tool(tool, folder, args.session, "close")
    print(state)
    return 0
