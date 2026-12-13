"""Opt-in nightly staging E2E: config, CORS error checks, fingerprinting, confirm retry, scrubbing, workflow CLI, and repair-first gate."""

from __future__ import annotations

import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import urllib.error
from argparse import Namespace
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import NamedTuple, NotRequired, TypedDict, cast
from urllib.parse import parse_qsl, urlencode, urljoin, urlsplit, urlunsplit
from urllib.request import Request

import secret_text

DEFAULT_SCHEDULE = "0 3 * * *"
DEFAULT_LABEL = "nightly-e2e"
DEFAULT_MAX_ISSUES_PER_RUN = 5
DEFAULT_CONFIRM_RETRIES = 1
DEFAULT_WORKFLOW = ".github/workflows/nightly-e2e.yml"
CHECKOUT_ACTION = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1"

ALLOWED_METHODS = frozenset({"GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"})
INFRA_KINDS = frozenset(
    {"timeout", "infra-error", "network-timeout", "dns-error", "runner-error"}
)
LOCAL_HOSTS = frozenset({"localhost", "127.0.0.1", "0.0.0.0", "::1"})
EXTRA_QUERY_KEYS = secret_text.URL_CREDENTIAL_PARAM_KEYS | frozenset(
    {"key", "auth", "code", "session", "email", "phone"}
)
ACAO = "access-control-allow-origin"
CORS_HEADERS = (
    ACAO,
    "access-control-allow-credentials",
    "access-control-allow-methods",
    "access-control-allow-headers",
    "vary",
)

FINGERPRINT_RE = re.compile(r"\bnightly-e2e:[0-9a-f]{12}\b")
EMAIL_RE = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
PHONE_RE = re.compile(
    r"(?<!\d)(?:\+\d{1,3}[\s.-]?)?(?:\(\d{2,5}\)|\d{2,5})[\s.-]?\d{3,5}(?:[\s.-]?\d{3,5})?(?!\d)"
)
JWT_CANDIDATE_RE = re.compile(
    r"\b[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]*\b"
)
HOME_PATH_RE = re.compile(r"(?:/Users/|/home/|C:\\Users\\)[^\s'\"`,;)]+")
CLOSES_ISSUE_RE = re.compile(
    r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#([1-9][0-9]*)\b"
)
NIGHTLY_DEFER_RE = re.compile(
    r"(?im)^Nightly E2E:\s*N/A — user, this session:\s*(\S.*)$"
)
CONTROL_CHAR_RE = re.compile(r"[\x00-\x1f\x7f]")
CRON_FIELD_RE = re.compile(r"^[0-9*/,-]+$")
KIND_SEP_RE = re.compile(r"[\s_]+")
SLASH_COLLAPSE_RE = re.compile(r"/{2,}")
SECRET_PATS = (
    re.compile(r"(?i)\b(?:authorization|cookie|set-cookie)\s*:\s*[^\r\n]+"),
    re.compile(r"(?i)\b(?:Bearer|Basic|Token)\s+[A-Za-z0-9._~+/=-]{8,}"),
    re.compile(
        secret_text.SECRET_WEBHOOK_URL_RE.pattern.removeprefix("^"), re.IGNORECASE
    ),
    re.compile(f"(?:{secret_text.SECRET_VALUE_RE.pattern})[A-Za-z0-9_.+/=-]*"),
    re.compile(
        r"\b" + secret_text.GOOGLE_API_KEY_RE.pattern.lstrip("^").rstrip("$") + r"\b"
    ),
)
UNPINNED_CHECKOUT_RE = re.compile(r"actions/checkout@(?!([0-9a-f]{40})\b)")
CLEANUP_STEP_RE = re.compile(r"\bhard-eng\.py\s+e2e-cleanup\b")

WORKFLOW_TEMPLATE = (
    'name: Nightly Staging E2E\n\non:\n  schedule:\n    - cron: "{schedule}"\n'
    "  workflow_dispatch:\n\npermissions: {{}}\n\nconcurrency:\n"
    "  group: nightly-e2e-${{{{ github.ref }}}}\n  cancel-in-progress: false\n\n"
    "jobs:\n  nightly-e2e:\n    name: nightly-e2e\n    runs-on: ubuntu-latest\n"
    "    timeout-minutes: 30\n    permissions:\n      contents: read\n      issues: write\n"
    '{env_block}    env:\n      HARD_ENG_E2E_RUN_ID: "nightly-${{{{ github.run_id }}}}"\n'
    '      E2E_BASE_URL: "{url}"\n    steps:\n      - uses: {checkout}\n'
    "        with:\n          persist-credentials: false\n{cors_step}{cmd_step}"
    "      - name: File deduplicated nightly E2E issues\n        if: always()\n"
    "        env:\n          GH_TOKEN: ${{{{ github.token }}}}\n        run: |\n"
    "          if [ -f .hard-eng/nightly-findings.json ]; then\n"
    "            python3 .hooks/hard-eng.py nightly-e2e file-issues --findings .hard-eng/nightly-findings.json\n"
    "          fi\n      - name: Verify no tagged E2E leftovers remain\n"
    "        if: always()\n        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
)


CorsProbeSpec = TypedDict(
    "CorsProbeSpec",
    {
        "path": str,
        "method": NotRequired[str],
        "origin": NotRequired[str],
        "expected_statuses": NotRequired[list[int]],
        "body": NotRequired[str],
        "serves_cors": NotRequired[bool],
    },
)

NightlyConfig = TypedDict(
    "NightlyConfig",
    {
        "enabled": bool,
        "url": str,
        "schedule": str,
        "label": str,
        "max_issues_per_run": int,
        "confirm_retries": int,
        "command": list[str],
        "routes": list[str],
        "cors_error_endpoints": list[CorsProbeSpec],
        "workflow": str,
        "environment": str,
        "repair_first": bool,
    },
)


@dataclass(frozen=True)
class Finding:
    route: str
    kind: str
    url: str
    detail: str
    status: int | None = None
    cors_headers: dict[str, str] = field(default_factory=dict)
    console_errors: list[str] = field(default_factory=list)
    network_summary: str = ""
    screenshot: str | None = None
    category: str = "product"


class OpenIssue(NamedTuple):
    number: int
    title: str
    url: str
    body: str
    fingerprints: frozenset[str]


class ConfirmResult(NamedTuple):
    confirmed: list[Finding]
    transient_blips: list[Finding]
    infra_failures: list[Finding]


class FilingPlan(NamedTuple):
    to_file: list[tuple[str, Finding]]
    skipped_duplicates: list[tuple[str, Finding, int]]
    deferred_by_cap: list[tuple[str, Finding]]


class FilingResult(NamedTuple):
    filed: list[tuple[str, str]]
    skipped_duplicates: list[tuple[str, Finding, int]]
    deferred_by_cap: list[tuple[str, Finding]]


HttpOpener = Callable[[Request, float], tuple[int, Mapping[str, str]]]


def _is_int(v: object) -> bool:
    return isinstance(v, int) and not isinstance(v, bool)


def _text(v: object, name: str, *, empty: bool = False) -> str:
    if not isinstance(v, str) or CONTROL_CHAR_RE.search(v):
        raise ValueError(f"nightly_e2e.{name}: single-line string required")
    out = v.strip()
    if not empty and not out:
        raise ValueError(f"nightly_e2e.{name}: nonempty string required")
    return out


def _flag(raw: Mapping[object, object], key: str, default: bool) -> bool:
    if type(val := raw.get(key, default)) is not bool:
        raise ValueError(f"nightly_e2e.{key}: boolean required")
    return val


def _route_path(raw: object, name: str) -> str:
    path = _text(raw, name)
    if not path.startswith("/") or any(c.isspace() for c in path):
        raise ValueError(f"nightly_e2e.{name}: must start with '/' ({path!r})")
    return path


def _hosted_url(raw: object, name: str) -> str:
    url = _text(raw, name)
    if secret_text.is_secret_value(url):
        raise ValueError(f"nightly_e2e.{name}: must not contain secrets")
    scheme, host, _, user, pwd, bad = secret_text.parse_url_safe(url)
    if bad or scheme != "https" or not host or user or pwd:
        raise ValueError(f"nightly_e2e.{name}: hosted https:// URL required")
    if host in LOCAL_HOSTS or host.endswith(".localhost"):
        raise ValueError(f"nightly_e2e.{name}: hosted target required, not localhost")
    return url.rstrip("/")


def _origin_of(url: str) -> str:
    u = urlsplit(url)
    base = f"{u.scheme.lower()}://{u.netloc.lower()}"
    return base if u.scheme and u.netloc else url.rstrip("/")


def _bounded_int(raw: object, name: str, low: int, high: int) -> int:
    if not _is_int(raw):
        raise ValueError(f"nightly_e2e.{name}: whole number ({low}..{high}) required")
    if not (low <= (n := cast(int, raw)) <= high):
        raise ValueError(f"nightly_e2e.{name}: must be {low}..{high}")
    return n


def _cors_extras(item: Mapping[object, object], spec: CorsProbeSpec) -> None:
    if "expected_statuses" in item:
        codes = item["expected_statuses"]
        if not isinstance(codes, list) or not all(
            _is_int(c) and 400 <= cast(int, c) <= 599 for c in codes
        ):
            raise ValueError(
                "nightly_e2e.expected_statuses: 400..599 integers required"
            )
        spec["expected_statuses"] = [cast(int, c) for c in codes]
    if "body" in item:
        body = item["body"]
        spec["body"] = body if isinstance(body, str) else json.dumps(body)
    if "serves_cors" in item:
        spec["serves_cors"] = _flag(item, "serves_cors", True)


def _cors_spec(item: object) -> CorsProbeSpec:
    if isinstance(item, str):
        return {"path": _route_path(item, "cors_error_endpoints[]")}
    if not isinstance(item, dict):
        raise TypeError("nightly_e2e.cors_error_endpoints: strings or objects only")
    if bad := sorted(set(item) - set(CorsProbeSpec.__annotations__)):
        raise ValueError(f"nightly_e2e.cors_error_endpoints: unknown key {bad[0]!r}")
    spec: CorsProbeSpec = {
        "path": _route_path(item.get("path"), "cors_error_endpoints[].path")
    }
    if "method" in item:
        method = _text(item["method"], "cors_error_endpoints[].method").upper()
        if method not in ALLOWED_METHODS:
            raise ValueError(f"nightly_e2e.cors_error_endpoints[].method: {method!r}")
        spec["method"] = method
    if "origin" in item:
        spec["origin"] = _origin_of(
            _hosted_url(item["origin"], "cors_error_endpoints[].origin")
        )
    _cors_extras(item, spec)
    return spec


def _config_lists(
    raw: Mapping[object, object],
) -> tuple[list[str], list[str], list[CorsProbeSpec]]:
    cmd = raw.get("command", [])
    routes, cors = raw.get("routes", []), raw.get("cors_error_endpoints", [])
    if not isinstance(cmd, list) or not all(
        isinstance(p, str) and p.strip() for p in cmd
    ):
        raise ValueError("nightly_e2e.command: list of nonempty strings required")
    if not isinstance(routes, list) or not isinstance(cors, list):
        raise TypeError("nightly_e2e.routes and cors_error_endpoints must be lists")
    return (
        list(cmd),
        [_route_path(x, "routes[]") for x in routes],
        [_cors_spec(x) for x in cors],
    )


def validate_nightly_config(raw: object) -> NightlyConfig | None:
    """Validate optional `nightly_e2e` block in hard-eng.gates.json; None when disabled."""
    if not isinstance(raw, dict):
        raise TypeError("nightly_e2e must be a JSON object")
    if bad := sorted(set(raw) - set(NightlyConfig.__annotations__)):
        raise ValueError(f"nightly_e2e has unknown key {bad[0]!r}")
    if not _flag(raw, "enabled", True):
        return None
    fields = _text(raw.get("schedule", DEFAULT_SCHEDULE), "schedule").split()
    if len(fields) != 5 or not all(CRON_FIELD_RE.fullmatch(p) for p in fields):
        raise ValueError("nightly_e2e.schedule: 5-field cron required")
    if len(label := _text(raw.get("label", DEFAULT_LABEL), "label")) > 50:
        raise ValueError("nightly_e2e.label: max 50 chars")
    wf = _text(raw.get("workflow", DEFAULT_WORKFLOW), "workflow")
    bad_wf = (
        not wf.startswith(".github/workflows/")
        or not wf.endswith((".yml", ".yaml"))
        or ".." in Path(wf).parts
    )
    if bad_wf:
        raise ValueError("nightly_e2e.workflow: must be under .github/workflows/*.yml")
    cmd, routes, cors = _config_lists(raw)
    cap_raw = raw.get("max_issues_per_run", DEFAULT_MAX_ISSUES_PER_RUN)
    ret_raw = raw.get("confirm_retries", DEFAULT_CONFIRM_RETRIES)
    return {
        "enabled": True,
        "url": _hosted_url(raw.get("url"), "url"),
        "schedule": " ".join(fields),
        "label": label,
        "max_issues_per_run": _bounded_int(cap_raw, "max_issues_per_run", 1, 20),
        "confirm_retries": _bounded_int(ret_raw, "confirm_retries", 0, 3),
        "command": cmd,
        "routes": routes,
        "cors_error_endpoints": cors,
        "workflow": wf,
        "environment": _text(raw.get("environment", ""), "environment", empty=True),
        "repair_first": _flag(raw, "repair_first", True),
    }


def sync_nightly(root: Path, raw: object | None) -> NightlyConfig | None:
    """Validate and sync `root` in `project_files.NIGHTLY_CONFIGS`."""
    from project_files import NIGHTLY_CONFIGS

    cfg = None if raw is None else validate_nightly_config(raw)
    if cfg is None:
        NIGHTLY_CONFIGS.pop(root, None)
    else:
        NIGHTLY_CONFIGS[root] = cfg
    return cfg


def load_nightly_config(root: Path) -> NightlyConfig | None:
    """Read and validate `nightly_e2e` from hard-eng.gates.json; None when absent or disabled."""
    if not (path := root / "hard-eng.gates.json").is_file():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    if isinstance(data, dict) and "nightly_e2e" in data:
        return validate_nightly_config(data["nightly_e2e"])
    return None


def normalize_route(route: str) -> str:
    """Normalize a route or full URL into a stable path without query or fragment."""
    s = route.strip()
    path = (
        (urlsplit(s).path or "/")
        if ("://" in s or s.startswith("//"))
        else s.split("#", 1)[0].split("?", 1)[0]
    )
    out = SLASH_COLLAPSE_RE.sub("/", path)
    out = out if out.startswith("/") else "/" + out
    return out.rstrip("/") if len(out) > 1 else out


def normalize_kind(kind: str) -> str:
    return KIND_SEP_RE.sub("-", kind.strip().lower()).strip("-") or "unknown"


def failure_fingerprint(route: str, kind: str) -> str:
    """Deterministic `nightly-e2e:<12-hex>` fingerprint from route and error kind/rule."""
    key = f"{normalize_route(route)}\0{normalize_kind(kind)}".encode()
    return f"nightly-e2e:{hashlib.sha256(key).hexdigest()[:12]}"


def extract_fingerprints(text: str) -> frozenset[str]:
    return frozenset(FINGERPRINT_RE.findall(text))


def scrub_url(url: str) -> str:
    """Strip userinfo, sensitive query values, and embedded secrets/PII from a URL."""
    if not (s := url.strip()):
        return ""
    u = urlsplit(s)
    if not u.scheme or not u.hostname:
        return scrub_text(s)
    host = u.hostname.lower()
    netloc = f"{host}:{u.port}" if u.port is not None else host
    pairs: list[tuple[str, str]] = []
    for k, v in parse_qsl(u.query, keep_blank_values=True):
        hide = (
            k.lower() in EXTRA_QUERY_KEYS
            or secret_text.is_secret_key((k,))
            or secret_text.is_secret_value(v, (k,))
            or EMAIL_RE.search(v)
        )
        pairs.append((k, "[redacted]" if hide else scrub_text(v)))
    return urlunsplit(
        (u.scheme.lower(), netloc, scrub_text(u.path), urlencode(pairs), "")
    )


def scrub_text(text: str) -> str:
    """Remove secrets, tokens, auth headers, webhook URLs, emails, phones, and home paths."""
    for pat in SECRET_PATS:
        text = pat.sub("[redacted-secret]", text)
    text = JWT_CANDIDATE_RE.sub(
        lambda m: "[redacted-secret]" if secret_text.is_jwt_token(m[0]) else m[0], text
    )
    text = EMAIL_RE.sub("[redacted-email]", text)
    text = PHONE_RE.sub(
        lambda m: "[redacted-phone]" if sum(c.isdigit() for c in m[0]) >= 9 else m[0],
        text,
    )
    return HOME_PATH_RE.sub("[redacted-path]", text)


def _is_infra(f: Finding) -> bool:
    return f.category == "infra" or normalize_kind(f.kind) in INFRA_KINDS


def confirm_findings(
    initial: Sequence[Finding],
    rerun: Callable[[Finding], Finding | None],
    retries: int = DEFAULT_CONFIRM_RETRIES,
) -> ConfirmResult:
    """Confirm failures with retry passes; separate blips and infra faults from product bugs."""
    confirmed: list[Finding] = []
    blips: list[Finding] = []
    infra: list[Finding] = []
    for item in initial:
        latest: Finding | None = item
        for _ in range(retries):
            if (latest := rerun(item)) is None:
                break
        (blips if latest is None else infra if _is_infra(latest) else confirmed).append(
            item if latest is None else latest
        )
    return ConfirmResult(confirmed, blips, infra)


def format_issue_title(f: Finding) -> str:
    return f"[nightly-e2e] {normalize_route(f.route)} {normalize_kind(f.kind)}"[:120]


def _format_cors_headers(status: int | None, headers: Mapping[str, str]) -> str:
    low = {k.lower(): scrub_text(v.strip()) for k, v in headers.items() if v.strip()}
    shown = [f"{k}: {low[k]}" for k in CORS_HEADERS if k in low]
    if status is not None and 400 <= status <= 599 and ACAO not in low:
        shown.append("Access-Control-Allow-Origin missing")
    return ", ".join(shown) if shown else "none"


def format_issue_body(f: Finding, *, confirmed: bool = True) -> str:
    """Format a scrubbed, plain-English issue body; screenshots attach on confirmed findings only."""
    lines = [
        f"Fingerprint: {failure_fingerprint(f.route, f.kind)}",
        f"Route: {normalize_route(f.route)}",
        f"Rule: {normalize_kind(f.kind)}",
        f"Category: {'infra' if _is_infra(f) else 'product'}",
        f"URL: {scrub_url(f.url)}",
    ]
    if f.status is not None:
        lines.append(f"HTTP status: {f.status}")
    if f.status is not None or f.cors_headers:
        lines.append(f"CORS headers: {_format_cors_headers(f.status, f.cors_headers)}")
    lines.append(f"Detail: {scrub_text(f.detail)}")
    if f.network_summary.strip():
        lines.append(f"Network summary: {scrub_text(f.network_summary)}")
    if f.console_errors:
        lines.extend(
            ["Console errors:", *(f"- {scrub_text(e)}" for e in f.console_errors[:10])]
        )
    if confirmed and f.screenshot:
        lines.append(f"Screenshot: {scrub_text(f.screenshot)}")
    return "\n".join(lines) + "\n"


def plan_issue_filings(
    confirmed: Sequence[Finding],
    open_issues: Sequence[OpenIssue],
    *,
    max_new: int = DEFAULT_MAX_ISSUES_PER_RUN,
) -> FilingPlan:
    """Deduplicate confirmed findings against open issues and enforce HE-SEND-LIMIT cap."""
    existing = {fp: issue.number for issue in open_issues for fp in issue.fingerprints}
    seen: set[str] = set()
    to_file: list[tuple[str, Finding]] = []
    skipped: list[tuple[str, Finding, int]] = []
    deferred: list[tuple[str, Finding]] = []
    for item in confirmed:
        fp = failure_fingerprint(item.route, item.kind)
        if fp in existing:
            skipped.append((fp, item, existing[fp]))
        elif fp in seen:
            skipped.append((fp, item, 0))
        else:
            seen.add(fp)
            (to_file if len(to_file) < max_new else deferred).append((fp, item))
    return FilingPlan(to_file, skipped, deferred)


def _parse_open_issues(raw_json: str, *, gitlab: bool) -> list[OpenIssue]:
    parsed = json.loads(raw_json) if raw_json.strip() else []
    if not isinstance(parsed, list):
        raise TypeError("Forge issue listing must return a JSON list")
    nk, uk, bk = (
        ("iid", "web_url", "description") if gitlab else ("number", "url", "body")
    )
    out: list[OpenIssue] = []
    for item in parsed:
        if isinstance(item, dict) and _is_int(num := item.get(nk)):
            t, u, b = (
                str(item.get("title") or ""),
                str(item.get(uk) or ""),
                str(item.get(bk) or ""),
            )
            out.append(
                OpenIssue(cast(int, num), t, u, b, extract_fingerprints(f"{t}\n{b}"))
            )
    return out


def list_open_nightly_issues(root: Path, label: str = DEFAULT_LABEL) -> list[OpenIssue]:
    """Query open issues carrying `label` on GitHub or GitLab."""
    from forge import detect_forge, glab
    from shipping import gh

    if detect_forge(root) == "gitlab":
        gl_cmd = ("issue", "list", "--output", "json", "--per-page", "50")
        return _parse_open_issues(
            glab(root, *gl_cmd, "--label", label, timeout=15.0), gitlab=True
        )
    gh_cmd = ("issue", "list", "--state", "open", "--json", "number,title,url,body")
    return _parse_open_issues(
        gh(root, *gh_cmd, "--limit", "50", "--label", label), gitlab=False
    )


def create_nightly_issue(root: Path, label: str, title: str, body: str) -> str:
    """Create one labeled issue on GitHub or GitLab and return its URL."""
    from forge import detect_forge, glab
    from shipping import gh

    is_gl = detect_forge(root) == "gitlab"
    fn, flag = (glab, "--description") if is_gl else (gh, "--body")
    return fn(
        root, "issue", "create", "--label", label, "--title", title, flag, body
    ).strip()


def file_nightly_issues(
    root: Path,
    config: NightlyConfig,
    confirmed: Sequence[Finding],
    *,
    dry_run: bool = False,
) -> FilingResult:
    """List open issues, deduplicate by fingerprint, apply HE-SEND-LIMIT cap, and file."""
    open_issues = list_open_nightly_issues(root, config["label"])
    plan = plan_issue_filings(
        confirmed, open_issues, max_new=config["max_issues_per_run"]
    )
    filed: list[tuple[str, str]] = []
    for fp, it in plan.to_file:
        if dry_run:
            filed.append((fp, f"dry-run:{fp}"))
        else:
            title, body = format_issue_title(it), format_issue_body(it, confirmed=True)
            filed.append((fp, create_nightly_issue(root, config["label"], title, body)))
    return FilingResult(filed, plan.skipped_duplicates, plan.deferred_by_cap)


def evaluate_cors_response(
    url: str,
    origin: str,
    status: int,
    headers: Mapping[str, str],
    *,
    serves_cors: bool = True,
    route: str | None = None,
) -> Finding | None:
    """Fail when a 4xx/429/5xx response on a CORS endpoint lacks a valid Access-Control-Allow-Origin."""
    if not serves_cors or not (400 <= status <= 599):
        return None
    low = {k.lower(): v.strip() for k, v in headers.items()}
    acao = low.get(ACAO, "")
    acac = low.get("access-control-allow-credentials", "").lower()
    if not acao:
        kind = "cors-missing-on-error"
        msg = f"HTTP {status} lacks Access-Control-Allow-Origin for {origin}; browsers turn this into an opaque network TypeError"
    elif not (acao == "*" or acao.lower() == origin.rstrip("/").lower()) or (
        acao == "*" and acac == "true"
    ):
        kind = "cors-invalid-on-error"
        msg = f"HTTP {status} returned invalid CORS headers (ACAO={acao!r}, ACAC={acac!r}) for {origin}"
    else:
        return None
    cors = {k: low[k] for k in CORS_HEADERS if k in low}
    return Finding(
        normalize_route(route or url), kind, scrub_url(url), msg, status, cors
    )


def _send_probe(
    req: Request, opener: HttpOpener | None, timeout: float
) -> tuple[int, Mapping[str, str]]:
    try:
        if opener is not None:
            return opener(req, timeout)
        from https_open import open_https

        with open_https(req, timeout=timeout) as resp:
            return resp.status, dict(resp.headers.items())
    except urllib.error.HTTPError as err:
        return err.code, (dict(err.headers.items()) if err.headers else {})


def probe_cors_error_endpoint(
    base_url: str,
    spec: CorsProbeSpec,
    *,
    opener: HttpOpener | None = None,
    timeout: float = 15.0,
) -> Finding | None:
    """Probe one configured endpoint for CORS headers on 4xx/429/5xx error responses."""
    path, method = spec["path"], spec.get("method", "GET")
    origin = spec.get("origin") or _origin_of(base_url)
    url = urljoin(base_url.rstrip("/") + "/", path.lstrip("/"))
    serves = spec.get("serves_cors")
    if serves is None:
        pre_hdrs = {"Origin": origin, "Access-Control-Request-Method": method}
        try:
            _, pre = _send_probe(
                Request(url, method="OPTIONS", headers=pre_hdrs), opener, timeout
            )
            serves = any(k.lower() == ACAO and v.strip() for k, v in pre.items())
        except (OSError, ValueError):
            serves = True
    data = spec["body"].encode("utf-8") if "body" in spec else None
    hdrs = {
        "Origin": origin,
        **({"Content-Type": "application/json"} if data is not None else {}),
    }
    try:
        status, resp_hdrs = _send_probe(
            Request(url, data=data, method=method, headers=hdrs), opener, timeout
        )
    except (OSError, ValueError) as err:
        msg = f"CORS probe request failed: {scrub_text(str(err))}"
        return Finding(
            normalize_route(path), "infra-error", scrub_url(url), msg, category="infra"
        )
    if hit := evaluate_cors_response(
        url, origin, status, resp_hdrs, serves_cors=serves, route=path
    ):
        return hit
    if (exp := spec.get("expected_statuses")) and status not in exp:
        msg = f"Expected error status in {exp}, got HTTP {status}"
        return Finding(
            normalize_route(path),
            "cors-probe-unexpected-status",
            scrub_url(url),
            msg,
            status,
        )
    return None


def evaluate_recorded_responses(
    entries: Sequence[object], default_origin: str
) -> list[Finding]:
    """Evaluate recorded HTTP responses JSON for CORS-on-error faults."""
    findings: list[Finding] = []
    for e in entries:
        if not isinstance(e, dict):
            raise TypeError("Recorded response entry must be a JSON object")
        url, status, raw_h = (
            str(e.get("url") or ""),
            e.get("status"),
            e.get("headers") or {},
        )
        if not url or not _is_int(status):
            raise ValueError("Recorded response needs nonempty url and integer status")
        if not isinstance(raw_h, dict):
            raise TypeError("Recorded response headers must be an object")
        hdrs = {str(k): str(v) for k, v in raw_h.items()}
        orig = str(e.get("origin") or default_origin)
        serves = e.get("serves_cors", True) is not False
        route = r if isinstance(r := e.get("route"), str) else None
        if hit := evaluate_cors_response(
            url, orig, cast(int, status), hdrs, serves_cors=serves, route=route
        ):
            findings.append(hit)
    return findings


def render_nightly_workflow(config: NightlyConfig) -> str:
    """Render an actionlint/zizmor-clean opt-in nightly staging E2E GitHub Actions workflow."""
    env = f"    environment: {config['environment']}\n" if config["environment"] else ""
    cors = (
        "      - name: Check CORS headers on 4xx/429/5xx error responses\n"
        "        run: python3 .hooks/hard-eng.py nightly-e2e cors-check --out .hard-eng/nightly-findings.json\n"
        "        continue-on-error: true\n"
        if config["cors_error_endpoints"]
        else ""
    )
    cmd = shlex.join(config["command"])
    run = f"      - name: Run deterministic nightly E2E suite\n        run: {cmd}\n        continue-on-error: true\n"
    return WORKFLOW_TEMPLATE.format(
        schedule=config["schedule"],
        url=config["url"],
        checkout=CHECKOUT_ACTION,
        env_block=env,
        cors_step=cors,
        cmd_step=run if cmd else "",
    )


def _step_has_cleanup(step: object) -> bool:
    return (
        isinstance(step, dict)
        and isinstance(run := step.get("run"), str)
        and bool(CLEANUP_STEP_RE.search(run))
        and "always()" in str(step.get("if") or "")
    )


def validate_nightly_workflow(
    root: Path, config: NightlyConfig, text: str | None = None
) -> list[str]:
    """Validate the nightly E2E workflow for schedule, pinning, cleanup, and permissions."""
    import yaml

    wf = config["workflow"]
    if text is None:
        if not (wf_path := root / wf).is_file():
            return [f"{wf}: missing; run nightly-e2e render-workflow --write"]
        text = wf_path.read_text(encoding="utf-8")
    try:
        parsed = yaml.safe_load(text)
    except yaml.YAMLError as err:
        return [f"{wf}: invalid YAML: {err}"]
    if not isinstance(parsed, dict):
        return [f"{wf}: workflow must be a YAML mapping"]
    issues: list[str] = []
    triggers = parsed.get("on", parsed.get(True))
    if not isinstance(triggers, dict) or "schedule" not in triggers:
        issues.append(f"{wf}: missing `on.schedule` cron trigger")
    if UNPINNED_CHECKOUT_RE.search(text):
        issues.append(f"{wf}: pin actions/checkout to a 40-char SHA")
    if parsed.get("permissions") != {}:
        issues.append(f"{wf}: declare top-level `permissions: {{}}`")
    jobs = parsed.get("jobs")
    if not isinstance(jobs, dict) or not jobs:
        issues.append(f"{wf}: workflow has no jobs")
    elif not any(
        isinstance(j, dict)
        and isinstance(st := j.get("steps"), list)
        and any(_step_has_cleanup(s) for s in st)
        for j in jobs.values()
    ):
        issues.append(f"{wf}: missing `hard-eng.py e2e-cleanup` with `if: always()`")
    return issues


def _first_err_line(err: BaseException) -> str:
    return " ".join(str(err).strip().splitlines()[:1]) or type(err).__name__


def session_nightly_notice(root: Path, config: NightlyConfig) -> str:
    """Return a concise SessionStart notice listing open nightly-E2E issues when configured."""
    label = config["label"]
    try:
        open_issues = list_open_nightly_issues(root, label)
    except (OSError, ValueError, subprocess.SubprocessError) as err:
        return f"Nightly E2E: could not check open `{label}` issues ({_first_err_line(err)}); inspect open issues before starting new feature work."
    if not open_issues:
        return ""
    preview = ", ".join(f"#{i.number} ({i.title[:50]})" for i in open_issues[:5])
    more = f" +{len(open_issues) - 5} more" if len(open_issues) > 5 else ""
    return f'Nightly E2E: {len(open_issues)} open `{label}` issue(s): {preview}{more}. Fix one first (`Closes #<n>`) or get explicit user deferral in the plan (`Nightly E2E: N/A — user, this session: <reason>, "<user words>"`) before starting new feature work.'


def _branch_closing_issues(root: Path, base: str, texts: Sequence[str]) -> set[int]:
    closed = {int(n) for text in texts for n in CLOSES_ISSUE_RE.findall(text)}
    if base and base != "HEAD":
        cmd = ["git", "log", "--format=%B", f"{base}..HEAD"]
        done = subprocess.run(
            cmd, cwd=root, capture_output=True, text=True, errors="replace", check=False
        )
        if done.returncode == 0:
            closed.update(int(n) for n in CLOSES_ISSUE_RE.findall(done.stdout))
    return closed


def repair_first_problem(
    root: Path,
    config: NightlyConfig,
    plan_paths: Sequence[Path],
    base: str,
    stage: str = "Ready",
) -> str | None:
    """Refuse starting new feature work while open nightly-E2E issues remain unaddressed."""
    from plan_runs import PERSON_QUOTE
    from project_files import is_ci_env

    ci_no_tok = is_ci_env() and not any(
        os.environ.get(n) for n in ("GH_TOKEN", "GITHUB_TOKEN", "GITLAB_TOKEN")
    )
    if stage == "Draft" or not config["repair_first"] or ci_no_tok:
        return None
    label = config["label"]
    try:
        open_issues = list_open_nightly_issues(root, label)
    except (OSError, ValueError, subprocess.SubprocessError) as err:
        return f"Nightly E2E repair-first gate: could not check open `{label}` issues ({_first_err_line(err)}); check connectivity or record an explicit user deferral"
    if not open_issues:
        return None
    texts = [
        p.read_text(encoding="utf-8", errors="replace")
        for p in plan_paths
        if p.is_file()
    ]
    if {i.number for i in open_issues} & _branch_closing_issues(root, base, texts):
        return None
    defers = [m.group(1) for t in texts for m in NIGHTLY_DEFER_RE.finditer(t)]
    if any(PERSON_QUOTE.search(d) for d in defers):
        return None
    listed = ", ".join(f"#{i.number}" for i in open_issues[:5])
    hint = 'write `Nightly E2E: N/A — user, this session: <reason>, "<user sentence>"` or fix an open issue (`Closes #<n>`)'
    if defers:
        return f"Nightly E2E repair-first gate: open `{label}` issues ({listed}) exist and the plan deferral does not quote the user's words; {hint}"
    return f"Nightly E2E repair-first gate: {len(open_issues)} open `{label}` issue(s) ({listed}) must be fixed before new feature work; {hint}"


def check_nightly_repair(
    root: Path,
    applicable: Sequence[Path],
    base: str,
    stage: str,
    *,
    active: bool = True,
    explicit: bool = False,
) -> None:
    """Enforce repair-first gate for `root` when registered in `project_files.NIGHTLY_CONFIGS`."""
    from project_files import NIGHTLY_CONFIGS

    cfg = NIGHTLY_CONFIGS.get(root) if (active or explicit) else None
    if cfg is not None and (
        problem := repair_first_problem(root, cfg, applicable, base, stage)
    ):
        raise ValueError(problem)


def _load_json_list(path: Path, key: str, flag: str) -> list[object]:
    raw = json.loads(path.read_text(encoding="utf-8"))
    entries = raw[key] if isinstance(raw, dict) and key in raw else raw
    if not isinstance(entries, list):
        raise TypeError(f"{flag} JSON must be a list or {{{key}: [...]}}")
    return entries


def _finding_from_json(raw: object) -> tuple[Finding, bool]:
    if not isinstance(raw, dict):
        raise TypeError("Each finding entry must be a JSON object")
    route = str(raw.get("route") or raw.get("url") or "/")
    kind = str(raw.get("kind") or raw.get("rule") or "unknown")
    st, hdrs, errs = (
        raw.get("status"),
        raw.get("cors_headers"),
        raw.get("console_errors"),
    )
    shot = raw.get("screenshot")
    f = Finding(
        route,
        kind,
        str(raw.get("url") or route),
        str(raw.get("detail") or f"{kind} on {route}"),
        cast(int, st) if _is_int(st) else None,
        {str(k): str(v) for k, v in hdrs.items()} if isinstance(hdrs, dict) else {},
        [str(e) for e in errs] if isinstance(errs, list) else [],
        str(raw.get("network_summary") or ""),
        shot if isinstance(shot, str) else None,
        "infra" if raw.get("category") == "infra" else "product",
    )
    return f, (raw.get("retry_passed") is True or raw.get("confirmed") is False)


def _finding_to_dict(f: Finding) -> dict[str, object]:
    return {
        "fingerprint": failure_fingerprint(f.route, f.kind),
        "route": normalize_route(f.route),
        "kind": normalize_kind(f.kind),
        "url": scrub_url(f.url),
        "status": f.status,
        "cors_headers": {k: scrub_text(v) for k, v in f.cors_headers.items()},
        "console_errors": [scrub_text(e) for e in f.console_errors],
        "network_summary": scrub_text(f.network_summary),
        "screenshot": scrub_text(f.screenshot) if f.screenshot else None,
        "detail": scrub_text(f.detail),
        "category": f.category,
        "confirmed": True,
    }


def _require_config(root: Path) -> NightlyConfig:
    if (cfg := load_nightly_config(root)) is None:
        raise ValueError("nightly_e2e is not enabled in hard-eng.gates.json")
    return cfg


def _cmd_cors_check(root: Path, args: Namespace) -> int:
    if args.responses is not None:
        raw = _load_json_list(Path(args.responses), "responses", "--responses")
        findings = evaluate_recorded_responses(
            raw, args.origin or "https://example.invalid"
        )
    elif args.url:
        u = urlsplit(args.url)
        if u.scheme != "https" or not u.netloc:
            raise ValueError("--url must be an https:// URL")
        base = f"{u.scheme}://{u.netloc}"
        path = (u.path or "/") + (f"?{u.query}" if u.query else "")
        hit = probe_cors_error_endpoint(
            base, {"path": path, "origin": args.origin or base}
        )
        findings = [hit] if hit else []
    else:
        cfg = _require_config(root)
        findings = [
            h
            for s in cfg["cors_error_endpoints"]
            if (h := probe_cors_error_endpoint(cfg["url"], s))
        ]
    if args.out is not None:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        payload = json.dumps(
            {"findings": [_finding_to_dict(f) for f in findings]}, indent=2
        )
        out.write_text(payload + "\n", encoding="utf-8")
    for it in findings:
        print(
            f"FAIL {normalize_route(it.route)} {normalize_kind(it.kind)}: {scrub_text(it.detail)}",
            file=sys.stderr,
        )
    if not findings:
        print("Nightly E2E CORS error check passed (0 findings).")
    return 1 if findings else 0


def _cmd_file_issues(root: Path, args: Namespace) -> int:
    if args.findings is None:
        raise ValueError("nightly-e2e file-issues requires --findings <path>")
    cfg = _require_config(root)
    entries = _load_json_list(Path(args.findings), "findings", "--findings")
    confirmed = [
        f
        for f, skip in (_finding_from_json(x) for x in entries)
        if not skip and not _is_infra(f)
    ]
    res = file_nightly_issues(root, cfg, confirmed, dry_run=bool(args.dry_run))
    cap = cfg["max_issues_per_run"]
    print(
        f"Nightly E2E issues: {len(res.filed)} filed, {len(res.skipped_duplicates)} duplicate(s) skipped, {len(res.deferred_by_cap)} deferred by HE-SEND-LIMIT cap (max {cap})."
    )
    for fp, url in res.filed:
        print(f"  {fp} -> {url}")
    return 0


def nightly_e2e_command(root: Path, args: Namespace) -> int:
    """CLI entry for `python3 .hooks/hard-eng.py nightly-e2e <action>`."""
    action = str(args.action)
    if action == "render-workflow":
        cfg = _require_config(root)
        rendered = render_nightly_workflow(cfg)
        if not args.write:
            sys.stdout.write(rendered)
            return 0
        from project_files import replace_file

        target = root / cfg["workflow"]
        target.parent.mkdir(parents=True, exist_ok=True)
        replace_file(target, rendered)
        print(cfg["workflow"])
        return 0
    if action == "validate-workflow":
        cfg = _require_config(root)
        if problems := validate_nightly_workflow(root, cfg):
            print("\n".join(problems), file=sys.stderr)
            return 1
        print(f"{cfg['workflow']}: valid.")
        return 0
    if action == "cors-check":
        return _cmd_cors_check(root, args)
    if action == "file-issues":
        return _cmd_file_issues(root, args)
    if (cfg := load_nightly_config(root)) is None:
        print("Nightly E2E: disabled (not configured in hard-eng.gates.json).")
        return 0
    fallback = (
        f"Nightly E2E: enabled ({cfg['url']}, label `{cfg['label']}`, 0 open issues)."
    )
    print(session_nightly_notice(root, cfg) or fallback)
    return 0
