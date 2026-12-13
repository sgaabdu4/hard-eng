"""Cross-provider MCP drift detection and target-line attribution."""

import json
import tomllib

from gate_config import JsonObject
from mcp_sync import (
    PROVIDER_FILES,
    canonical_target,
    claude_server_from_peer,
    codex_server_from_peer,
    inline_mcp_servers_span,
    is_disabled_entry,
    is_plugin_mcp_path,
    skip_toml_string,
    toml_string,
)

MCP_DRIFT_HEADER = (
    "Cross-provider MCP drift: Keep `.mcp.json`, `.codex/config.toml`, "
    "`.agents/mcp_config.json`, and `.agents/plugins/<name>/mcp_config.json` "
    "aligned on the same command, args, cwd, or URL for each compatible server."
)

McpOccurrence = tuple[str, str, str, JsonObject]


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
