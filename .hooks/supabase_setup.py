"""Conditional Supabase detection, MCP configuration, and SQL RLS auth checking."""

import ast
import ipaddress
import json
import os
import re
import sys
import tomllib
from collections.abc import Iterable
from pathlib import Path, PurePosixPath
from urllib.parse import parse_qsl, urlparse

from gate_config import JsonObject, nonproduction_source
from project_files import read_project_file
from source_scan import SLASH, scanned_spans

SUPABASE_CLOUD_MCP_URL = "https://mcp.supabase.com/mcp"
SUPABASE_CONFIG_NAMES = frozenset({"config.toml", "config.jsonc"})
SUPABASE_PROJECT_REF = re.compile(r"^[a-z0-9][a-z0-9-]{1,62}$")
SUPABASE_FEATURES = re.compile(r"^[a-z][a-z0-9_-]*(?:,[a-z][a-z0-9_-]*)*$")
SUPABASE_JS_PKG = (
    r"(?:(?:npm|jsr):|https://(?:esm\.sh|cdn\.jsdelivr\.net/npm|unpkg\.com)/)?"
    r"@supabase/(?:supabase-js|ssr|auth-helpers-[\w-]+)(?:@[^'\"`$]+)?"
)
SUPABASE_SPEC = re.compile(rf"^{SUPABASE_JS_PKG}(?:/.*)?$")
SUPABASE_JS_IMPORT = re.compile(
    rf"(?:(?:from|import)\s+['\"]{SUPABASE_JS_PKG}['\"]"
    rf"|\bimport\s*\(\s*(?:['\"]{SUPABASE_JS_PKG}['\"]|`{SUPABASE_JS_PKG}`)\s*(?:,|\))"
    rf"|\brequire\s*\(\s*['\"]@supabase/(?:supabase-js|ssr|auth-helpers-[\w-]+)['\"]\s*\)"
    r"|\b(?:import|export)\s+['\"]package:supabase(?:_flutter)?/)"
)
JS_MODULE_SPEC = re.compile(
    r"(?:(?:from|import)\s+['\"]([^'\"\n]+)['\"]"
    r"|\bimport\s*\(\s*(?:['\"]([^'\"\n]+)['\"]|`([^`$\n]+)`)\s*(?:,|\))"
    r"|\brequire\s*\(\s*['\"]([^'\"\n]+)['\"]\s*\))"
)
SUPABASE_PY_FALLBACK = re.compile(
    r"^\s*(?:from\s+supabase(?:\.\w+)*\s+import\b|import\s+(?:[\w.]+(?:\s+as\s+\w+)?\s*,\s*)*supabase\b)",
    re.MULTILINE,
)
DOLLAR_TAG = re.compile(r"\$(?:[A-Za-z_][A-Za-z0-9_]*)?\$")
SQL_WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
RLS_AUTH_FUNCTIONS = frozenset({"uid", "jwt", "role"})
RLS_AUTH_HEADER = (
    "HE-HOT-PATH: Wrap auth.uid(), auth.jwt() and auth.role() in (SELECT ...) "
    "inside CREATE/ALTER POLICY so Postgres caches the result once per query instead of per row."
)
MCP_FILES = (
    (".mcp.json", "mcpServers"),
    (".codex/config.toml", "mcp_servers"),
    (".agents/mcp_config.json", "mcpServers"),
)
CLOUD_MCP_KEYS: dict[str, frozenset[str]] = {
    ".mcp.json": frozenset({"type", "url"}),
    ".codex/config.toml": frozenset(
        {
            "url",
            "enabled_tools",
            "disabled_tools",
            "tool_timeout_sec",
            "startup_timeout_sec",
        }
    ),
    ".agents/mcp_config.json": frozenset({"serverUrl", "url", "disabledTools"}),
}
LOCAL_SUPABASE_HOSTS = frozenset({"localhost", "127.0.0.1", "::1", "0.0.0.0"})
LOCAL_SUPABASE_SUFFIXES = (".local", ".localhost", ".internal", ".test", ".home.arpa")
ALLOWED_SCHEMAS = frozenset({"auth", "pg_catalog"})
CLAUSE_KEYWORDS = frozenset(
    {
        "from",
        "where",
        "join",
        "inner",
        "left",
        "right",
        "full",
        "outer",
        "cross",
        "natural",
        "on",
        "using",
        "group",
        "order",
        "by",
        "asc",
        "desc",
        "nulls",
        "first",
        "last",
        "having",
        "limit",
        "offset",
        "fetch",
        "next",
        "rows",
        "only",
        "union",
        "intersect",
        "except",
        "all",
        "any",
        "some",
        "exists",
    }
)
ALIAS_STOP_WORDS = CLAUSE_KEYWORDS | frozenset({"set", "for", "window", "lateral"})
INITPLAN_SAFE_WORDS = frozenset(
    {
        "select",
        "null",
        "true",
        "false",
        "and",
        "or",
        "not",
        "is",
        "in",
        "like",
        "ilike",
        "between",
        "case",
        "when",
        "then",
        "else",
        "end",
        "as",
        "cast",
        "distinct",
        "array",
        "text",
        "uuid",
        "int",
        "int2",
        "int4",
        "int8",
        "integer",
        "bigint",
        "smallint",
        "numeric",
        "decimal",
        "real",
        "float",
        "float4",
        "float8",
        "boolean",
        "bool",
        "json",
        "jsonb",
        "varchar",
        "char",
        "character",
        "varying",
        "timestamptz",
        "timestamp",
        "date",
        "time",
        "interval",
        "regrole",
        "double",
        "precision",
        "with",
        "without",
        "zone",
        "current_user",
        "session_user",
        "current_role",
    }
)


def is_supabase_config(relative: Path | PurePosixPath) -> bool:
    """True for supabase/config.toml or supabase/config.jsonc at any depth."""
    return (
        relative.name in SUPABASE_CONFIG_NAMES
        and len(relative.parts) >= 2
        and relative.parts[-2] == "supabase"
    )


def _alias_flags(mapping: object) -> dict[str, bool]:
    if not isinstance(mapping, dict):
        return {}
    return {
        key.rstrip("/"): SUPABASE_SPEC.match(value) is not None
        for key, value in mapping.items()
        if isinstance(key, str) and isinstance(value, str)
    }


def _collect_alias_scopes(
    imports_root: Path,
    scopes_base: Path,
    config: dict[str, object],
    root_resolved: Path,
    out: list[tuple[Path, bool, bool, dict[str, bool]]],
) -> None:
    if top := _alias_flags(config.get("imports")):
        out.append((imports_root, False, True, top))
    scopes = config.get("scopes")
    if not isinstance(scopes, dict):
        return
    for prefix, mapping in scopes.items():
        if not isinstance(prefix, str) or prefix.startswith(
            ("http://", "https://", "data:")
        ):
            continue
        if not (scoped := _alias_flags(mapping)):
            continue
        target = (scopes_base / prefix).resolve()
        if target.is_relative_to(root_resolved):
            out.append((target, True, prefix.endswith("/"), scoped))


def supabase_deno_alias_scopes(
    root: Path, files: Iterable[Path]
) -> list[tuple[Path, bool, bool, dict[str, bool]]]:
    """Collect scoped Deno import-map aliases (including external importMap files and exact vs prefix scopes)."""
    from untrusted_input import jsonc_config

    root_resolved = root.resolve()
    found: list[tuple[Path, bool, bool, dict[str, bool]]] = []
    for path in files:
        if path.name not in {"deno.json", "deno.jsonc"}:
            continue
        relative = path.relative_to(root)
        if nonproduction_source(relative) or {".agents", ".claude", ".hooks"} & set(
            relative.parts
        ):
            continue
        try:
            config = jsonc_config(path.name, path.read_text(errors="replace"))
        except (OSError, ValueError, TypeError):
            continue
        base = path.parent.resolve()
        _collect_alias_scopes(base, base, config, root_resolved, found)
        imp_map = (
            config.get("importMap")
            if "imports" not in config and "scopes" not in config
            else None
        )
        if isinstance(imp_map, str) and not imp_map.startswith(("http://", "https://")):
            map_path = (path.parent / imp_map).resolve()
            if map_path.is_relative_to(root_resolved) and map_path.is_file():
                try:
                    map_cfg = jsonc_config(
                        map_path.name, map_path.read_text(errors="replace")
                    )
                except (OSError, ValueError, TypeError):
                    continue
                _collect_alias_scopes(
                    base, map_path.parent.resolve(), map_cfg, root_resolved, found
                )
    return found


def deno_aliases_for(
    path: Path, scopes: list[tuple[Path, bool, bool, dict[str, bool]]]
) -> frozenset[str]:
    """Return Supabase Deno import-map aliases active for a file after applying more specific overrides."""
    if not scopes:
        return frozenset()
    resolved = path.resolve()
    matching = [
        item
        for item in scopes
        if resolved == item[0] or (item[2] and resolved.is_relative_to(item[0]))
    ]
    matching.sort(key=lambda item: (len(item[0].parts), item[1], not item[2]))
    effective: dict[str, bool] = {}
    for _, _, _, mapping in matching:
        effective.update(mapping)
    return frozenset(key for key, is_sb in effective.items() if is_sb)


def _python_imports_supabase(source: str) -> bool:
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return SUPABASE_PY_FALLBACK.search(source) is not None
    for node in ast.walk(tree):
        if isinstance(node, ast.Import) and any(
            alias.name == "supabase" or alias.name.startswith("supabase.")
            for alias in node.names
        ):
            return True
        if (
            isinstance(node, ast.ImportFrom)
            and node.module is not None
            and (node.module == "supabase" or node.module.startswith("supabase."))
        ):
            return True
    return False


def _slash_imports_supabase(
    source: str, suffix: str, aliases: frozenset[str] = frozenset()
) -> bool:
    spans = [(start, end) for _, start, end, _ in scanned_spans(source, suffix)]
    for match in SUPABASE_JS_IMPORT.finditer(source):
        pos = match.start()
        if not any(start <= pos < end for start, end in spans):
            return True
    if not aliases:
        return False
    for match in JS_MODULE_SPEC.finditer(source):
        pos = match.start()
        if any(start <= pos < end for start, end in spans):
            continue
        spec = next((group for group in match.groups() if group), "")
        if spec in aliases or any(spec.startswith(f"{alias}/") for alias in aliases):
            return True
    return False


def uses_supabase(
    source: str, suffix: str = "", aliases: frozenset[str] = frozenset()
) -> bool:
    if "supabase" not in source and not any(alias in source for alias in aliases):
        return False
    if suffix == ".py":
        return _python_imports_supabase(source)
    if suffix in SLASH:
        return _slash_imports_supabase(source, suffix, aliases)
    return SUPABASE_JS_IMPORT.search(source) is not None or _python_imports_supabase(
        source
    )


def _valid_cloud_param(key: str, value: str) -> bool:
    if key == "project_ref":
        return SUPABASE_PROJECT_REF.fullmatch(value) is not None
    if key == "read_only":
        return value in {"true", "false"}
    if key == "features":
        return SUPABASE_FEATURES.fullmatch(value) is not None
    return False


def supabase_cloud_url(value: object) -> bool:
    if not isinstance(value, str) or "#" in value:
        return False
    parsed = urlparse(value)
    if (
        parsed.scheme != "https"
        or parsed.netloc != "mcp.supabase.com"
        or parsed.path not in {"/mcp", "/mcp/"}
        or parsed.username
        or parsed.password
        or parsed.port is not None
        or parsed.fragment
    ):
        return False
    if not parsed.query:
        return True
    pairs = parse_qsl(parsed.query, keep_blank_values=True)
    seen: set[str] = set()
    for key, param_value in pairs:
        if key in seen or not _valid_cloud_param(key, param_value):
            return False
        seen.add(key)
    return True


def _canonical_cloud_url(url: str) -> tuple[str, tuple[tuple[str, str], ...]]:
    parsed = urlparse(url)
    params = tuple(sorted(parse_qsl(parsed.query, keep_blank_values=True)))
    return parsed.path.rstrip("/"), params


def supabase_cloud_host(url_value: str) -> bool:
    endpoint = urlparse(url_value)
    if endpoint.scheme not in {"http", "https"} or not endpoint.hostname:
        raise ValueError("SUPABASE_URL must be the deployed HTTP(S) endpoint")
    host = endpoint.hostname
    return host == "supabase.co" or host.endswith(".supabase.co")


def _supabase_url_project_ref(url_value: str) -> str | None:
    host = urlparse(url_value).hostname or ""
    if not host.endswith(".supabase.co"):
        return None
    prefix = host.removesuffix(".supabase.co")
    if "." in prefix or SUPABASE_PROJECT_REF.fullmatch(prefix) is None:
        return None
    return prefix


def _is_local_or_internal_supabase_url(url_value: str) -> bool:
    endpoint = urlparse(url_value)
    host = (endpoint.hostname or "").lower().rstrip(".")
    try:
        ipaddress.ip_address(host)
        return True
    except ValueError:
        pass
    return (
        endpoint.scheme == "http"
        or host in LOCAL_SUPABASE_HOSTS
        or host.endswith(LOCAL_SUPABASE_SUFFIXES)
    )


def _legacy_stdio(server: JsonObject) -> bool:
    command = server.get("command")
    args = server.get("args")
    if isinstance(command, str) and "@supabase/mcp-server-supabase" in command:
        return True
    return isinstance(args, list) and any(
        isinstance(arg, str) and "@supabase/mcp-server-supabase" in arg for arg in args
    )


def reject_unsafe_supabase_mcp(servers: object, source: str) -> None:
    """Refuse legacy stdio Supabase MCP entries or unsafe mcp.supabase.com URLs under any server name."""
    if not isinstance(servers, dict):
        return
    for name, entry in servers.items():
        if not isinstance(entry, dict):
            continue
        if _legacy_stdio(entry):
            raise ValueError(
                f"Legacy Supabase stdio entry {name!r} in {source} is not supported; "
                "remove @supabase/mcp-server-supabase and migrate to Cloud OAuth or ./scripts/supabase-mcp"
            )
        for key in ("url", "serverUrl"):
            val = entry.get(key)
            if (
                isinstance(val, str)
                and (urlparse(val).hostname or "").lower() == "mcp.supabase.com"
            ):
                _validate_url_entry(source, entry)
                break


def _url_project_ref(url: str) -> str | None:
    for key, value in parse_qsl(urlparse(url).query, keep_blank_values=True):
        if key == "project_ref" and value:
            return value
    return None


def _raw_supabase_entries(root: Path) -> list[tuple[str, JsonObject]]:
    found: list[tuple[str, JsonObject]] = []
    for name, section in MCP_FILES:
        path = root / name
        if not path.is_file():
            continue
        parsed = read_project_file(
            path, root, tomllib.loads if name.endswith(".toml") else json.loads
        )
        servers = parsed.get(section, {})
        reject_unsafe_supabase_mcp(servers, name)
        if not isinstance(servers, dict) or "supabase" not in servers:
            continue
        entry = servers["supabase"]
        if not isinstance(entry, dict):
            raise TypeError(
                f"Unsupported existing Supabase MCP entry in {name}; expected an object"
            )
        found.append((name, entry))
    return found


def _validate_url_entry(host_file: str, server: JsonObject) -> None:
    url = server.get("url")
    server_url = server.get("serverUrl")
    if host_file in {".mcp.json", ".codex/config.toml"} and "serverUrl" in server:
        raise ValueError(
            f"Unsupported existing Supabase MCP entry in {host_file}; use 'url' instead of 'serverUrl'"
        )
    allowed_keys = CLOUD_MCP_KEYS.get(host_file, frozenset({"type", "url"}))
    if unexpected := sorted(set(server) - allowed_keys):
        raise ValueError(
            f"Unsupported existing Supabase MCP entry in {host_file}; remove unsupported fields ({', '.join(unexpected)}) so no credentials are stored in tracked MCP config"
        )
    if url is not None and server_url is not None and url != server_url:
        raise ValueError(
            f"Unsupported existing Supabase MCP entry in {host_file}; resolve or migrate it before setup"
        )
    chosen = url if url is not None else server_url
    transport = server.get("type")
    if transport not in (None, "http") or not supabase_cloud_url(chosen):
        raise ValueError(
            f"Unsupported existing Supabase MCP entry in {host_file}; resolve or migrate it before setup"
        )


def _validate_existing_entries(
    root: Path, entries: list[tuple[str, JsonObject]]
) -> None:
    from mcp_setup import repository_launcher

    for host_file, server in entries:
        if _legacy_stdio(server):
            raise ValueError(
                "Legacy Supabase stdio entry needs Cloud OAuth or the repository secret-loading "
                "launcher ./scripts/supabase-mcp; preserve settings and migrate before setup"
            )
        if server.get("url") is not None or server.get("serverUrl") is not None:
            _validate_url_entry(host_file, server)
            continue
        transport = server.get("type")
        if (
            (host_file.endswith(".toml") and "type" in server)
            or transport not in (None, "stdio")
            or repository_launcher(root, server.get("command")) is None
        ):
            raise ValueError(
                f"Unsupported existing Supabase MCP entry in {host_file}; resolve or migrate it before setup"
            )


def _apply_project_ref(
    by_key: dict[tuple[str, tuple[tuple[str, str], ...]], str],
    project_ref: str,
    host_ref: str | None,
) -> None:
    if SUPABASE_PROJECT_REF.fullmatch(project_ref) is None:
        raise ValueError(
            "SUPABASE_PROJECT_REF must contain only lowercase letters, digits and hyphens"
        )
    if host_ref is not None and host_ref != project_ref:
        raise ValueError(
            "Conflicting SUPABASE_URL and SUPABASE_PROJECT_REF; resolve the intended project before setup"
        )
    if not by_key:
        default = f"{SUPABASE_CLOUD_MCP_URL}?project_ref={project_ref}&read_only=true"
        by_key[_canonical_cloud_url(default)] = default
    elif any(_url_project_ref(url) != project_ref for url in by_key.values()):
        raise ValueError(
            "Conflicting SUPABASE_PROJECT_REF and Supabase MCP URL; resolve the intended project before setup"
        )


def _resolve_cloud_url(
    existing: list[JsonObject], host_ref: str | None = None
) -> str | None:
    from mcp_setup import server_url

    by_key: dict[tuple[str, tuple[tuple[str, str], ...]], str] = {}
    for server in existing:
        if supabase_cloud_url(url := server_url(server)):
            by_key.setdefault(_canonical_cloud_url(str(url)), str(url))
    env_url = os.environ.get("SUPABASE_MCP_URL", "").strip() or None
    if env_url is not None:
        if not supabase_cloud_url(env_url):
            raise ValueError(
                "SUPABASE_MCP_URL must use https://mcp.supabase.com/mcp with only documented query parameters and no fragments"
            )
        by_key.setdefault(_canonical_cloud_url(env_url), env_url)
    if project_ref := os.environ.get("SUPABASE_PROJECT_REF", "").strip():
        _apply_project_ref(by_key, project_ref, host_ref)
    if len(by_key) > 1:
        raise ValueError(
            "Conflicting Supabase MCP targets; resolve the intended service before setup"
        )
    chosen = next(iter(by_key.values()), None)
    if (
        chosen is not None
        and host_ref is not None
        and _url_project_ref(chosen) != host_ref
    ):
        raise ValueError(
            "Conflicting SUPABASE_URL project and Supabase MCP URL; resolve the intended project before setup"
        )
    return chosen


def _existing_launcher(root: Path, existing: list[JsonObject]) -> str | None:
    from mcp_setup import repository_launcher

    launchers = {
        launcher
        for server in existing
        if (launcher := repository_launcher(root, server.get("command"))) is not None
    }
    if len(launchers) > 1:
        raise ValueError(
            "Conflicting Supabase launcher definitions; resolve the intended service before setup"
        )
    return next(iter(launchers), None)


def _pending_supabase(self_hosted: bool) -> None:
    if self_hosted:
        print(
            "MCP setup pending: self-hosted Supabase requires executable scripts/supabase-mcp loading "
            "the existing gitignored env file; follow .agents/skills/supabase-backend/references/deploy-and-mcp.md "
            "before setup. Never put keys or tokens in tracked MCP configuration.",
            file=sys.stderr,
        )
        return
    print(
        "MCP setup pending: Supabase needs the project target. Reuse existing project configuration; "
        "ask only if unresolved, then supply SUPABASE_PROJECT_REF or SUPABASE_MCP_URL for Cloud OAuth, "
        "or executable scripts/supabase-mcp for self-hosted. Follow "
        ".agents/skills/supabase-backend/references/deploy-and-mcp.md.",
        file=sys.stderr,
    )


def supabase_server(root: Path) -> JsonObject | None:
    """Resolve Cloud OAuth or self-hosted Supabase MCP without storing secrets in tracked config."""
    from mcp_setup import repository_launcher, service_value

    entries = _raw_supabase_entries(root)
    _validate_existing_entries(root, entries)
    existing = [entry for _, entry in entries]
    configured_launcher = _existing_launcher(root, existing)
    url_value = service_value(existing, "SUPABASE_URL")
    host_cloud = supabase_cloud_host(url_value) if url_value is not None else None
    local_host = (
        _is_local_or_internal_supabase_url(url_value)
        if url_value is not None
        else False
    )
    host_ref = (
        _supabase_url_project_ref(url_value)
        if url_value is not None and host_cloud
        else None
    )
    repo_script = repository_launcher(root, "./scripts/supabase-mcp")
    cloud_url = _resolve_cloud_url(existing, host_ref)
    if cloud_url is not None:
        if local_host:
            raise ValueError(
                "Existing Supabase Cloud MCP conflicts with self-hosting; resolve the migration before setup"
            )
        if configured_launcher is not None or repo_script is not None:
            raise ValueError(
                "Existing Supabase local MCP conflicts with Cloud OAuth; preserve it and resolve the migration before setup"
            )
        return {"url": cloud_url}
    if configured_launcher is not None:
        if host_cloud is True:
            raise ValueError(
                "Existing Supabase local MCP conflicts with Cloud OAuth; preserve it and resolve the migration before setup"
            )
        if any(
            server.get("command") == configured_launcher
            and (server.get("args") or server.get("env"))
            for server in existing
        ):
            raise ValueError(
                "Reuse the Supabase launcher with its existing secret owner; migrate arguments/env before sharing it across hosts"
            )
        return {"command": configured_launcher}
    if host_cloud is not True and repo_script is not None:
        return {"command": repo_script}
    _pending_supabase(local_host)
    return None


def _skip_block_comment(text: str, index: int) -> tuple[int, int]:
    depth, newlines, position = 1, 0, index + 2
    while position < len(text) and depth:
        if text.startswith("/*", position):
            depth += 1
            position += 2
        elif text.startswith("*/", position):
            depth -= 1
            position += 2
        else:
            newlines += text[position] == "\n"
            position += 1
    return position, newlines


def _skip_quoted(
    text: str, index: int, quote: str, backslash: bool = False
) -> tuple[int, int]:
    newlines, position = 0, index + 1
    while position < len(text):
        char = text[position]
        if backslash and char == "\\" and position + 1 < len(text):
            newlines += text[position + 1] == "\n"
            position += 2
        elif char == quote:
            if position + 1 < len(text) and text[position + 1] == quote:
                position += 2
            else:
                return position + 1, newlines
        else:
            newlines += char == "\n"
            position += 1
    return position, newlines


def _skip_dollar_quote(text: str, index: int, tag: str) -> tuple[int, int]:
    close = text.find(tag, index + len(tag))
    end = len(text) if close < 0 else close + len(tag)
    return end, text.count("\n", index, end)


def _next_sql_token(
    text: str, index: int, line: int
) -> tuple[int, int, tuple[str, str, int] | None]:
    char = text[index]
    if char.isspace():
        return index + 1, line + (char == "\n"), None
    if text.startswith("--", index):
        end = text.find("\n", index + 2)
        return (len(text), line, None) if end < 0 else (end + 1, line + 1, None)
    if text.startswith("/*", index):
        end, added = _skip_block_comment(text, index)
        return end, line + added, None
    if char in "eE" and text[index + 1 : index + 2] == "'":
        end, added = _skip_quoted(text, index + 1, "'", backslash=True)
        return end, line + added, ("LIT", "", line)
    if char == "'":
        end, added = _skip_quoted(text, index, "'")
        return end, line + added, ("LIT", "", line)
    if char == '"':
        end, added = _skip_quoted(text, index, '"')
        ident = text[index + 1 : end - 1].replace('""', '"')
        return end, line + added, ("IDENT", ident, line)
    if char == "$" and (dollar := DOLLAR_TAG.match(text, index)):
        end, added = _skip_dollar_quote(text, index, dollar[0])
        return end, line + added, ("LIT", "", line)
    if word := SQL_WORD.match(text, index):
        return word.end(), line, ("WORD", word[0].lower(), line)
    return index + 1, line, ("PUNCT", char, line)


def _sql_statements(text: str) -> list[list[tuple[str, str, int]]]:
    statements: list[list[tuple[str, str, int]]] = []
    current: list[tuple[str, str, int]] = []
    index, line = 0, 1
    while index < len(text):
        index, line, token = _next_sql_token(text, index, line)
        if token is None:
            continue
        if token[0] == "PUNCT" and token[1] == ";":
            if current:
                statements.append(current)
                current = []
        else:
            current.append(token)
    if current:
        statements.append(current)
    return statements


def _paren_pairs(tokens: list[tuple[str, str, int]]) -> dict[int, int]:
    stack: list[int] = []
    pairs: dict[int, int] = {}
    for index, (kind, value, _) in enumerate(tokens):
        if kind == "PUNCT" and value == "(":
            stack.append(index)
        elif kind == "PUNCT" and value == ")" and stack:
            pairs[stack.pop()] = index
    return pairs


def _is_cast_type_position(
    tokens: list[tuple[str, str, int]], idx: int, start: int
) -> bool:
    if (
        idx >= start + 2
        and tokens[idx - 1][:2] == ("PUNCT", ":")
        and tokens[idx - 2][:2] == ("PUNCT", ":")
    ):
        return True
    if idx >= start + 1 and tokens[idx - 1][:2] == ("WORD", "as"):
        return True
    return (
        idx >= start + 4
        and tokens[idx - 1][:2] == ("PUNCT", ".")
        and tokens[idx - 3][:2] == ("PUNCT", ":")
        and tokens[idx - 4][:2] == ("PUNCT", ":")
    )


def _parse_from_item(
    tokens: list[tuple[str, str, int]],
    idx: int,
    end: int,
    aliases: set[str],
    refs: set[int],
) -> tuple[int, bool]:
    if idx < end and tokens[idx][:2] == ("WORD", "only"):
        refs.add(idx)
        idx += 1
    if (
        idx >= end
        or tokens[idx][:2] == ("WORD", "lateral")
        or tokens[idx][:2] == ("PUNCT", "(")
    ):
        return idx, False
    if tokens[idx][0] not in {"WORD", "IDENT"}:
        return idx, False
    table = tokens[idx][1]
    refs.add(idx)
    idx += 1
    if (
        idx + 1 < end
        and tokens[idx][:2] == ("PUNCT", ".")
        and tokens[idx + 1][0] in {"WORD", "IDENT"}
    ):
        table = tokens[idx + 1][1]
        refs.update({idx, idx + 1})
        idx += 2
    if idx < end and tokens[idx][:2] == ("WORD", "as"):
        refs.add(idx)
        idx += 1
    if (
        idx < end
        and tokens[idx][0] in {"WORD", "IDENT"}
        and not (tokens[idx][0] == "WORD" and tokens[idx][1] in ALIAS_STOP_WORDS)
    ):
        aliases.add(tokens[idx][1])
        refs.add(idx)
        idx += 1
    else:
        aliases.add(table)
    return idx, True


def _collect_subquery_aliases(
    tokens: list[tuple[str, str, int]], start: int, end: int
) -> tuple[set[str], set[int]] | None:
    aliases: set[str] = set()
    refs: set[int] = set()
    depth, idx = 0, start + 2
    while idx < end:
        kind, value, _ = tokens[idx]
        if kind == "PUNCT" and value == "(":
            depth += 1
            idx += 1
            continue
        if kind == "PUNCT" and value == ")":
            depth = max(0, depth - 1)
            idx += 1
            continue
        if depth == 0 and kind == "WORD" and value in {"from", "join"}:
            idx, ok = _parse_from_item(tokens, idx + 1, end, aliases, refs)
            if not ok:
                return None
            while depth == 0 and idx < end and tokens[idx][:2] == ("PUNCT", ","):
                idx, ok = _parse_from_item(tokens, idx + 1, end, aliases, refs)
                if not ok:
                    return None
            continue
        idx += 1
    return aliases, refs


def _is_allowed_initplan_ident(
    tokens: list[tuple[str, str, int]],
    idx: int,
    start: int,
    end: int,
    *,
    has_from: bool = False,
) -> bool:
    kind, value, _ = tokens[idx]
    if kind == "WORD" and (
        value in INITPLAN_SAFE_WORDS or (has_from and value in CLAUSE_KEYWORDS)
    ):
        return True
    if idx + 1 < end and tokens[idx + 1][:2] == ("PUNCT", "("):
        return True
    return _is_cast_type_position(tokens, idx, start)


def _check_initplan_ident(
    tokens: list[tuple[str, str, int]],
    idx: int,
    start: int,
    end: int,
    local_aliases: set[str],
    skip: set[int],
) -> bool:
    kind, value, _ = tokens[idx]
    if kind == "WORD" and value == "lateral":
        return False
    has_dot_rhs = (
        idx + 2 < end
        and tokens[idx + 1][:2] == ("PUNCT", ".")
        and tokens[idx + 2][0] in {"WORD", "IDENT"}
    )
    if _is_cast_type_position(tokens, idx, start):
        if has_dot_rhs:
            skip.add(idx + 2)
        return True
    if has_dot_rhs:
        is_func = idx + 3 < end and tokens[idx + 3][:2] == ("PUNCT", "(")
        if (is_func and value in ALLOWED_SCHEMAS) or (
            not is_func and value in local_aliases
        ):
            skip.add(idx + 2)
            return True
        return False
    return _is_allowed_initplan_ident(
        tokens, idx, start, end, has_from=bool(local_aliases)
    )


def _subquery_is_uncorrelated_initplan(
    tokens: list[tuple[str, str, int]], start: int, end: int
) -> bool:
    collected = _collect_subquery_aliases(tokens, start, end)
    if collected is None:
        return False
    local_aliases, ref_positions = collected
    skip = set(ref_positions)
    for idx in range(start + 2, end):
        if idx in skip or tokens[idx][0] not in {"WORD", "IDENT"}:
            continue
        if not _check_initplan_ident(tokens, idx, start, end, local_aliases, skip):
            return False
    return True


def _is_cached_scalar_select(
    tokens: list[tuple[str, str, int]], pairs: dict[int, int], pos: int
) -> bool:
    enclosing = [
        (open_idx, close_idx)
        for open_idx, close_idx in pairs.items()
        if open_idx < pos < close_idx
        and open_idx + 1 < close_idx
        and tokens[open_idx + 1][:2] == ("WORD", "select")
    ]
    if not enclosing:
        return False
    open_idx, close_idx = max(enclosing, key=lambda span: span[0])
    return _subquery_is_uncorrelated_initplan(tokens, open_idx, close_idx)


def _policy_uncached_calls(
    tokens: list[tuple[str, str, int]],
) -> list[tuple[int, str]]:
    if (
        len(tokens) < 7
        or tokens[0][0] != "WORD"
        or tokens[0][1] not in {"create", "alter"}
        or tokens[1][0] != "WORD"
        or tokens[1][1] != "policy"
    ):
        return []
    pairs = _paren_pairs(tokens)
    hits: list[tuple[int, str]] = []
    for pos in range(2, len(tokens) - 4):
        kind, value, line = tokens[pos]
        if (
            kind in {"WORD", "IDENT"}
            and value == "auth"
            and tokens[pos + 1][:2] == ("PUNCT", ".")
            and tokens[pos + 2][0] in {"WORD", "IDENT"}
            and tokens[pos + 2][1] in RLS_AUTH_FUNCTIONS
            and tokens[pos + 3][:2] == ("PUNCT", "(")
            and tokens[pos + 4][:2] == ("PUNCT", ")")
            and not _is_cached_scalar_select(tokens, pairs, pos)
        ):
            hits.append((line, f"auth.{tokens[pos + 2][1]}()"))
    return hits


def uncached_rls_auth_lines(text: str) -> list[tuple[int, str]]:
    """Return (1-based line, call) for each unwrapped auth.uid/jwt/role() inside CREATE/ALTER POLICY."""
    lowered = text.lower()
    if "policy" not in lowered or "auth" not in lowered:
        return []
    return [
        hit for stmt in _sql_statements(text) for hit in _policy_uncached_calls(stmt)
    ]


def uncached_rls_auth_hits(name: str, text: str) -> list[str]:
    return [
        f"{name}:{line} calls {call} inside CREATE/ALTER POLICY without (SELECT {call})"
        for line, call in uncached_rls_auth_lines(text)
    ]
