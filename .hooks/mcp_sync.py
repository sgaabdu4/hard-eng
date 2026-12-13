"""Cross-provider MCP translation, TOML serialization, mirroring, and drift detection."""

import json
import tomllib
from pathlib import Path, PurePosixPath
from urllib.parse import parse_qsl, urlencode, urlparse, urlunparse

from agy_plugins import (
    AGY_AUTH_PROVIDER,
    agy_server_from_claude,
    agy_server_from_codex,
    copy_stdio_fields,
    is_disabled_entry,
    is_git_ignored,
    is_plugin_mcp_path,
    is_symlink_destination,
    nonempty_str,
    peer_transport_target,
    read_agy_server_maps,
    string_dict,
    string_list,
    timeout_seconds,
    valid_agy_oauth,
)
from gate_config import JsonObject, JsonValue, json_file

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
HEADER_FLAGS = frozenset({"-h", "--header", "--headers"})
SECRET_HEADER_NAMES = frozenset(
    {
        "authorization",
        "x-api-key",
        "apikey",
        "x-auth-token",
        "cookie",
        "proxy-authorization",
    }
)
SECRET_VALUE_PREFIXES = ("bearer ", "basic ", "token ")
McpOccurrence = tuple[str, str, str, JsonObject]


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
    raise TypeError(f"Unsupported TOML value: {type(value).__name__}")


def codex_table_entry(server: str, settings: JsonObject) -> str:
    header = f"\n[mcp_servers.{toml_string(server)}]\n"
    return header + "".join(
        f"{key if _bare_toml_key(key) else toml_string(key)} = {toml_value(value)}\n"
        for key, value in settings.items()
    )


def inline_mcp_servers_span(text: str) -> tuple[int, int] | None:
    idx = 0
    length = len(text)
    while idx < length:
        line_start = idx
        line_end = text.find("\n", idx)
        if line_end < 0:
            line_end = length
        stripped = text[line_start:line_end].lstrip()
        if stripped.startswith("["):
            return None
        for key in ("mcp_servers", '"mcp_servers"', "'mcp_servers'"):
            if stripped.startswith(key):
                rest = stripped[len(key) :].lstrip()
                if rest.startswith("=") and rest[1:].lstrip().startswith("{"):
                    eq = text.find("=", line_start, line_end)
                    brace = text.find("{", eq + 1, line_end)
                    if brace >= 0 and (end := _matching_brace(text, brace)) is not None:
                        return line_start, end
                break
        idx = line_end + 1
    return None


def _inline_mcp_servers_end(text: str) -> int | None:
    span = inline_mcp_servers_span(text)
    return span[1] if span is not None else None


def skip_toml_string(text: str, pos: int) -> int:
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
            pos = skip_toml_string(text, pos)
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
    sep = " " if before.endswith(("{", ",")) else ", "
    entry = f"{toml_string(server)} = {toml_value(settings)}"
    updated = f"{before}{sep}{entry} {codex_config[close:]}"
    tomllib.loads(updated)
    return updated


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


def entries_disagree(first: JsonValue, second: JsonValue) -> bool:
    if (
        not isinstance(first, dict)
        or not isinstance(second, dict)
        or is_disabled_entry(first)
        or is_disabled_entry(second)
    ):
        return False
    t1 = canonical_target(first)
    t2 = canonical_target(second)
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
        if (target := canonical_target(entry)) is not None:
            seen_keys.add(target[0])
        if first_mirrored is None:
            first_mirrored = mirrored
    if len(seen_keys) > 1:
        return None
    return first_mirrored


def _mirror_into_codex(
    changes: dict[str, str],
    skip: set[str],
    codex_config: str,
    codex_existing: JsonObject,
    sources: list[JsonObject],
) -> str:
    added = codex_config
    seen = set(codex_existing) | skip
    candidates = sorted({key for source in sources for key in source} - seen)
    for server in candidates:
        if (
            mirrored := _agreed_candidate(server, sources, codex_server_from_peer)
        ) is not None:
            added = append_codex_table(added, server, mirrored)
    if added != codex_config:
        changes[".codex/config.toml"] = added
    return added


def _mirror_into_claude(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    claude_current: JsonObject,
    claude_existing: JsonObject,
    sources: list[JsonObject],
) -> set[str]:
    before = json.dumps(claude_current)
    seen = set(claude_existing) | skip
    added: set[str] = set()
    candidates = sorted({key for source in sources for key in source} - seen)
    for server in candidates:
        if (
            mirrored := _agreed_candidate(server, sources, claude_server_from_peer)
        ) is not None:
            claude_existing[server] = mirrored
            added.add(server)
    if json.dumps(claude_current) != before:
        changes[".mcp.json"] = json_file(root, claude_current)
    return added


def mirror_peer_mcp_configs(
    root: Path,
    changes: dict[str, str],
    skip: set[str],
    claude_snapshot: JsonObject,
    codex_snapshot: JsonObject,
    claude_current: JsonObject,
    claude_existing: JsonObject,
    codex_config: str,
) -> tuple[str, set[str]]:
    from supabase_setup import reject_unsafe_supabase_mcp

    claude_ignored = is_git_ignored(root, ".mcp.json")
    codex_ignored = is_git_ignored(root, ".codex/config.toml")
    tracked_claude = {} if claude_ignored else claude_snapshot
    tracked_codex = {} if codex_ignored else codex_snapshot
    agy_maps = read_agy_server_maps(root)
    for agy_map in agy_maps:
        reject_unsafe_supabase_mcp(
            agy_map, ".agents/mcp_config.json", require_migration="supabase" in skip
        )
    if not codex_ignored and not is_symlink_destination(root, ".codex/config.toml"):
        codex_config = _mirror_into_codex(
            changes,
            skip,
            codex_config,
            codex_snapshot,
            [tracked_claude, *agy_maps],
        )
    mirrored_claude: set[str] = set()
    if not claude_ignored and not is_symlink_destination(root, ".mcp.json"):
        mirrored_claude = _mirror_into_claude(
            root,
            changes,
            skip,
            claude_current,
            claude_existing,
            [tracked_codex, *agy_maps],
        )
    return codex_config, mirrored_claude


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


def _scrub_header_value(arg: str) -> str | None:
    from secret_text import is_secret_value

    if ":" not in arg:
        return None
    hdr, _, val = arg.partition(":")
    if val.startswith("//"):
        return None
    hdr_clean = hdr.strip().lower()
    val_clean = val.strip()
    if (
        hdr_clean in SECRET_HEADER_NAMES
        or val_clean.lower().startswith(SECRET_VALUE_PREFIXES)
        or is_secret_value(val_clean, (hdr_clean,))
    ):
        return f"{hdr}: <redacted>"
    return None


def _redact_header_arg(val: str) -> str:
    if ":" in val and not val.partition(":")[2].startswith("//"):
        hdr, _, _ = val.partition(":")
        return f"{hdr}: <redacted>"
    return "<redacted>"


def _scrub_arg(arg: str, prev_secret_flag: bool, prev_header_flag: bool) -> str:
    from secret_text import is_secret_value, key_words

    if prev_secret_flag:
        return "<redacted>"
    if prev_header_flag:
        return _redact_header_arg(arg)
    if "=" in arg:
        key, _, val = arg.partition("=")
        if key.lower() in HEADER_FLAGS:
            return f"{key}={_redact_header_arg(val)}"
        if (set(key_words(key.lstrip("-"))) & SECRET_FLAG_WORDS) or is_secret_value(
            val, (key,)
        ):
            return f"{key}=<redacted>"
    if (scrubbed := _scrub_header_value(arg)) is not None:
        return scrubbed
    if is_secret_value(arg):
        return "<redacted>"
    return arg


def _scrub_stdio_display(command: str, args: tuple[str, ...], cwd: str) -> str:
    shown: list[str] = [command]
    expect_secret = False
    expect_header = False
    for arg in args:
        shown.append(_scrub_arg(arg, expect_secret, expect_header))
        is_flag = "=" not in arg and arg.startswith("-")
        expect_secret = is_flag and _is_secret_flag(arg)
        expect_header = is_flag and arg.lower() in HEADER_FLAGS
    text = " ".join(shown)
    return f"{text} [cwd={cwd}]" if cwd != "." else text


def canonical_target(entry: JsonObject) -> tuple[tuple[object, ...], str] | None:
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


def _read_toml_key(text: str, pos: int, limit: int) -> tuple[str, int] | None:
    if pos >= limit:
        return None
    if text[pos] in {'"', "'"}:
        end = skip_toml_string(text, pos)
        raw = text[pos:end]
        if len(raw) < 2 or raw[-1] != raw[0]:
            return None
        try:
            key = json.loads(raw) if raw[0] == '"' else raw[1:-1]
        except ValueError:
            return None
        return (key, end) if isinstance(key, str) else None
    end = pos
    while end < limit and (text[end].isalnum() or text[end] in "-_"):
        end += 1
    return (text[pos:end], end) if end > pos else None


def _skip_inline_value(text: str, pos: int, limit: int) -> int:
    depth = 0
    while pos < limit:
        ch = text[pos]
        if ch in {'"', "'"}:
            pos = skip_toml_string(text, pos)
            continue
        if ch in "{[":
            depth += 1
        elif ch in "}]":
            if depth == 0:
                return pos
            depth -= 1
        elif ch == "," and depth == 0:
            return pos
        pos += 1
    return pos


def _inline_toml_server_block(
    text: str, lines: list[str], server: str
) -> tuple[int, list[tuple[int, str]]] | None:
    span = inline_mcp_servers_span(text)
    if span is None:
        return None
    span_start, span_end = span
    open_brace = text.find("{", span_start, span_end)
    if open_brace < 0:
        return None
    pos = open_brace + 1
    while pos < span_end:
        while pos < span_end and text[pos] in " \t\r\n,":
            pos += 1
        parsed = _read_toml_key(text, pos, span_end)
        if parsed is None:
            break
        key, eq_pos = parsed
        while eq_pos < span_end and text[eq_pos] in " \t":
            eq_pos += 1
        if eq_pos >= span_end or text[eq_pos] != "=":
            break
        val_start = eq_pos + 1
        while val_start < span_end and text[val_start] in " \t":
            val_start += 1
        val_end = _skip_inline_value(text, val_start, span_end)
        if key == server:
            start_line = text.count("\n", 0, pos) + 1
            end_line = text.count("\n", 0, max(pos, val_end - 1)) + 1
            return start_line, [
                (ln, lines[ln - 1]) for ln in range(start_line, end_line + 1)
            ]
        pos = val_end
    return None


def _table_entry_block(
    lines: list[str], server: str
) -> tuple[int, list[tuple[int, str]]] | None:
    in_section = False
    key_forms = (server, toml_string(server), f"'{server}'")
    matched: list[tuple[int, str]] = []
    depth = 0
    for idx, raw in enumerate(lines):
        if depth > 0:
            matched.append((idx + 1, raw))
            delta, _ = _delimiter_line_delta(raw, True, "{[", "}]")
            depth = max(0, depth + delta)
            continue
        stripped = raw.strip()
        if stripped.startswith("["):
            if in_section:
                break
            in_section = stripped.startswith("[mcp_servers]")
            continue
        if not in_section:
            continue
        for form in key_forms:
            if stripped.startswith(form):
                rest = stripped[len(form) :].lstrip()
                if rest.startswith(("=", ".")):
                    matched.append((idx + 1, raw))
                    delta, _ = _delimiter_line_delta(rest, True, "{[", "}]")
                    depth = max(0, delta)
                break
    return (matched[0][0], matched) if matched else None


def _toml_server_block(
    text: str, lines: list[str], server: str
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
    if start >= 0:
        block: list[tuple[int, str]] = [(start + 1, lines[start])]
        for idx in range(start + 1, len(lines)):
            if lines[idx].lstrip().startswith("["):
                break
            block.append((idx + 1, lines[idx]))
        return start + 1, block
    if (inline := _inline_toml_server_block(text, lines, server)) is not None:
        return inline
    if (table_entry := _table_entry_block(lines, server)) is not None:
        return table_entry
    return 1, []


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


def _delimiter_line_delta(
    segment: str, is_toml: bool, open_chars: str, close_chars: str
) -> tuple[int, bool]:
    delta = 0
    seen = False
    pos = 0
    length = len(segment)
    while pos < length:
        ch = segment[pos]
        if ch in {'"', "'"}:
            pos = skip_toml_string(segment, pos)
            continue
        if is_toml and ch == "#":
            break
        if ch in open_chars:
            delta += 1
            seen = True
        elif ch in close_chars:
            delta -= 1
        pos += 1
    return delta, seen


def _bracket_span(
    block: list[tuple[int, str]], start_idx: int, col: int, is_toml: bool
) -> list[int]:
    depth = 0
    seen = False
    span: list[int] = []
    for idx in range(start_idx, len(block)):
        line_no, raw = block[idx]
        segment = raw[col:] if idx == start_idx else raw
        delta, line_seen = _delimiter_line_delta(segment, is_toml, "[", "]")
        depth += delta
        seen = seen or line_seen
        span.append(line_no)
        if seen and depth <= 0:
            break
    return span


def _toml_field_sep(raw: str, stripped: str, key: str, server: str) -> int:
    key_forms = (key, f'"{key}"', f"'{key}'")
    srv_forms = (server, toml_string(server), f"'{server}'")
    forms = (*key_forms, *(f"{sf}.{kf}" for sf in srv_forms for kf in key_forms))
    for form in forms:
        if stripped.startswith(form):
            rest = stripped[len(form) :].lstrip()
            if rest.startswith("="):
                return raw.find("=", len(raw) - len(stripped) + len(form))
            return -1
    return -1


def _field_span(
    block: list[tuple[int, str]], is_toml: bool, key: str, server: str
) -> list[int]:
    for idx, (line_no, raw) in enumerate(block):
        stripped = raw.lstrip()
        if is_toml:
            sep_col = _toml_field_sep(raw, stripped, key, server)
        else:
            token = f'"{key}"'
            sep_col = -1
            if (at := raw.find(token)) >= 0:
                rest = raw[at + len(token) :].lstrip()
                if rest.startswith(":"):
                    sep_col = raw.find(":", at + len(token))
        if sep_col < 0:
            continue
        if key == "args":
            return _bracket_span(block, idx, sep_col + 1, is_toml)
        return [line_no]
    return []


def _target_lines(name: str, text: str, server: str, entry: JsonObject) -> list[int]:
    lines = text.splitlines()
    is_toml = name.endswith(".toml")
    header, block = (
        _toml_server_block(text, lines, server)
        if is_toml
        else _json_server_block(lines, server)
    )
    primary = ("command",) if entry.get("command") else ("url", "serverUrl")
    extras = ("args", "cwd") if entry.get("command") else ("type",)
    primary_lines: list[int] = []
    for key in primary:
        primary_lines.extend(_field_span(block, is_toml, key, server))
    if not primary_lines:
        return sorted({ln for ln, _ in block}) if block else [header]
    found = list(primary_lines)
    for key in extras:
        found.extend(_field_span(block, is_toml, key, server))
    return sorted(set(found))


def _server_line(name: str, text: str, server: str, entry: JsonObject) -> int:
    return _target_lines(name, text, server, entry)[0]


def _parsed_mcp_sources(
    texts: dict[str, str],
) -> tuple[list[McpOccurrence], set[str]]:
    sources: list[McpOccurrence] = []
    present_providers: set[str] = set()
    candidates = [(file, provider) for provider, file in PROVIDER_FILES.items()] + [
        (file, "agy") for file in sorted(texts) if is_plugin_mcp_path(file)
    ]
    for fname, provider in candidates:
        if fname not in texts:
            continue
        content = texts[fname]
        is_toml = fname.endswith(".toml")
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
        sources.append((fname, provider, content, servers))
        present_providers.add(provider)
    return sources, present_providers


def _compatible_for_provider(
    src_provider: str, target_provider: str, entry: JsonObject
) -> bool:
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


def _collect_mcp_occurrences(
    sources: list[McpOccurrence],
) -> dict[str, list[McpOccurrence]]:
    from mcp_setup import retired_server

    occurrences: dict[str, list[McpOccurrence]] = {}
    for fname, provider, content, servers in sources:
        for server, entry in servers.items():
            if not isinstance(entry, dict) or retired_server(server, entry):
                continue
            occurrences.setdefault(server, []).append((fname, provider, content, entry))
    return occurrences


def _mutually_comparable(p1: str, e1: JsonObject, p2: str, e2: JsonObject) -> bool:
    if p1 == p2:
        return True
    return _compatible_for_provider(p1, p2, e1) and _compatible_for_provider(p2, p1, e2)


def _format_mismatch_members(
    server: str, involved: list[tuple[str, str, JsonObject, str]]
) -> str:
    parts: list[str] = []
    for fname, content, entry, disp in involved:
        safe = disp.replace("(", "[").replace(")", "]")
        line_nos = _target_lines(fname, content, server, entry)
        parts.extend(f"{fname}:{ln}" for ln in line_nos[:-1])
        parts.append(f"{fname}:{line_nos[-1]} `{safe}`")
    return ", ".join(parts)


def _target_mismatch_hits(occurrences: dict[str, list[McpOccurrence]]) -> list[str]:
    hits: list[str] = []
    for server in sorted(occurrences):
        active = [
            (fname, provider, content, entry, target[0], target[1])
            for fname, provider, content, entry in occurrences[server]
            if not is_disabled_entry(entry)
            and (target := canonical_target(entry)) is not None
        ]
        involved: list[tuple[str, str, JsonObject, str]] = []
        seen_files: set[str] = set()
        for idx, (f1, p1, c1, e1, k1, d1) in enumerate(active):
            if f1 in seen_files:
                continue
            if any(
                f1 != f2 and k1 != k2 and _mutually_comparable(p1, e1, p2, e2)
                for j, (f2, p2, _, e2, k2, _) in enumerate(active)
                if j != idx
            ):
                seen_files.add(f1)
                involved.append((f1, c1, e1, d1))
        if len(involved) < 2:
            continue
        members = _format_mismatch_members(server, involved)
        hits.append(f"server `{server}` differs across providers ({members})")
    return hits


def _eligible_missing_sources(
    items: list[McpOccurrence],
    providers_with: set[str],
    target_provider: str,
    has_standalone_agy: bool,
) -> list[tuple[str, str, JsonObject]]:
    source_items = (
        [item for item in items if item[1] == "claude"]
        if target_provider == "agy"
        and has_standalone_agy
        and "claude" in providers_with
        else items
    )
    return [
        (fname, content, entry)
        for fname, provider, content, entry in source_items
        if _compatible_for_provider(provider, target_provider, entry)
    ]


def _missing_provider_hits(
    occurrences: dict[str, list[McpOccurrence]],
    present_providers: set[str],
    has_standalone_agy: bool,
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
            eligible = _eligible_missing_sources(
                items, providers_with, target_provider, has_standalone_agy
            )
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


def mcp_drift_hits(texts: dict[str, str]) -> list[str]:
    """Detect target/version mismatches and missing compatible MCP entries across present providers."""
    sources, present_providers = _parsed_mcp_sources(texts)
    if len(sources) < 2:
        return []
    occurrences = _collect_mcp_occurrences(sources)
    hits = _target_mismatch_hits(occurrences)
    if len(present_providers) >= 2:
        hits.extend(
            _missing_provider_hits(
                occurrences, present_providers, ".agents/mcp_config.json" in texts
            )
        )
    return hits
