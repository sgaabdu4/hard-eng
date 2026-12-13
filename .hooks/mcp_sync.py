"""Cross-provider MCP translation, TOML serialization, mirroring, and drift detection."""

import json
import math
import tomllib
from pathlib import Path, PurePosixPath
from urllib.parse import parse_qsl, urlencode, urlparse, urlunparse

from gate_config import JsonObject, JsonValue, json_file
from project_files import read_project_file

AGY_AUTH_PROVIDER = "google_credentials"
MCP_DRIFT_HEADER = (
    "Cross-provider MCP drift: Keep `.mcp.json`, `.codex/config.toml`, "
    "`.agents/mcp_config.json`, and `.agents/plugins/<name>/mcp_config.json` "
    "aligned on the same command, args, cwd, or URL for each compatible server."
)
PROVIDER_FILES = {
    "claude": ".mcp.json",
    "codex": ".codex/config.toml",
    "agy": ".agents/mcp_config.json",
}
PLUGIN_VARS = ("${PLUGIN_ROOT}", "${PLUGIN_DATA}")
CLAUDE_OAUTH_KEYS = frozenset({"clientId", "callbackPort"})
CLAUDE_TOOL_FILTER_KEYS = (
    "enabled_tools",
    "disabled_tools",
    "enabledTools",
    "disabledTools",
    "tools",
)
SECRET_FLAG_WORDS = frozenset(
    {"token", "key", "apikey", "secret", "password", "passwd", "pwd", "auth"}
)


def is_plugin_mcp_path(name: str) -> bool:
    parts = name.split("/")
    return (
        len(parts) == 4
        and parts[0] == ".agents"
        and parts[1] == "plugins"
        and bool(parts[2])
        and parts[3] == "mcp_config.json"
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


def valid_agy_oauth(value: JsonValue) -> JsonObject | None:
    if not isinstance(value, dict) or not value:
        return None
    if "clientId" in value and nonempty_str(value["clientId"]) is None:
        return None
    return dict(value)


def _valid_claude_oauth(value: JsonValue) -> JsonObject | None:
    valid = valid_agy_oauth(value)
    if valid is None or not (valid.keys() <= CLAUDE_OAUTH_KEYS):
        return None
    if "callbackPort" in valid:
        port = valid["callbackPort"]
        if isinstance(port, bool) or not isinstance(port, int) or port <= 0:
            return None
    return valid


def _bare_toml_key(key: str) -> bool:
    return bool(key) and all(c.isascii() and (c.isalnum() or c in "-_") for c in key)


def toml_string(text: str) -> str:
    return json.dumps(text, ensure_ascii=False).replace("\x7f", "\\u007f")


def toml_value(value: JsonValue) -> str:
    if isinstance(value, str):
        return toml_string(value)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return json.dumps(value)
    if isinstance(value, list):
        return "[" + ", ".join(toml_value(item) for item in value) + "]"
    if isinstance(value, dict):
        if not value:
            return "{}"
        inner = ", ".join(
            f"{toml_string(key)} = {toml_value(item)}" for key, item in value.items()
        )
        return f"{{ {inner} }}"
    return json.dumps(value, ensure_ascii=False)


def codex_table_entry(server: str, settings: JsonObject) -> str:
    header = f"\n[mcp_servers.{toml_string(server)}]\n"
    return header + "".join(
        f"{key if _bare_toml_key(key) else toml_string(key)} = {toml_value(value)}\n"
        for key, value in settings.items()
    )


def _inline_mcp_servers_end(text: str) -> int | None:
    idx = 0
    length = len(text)
    while idx < length:
        line_start = idx
        line_end = text.find("\n", idx)
        if line_end < 0:
            line_end = length
        stripped = text[line_start:line_end].lstrip()
        if stripped.startswith("mcp_servers"):
            rest = stripped[len("mcp_servers") :].lstrip()
            if rest.startswith("="):
                brace = text.find("{", line_start + len("mcp_servers"))
                if brace >= 0:
                    return _matching_brace(text, brace)
        idx = line_end + 1
    return None


def _skip_toml_string(text: str, pos: int) -> int:
    quote = text[pos]
    pos += 1
    while pos < len(text):
        if quote == '"' and text[pos] == "\\":
            pos += 2
            continue
        if text[pos] == quote:
            return pos + 1
        pos += 1
    return pos


def _matching_brace(text: str, start: int) -> int | None:
    depth = 0
    pos = start
    while pos < len(text):
        ch = text[pos]
        if ch in {'"', "'"}:
            pos = _skip_toml_string(text, pos)
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return pos
        pos += 1
    return None


def append_codex_table(codex_config: str, server: str, settings: JsonObject) -> str:
    candidate = codex_config + codex_table_entry(server, settings)
    try:
        tomllib.loads(candidate)
        return candidate
    except tomllib.TOMLDecodeError:
        pass
    close = _inline_mcp_servers_end(codex_config)
    if close is None:
        raise ValueError(
            f"Cannot append Codex MCP server `{server}` to `.codex/config.toml` without producing invalid TOML"
        )
    before = codex_config[:close].rstrip()
    sep = "" if before.endswith("{") else ", "
    entry = f"{toml_string(server)} = {toml_value(settings)}"
    updated = f"{before}{sep}{entry} {codex_config[close:]}"
    tomllib.loads(updated)
    return updated


def is_disabled_entry(settings: JsonObject) -> bool:
    return (
        settings.get("disabled") is True
        or settings.get("enabled") is False
        or settings.get("enabledTools") == []
        or settings.get("enabled_tools") == []
    )


def _contains_plugin_var(value: JsonValue) -> bool:
    if isinstance(value, str):
        return any(var in value for var in PLUGIN_VARS)
    if isinstance(value, list):
        return any(_contains_plugin_var(item) for item in value)
    if isinstance(value, dict):
        return any(_contains_plugin_var(item) for item in value.values())
    return False


def _uses_plugin_vars(settings: JsonObject) -> bool:
    return any(
        _contains_plugin_var(settings[key])
        for key in (
            "command",
            "args",
            "env",
            "cwd",
            "url",
            "serverUrl",
            "headers",
            "http_headers",
        )
        if key in settings
    )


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
        or is_disabled_entry(settings)
        or _uses_plugin_vars(settings)
        or any(bool(settings.get(key)) for key in CLAUDE_TOOL_FILTER_KEYS)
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
    if settings.get("oauth"):
        oauth = _valid_claude_oauth(settings.get("oauth"))
        if oauth is None:
            return None
        mirrored["oauth"] = oauth
    return mirrored


def codex_server_from_peer(settings: JsonValue) -> JsonObject | None:
    if (
        not isinstance(settings, dict)
        or is_disabled_entry(settings)
        or _uses_plugin_vars(settings)
        or bool(settings.get("tools"))
        or bool(settings.get("oauth"))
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


def _read_agy_server_maps(root: Path) -> list[JsonObject]:
    from agy_plugins import is_git_ignored, plugin_mcp_files

    maps: list[JsonObject] = []
    for name in (".agents/mcp_config.json", *plugin_mcp_files(root)):
        if is_git_ignored(root, name):
            continue
        path = root / name
        if not path.is_file():
            continue
        parsed = read_project_file(path, root)
        if isinstance(parsed, dict) and isinstance(
            found := parsed.get("mcpServers"), dict
        ):
            maps.append(found)
    return maps


def entries_disagree(first: JsonValue, second: JsonValue) -> bool:
    if (
        not isinstance(first, dict)
        or not isinstance(second, dict)
        or is_disabled_entry(first)
        or is_disabled_entry(second)
    ):
        return False
    t1 = _canonical_target(first)
    t2 = _canonical_target(second)
    return t1 is not None and t2 is not None and t1[0] != t2[0]


def _agreed_candidate(
    server: str, sources: list[JsonObject], convert: object
) -> JsonObject | None:
    from mcp_setup import retired_server

    assert callable(convert)
    first_mirrored: JsonObject | None = None
    seen_keys: set[tuple[object, ...]] = set()
    for source in sources:
        if server not in source:
            continue
        entry = source[server]
        if not isinstance(entry, dict) or retired_server(server, entry):
            continue
        mirrored = convert(entry)
        if not isinstance(mirrored, dict):
            continue
        if (target := _canonical_target(entry)) is not None:
            seen_keys.add(target[0])
        if first_mirrored is None:
            first_mirrored = mirrored
    if len(seen_keys) > 1:
        return None
    return first_mirrored


def _mirror_into_codex(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    codex_config: str,
    codex_existing: JsonObject,
    sources: list[JsonObject],
) -> str:
    from agy_plugins import resolved_config_path

    added = codex_config
    seen = set(codex_existing) | skip
    candidates = sorted({key for source in sources for key in source} - seen)
    for server in candidates:
        if (
            mirrored := _agreed_candidate(server, sources, codex_server_from_peer)
        ) is not None:
            added = append_codex_table(added, server, mirrored)
            seen.add(server)
    if added != codex_config:
        changes[resolved_config_path(root, ".codex/config.toml")] = added
    return added


def _mirror_into_claude(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    claude_current: JsonObject,
    sources: list[JsonObject],
) -> set[str]:
    from agy_plugins import resolved_config_path

    existing = claude_current.setdefault("mcpServers", {})
    if not isinstance(existing, dict):
        return set()
    before = json.dumps(claude_current)
    seen = set(existing) | skip
    added: set[str] = set()
    candidates = sorted({key for source in sources for key in source} - seen)
    for server in candidates:
        if (
            mirrored := _agreed_candidate(server, sources, claude_server_from_peer)
        ) is not None:
            existing[server] = mirrored
            seen.add(server)
            added.add(server)
    if json.dumps(claude_current) != before:
        changes[resolved_config_path(root, ".mcp.json")] = json_file(
            root, claude_current
        )
    return added


def mirror_peer_mcp_configs(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    claude_snapshot: JsonObject,
    codex_snapshot: JsonObject,
    claude_current: JsonObject,
    codex_config: str,
) -> tuple[str, set[str]]:
    from agy_plugins import is_git_ignored
    from supabase_setup import reject_unsafe_supabase_mcp

    claude_ignored = is_git_ignored(root, ".mcp.json")
    codex_ignored = is_git_ignored(root, ".codex/config.toml")
    tracked_claude = {} if claude_ignored else claude_snapshot
    tracked_codex = {} if codex_ignored else codex_snapshot
    agy_maps = _read_agy_server_maps(root)
    for agy_map in agy_maps:
        reject_unsafe_supabase_mcp(
            agy_map, ".agents/mcp_config.json", require_migration="supabase" in skip
        )
    if not codex_ignored:
        codex_config = _mirror_into_codex(
            root,
            changes,
            skip,
            codex_config,
            codex_snapshot,
            [tracked_claude, *agy_maps],
        )
    mirrored_claude: set[str] = set()
    if not claude_ignored:
        mirrored_claude = _mirror_into_claude(
            root,
            changes,
            skip,
            claude_current,
            [tracked_codex, *agy_maps],
        )
    return codex_config, mirrored_claude


def _toml_server_block(
    lines: list[str], server: str
) -> tuple[int, list[tuple[int, str]]]:
    prefixes = (
        f"[mcp_servers.{server}]",
        f"[mcp_servers.{toml_string(server)}]",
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


def _field_line(
    block: list[tuple[int, str]], is_toml: bool, keys: tuple[str, ...]
) -> int | None:
    for key in keys:
        for line_no, raw in block:
            stripped = raw.lstrip()
            if is_toml and stripped.startswith(key):
                if stripped[len(key) :].lstrip().startswith("="):
                    return line_no
            elif not is_toml and f'"{key}"' in stripped:
                at = stripped.find(f'"{key}"')
                if stripped[at + len(key) + 2 :].lstrip().startswith(":"):
                    return line_no
    return None


def _server_line(
    name: str,
    text: str,
    server: str,
    entry: JsonObject,
    focus: str = "",
) -> int:
    lines = text.splitlines()
    is_toml = name.endswith(".toml")
    header, block = (
        _toml_server_block(lines, server)
        if is_toml
        else _json_server_block(lines, server)
    )
    if focus == "command":
        return _field_line(block, is_toml, ("command",)) or header
    if focus == "cwd":
        return _field_line(block, is_toml, ("cwd",)) or header
    if focus == "url":
        return _field_line(block, is_toml, ("url", "serverUrl")) or header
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
        quoted = json.dumps(token, ensure_ascii=False)
        for line_no, raw in block:
            if quoted in raw or token in raw:
                return line_no
    return header


def _normalized_cwd(raw_cwd: JsonValue) -> str:
    text = nonempty_str(raw_cwd)
    if text is None:
        return "."
    return PurePosixPath(text).as_posix()


def _scrub_url(url: str) -> str:
    from secret_text import URL_CREDENTIAL_PARAM_KEYS, is_secret_value, key_words

    parsed = urlparse(url)
    host = (parsed.hostname or "").lower()
    try:
        port = parsed.port
    except ValueError:
        port = None
    netloc = f"{host}:{port}" if port is not None else host
    query_items = parse_qsl(parsed.query, keep_blank_values=True)
    scrubbed_query = urlencode(
        [
            (
                key,
                "<redacted>"
                if key.lower() in URL_CREDENTIAL_PARAM_KEYS
                or bool(set(key_words(key)) & SECRET_FLAG_WORDS)
                or is_secret_value(val, (key,))
                else val,
            )
            for key, val in query_items
        ]
    )
    return urlunparse((parsed.scheme, netloc, parsed.path, "", scrubbed_query, ""))


def _is_secret_flag(arg: str) -> bool:
    from secret_text import key_words

    cleaned = arg.lstrip("-")
    if not cleaned:
        return False
    return bool(set(key_words(cleaned)) & SECRET_FLAG_WORDS)


def _scrub_arg(arg: str, prev_secret_flag: bool) -> str:
    from secret_text import is_secret_value, key_words

    if prev_secret_flag:
        return "<redacted>"
    if "=" in arg:
        key, _, val = arg.partition("=")
        if (set(key_words(key.lstrip("-"))) & SECRET_FLAG_WORDS) or is_secret_value(
            val, (key,)
        ):
            return f"{key}=<redacted>"
    if is_secret_value(arg):
        return "<redacted>"
    return arg


def _scrub_stdio_display(command: str, args: tuple[str, ...], cwd: str) -> str:
    shown: list[str] = [command]
    expect_secret = False
    for arg in args:
        shown.append(_scrub_arg(arg, expect_secret))
        expect_secret = "=" not in arg and arg.startswith("-") and _is_secret_flag(arg)
    text = " ".join(shown)
    return f"{text} [cwd={cwd}]" if cwd != "." else text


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
        cwd = _normalized_cwd(entry.get("cwd"))
        return ("stdio", command, args, cwd), _scrub_stdio_display(command, args, cwd)
    assert url is not None
    parsed = urlparse(url)
    scheme = parsed.scheme.lower()
    host = (parsed.hostname or "").lower()
    try:
        port = parsed.port
    except ValueError:
        port = None
    if (scheme == "https" and port == 443) or (scheme == "http" and port == 80):
        port = None
    netloc = f"{host}:{port}" if port is not None else host
    path = "" if parsed.path in ("", "/") else parsed.path
    transport = (
        entry.get("type") if entry.get("type") in {"sse", "websocket"} else "http"
    )
    query = tuple(sorted(parse_qsl(parsed.query, keep_blank_values=True)))
    key = (transport, scheme, netloc, path, query)
    return key, _scrub_url(url)


def _resolve_alias_text(
    root: Path, texts: dict[str, str], names: set[str], name: str
) -> tuple[str, str] | None:
    if name in texts:
        return name, texts[name]
    if name not in names:
        return None
    path = root / name
    if not path.is_symlink():
        return None
    try:
        target = path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return None
    if target in texts:
        return target, texts[target]
    return None


def _parsed_mcp_sources(
    root: Path, texts: dict[str, str], names: list[str]
) -> tuple[dict[str, tuple[str, str, JsonObject]], set[str]]:
    name_set = set(names)
    parsed_files: dict[str, tuple[str, str, JsonObject]] = {}
    present_providers: set[str] = set()
    candidates = [(file, provider) for provider, file in PROVIDER_FILES.items()] + [
        (file, "agy") for file in sorted(name_set) if is_plugin_mcp_path(file)
    ]
    for logical, provider in candidates:
        resolved = _resolve_alias_text(root, texts, name_set, logical)
        if resolved is None:
            continue
        actual, content = resolved
        is_toml = logical.endswith(".toml")
        try:
            loaded = tomllib.loads(content) if is_toml else json.loads(content)
        except ValueError:
            continue
        servers = (
            loaded.get("mcp_servers" if is_toml else "mcpServers")
            if isinstance(loaded, dict)
            else None
        )
        if not isinstance(servers, dict):
            continue
        parsed_files[actual] = (provider, content, servers)
        present_providers.add(provider)
    return parsed_files, present_providers


def _compatible_for_provider(
    src_provider: str, target_provider: str, entry: JsonObject
) -> bool:
    from agy_plugins import agy_server_from_claude, agy_server_from_codex

    if is_disabled_entry(entry):
        return False
    if target_provider == "claude":
        return claude_server_from_peer(entry) is not None
    if target_provider == "codex":
        return codex_server_from_peer(entry) is not None
    if src_provider == "claude":
        return agy_server_from_claude(entry) is not None
    if src_provider == "codex":
        return agy_server_from_codex(entry) is not None
    return True


McpOccurrence = tuple[str, str, str, JsonObject]


def _collect_mcp_occurrences(
    parsed_files: dict[str, tuple[str, str, JsonObject]],
) -> dict[str, list[McpOccurrence]]:
    from mcp_setup import retired_server

    occurrences: dict[str, list[McpOccurrence]] = {}
    for fname, (provider, content, servers) in parsed_files.items():
        for server, entry in servers.items():
            if not isinstance(entry, dict) or retired_server(server, entry):
                continue
            occurrences.setdefault(server, []).append((fname, provider, content, entry))
    return occurrences


def _mutually_comparable(p1: str, e1: JsonObject, p2: str, e2: JsonObject) -> bool:
    if p1 == p2:
        return True
    return _compatible_for_provider(p1, p2, e1) and _compatible_for_provider(p2, p1, e2)


def _mismatch_focus(keys: list[tuple[object, ...]]) -> str:
    kinds = {key[0] for key in keys}
    if len(kinds) > 1:
        return ""
    if "stdio" in kinds:
        if len({key[1] for key in keys}) > 1:
            return "command"
        if len({key[3] for key in keys}) > 1:
            return "cwd"
        return "args"
    return "url"


def _target_mismatch_hits(occurrences: dict[str, list[McpOccurrence]]) -> list[str]:
    hits: list[str] = []
    for server in sorted(occurrences):
        active = [
            (fname, provider, content, entry, target[0], target[1])
            for fname, provider, content, entry in occurrences[server]
            if not is_disabled_entry(entry)
            and (target := _canonical_target(entry)) is not None
        ]
        involved: list[tuple[str, str, JsonObject, tuple[object, ...], str]] = []
        for idx, (f1, p1, c1, e1, k1, d1) in enumerate(active):
            if any(
                k1 != k2 and _mutually_comparable(p1, e1, p2, e2)
                for j, (_, p2, _, e2, k2, _) in enumerate(active)
                if j != idx
            ):
                involved.append((f1, c1, e1, k1, d1))
        if len(involved) < 2:
            continue
        focus = _mismatch_focus([item[3] for item in involved])
        members = ", ".join(
            f"{fname}:{_server_line(fname, content, server, entry, focus)} "
            f"`{disp.replace('(', '[').replace(')', ']')}`"
            for fname, content, entry, _, disp in involved
        )
        hits.append(f"server `{server}` differs across providers ({members})")
    return hits


def _missing_provider_hits(
    occurrences: dict[str, list[McpOccurrence]],
    present_providers: set[str],
) -> list[str]:
    hits: list[str] = []
    for server in sorted(occurrences):
        items = occurrences[server]
        providers_with = {provider for _, provider, _, _ in items}
        for target_provider in ("claude", "codex", "agy"):
            if (
                target_provider not in present_providers
                or target_provider in providers_with
            ):
                continue
            eligible = [
                (fname, content, entry)
                for fname, provider, content, entry in items
                if _compatible_for_provider(provider, target_provider, entry)
            ]
            if not eligible:
                continue
            target_file = PROVIDER_FILES[target_provider]
            if len(eligible) == 1:
                fname, content, entry = eligible[0]
                lno = _server_line(fname, content, server, entry)
                hits.append(
                    f"{fname}:{lno} server `{server}` is missing from {target_file}"
                )
            else:
                sources = ", ".join(
                    f"{fname}:{_server_line(fname, content, server, entry)}"
                    for fname, content, entry in eligible
                )
                hits.append(
                    f"server `{server}` is missing from {target_file} ({sources})"
                )
    return hits


def mcp_drift_hits(
    root: Path, texts: dict[str, str], names: list[str] | None = None
) -> list[str]:
    """Detect target/version mismatches and missing compatible MCP entries across present providers."""
    parsed_files, present_providers = _parsed_mcp_sources(
        root, texts, list(texts) if names is None else names
    )
    if len(parsed_files) < 2:
        return []
    occurrences = _collect_mcp_occurrences(parsed_files)
    hits = _target_mismatch_hits(occurrences)
    if len(present_providers) >= 2:
        hits.extend(_missing_provider_hits(occurrences, present_providers))
    return hits
