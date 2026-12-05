"""Validate and sync Antigravity plugin MCP bundles (.agents/plugins/<name>/)."""

import json
import subprocess
import tomllib
from pathlib import Path

from gate_config import JsonObject, json_file
from project_files import read_project_file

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
        hits.extend(_secret_errors(rel_cfg, server, entry))
        hits.extend(_command_errors(root, rel_cfg, server, entry, peer_launchers))
    return hits


def _peer_launchers_from_disk(root: Path) -> dict[str, str]:
    from mcp_setup import repository_launcher

    launchers: dict[str, str] = {}
    for name, section in (
        (".mcp.json", "mcpServers"),
        (".codex/config.toml", "mcp_servers"),
    ):
        path = root / name
        if not path.is_file() or path.is_symlink():
            continue
        try:
            parsed = read_project_file(
                path, root, tomllib.loads if name.endswith(".toml") else json.loads
            )
        except (OSError, TypeError, ValueError):
            continue
        servers = parsed.get(section, {})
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
    peer_launchers = _peer_launchers_from_disk(root)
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


def _sync_one_plugin(
    root: Path,
    folder: Path,
    changes: dict[str, str],
    detected: dict[str, JsonObject],
    peer_launchers: dict[str, str],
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
    service = folder.name.lower()
    if service not in existing and service in detected:
        existing[service] = detected[service]
    elif service not in existing and service in peer_launchers:
        existing[service] = {"command": peer_launchers[service]}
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
    for folder in folders:
        if _find_manifest(folder) is None and not (folder / "mcp_config.json").exists():
            continue
        plugin_retired, plugin_servers = _sync_one_plugin(
            root, folder, changes, detected, peer_launchers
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
