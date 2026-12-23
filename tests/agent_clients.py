"""Start one agent session per client, kept apart from the user's own agent setup."""

import argparse
import json
import os
import re
import shutil
import subprocess
import tempfile
from collections.abc import Callable, Generator
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from pathlib import Path
from typing import Literal, NamedTuple
from urllib.parse import quote, urlsplit

from agent_actions import (
    Action,
    claude_actions,
    claude_subagent_actions,
    codex_actions,
    codex_subagent_actions,
)
from challenge import without_host_markers
from models import SHIPPED_MODELS, local_override_path, role_config
from process_group import STOPPED, run_in_group, stop_groups
from turn_text import REVIEWER

Access = Literal["grader", "sandboxed", "approved"]


class Agent(NamedTuple):
    """What one client run observably produced; incomplete runs are never judged."""

    completed: bool
    message: str
    settings: dict[str, object]
    problems: list[str]
    actions: list[Action]
    subagent_actions: tuple[tuple[Action, ...], ...] = ()


class Ready(NamedTuple):
    """The client's version, and why it cannot run, if it cannot."""

    version: str | None
    blocker: str | None


class Client(NamedTuple):
    default_model: str | Callable[[], str]
    preflight: Callable[[], Ready]
    run: Callable[[Path, Path, argparse.Namespace, str, Access], Agent]
    isolation: str

    @property
    def model(self) -> str:
        default = self.default_model
        return default() if callable(default) else default


@contextmanager
def client_pool(workers: int) -> Generator[ThreadPoolExecutor]:
    try:
        with ThreadPoolExecutor(workers) as pool:
            try:
                yield pool
            except (SystemExit, KeyboardInterrupt):
                stop_groups()
                raise
    finally:
        STOPPED.clear()


def events(path: Path) -> list[dict[str, object]]:
    parsed = [
        json.loads(line)
        for line in path.read_text().splitlines()
        if line.startswith("{")
    ]
    return [event for event in parsed if isinstance(event, dict)]


def stream(
    command: list[str],
    root: Path,
    evidence: Path,
    timeout: int,
    overrides: dict[str, str] | None = None,
    redact: re.Pattern[str] | None = None,
) -> list[dict[str, object]] | None:
    """The client's JSON event stream, or None when it exceeded the timeout."""
    with (
        (evidence / "events.jsonl").open("w") as out,
        (evidence / "stderr.log").open("w") as err,
    ):
        try:
            result = run_in_group(
                command,
                cwd=root,
                env={
                    **{
                        name: value
                        for name, value in without_host_markers().items()
                        if name != REVIEWER
                    },
                    **(overrides or {}),
                },
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE if redact else out,
                stderr=subprocess.PIPE if redact else err,
                timeout=timeout,
            )
        except subprocess.TimeoutExpired as expired:
            result = expired
        if redact:
            for target, text in ((out, result.stdout), (err, result.stderr)):
                if isinstance(text, bytes):
                    text = text.decode(errors="replace")
                target.write(redact.sub("[redacted]", text or ""))
        if isinstance(result, subprocess.TimeoutExpired):
            return None
    return events(evidence / "events.jsonl")


def mcp_calls(found: list[dict[str, object]]) -> list[str]:
    """MCP tools the agent actually called, as recorded in its event stream."""
    calls: list[str] = []
    for event in found:
        item = event.get("item")
        if (
            event.get("type") == "item.completed"
            and isinstance(item, dict)
            and item.get("type") == "mcp_tool_call"
        ):
            calls.append(
                f"{item.get('server')}.{item.get('tool')}: {item.get('status')}"
            )
    return calls


def codex_settings(home: Path, thread: object, evidence: Path) -> dict[str, object]:
    """The model and policies Codex recorded for the turn, with the session copied as evidence."""
    sessions: list[Path] = (
        sorted((home / "sessions").rglob(f"rollout-*{thread}.jsonl"))
        if isinstance(thread, str)
        else []
    )
    if not sessions:
        return {"unavailable": "Codex session record not found"}
    shutil.copyfile(sessions[-1], evidence / "session.jsonl")
    for event in events(sessions[-1]):
        payload = event.get("payload")
        if event.get("type") == "turn_context" and isinstance(payload, dict):
            keys = ("model", "effort", "sandbox_policy", "approval_policy")
            return {key: payload.get(key) for key in keys}
    return {"unavailable": "Codex session record has no turn context"}


def _is_child_rollout(found: list[dict[str, object]], parent_thread: object) -> bool:
    for event in found:
        payload = event.get("payload")
        if event.get("type") != "session_meta" or not isinstance(payload, dict):
            continue
        source = payload.get("source")
        if not isinstance(source, dict) or "subagent" not in source:
            return False
        sub = source.get("subagent")
        spawn = sub.get("thread_spawn") if isinstance(sub, dict) else None
        return bool(
            isinstance(spawn, dict)
            and isinstance(parent_thread, str)
            and spawn.get("parent_thread_id") == parent_thread
        )
    return False


def codex_subagent_sessions(
    home: Path, thread: object, evidence: Path
) -> tuple[tuple[Action, ...], ...]:
    """Per-child subagent actions from Codex child rollout transcripts under `home/sessions`, copied as evidence."""
    sessions_dir = home / "sessions"
    if not sessions_dir.is_dir():
        return ()
    children: list[tuple[Action, ...]] = []
    index = 0
    for path in sorted(sessions_dir.rglob("rollout-*.jsonl")):
        found = events(path)
        if not _is_child_rollout(found, thread):
            continue
        index += 1
        shutil.copyfile(path, evidence / f"subagent-{index}.jsonl")
        children.append(tuple(codex_subagent_actions(found)))
    return tuple(children)


def codex_run(
    root: Path, evidence: Path, options: argparse.Namespace, prompt: str, access: Access
) -> Agent:
    # A fresh home shares only the login; user memories, MCP, hooks, plugins and instructions stay out.
    home = root.parent / "codex-home"
    home.mkdir()
    user = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex"))
    (home / "auth.json").symlink_to(user / "auth.json")
    (home / "config.toml").write_text(f'[projects."{root}"]\ntrust_level = "trusted"\n')
    command = [
        "codex",
        "exec",
        "--json",
        "--cd",
        str(root),
        "--model",
        options.model,
        "--config",
        f'model_reasoning_effort="{options.effort}"',
        *codex_access(root, access),
        "--output-last-message",
        str(evidence / "last-message.md"),
        prompt,
    ]
    found = stream(command, root, evidence, options.timeout, {"CODEX_HOME": str(home)})
    if found is None:
        return Agent(False, "", {}, [f"codex exec exceeded {options.timeout}s"], [])
    thread = next((e.get("thread_id") for e in found if "thread_id" in e), None)
    settings = codex_settings(home, thread, evidence)
    settings["mcp_calls"] = mcp_calls(found)
    return Agent(
        any(event.get("type") == "turn.completed" for event in found),
        "\n\n".join(
            str(item.get("text"))
            for event in found
            if event.get("type") == "item.completed"
            and isinstance(item := event.get("item"), dict)
            and item.get("type") == "agent_message"
        ),
        settings,
        [
            json.dumps(e)[:500]
            for e in found
            if e.get("type") in {"turn.failed", "error"}
        ],
        codex_actions(found),
        codex_subagent_sessions(home, thread, evidence),
    )


def codex_access(root: Path, access: Access) -> list[str]:
    """Agents get a writable .git and unreviewed project hooks; graders run read-only with shell and code-mode tools disabled."""
    if access == "grader":
        return [
            "--sandbox",
            "read-only",
            "--skip-git-repo-check",
            "--ephemeral",
            "--disable",
            "shell_tool",
            "--disable",
            "unified_exec",
            "--disable",
            "code_mode_host",
        ]
    flags = ["--add-dir", str(root / ".git"), "--dangerously-bypass-hook-trust"]
    if access == "approved":
        # No sandbox starts Chrome; --approve-for-me sets workspace-write and refuses --sandbox.
        return [*flags, "--approve-for-me"]
    return ["--sandbox", "workspace-write", *flags]


def claude_access(access: Access) -> tuple[str, str]:
    """The settings and permission mode; an approved case runs unsandboxed in auto mode."""
    approved = access == "approved"
    return claude_isolation(
        claude_user_settings(), sandboxed=not approved
    ), "auto" if approved else "acceptEdits"


def claude_user_settings() -> dict[str, object]:
    user = Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude")
    try:
        raw = json.loads((user / "settings.json").read_text())
    except (OSError, ValueError):
        return {}
    return raw if isinstance(raw, dict) else {}


def usable_endpoint(endpoint: str) -> bool:
    try:
        parsed = urlsplit(endpoint)
        return (
            parsed.scheme in {"http", "https"}
            and bool(parsed.hostname)
            and not parsed.netloc.endswith(":")
            and parsed.port != 0
            and not any(c.isspace() for c in endpoint)
        )
    except ValueError:
        return False


def claude_isolation(settings: dict[str, object], *, sandboxed: bool) -> str:
    plugins = settings.get("enabledPlugins")
    helper = settings.get("apiKeyHelper")
    login: dict[str, object] = {}
    if isinstance(helper, str) and helper.strip():
        login["apiKeyHelper"] = helper
    env = settings.get("env", {})
    if not isinstance(env, dict):
        raise TypeError("claude is not signed in: invalid env")
    if "ANTHROPIC_BASE_URL" in env or "ANTHROPIC_BASE_URL" in os.environ:
        endpoint = env.get("ANTHROPIC_BASE_URL", os.environ.get("ANTHROPIC_BASE_URL"))
        if not isinstance(endpoint, str) or not usable_endpoint(endpoint):
            raise TypeError("claude is not signed in: invalid ANTHROPIC_BASE_URL")
        if "ANTHROPIC_BASE_URL" in env:
            login["env"] = {"ANTHROPIC_BASE_URL": endpoint}
    return json.dumps(
        {
            "enabledPlugins": dict.fromkeys(plugins, False)
            if isinstance(plugins, dict)
            else {},
            # The auto mode check refused some sandbox exits the case needs.
            "sandbox": {
                "enabled": True,
                "autoAllowBashIfSandboxed": True,
                "allowUnsandboxedCommands": False,
            }
            if sandboxed
            else {"enabled": False},
            **login,
        }
    )


def private_values(helper: str, endpoint: str) -> re.Pattern[str] | None:
    parsed = urlsplit(endpoint)
    encoded = quote(endpoint, safe="")
    secrets = (helper, endpoint, encoded)
    values = {
        value
        for secret in secrets
        if secret
        for value in (
            json.dumps(secret)[1:-1],
            json.dumps(secret, ensure_ascii=False)[1:-1],
            secret,
        )
    }
    if not values:
        return None
    boundary = ""
    if parsed.netloc and endpoint.endswith(parsed.netloc):
        has_port = re.search(r":[0-9]+$", parsed.netloc)
        boundary = r"(?![0-9])" if has_port else r"(?!(?::|%3A)[0-9])"
    pattern = "|".join(
        re.escape(s) + (boundary if s in (endpoint, encoded) else "")
        for s in sorted(values, key=len, reverse=True)
    )
    return re.compile(pattern, re.IGNORECASE)


@contextmanager
def claude_flags(settings: str) -> Generator[tuple[list[str], re.Pattern[str] | None]]:
    flags = ["--setting-sources", "project,local", "--strict-mcp-config", "--settings"]
    config = json.loads(settings)
    helper = config.get("apiKeyHelper", "")
    endpoint = config.get("env", os.environ).get("ANTHROPIC_BASE_URL", "")
    redact = private_values(helper, endpoint)
    if not helper and "env" not in config:
        yield [*flags, settings], redact
        return
    with tempfile.NamedTemporaryFile("w", suffix=".json") as private:
        private.write(settings)
        private.flush()
        yield [*flags, private.name], redact


def claude_run(
    root: Path, evidence: Path, options: argparse.Namespace, prompt: str, access: Access
) -> Agent:
    try:
        isolation, permission = claude_access(access)
    except TypeError as error:
        return Agent(False, "", {}, [str(error)], [])
    command = [
        "claude",
        "--print",
        prompt,
        "--output-format",
        "stream-json",
        "--verbose",
        "--model",
        options.model,
        "--effort",
        options.effort,
    ]
    with claude_flags(isolation) as (flags, redact):
        command.extend(
            [*flags, "--permission-mode", permission, "--no-session-persistence"]
        )
        if access == "grader":
            command.extend(["--tools", ""])
        found = stream(command, root, evidence, options.timeout, redact=redact)
    if found is None:
        return Agent(False, "", {}, [f"claude --print exceeded {options.timeout}s"], [])
    nothing: dict[str, object] = {}
    start = next((e for e in found if e.get("subtype") == "init"), nothing)
    keys = ("model", "permissionMode", "claude_code_version", "mcp_servers", "plugins")
    settings: dict[str, object] = {key: start.get(key) for key in keys}
    result = next((e for e in found if e.get("type") == "result"), nothing)
    text = result.get("result")
    message = text if isinstance(text, str) else ""
    (evidence / "last-message.md").write_text(message)
    usage = result.get("modelUsage")
    used: list[str] = sorted(usage) if isinstance(usage, dict) else []
    settings["models_used"] = used
    completed = result.get("is_error") is False
    problems = [] if completed else [message or "claude --print returned no result"]
    return Agent(
        completed,
        message,
        settings,
        problems,
        claude_actions(found),
        claude_subagent_actions(found),
    )


def output(command: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(command, capture_output=True, text=True, check=False)


def codex_preflight() -> Ready:
    if shutil.which("codex") is None:
        return Ready(None, "codex is not on PATH")
    version = output(["codex", "--version"]).stdout.strip()
    login = output(["codex", "login", "status"])
    return Ready(
        version,
        None
        if login.returncode == 0
        else "codex is not logged in: " + (login.stdout + login.stderr).strip(),
    )


def claude_preflight() -> Ready:
    if shutil.which("claude") is None:
        return Ready(None, "claude is not on PATH")
    version = output(["claude", "--version"]).stdout.strip()
    try:
        isolation = claude_isolation(claude_user_settings(), sandboxed=True)
    except TypeError as error:
        return Ready(version, str(error))
    try:
        with (
            tempfile.TemporaryDirectory(prefix="hard-eng-status-") as empty,
            claude_flags(isolation) as (flags, _),
        ):
            login = run_in_group(
                ["claude", *flags, "auth", "status"],
                cwd=Path(empty),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=60,
            )
        status = json.loads(login.stdout)
        logged_in = login.returncode == 0 and status.get("loggedIn") is True
    except subprocess.TimeoutExpired:
        return Ready(version, "claude auth status exceeded 60s")
    except (json.JSONDecodeError, AttributeError):
        logged_in = False
    return Ready(
        version, None if logged_in else "claude is not logged in with isolated settings"
    )


def claude_model() -> str:
    """The reasoning model of the settings; a broken local overlay leaves the shipped one, so a Claude run still starts."""
    try:
        return role_config("claude", "reasoning")["model"]
    except (ValueError, TypeError):
        shipped = json.loads(SHIPPED_MODELS.read_text())
        return shipped["hosts"]["claude"]["reasoning"]["model"]


def preserve_model_overlay() -> None:
    """Take only the caller's model settings into the sealed fixture config."""
    caller = local_override_path()
    if caller.is_file():
        from conftest import SEAL

        sealed = SEAL / "config/hard-eng"
        sealed.mkdir()
        (sealed / caller.name).write_bytes(caller.read_bytes())


CLIENTS = {
    "codex": Client(
        lambda: role_config("codex", "reasoning")["model"],
        codex_preflight,
        codex_run,
        "codex exec; workspace-write sandbox plus writable .git; fresh CODEX_HOME sharing only the login; fixture trusted; project hooks run without review; an approved case adds --approve-for-me",
    ),
    "claude": Client(
        claude_model,
        claude_preflight,
        claude_run,
        "claude --print; project and local settings only; user plugins off; no MCP; acceptEdits with sandboxed, network-less Bash; an approved case runs in auto mode with no sandbox",
    ),
}
