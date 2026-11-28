"""Conditional Supabase detection, MCP configuration, and SQL RLS auth checking."""

import io
import os
import re
import sys
import tokenize
from pathlib import Path, PurePosixPath
from urllib.parse import parse_qsl, urlparse

from gate_config import JsonObject
from source_scan import SLASH, code_without_comments

SUPABASE_CLOUD_MCP_URL = "https://mcp.supabase.com/mcp"
SUPABASE_CONFIG_NAMES = frozenset({"config.toml", "config.jsonc"})
SUPABASE_PROJECT_REF = re.compile(r"^[a-z0-9][a-z0-9-]{1,62}$")
SUPABASE_FEATURES = re.compile(r"^[a-z][a-z0-9_-]*(?:,[a-z][a-z0-9_-]*)*$")
SUPABASE_JS_PKG = (
    r"(?:(?:npm|jsr):)?@supabase/(?:supabase-js|ssr|auth-helpers-[\w-]+)(?:@[^'\"]+)?"
)
SUPABASE_IMPORT = re.compile(
    rf"(?:(?:from|import)\s+['\"]{SUPABASE_JS_PKG}['\"]"
    rf"|\bimport\s*\(\s*['\"]{SUPABASE_JS_PKG}['\"]\s*\)"
    rf"|\brequire\s*\(\s*['\"]@supabase/(?:supabase-js|ssr|auth-helpers-[\w-]+)['\"]\s*\)"
    r"|\b(?:from\s+supabase(?:\.\w+)*\s+import|import\s+supabase\b)"
    r"|\b(?:import|export)\s+['\"]package:supabase(?:_flutter)?/)"
)
LEGACY_RUNNERS = frozenset({"npx", "bunx", "bun", "pnpm", "npm", "deno"})
DOLLAR_TAG = re.compile(r"\$(?:[A-Za-z_][A-Za-z0-9_]*)?\$")
SQL_WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
RLS_AUTH_FUNCTIONS = frozenset({"uid", "jwt", "role"})
RLS_AUTH_HEADER = (
    "HE-HOT-PATH: Wrap auth.uid(), auth.jwt() and auth.role() in (SELECT ...) "
    "inside CREATE POLICY so Postgres caches the result once per query instead of per row."
)


def is_supabase_config(relative: Path | PurePosixPath) -> bool:
    """True for supabase/config.toml or supabase/config.jsonc at any depth."""
    return (
        relative.name in SUPABASE_CONFIG_NAMES
        and len(relative.parts) >= 2
        and relative.parts[-2] == "supabase"
    )


def _strip_python_comments(source: str) -> str:
    try:
        tokens = list(tokenize.generate_tokens(io.StringIO(source).readline))
    except (tokenize.TokenError, IndentationError, SyntaxError):
        return "\n".join(
            "" if line.lstrip().startswith("#") else line
            for line in source.splitlines()
        )
    parts: list[str] = []
    for token in tokens:
        if token.type != tokenize.COMMENT:
            parts.append(token.string)
            if token.type in {tokenize.NAME, tokenize.NUMBER}:
                parts.append(" ")
    return "".join(parts)


def uses_supabase(source: str, suffix: str = "") -> bool:
    cleaned = source
    if suffix in SLASH:
        cleaned = code_without_comments(source, suffix)
    elif suffix == ".py":
        cleaned = _strip_python_comments(source)
    return SUPABASE_IMPORT.search(cleaned) is not None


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


def supabase_cloud_host(url_value: str) -> bool:
    endpoint = urlparse(url_value)
    if endpoint.scheme not in {"http", "https"} or not endpoint.hostname:
        raise ValueError("SUPABASE_URL must be the deployed HTTP(S) endpoint")
    host = endpoint.hostname
    return host == "supabase.co" or host.endswith(".supabase.co")


def _legacy_stdio(server: JsonObject) -> bool:
    command = server.get("command")
    args = server.get("args")
    if not isinstance(command, str) or Path(command).name not in LEGACY_RUNNERS:
        return False
    return isinstance(args, list) and any(
        isinstance(arg, str) and "@supabase/mcp-server-supabase" in arg for arg in args
    )


def _url_project_ref(url: str) -> str | None:
    for key, value in parse_qsl(urlparse(url).query, keep_blank_values=True):
        if key == "project_ref" and value:
            return value
    return None


def _validate_existing_entries(root: Path, existing: list[JsonObject]) -> None:
    from mcp_setup import repository_launcher, server_url

    for server in existing:
        if _legacy_stdio(server):
            raise ValueError(
                "Legacy Supabase stdio entry needs Cloud OAuth or the repository secret-loading "
                "launcher ./scripts/supabase-mcp; preserve settings and migrate before setup"
            )
        url = server_url(server)
        command = server.get("command")
        if url is not None:
            if command is not None or not supabase_cloud_url(url):
                raise ValueError(
                    "Unsupported existing Supabase MCP entry; resolve or migrate it before setup"
                )
            continue
        if repository_launcher(root, command) is None:
            raise ValueError(
                "Unsupported existing Supabase MCP entry; resolve or migrate it before setup"
            )


def _resolve_cloud_url(existing: list[JsonObject]) -> str | None:
    from mcp_setup import server_url

    urls = {
        str(url) for server in existing if supabase_cloud_url(url := server_url(server))
    }
    env_url = os.environ.get("SUPABASE_MCP_URL", "").strip() or None
    if env_url is not None:
        if not supabase_cloud_url(env_url):
            raise ValueError(
                "SUPABASE_MCP_URL must use https://mcp.supabase.com/mcp with only documented query parameters and no fragments"
            )
        urls.add(env_url)
    project_ref = os.environ.get("SUPABASE_PROJECT_REF", "").strip() or None
    if project_ref is not None:
        if SUPABASE_PROJECT_REF.fullmatch(project_ref) is None:
            raise ValueError(
                "SUPABASE_PROJECT_REF must contain only lowercase letters, digits and hyphens"
            )
        if not urls:
            urls.add(
                f"{SUPABASE_CLOUD_MCP_URL}?project_ref={project_ref}&read_only=true"
            )
        elif any(_url_project_ref(url) != project_ref for url in urls):
            raise ValueError(
                "Conflicting SUPABASE_PROJECT_REF and Supabase MCP URL; resolve the intended project before setup"
            )
    if len(urls) > 1:
        raise ValueError(
            "Conflicting Supabase MCP targets; resolve the intended service before setup"
        )
    return next(iter(urls), None)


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
    from mcp_setup import existing_servers, repository_launcher, service_value

    existing = existing_servers(root, "supabase")
    _validate_existing_entries(root, existing)
    configured_launcher = _existing_launcher(root, existing)
    url_value = service_value(existing, "SUPABASE_URL")
    host_cloud = supabase_cloud_host(url_value) if url_value is not None else None
    cloud_url = _resolve_cloud_url(existing)
    if cloud_url is not None:
        if host_cloud is False:
            raise ValueError(
                "Existing Supabase Cloud MCP conflicts with self-hosting; resolve the migration before setup"
            )
        if configured_launcher is not None:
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
    if host_cloud is not True and (
        launcher := repository_launcher(root, "./scripts/supabase-mcp")
    ):
        return {"command": launcher}
    _pending_supabase(host_cloud is False)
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
        ident = text[index + 1 : end - 1].replace('""', '"').lower()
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


def _is_cached_scalar_select(tokens: list[tuple[str, str, int]], pos: int) -> bool:
    back = pos - 1
    while back >= 0 and tokens[back][0] == "PUNCT" and tokens[back][1] == "(":
        back -= 1
    if back < 1 or tokens[back][0] != "WORD" or tokens[back][1] != "select":
        return False
    return tokens[back - 1][0] == "PUNCT" and tokens[back - 1][1] == "("


def _policy_uncached_calls(
    tokens: list[tuple[str, str, int]],
) -> list[tuple[int, str]]:
    if (
        len(tokens) < 7
        or tokens[0][0] != "WORD"
        or tokens[0][1] != "create"
        or tokens[1][0] != "WORD"
        or tokens[1][1] != "policy"
    ):
        return []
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
            and not _is_cached_scalar_select(tokens, pos)
        ):
            hits.append((line, f"auth.{tokens[pos + 2][1]}()"))
    return hits


def uncached_rls_auth_lines(text: str) -> list[tuple[int, str]]:
    """Return (1-based line, call) for each unwrapped auth.uid/jwt/role() inside CREATE POLICY."""
    if "policy" not in text.lower() or "auth." not in text.lower():
        return []
    return [
        hit for stmt in _sql_statements(text) for hit in _policy_uncached_calls(stmt)
    ]


def uncached_rls_auth_hits(name: str, text: str) -> list[str]:
    return [
        f"{name}:{line} calls {call} inside CREATE POLICY without (SELECT {call})"
        for line, call in uncached_rls_auth_lines(text)
    ]
