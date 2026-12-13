"""Validate and sync Antigravity plugin MCP bundles (.agents/plugins/<name>/)."""

import json
import math
import subprocess
import tomllib
from collections.abc import Callable
from pathlib import Path
from urllib.parse import parse_qsl, urlparse

from gate_config import JsonObject, JsonValue, json_file
from project_files import read_project_file

AGY_AUTH_PROVIDER = "google_credentials"
MCP_DRIFT_HEADER = (
    "Cross-provider MCP drift: Keep `.mcp.json`, `.codex/config.toml`, "
    "`.agents/mcp_config.json`, and `.agents/plugins/<name>/mcp_config.json` "
    "aligned on the same command, args, or URL for each compatible server."
)
PROVIDER_FILES = {
    "claude": ".mcp.json",
    "codex": ".codex/config.toml",
    "agy": ".agents/mcp_config.json",
}
AGY_PLUGIN_HEADER = (
    "Antigravity plugin MCP: Each `.agents/plugins/<name>/` bundle with "
    "`mcp_config.json` needs a valid `plugin.json`, Antigravity's native schema "
    "(no `type` field, no `${PLUGIN_ROOT}` in `command`), no committed secrets, "
    "and an executable relative launcher matching `.mcp.json` / `.codex/config.toml`."
)
PLUGINS_ROOT = ".agents/plugins"
MANIFEST_NAMES = (
    "plugin.json",
    ".antigravity-plugin/plugin.json",
    ".gemini-plugin/plugin.json",
)
SECRET_ENV_PARTS = (
    "API_KEY",
    "SECRET",
    "TOKEN",
    "PASSWORD",
    "PRIVATE_KEY",
    "ACCESS_KEY",
    "CREDENTIALS",
)
SECRET_HEADERS = frozenset(
    {"authorization", "x-api-key", "apikey", "x-auth-token", "cookie"}
)
UNEXPANDED_COMMAND_VARS = ("${PLUGIN_ROOT}", "${PLUGIN_DATA}")


def plugin_dirs(root: Path) -> list[Path]:
    """Direct plugin subdirectories contained inside `.agents/plugins/`."""
    base = root / PLUGINS_ROOT
    if not base.is_dir() or base.is_symlink():
        return []
    resolved_root = root.resolve()
    dirs: list[Path] = []
    for entry in sorted(base.iterdir(), key=lambda p: p.name):
        if entry.is_symlink() or not entry.is_dir():
            continue
        if not entry.resolve().is_relative_to(resolved_root):
            continue
        dirs.append(entry)
    return dirs


def plugin_mcp_files(root: Path) -> list[str]:
    """Relative POSIX paths to every `.agents/plugins/<name>/mcp_config.json`."""
    resolved_root = root.resolve()
    found: list[str] = []
    for folder in plugin_dirs(root):
        cfg = folder / "mcp_config.json"
        if (
            cfg.is_file()
            and not cfg.is_symlink()
            and cfg.resolve().is_relative_to(resolved_root)
        ):
            found.append(cfg.relative_to(root).as_posix())
    return found


def _find_manifest(folder: Path) -> Path | None:
    for rel in MANIFEST_NAMES:
        candidate = folder / rel
        if candidate.is_file() and not candidate.is_symlink():
            return candidate
    return None


def _manifest_errors(root: Path, folder: Path, has_mcp: bool) -> list[str]:
    rel_dir = folder.relative_to(root).as_posix()
    manifest = _find_manifest(folder)
    if manifest is None:
        if has_mcp:
            return [
                (
                    f"{rel_dir}/mcp_config.json has no `plugin.json`; Antigravity skips "
                    "a plugin folder without a manifest"
                )
            ]
        return []
    rel_manifest = manifest.relative_to(root).as_posix()
    try:
        parsed = read_project_file(manifest, root)
    except (OSError, TypeError, ValueError) as error:
        return [f"{rel_manifest} is invalid: {error}"]
    name = parsed.get("name")
    if not isinstance(name, str) or not name.strip():
        return [f'{rel_manifest} must declare a non-empty string "name"']
    return []


def _secret_errors(rel_cfg: str, server: str, entry: JsonObject) -> list[str]:
    hits: list[str] = []
    env = entry.get("env")
    if isinstance(env, dict):
        for key, value in sorted(env.items()):
            upper = key.upper()
            if (
                isinstance(value, str)
                and value.strip()
                and any(part in upper for part in SECRET_ENV_PARTS)
            ):
                hits.append(
                    f"{rel_cfg} server `{server}` embeds secret env `{key}`; load "
                    "secrets from a gitignored env file inside a repository launcher"
                )
    headers = entry.get("headers")
    if isinstance(headers, dict):
        for key, value in sorted(headers.items()):
            if (
                key.lower() in SECRET_HEADERS
                and isinstance(value, str)
                and value.strip()
            ):
                hits.append(
                    f"{rel_cfg} server `{server}` embeds sensitive header `{key}`; "
                    "never commit credentials in tracked MCP config"
                )
    return hits


def _command_errors(
    root: Path,
    rel_cfg: str,
    server: str,
    entry: JsonObject,
    peer_launchers: dict[str, str],
) -> list[str]:
    from mcp_setup import repository_launcher

    hits: list[str] = []
    command = entry.get("command")
    url = entry.get("url") or entry.get("serverUrl")
    if command and url:
        hits.append(
            f'{rel_cfg} server `{server}` sets both "command" and "url"; pick one transport'
        )
    if isinstance(command, str):
        if any(var in command for var in UNEXPANDED_COMMAND_VARS):
            hits.append(
                f"{rel_cfg} server `{server}` uses `${{PLUGIN_ROOT}}`/`${{PLUGIN_DATA}}` "
                'in "command"; Antigravity only expands them in "args", "env" and "cwd"'
            )
        elif command.startswith("./") and repository_launcher(root, command) is None:
            hits.append(
                f"{rel_cfg} server `{server}` points to missing or non-executable "
                f"launcher `{command}`"
            )
    expected = peer_launchers.get(server)
    if expected and command != expected:
        hits.append(
            f"{rel_cfg} server `{server}` uses `{command or url or ''}` instead of "
            f"the repository launcher `{expected}` configured in `.mcp.json`/`.codex/config.toml`"
        )
    return hits


def _server_errors(
    root: Path,
    rel_cfg: str,
    servers: JsonObject,
    peer_launchers: dict[str, str],
) -> list[str]:
    from mcp_setup import retired_server
    from supabase_setup import reject_unsafe_supabase_mcp

    hits: list[str] = []
    try:
        reject_unsafe_supabase_mcp(servers, rel_cfg)
    except ValueError as error:
        hits.append(str(error))
    for server, entry in sorted(servers.items()):
        if not isinstance(entry, dict):
            hits.append(f"{rel_cfg} server `{server}` must be a JSON object")
            continue
        if retired_server(server, entry):
            hits.append(
                f"{rel_cfg} server `{server}` is a retired integration; remove it"
            )
            continue
        if "type" in entry:
            hits.append(
                f'{rel_cfg} server `{server}` sets unknown field "type"; Antigravity '
                'infers transport from "command" or "url"'
            )
        hits.extend(_agy_oauth_errors(rel_cfg, server, entry))
        hits.extend(_secret_errors(rel_cfg, server, entry))
        hits.extend(_command_errors(root, rel_cfg, server, entry, peer_launchers))
    return hits


def valid_agy_oauth(value: JsonValue) -> JsonObject | None:
    if not isinstance(value, dict) or not value:
        return None
    if "clientId" in value and nonempty_str(value["clientId"]) is None:
        return None
    return dict(value)


def _agy_oauth_errors(rel_cfg: str, server: str, entry: JsonObject) -> list[str]:
    hits: list[str] = []
    if "authProviderType" in entry and entry["authProviderType"] != AGY_AUTH_PROVIDER:
        hits.append(
            f'{rel_cfg} server `{server}` sets invalid "authProviderType"; '
            f'Antigravity only accepts "{AGY_AUTH_PROVIDER}"'
        )
    if "oauth" in entry:
        oauth = entry["oauth"]
        if not isinstance(oauth, dict) or (
            "clientId" in oauth and nonempty_str(oauth["clientId"]) is None
        ):
            hits.append(
                f'{rel_cfg} server `{server}` sets invalid "oauth.clientId"; '
                "Antigravity requires a non-empty string"
            )
    return hits


def _peer_launchers_from_texts(root: Path, texts: dict[str, str]) -> dict[str, str]:
    from mcp_setup import repository_launcher

    launchers: dict[str, str] = {}
    for name, section in (
        (".mcp.json", "mcpServers"),
        (".codex/config.toml", "mcp_servers"),
    ):
        if name not in texts:
            continue
        try:
            parsed = (
                tomllib.loads(texts[name])
                if name.endswith(".toml")
                else json.loads(texts[name])
            )
        except ValueError:
            continue
        servers = parsed.get(section, {}) if isinstance(parsed, dict) else {}
        if not isinstance(servers, dict):
            continue
        for server, entry in servers.items():
            if isinstance(entry, dict) and (
                cmd := repository_launcher(root, entry.get("command"))
            ):
                launchers.setdefault(server, cmd)
    return launchers


def _peer_launchers_from_maps(
    root: Path,
    detected: dict[str, JsonObject],
    claude_servers: JsonObject,
    codex_servers: JsonObject,
) -> dict[str, str]:
    from mcp_setup import repository_launcher

    launchers: dict[str, str] = {}
    for mapping in (detected, claude_servers, codex_servers):
        for server, entry in mapping.items():
            if isinstance(entry, dict) and (
                cmd := repository_launcher(root, entry.get("command"))
            ):
                launchers.setdefault(server, cmd)
    return launchers


def _parse_mcp_config(root: Path, cfg: Path) -> tuple[JsonObject | None, str | None]:
    rel_cfg = cfg.relative_to(root).as_posix()
    try:
        parsed = read_project_file(cfg, root)
    except (OSError, TypeError, ValueError) as error:
        return None, f"{rel_cfg} is invalid: {error}"
    servers = parsed.get("mcpServers")
    if not isinstance(servers, dict):
        return None, f'{rel_cfg} must hold a JSON object under "mcpServers"'
    return servers, None


def agy_plugin_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Validate every tracked/present Antigravity plugin bundle under `.agents/plugins/`."""
    if not any(name.startswith(f"{PLUGINS_ROOT}/") for name in texts):
        return []
    peer_launchers = _peer_launchers_from_texts(root, texts)
    hits: list[str] = []
    for folder in plugin_dirs(root):
        cfg = folder / "mcp_config.json"
        has_mcp = cfg.is_file() and not cfg.is_symlink()
        hits.extend(_manifest_errors(root, folder, has_mcp))
        if not has_mcp:
            continue
        servers, err = _parse_mcp_config(root, cfg)
        if err is not None:
            hits.append(err)
            continue
        assert servers is not None
        hits.extend(
            _server_errors(
                root, cfg.relative_to(root).as_posix(), servers, peer_launchers
            )
        )
    return hits


def _fill_plugin_server(
    service: str,
    existing: JsonObject,
    detected: dict[str, JsonObject],
    peer_launchers: dict[str, str],
    claude_servers: JsonObject,
    codex_servers: JsonObject,
    pending: set[str],
) -> None:
    if service in existing:
        return
    if service in detected:
        existing[service] = detected[service]
        return
    if service in peer_launchers:
        existing[service] = {"command": peer_launchers[service]}
        return
    if service in pending:
        return
    from mcp_setup import (
        _agy_server_from_claude,
        _agy_server_from_codex,
        retired_server,
    )

    if (
        service in claude_servers
        and not retired_server(service, claude_servers[service])
        and (mirrored := _agy_server_from_claude(claude_servers[service])) is not None
    ):
        existing[service] = mirrored
        return
    if (
        service in codex_servers
        and not retired_server(service, codex_servers[service])
        and (mirrored := _agy_server_from_codex(codex_servers[service])) is not None
    ):
        existing[service] = mirrored


def _sync_one_plugin(
    root: Path,
    folder: Path,
    changes: dict[str, str],
    detected: dict[str, JsonObject],
    peer_launchers: dict[str, str],
    claude_servers: JsonObject,
    codex_servers: JsonObject,
    pending: set[str],
) -> tuple[list[str], set[str]]:
    from mcp_setup import retired_server

    cfg = folder / "mcp_config.json"
    rel_cfg = cfg.relative_to(root).as_posix()
    has_mcp = cfg.is_file() and not cfg.is_symlink()
    if manifest_errs := _manifest_errors(root, folder, has_mcp):
        raise ValueError("; ".join(manifest_errs))
    current: JsonObject = read_project_file(cfg, root) if has_mcp else {}
    before = json.dumps(current)
    existing = current.setdefault("mcpServers", {})
    if not isinstance(existing, dict):
        raise TypeError(f"Conflicting MCP servers in {rel_cfg}; expected an object")
    for server in {k for k, v in existing.items() if retired_server(k, v)}:
        del existing[server]
    if errors := _server_errors(root, rel_cfg, existing, peer_launchers):
        raise ValueError("; ".join(errors))
    _fill_plugin_server(
        folder.name.lower(),
        existing,
        detected,
        peer_launchers,
        claude_servers,
        codex_servers,
        pending,
    )
    if json.dumps(current) != before:
        if current == {"mcpServers": {}}:
            return ([rel_cfg] if has_mcp else []), set()
        changes[rel_cfg] = json_file(root, current)
    return [], set(existing.keys())


def sync_agy_plugins(
    root: Path,
    changes: dict[str, str],
    detected: dict[str, JsonObject],
    claude_servers: JsonObject,
    codex_servers: JsonObject,
    pending: set[str] | None = None,
) -> tuple[list[str], set[str]]:
    """Validate, retire and sync Antigravity plugin MCP bundles during setup."""
    folders = plugin_dirs(root)
    if not folders:
        return [], set()
    peer_launchers = _peer_launchers_from_maps(
        root, detected, claude_servers, codex_servers
    )
    retired: list[str] = []
    covered: set[str] = set()
    skipped = pending or set()
    for folder in folders:
        if _find_manifest(folder) is None and not (folder / "mcp_config.json").exists():
            continue
        plugin_retired, plugin_servers = _sync_one_plugin(
            root,
            folder,
            changes,
            detected,
            peer_launchers,
            claude_servers,
            codex_servers,
            skipped,
        )
        retired.extend(plugin_retired)
        covered.update(plugin_servers)
    return retired, covered


def _git_tracked(root: Path, relative: str) -> bool:
    spec = ":(literal)" + relative
    return (
        subprocess.run(
            ["git", "ls-files", "--error-unmatch", "--", spec],
            cwd=root,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        ).returncode
        == 0
    )


def is_git_ignored(root: Path, name: str) -> bool:
    path = root / name
    if not path.exists() and not path.is_symlink():
        return False
    resolved = path.resolve()
    root_resolved = root.resolve()
    if not resolved.is_relative_to(root_resolved):
        return True
    target = resolved.relative_to(root_resolved).as_posix()
    if target != name:
        return not (_git_tracked(root, name) and _git_tracked(root, target))
    ignored = subprocess.run(
        ["git", "check-ignore", "-q", "--", name],
        cwd=root,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    if ignored.returncode == 1:
        return False
    if ignored.returncode != 0:
        return (root / ".git").exists()
    return not _git_tracked(root, name)


def toml_value(value: JsonValue) -> str:
    if isinstance(value, dict):
        if not value:
            return "{}"
        inner = ", ".join(
            f"{json.dumps(key)} = {toml_value(item)}" for key, item in value.items()
        )
        return f"{{ {inner} }}"
    return json.dumps(value)


def codex_table_entry(server: str, settings: JsonObject) -> str:
    return f'\n[mcp_servers."{server}"]\n' + "".join(
        f"{key} = {toml_value(value)}\n" for key, value in settings.items()
    )


def _is_disabled_entry(settings: JsonObject) -> bool:
    return (
        settings.get("disabled") is True
        or settings.get("enabled") is False
        or settings.get("enabledTools") == []
        or settings.get("enabled_tools") == []
    )


def _pending_managed_stdio(server: str, entry: JsonObject) -> bool:
    if server not in {"appwrite", "sentry", "supabase"}:
        return False
    command = entry.get("command")
    if not isinstance(command, str) or not command.strip():
        return False
    return (
        not command.startswith("./") or "/../" in command or command.startswith("./..")
    )


def nonempty_str(value: JsonValue) -> str | None:
    return value if isinstance(value, str) and value.strip() else None


def string_list(value: JsonValue) -> list[JsonValue] | None:
    if (
        isinstance(value, list)
        and value
        and all(isinstance(item, str) for item in value)
    ):
        return list(value)
    return None


def string_dict(value: JsonValue) -> JsonObject | None:
    if (
        isinstance(value, dict)
        and value
        and all(isinstance(item, str) for item in value.values())
    ):
        return dict(value)
    return None


def timeout_seconds(value: JsonValue) -> int | None:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    if not math.isfinite(value) or value <= 0:
        return None
    return value if isinstance(value, int) else math.ceil(value)


def copy_stdio_fields(source: JsonObject, target: JsonObject) -> None:
    if (args := string_list(source.get("args"))) is not None:
        target["args"] = args
    if (env := string_dict(source.get("env"))) is not None:
        target["env"] = env
    if (cwd := nonempty_str(source.get("cwd"))) is not None:
        target["cwd"] = cwd


def peer_transport_target(settings: JsonObject) -> tuple[str, str] | None:
    transport = settings.get("type")
    if transport not in (None, "stdio", "http"):
        return None
    command = nonempty_str(settings.get("command"))
    url = nonempty_str(settings.get("url")) or nonempty_str(settings.get("serverUrl"))
    if transport is None and command and url:
        return None
    if command and transport in (None, "stdio"):
        return ("stdio", command)
    if url and transport in (None, "http"):
        return ("http", url)
    return None


def claude_server_from_peer(settings: JsonValue) -> JsonObject | None:
    if (
        not isinstance(settings, dict)
        or _is_disabled_entry(settings)
        or settings.get("environment_id") not in (None, "", "local")
        or settings.get("authProviderType") == AGY_AUTH_PROVIDER
        or settings.get("bearer_token_env_var")
        or settings.get("env_http_headers")
        or settings.get("http_headers_helper")
        or settings.get("headersHelper")
    ):
        return None
    resolved = peer_transport_target(settings)
    if resolved is None:
        return None
    kind, target = resolved
    if kind == "stdio":
        mirrored: JsonObject = {"command": target}
        copy_stdio_fields(settings, mirrored)
        return mirrored
    mirrored = {"type": "http", "url": target}
    headers = string_dict(settings.get("headers")) or string_dict(
        settings.get("http_headers")
    )
    if headers is not None:
        mirrored["headers"] = headers
    return mirrored


def codex_server_from_peer(settings: JsonValue) -> JsonObject | None:
    if (
        not isinstance(settings, dict)
        or _is_disabled_entry(settings)
        or settings.get("headersHelper")
        or settings.get("authProviderType") == AGY_AUTH_PROVIDER
    ):
        return None
    resolved = peer_transport_target(settings)
    if resolved is None:
        return None
    kind, target = resolved
    if kind == "stdio":
        mirrored: JsonObject = {"command": target}
        copy_stdio_fields(settings, mirrored)
    else:
        mirrored = {"url": target}
        if (headers := string_dict(settings.get("headers"))) is not None:
            mirrored["http_headers"] = headers
    for src_key, dst_key in (
        ("disabledTools", "disabled_tools"),
        ("enabledTools", "enabled_tools"),
    ):
        if (items := string_list(settings.get(src_key))) is not None:
            mirrored[dst_key] = items
    if (timeout := timeout_seconds(settings.get("timeoutSeconds"))) is not None:
        mirrored["tool_timeout_sec"] = timeout
    return mirrored


def _read_agy_servers(root: Path, changes: dict[str, str]) -> JsonObject:
    servers: JsonObject = {}
    for name in (".agents/mcp_config.json", *plugin_mcp_files(root)):
        if is_git_ignored(root, name):
            continue
        if name in changes:
            parsed: object = json.loads(changes[name])
        elif (path := root / name).is_file():
            parsed = read_project_file(path, root)
        else:
            continue
        if isinstance(parsed, dict) and isinstance(
            found := parsed.get("mcpServers"), dict
        ):
            for key, entry in found.items():
                servers.setdefault(key, entry)
    return servers


def mirror_peer_mcp_configs(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    claude_snapshot: JsonObject,
    codex_snapshot: JsonObject,
    claude_current: JsonObject,
    codex_config: str,
) -> tuple[JsonObject, str]:
    from mcp_setup import retired_server
    from supabase_setup import reject_unsafe_supabase_mcp

    claude_ignored = is_git_ignored(root, ".mcp.json")
    codex_ignored = is_git_ignored(root, ".codex/config.toml")
    tracked_claude = {} if claude_ignored else claude_snapshot
    tracked_codex = {} if codex_ignored else codex_snapshot
    tracked_agy = _read_agy_servers(root, changes)
    reject_unsafe_supabase_mcp(
        tracked_agy, ".agents/mcp_config.json", require_migration="supabase" in skip
    )
    if not codex_ignored:
        codex_config = _mirror_into_codex(
            changes,
            skip,
            codex_config,
            codex_snapshot,
            (tracked_claude, tracked_agy),
            retired_server,
        )
    if not claude_ignored:
        _mirror_into_claude(
            root,
            changes,
            skip,
            claude_current,
            (tracked_codex, tracked_agy),
            retired_server,
        )
    return claude_current, codex_config


def _mirror_into_codex(
    changes: dict[str, str],
    skip: set[str],
    codex_config: str,
    codex_existing: JsonObject,
    sources: tuple[JsonObject, ...],
    retired_check: Callable[[str, object], bool],
) -> str:
    added = codex_config
    seen = set(codex_existing) | skip
    for source in sources:
        for server in sorted(source.keys() - seen):
            entry = source[server]
            if retired_check(server, entry):
                continue
            if (mirrored := codex_server_from_peer(entry)) is not None:
                added += codex_table_entry(server, mirrored)
                seen.add(server)
    if added != codex_config:
        changes[".codex/config.toml"] = added
    return added


def _mirror_into_claude(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    claude_current: JsonObject,
    sources: tuple[JsonObject, ...],
    retired_check: Callable[[str, object], bool],
) -> None:
    existing = claude_current.setdefault("mcpServers", {})
    if not isinstance(existing, dict):
        return
    before = json.dumps(claude_current)
    seen = set(existing) | skip
    for source in sources:
        for server in sorted(source.keys() - seen):
            entry = source[server]
            if retired_check(server, entry):
                continue
            if (mirrored := claude_server_from_peer(entry)) is not None:
                existing[server] = mirrored
                seen.add(server)
    if json.dumps(claude_current) != before:
        changes[".mcp.json"] = json_file(root, claude_current)


def _toml_server_block(
    lines: list[str], server: str
) -> tuple[int, list[tuple[int, str]]]:
    prefixes = (
        f"[mcp_servers.{server}]",
        f'[mcp_servers."{server}"]',
        f"[mcp_servers.'{server}']",
    )
    start = next(
        (
            idx
            for idx, raw in enumerate(lines)
            if any(raw.strip().startswith(prefix) for prefix in prefixes)
        ),
        -1,
    )
    if start < 0:
        return 1, []
    block: list[tuple[int, str]] = [(start + 1, lines[start])]
    for idx in range(start + 1, len(lines)):
        if lines[idx].lstrip().startswith("["):
            break
        block.append((idx + 1, lines[idx]))
    return start + 1, block


def _json_server_block(
    lines: list[str], server: str
) -> tuple[int, list[tuple[int, str]]]:
    needle = f'"{server}"'
    start = -1
    for idx, raw in enumerate(lines):
        if (at := raw.find(needle)) < 0:
            continue
        rest = raw[at + len(needle) :].lstrip()
        if not rest.startswith(":"):
            continue
        after = rest[1:].lstrip()
        if after.startswith("{") or (
            not after
            and idx + 1 < len(lines)
            and lines[idx + 1].lstrip().startswith("{")
        ):
            start = idx
            break
    if start < 0:
        return 1, []
    block: list[tuple[int, str]] = []
    depth, seen_open = 0, False
    for idx in range(start, len(lines)):
        raw = lines[idx]
        block.append((idx + 1, raw))
        depth += raw.count("{") - raw.count("}")
        seen_open = seen_open or "{" in raw
        if seen_open and depth <= 0:
            break
    return start + 1, block


def _server_line(name: str, text: str, server: str, entry: JsonObject) -> int:
    lines = text.splitlines()
    header, block = (
        _toml_server_block(lines, server)
        if name.endswith(".toml")
        else _json_server_block(lines, server)
    )
    raw_args = entry.get("args")
    args = (
        [item for item in reversed(raw_args) if isinstance(item, str) and item]
        if isinstance(raw_args, list)
        else []
    )
    tokens = [
        *filter(
            None,
            (
                nonempty_str(entry.get("url") or entry.get("serverUrl")),
                *args,
                nonempty_str(entry.get("command")),
            ),
        )
    ]
    for token in tokens:
        quoted = json.dumps(token)
        for line_no, raw in block:
            if quoted in raw or token in raw:
                return line_no
    return header


def _canonical_target(entry: JsonObject) -> tuple[tuple[object, ...], str] | None:
    command = nonempty_str(entry.get("command"))
    url = nonempty_str(entry.get("url")) or nonempty_str(entry.get("serverUrl"))
    if bool(command) == bool(url):
        return None
    if command:
        raw_args = entry.get("args")
        args = (
            tuple(item for item in raw_args if isinstance(item, str))
            if isinstance(raw_args, list)
            and all(isinstance(item, str) for item in raw_args)
            else ()
        )
        return ("stdio", command, args), " ".join((command, *args))
    assert url is not None
    parsed = urlparse(url)
    transport = (
        entry.get("type") if entry.get("type") in {"sse", "websocket"} else "http"
    )
    query = tuple(sorted(parse_qsl(parsed.query, keep_blank_values=True)))
    key = (
        transport,
        parsed.scheme.lower(),
        parsed.netloc.lower(),
        parsed.path.rstrip("/"),
        query,
    )
    return key, url


def _parsed_mcp_sources(
    texts: dict[str, str],
) -> tuple[dict[str, tuple[str, JsonObject]], set[str]]:
    parsed_files: dict[str, tuple[str, JsonObject]] = {}
    present_providers: set[str] = set()
    candidates = [
        (name, provider) for provider, name in PROVIDER_FILES.items() if name in texts
    ] + [
        (name, "agy")
        for name in sorted(texts)
        if name.startswith(f"{PLUGINS_ROOT}/") and name.endswith("/mcp_config.json")
    ]
    for name, provider in candidates:
        is_toml = name.endswith(".toml")
        try:
            loaded = tomllib.loads(texts[name]) if is_toml else json.loads(texts[name])
        except ValueError:
            continue
        servers = (
            loaded.get("mcp_servers" if is_toml else "mcpServers")
            if isinstance(loaded, dict)
            else None
        )
        if not isinstance(servers, dict) or (is_toml and not servers):
            continue
        parsed_files[name] = (provider, servers)
        present_providers.add(provider)
    return parsed_files, present_providers


def _compatible_for_provider(
    server: str, src_provider: str, target_provider: str, entry: JsonObject
) -> bool:
    from mcp_setup import _agy_server_from_claude, _agy_server_from_codex

    if _is_disabled_entry(entry) or _pending_managed_stdio(server, entry):
        return False
    if target_provider == "claude":
        return claude_server_from_peer(entry) is not None
    if target_provider == "codex":
        return codex_server_from_peer(entry) is not None
    if src_provider == "claude":
        return _agy_server_from_claude(entry) is not None
    if src_provider == "codex":
        return _agy_server_from_codex(entry) is not None
    return True


McpOccurrence = tuple[str, str, int, JsonObject]


def _collect_mcp_occurrences(
    texts: dict[str, str], parsed_files: dict[str, tuple[str, JsonObject]]
) -> dict[str, list[McpOccurrence]]:
    from mcp_setup import retired_server

    occurrences: dict[str, list[McpOccurrence]] = {}
    for name, (provider, servers) in parsed_files.items():
        text = texts[name]
        for server, entry in servers.items():
            if not isinstance(entry, dict) or retired_server(server, entry):
                continue
            occurrences.setdefault(server, []).append(
                (name, provider, _server_line(name, text, server, entry), entry)
            )
    return occurrences


def _target_mismatch_hits(
    occurrences: dict[str, list[McpOccurrence]],
) -> tuple[list[str], set[str]]:
    hits: list[str] = []
    mismatched: set[str] = set()
    for server in sorted(occurrences):
        targets = [
            (fname, lno, target[0], target[1])
            for fname, _, lno, entry in occurrences[server]
            if (target := _canonical_target(entry)) is not None
        ]
        if len({item[2] for item in targets}) > 1:
            mismatched.add(server)
            members = ", ".join(
                f"{fname}:{lno} `{disp.replace('(', '[').replace(')', ']')}`"
                for fname, lno, _, disp in targets
            )
            hits.append(f"server `{server}` differs across providers ({members})")
    return hits, mismatched


def _missing_provider_hits(
    occurrences: dict[str, list[McpOccurrence]],
    present_providers: set[str],
    mismatched: set[str],
) -> list[str]:
    hits: list[str] = []
    for server in sorted(occurrences.keys() - mismatched):
        items = occurrences[server]
        providers_with = {provider for _, provider, _, _ in items}
        for target_provider in ("claude", "codex", "agy"):
            if (
                target_provider not in present_providers
                or target_provider in providers_with
                or not any(
                    _compatible_for_provider(server, provider, target_provider, entry)
                    for _, provider, _, entry in items
                )
            ):
                continue
            target_file = PROVIDER_FILES[target_provider]
            if len(items) == 1:
                fname, _, lno, _ = items[0]
                hits.append(
                    f"{fname}:{lno} server `{server}` is missing from {target_file}"
                )
            else:
                sources = ", ".join(f"{fname}:{lno}" for fname, _, lno, _ in items)
                hits.append(
                    f"server `{server}` is missing from {target_file} ({sources})"
                )
    return hits


def mcp_drift_hits(texts: dict[str, str]) -> list[str]:
    """Detect target/version mismatches and missing compatible MCP entries across present providers."""
    parsed_files, present_providers = _parsed_mcp_sources(texts)
    if len(parsed_files) < 2:
        return []
    occurrences = _collect_mcp_occurrences(texts, parsed_files)
    hits, mismatched = _target_mismatch_hits(occurrences)
    if len(present_providers) >= 2:
        hits.extend(_missing_provider_hits(occurrences, present_providers, mismatched))
    return hits
