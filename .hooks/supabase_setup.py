"""Conditional Supabase detection and MCP server configuration."""

import os
import re
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import parse_qs, urlparse

from gate_config import JsonObject

SUPABASE_CLOUD_MCP_URL = "https://mcp.supabase.com/mcp"
SUPABASE_CONFIG_NAMES = frozenset({"config.toml", "config.jsonc"})
SUPABASE_PROJECT_REF = re.compile(r"^[a-z0-9][a-z0-9-]{1,62}$")
SUPABASE_IMPORT = re.compile(
    r"(?:(?:from|import)\s+['\"](?:(?:npm|jsr):)?@supabase/(?:supabase-js|ssr|auth-helpers-[\w-]+)(?:@[^'\"]+)?['\"]"
    r"|require\(['\"]@supabase/(?:supabase-js|ssr|auth-helpers-[\w-]+)['\"]\)"
    r"|\b(?:from\s+supabase(?:\.\w+)*\s+import|import\s+supabase\b)"
    r"|package:supabase(?:_flutter)?/)"
)
LEGACY_RUNNERS = frozenset({"npx", "bunx", "bun", "pnpm", "npm", "deno"})
SECRET_QUERY_KEYS = frozenset({"access_token", "token", "key", "secret", "apikey"})


def is_supabase_config(relative: Path | PurePosixPath) -> bool:
    """True for supabase/config.toml or supabase/config.jsonc at any depth."""
    return (
        relative.name in SUPABASE_CONFIG_NAMES
        and len(relative.parts) >= 2
        and relative.parts[-2] == "supabase"
    )


def uses_supabase(source: str) -> bool:
    return SUPABASE_IMPORT.search(source) is not None


def supabase_cloud_url(value: object) -> bool:
    if not isinstance(value, str):
        return False
    parsed = urlparse(value)
    if (
        parsed.scheme != "https"
        or parsed.netloc != "mcp.supabase.com"
        or parsed.path not in {"/mcp", "/mcp/"}
        or parsed.username
        or parsed.password
    ):
        return False
    params = parse_qs(parsed.query, keep_blank_values=True)
    return not any(key.lower() in SECRET_QUERY_KEYS for key in params)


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
    refs = parse_qs(urlparse(url).query).get("project_ref")
    return refs[0] if refs and refs[0] else None


def _resolve_cloud_url(existing: list[JsonObject]) -> str | None:
    from mcp_setup import server_url

    urls = {
        str(url) for server in existing if supabase_cloud_url(url := server_url(server))
    }
    env_url = os.environ.get("SUPABASE_MCP_URL", "").strip() or None
    if env_url is not None:
        if not supabase_cloud_url(env_url):
            raise ValueError(
                "SUPABASE_MCP_URL must use https://mcp.supabase.com/mcp without secret query parameters"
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
        elif any(
            (existing_ref := _url_project_ref(url)) is not None
            and existing_ref != project_ref
            for url in urls
        ):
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
    if any(_legacy_stdio(server) for server in existing):
        raise ValueError(
            "Legacy Supabase stdio entry needs Cloud OAuth or the repository secret-loading "
            "launcher ./scripts/supabase-mcp; preserve settings and migrate before setup"
        )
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
