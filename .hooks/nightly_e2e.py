"""Opt-in nightly staging E2E: config, CORS error checks, fingerprinting, confirm retry, scrubbing, workflow CLI, and repair-first gate."""

from __future__ import annotations

import hashlib
import ipaddress
import json
import re
import subprocess
import sys
import urllib.error
import urllib.parse as urlparse
from argparse import Namespace
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path
from typing import NamedTuple, NotRequired, TypedDict, cast
from urllib.request import Request

import secret_text

DEFAULT_SCHEDULE = "0 3 * * *"
DEFAULT_LABEL = "nightly-e2e"
DEFAULT_MAX_ISSUES_PER_RUN = 5
DEFAULT_WORKFLOW = ".github/workflows/nightly-e2e.yml"

ALLOWED_METHODS = frozenset({"GET", "HEAD"})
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
URL_IN_TEXT_RE = re.compile(r"https?://[^\s'\"<>)\]]+")
CLOSES_ISSUE_RE = re.compile(
    r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#([1-9][0-9]*)\b"
)
PLAN_CLOSES_RE = re.compile(
    r"(?im)^(?:\s*[-*]\s+)?(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#([1-9][0-9]*)\b"
)
ISSUE_REF_RE = re.compile(r"#([1-9][0-9]*)\b")
NIGHTLY_DEFER_RE = re.compile(
    r"(?im)^Nightly E2E:\s*N/A — user, this session:\s*(\S.*)$"
)
CONTROL_CHAR_RE = re.compile(r"[\x00-\x1f\x7f]")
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

CorsProbeSpec = TypedDict(
    "CorsProbeSpec",
    {
        "path": str,
        "method": NotRequired[str],
        "origin": NotRequired[str],
        "expected_statuses": NotRequired[list[int]],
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
        "command": list[str],
        "cors_error_endpoints": list[CorsProbeSpec],
        "workflow": str,
        "environment": str,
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


HeadersInput = Sequence[tuple[str, str]] | Mapping[str, str]
HttpOpener = Callable[[Request, float], tuple[int, HeadersInput]]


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


def _is_non_public_ip(host: str) -> bool:
    try:
        return not ipaddress.ip_address(host.strip("[]")).is_global
    except ValueError:
        return False


def _hosted_url(raw: object, name: str) -> str:
    url = _text(raw, name)
    if secret_text.is_secret_value(url):
        raise ValueError(f"nightly_e2e.{name}: must not contain secrets")
    u = urlparse.urlsplit(url)
    scheme, host, _, user, pwd, bad = secret_text.parse_url_safe(url)
    if bad or scheme != "https" or not host or user or pwd:
        raise ValueError(f"nightly_e2e.{name}: hosted https:// URL required")
    if u.query or u.fragment:
        raise ValueError(f"nightly_e2e.{name}: query strings and fragments forbidden")
    if host in LOCAL_HOSTS or host.endswith(".localhost") or _is_non_public_ip(host):
        raise ValueError(f"nightly_e2e.{name}: hosted target required, not local IP")
    return url.rstrip("/")


def _origin_of(url: str) -> str:
    u = urlparse.urlsplit(url)
    return (
        f"{u.scheme.lower()}://{u.netloc.lower()}"
        if u.scheme and u.netloc
        else url.rstrip("/")
    )


def _bounded_int(raw: object, name: str, low: int, high: int) -> int:
    if not _is_int(raw):
        raise ValueError(f"nightly_e2e.{name}: whole number ({low}..{high}) required")
    if not (low <= (n := cast(int, raw)) <= high):
        raise ValueError(f"nightly_e2e.{name}: must be {low}..{high}")
    return n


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
            raise ValueError(
                f"nightly_e2e.cors_error_endpoints[].method: GET/HEAD only, got {method!r}"
            )
        spec["method"] = method
    if "origin" in item:
        spec["origin"] = _origin_of(
            _hosted_url(item["origin"], "cors_error_endpoints[].origin")
        )
    if "expected_statuses" in item:
        codes = item["expected_statuses"]
        if not isinstance(codes, list) or not all(
            _is_int(c) and 400 <= cast(int, c) <= 599 for c in codes
        ):
            raise ValueError(
                "nightly_e2e.expected_statuses: 400..599 integers required"
            )
        spec["expected_statuses"] = [cast(int, c) for c in codes]
    if "serves_cors" in item:
        spec["serves_cors"] = _flag(item, "serves_cors", True)
    return spec


def _config_lists(
    raw: Mapping[object, object],
) -> tuple[list[str], list[CorsProbeSpec]]:
    cmd, cors = raw.get("command", []), raw.get("cors_error_endpoints", [])
    if not isinstance(cmd, list) or not all(
        isinstance(p, str) and p.strip() for p in cmd
    ):
        raise ValueError("nightly_e2e.command: list of nonempty strings required")
    if not isinstance(cors, list):
        raise TypeError("nightly_e2e.cors_error_endpoints must be a list")
    return list(cmd), [_cors_spec(x) for x in cors]


def validate_nightly_config(raw: object) -> NightlyConfig | None:
    """Validate optional `nightly_e2e` block in hard-eng.gates.json; None when disabled."""
    if not isinstance(raw, dict):
        raise TypeError("nightly_e2e must be a JSON object")
    if bad := sorted(set(raw) - set(NightlyConfig.__annotations__)):
        raise ValueError(f"nightly_e2e has unknown key {bad[0]!r}")
    if not _flag(raw, "enabled", True):
        return None
    from nightly_e2e_workflow import valid_cron, valid_workflow_path

    fields = _text(raw.get("schedule", DEFAULT_SCHEDULE), "schedule").split()
    if not valid_cron(fields):
        raise ValueError("nightly_e2e.schedule: valid 5-field cron required")
    if len(label := _text(raw.get("label", DEFAULT_LABEL), "label")) > 50:
        raise ValueError("nightly_e2e.label: max 50 chars")
    wf = _text(raw.get("workflow", DEFAULT_WORKFLOW), "workflow")
    if not valid_workflow_path(wf):
        raise ValueError(
            "nightly_e2e.workflow: must be directly under .github/workflows/*.yml"
        )
    cmd, cors = _config_lists(raw)
    cap_raw = raw.get("max_issues_per_run", DEFAULT_MAX_ISSUES_PER_RUN)
    return {
        "enabled": True,
        "url": _hosted_url(raw.get("url"), "url"),
        "schedule": " ".join(fields),
        "label": label,
        "max_issues_per_run": _bounded_int(cap_raw, "max_issues_per_run", 1, 20),
        "command": cmd,
        "cors_error_endpoints": cors,
        "workflow": wf,
        "environment": _text(raw.get("environment", ""), "environment", empty=True),
    }


def sync_nightly(root: Path, raw: object | None) -> NightlyConfig | None:
    """Validate and sync `root` in `project_files.NIGHTLY_CONFIGS`."""
    from project_files import NIGHTLY_CONFIGS, NIGHTLY_UNCONFIGURED

    cfg = None if raw is None else validate_nightly_config(raw)
    if cfg is None:
        NIGHTLY_UNCONFIGURED[0] = root
        if NIGHTLY_CONFIGS:
            NIGHTLY_CONFIGS[root] = None
        return None
    if NIGHTLY_UNCONFIGURED[0] == root:
        NIGHTLY_UNCONFIGURED[0] = None
    NIGHTLY_CONFIGS[root] = cfg
    return cfg


def load_nightly_config(root: Path) -> NightlyConfig | None:
    """Read and validate `nightly_e2e` from hard-eng.gates.json; None when absent or disabled."""
    if not (path := root / "hard-eng.gates.json").is_file():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    return (
        validate_nightly_config(data["nightly_e2e"])
        if isinstance(data, dict) and "nightly_e2e" in data
        else None
    )


def _scrub_plain(text: str) -> str:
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


def scrub_url(url: str) -> str:
    """Strip userinfo, sensitive query values, and decoded path secrets/PII from a URL."""
    if not (s := url.strip()):
        return ""
    u = urlparse.urlsplit(s)
    if not u.scheme or not u.hostname:
        return _scrub_plain(urlparse.unquote(s))
    host = f"[{u.hostname.lower()}]" if ":" in u.hostname else u.hostname.lower()
    try:
        port = u.port
    except ValueError:
        return _scrub_plain(urlparse.unquote(s))
    netloc = f"{host}:{port}" if port is not None else host
    pairs: list[tuple[str, str]] = []
    for k, v in urlparse.parse_qsl(u.query, keep_blank_values=True):
        hide = (
            k.lower() in EXTRA_QUERY_KEYS
            or secret_text.is_secret_key((k,))
            or secret_text.is_secret_value(v, (k,))
            or bool(EMAIL_RE.search(v))
        )
        pairs.append((k, "[redacted]" if hide else _scrub_plain(urlparse.unquote(v))))
    clean_path = _scrub_plain(urlparse.unquote(u.path))
    return urlparse.urlunsplit(
        (u.scheme.lower(), netloc, clean_path, urlparse.urlencode(pairs), "")
    )


def scrub_text(text: str) -> str:
    """Remove secrets, URL credentials, auth headers, webhook URLs, emails, phones, and home paths."""
    return _scrub_plain(URL_IN_TEXT_RE.sub(lambda m: scrub_url(m[0]), text))


def normalize_route(route: str) -> str:
    """Normalize and scrub a route or full URL into a stable path without query or fragment."""
    s = route.strip()
    path = (
        (urlparse.urlsplit(s).path or "/")
        if ("://" in s or s.startswith("//"))
        else s.split("#", 1)[0].split("?", 1)[0]
    )
    out = SLASH_COLLAPSE_RE.sub("/", _scrub_plain(urlparse.unquote(path)))
    out = out if out.startswith("/") else "/" + out
    return out.rstrip("/") if len(out) > 1 else out


def normalize_kind(kind: str) -> str:
    return (
        KIND_SEP_RE.sub("-", _scrub_plain(kind.strip()).lower()).strip("-") or "unknown"
    )


def failure_fingerprint(route: str, kind: str) -> str:
    """Deterministic `nightly-e2e:<12-hex>` fingerprint from scrubbed route and error kind."""
    key = f"{normalize_route(route)}\0{normalize_kind(kind)}".encode()
    return f"nightly-e2e:{hashlib.sha256(key).hexdigest()[:12]}"


def extract_fingerprints(text: str) -> frozenset[str]:
    return frozenset(FINGERPRINT_RE.findall(text))


def _is_infra(f: Finding) -> bool:
    return f.category == "infra" or normalize_kind(f.kind) in INFRA_KINDS


def confirm_findings(
    initial: Sequence[Finding], rerun: Callable[[Finding], Finding | None]
) -> ConfirmResult:
    """Confirm failures with one retry pass; separate blips and infra faults from product bugs."""
    confirmed: list[Finding] = []
    blips: list[Finding] = []
    infra: list[Finding] = []
    for item in initial:
        latest = rerun(item)
        (blips if latest is None else infra if _is_infra(latest) else confirmed).append(
            item if latest is None else latest
        )
    return ConfirmResult(confirmed, blips, infra)


def _safe_screenshot_url(raw: str | None) -> str | None:
    if not raw or not (s := raw.strip()):
        return None
    scheme, host, _, user, pwd, bad = secret_text.parse_url_safe(s)
    return (
        scrub_url(s)
        if not bad and scheme == "https" and host and not user and not pwd
        else None
    )


def format_issue_title(f: Finding) -> str:
    return f"[nightly-e2e] {normalize_route(f.route)} {normalize_kind(f.kind)}"[:120]


def _format_cors_headers(status: int | None, headers: Mapping[str, str]) -> str:
    low = {k.lower(): scrub_text(v.strip()) for k, v in headers.items() if v.strip()}
    shown = [f"{k}: {low[k]}" for k in CORS_HEADERS if k in low]
    if status is not None and 400 <= status <= 599 and ACAO not in low:
        shown.append("Access-Control-Allow-Origin missing")
    return ", ".join(shown) if shown else "none"


def format_issue_body(f: Finding) -> str:
    """Format a scrubbed, plain-English issue body for a confirmed finding."""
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
    if shot := _safe_screenshot_url(f.screenshot):
        lines.append(f"Screenshot: {shot}")
    return "\n".join(lines) + "\n"


def plan_issue_filings(
    confirmed: Sequence[Finding],
    open_issues: Sequence[OpenIssue],
    *,
    max_new: int = DEFAULT_MAX_ISSUES_PER_RUN,
    already_sent: int = 0,
) -> FilingPlan:
    """Deduplicate confirmed findings against open issues and enforce HE-SEND-LIMIT cap."""
    existing = {fp: issue.number for issue in open_issues for fp in issue.fingerprints}
    budget, seen = max(0, max_new - max(0, already_sent)), set()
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
            (to_file if len(to_file) < budget else deferred).append((fp, item))
    return FilingPlan(to_file, skipped, deferred)


def _flatten_gh_items(raw_json: str) -> list[dict[object, object]]:
    parsed = json.loads(raw_json) if raw_json.strip() else []
    if not isinstance(parsed, list):
        raise TypeError("Forge issue listing must return a JSON list")
    items = (
        [row for page in parsed if isinstance(page, list) for row in page]
        if parsed and isinstance(parsed[0], list)
        else parsed
    )
    return [row for row in items if isinstance(row, dict) and "pull_request" not in row]


def _forge_issue_items(
    root: Path, label: str, *, include_closed: bool, since: str = ""
) -> tuple[list[dict[object, object]], bool]:
    from forge import detect_forge, glab
    from shipping import gh

    if detect_forge(root) != "gitlab":
        state = "all" if include_closed else "open"
        extra = f"&since={since}" if since else ""
        ep = f"repos/{{owner}}/{{repo}}/issues?state={state}&labels={urlparse.quote(label, safe='')}{extra}&per_page=100"
        return _flatten_gh_items(gh(root, "api", "--paginate", "--slurp", ep)), False
    out: list[dict[object, object]] = []
    base = (
        "issue",
        "list",
        "--output",
        "json",
        *(("--all",) if include_closed else ()),
        "--per-page",
        "100",
        "--label",
        label,
    )
    page = 1
    while True:
        raw = glab(root, *base, "--page", str(page), timeout=15.0)
        parsed = json.loads(raw) if raw.strip() else []
        if not isinstance(parsed, list):
            raise TypeError("GitLab issue listing must return a JSON list")
        rows = [row for row in parsed if isinstance(row, dict)]
        out.extend(rows)
        if len(rows) < 100:
            return out, True
        page += 1


def list_open_nightly_issues(root: Path, label: str = DEFAULT_LABEL) -> list[OpenIssue]:
    """Query all open issues carrying `label` on GitHub or GitLab (paginated)."""
    items, is_gl = _forge_issue_items(root, label, include_closed=False)
    nk, bk = ("iid", "description") if is_gl else ("number", "body")
    return [
        OpenIssue(
            cast(int, num),
            extract_fingerprints(f"{it.get('title') or ''}\n{it.get(bk) or ''}"),
        )
        for it in items
        if _is_int(num := it.get(nk))
    ]


def _count_sent_today(root: Path, label: str) -> int:
    today = datetime.now(UTC).strftime("%Y-%m-%d")
    items, _ = _forge_issue_items(
        root, label, include_closed=True, since=f"{today}T00:00:00Z"
    )
    return sum(1 for row in items if str(row.get("created_at") or "").startswith(today))


def create_nightly_issue(root: Path, label: str, title: str, body: str) -> str:
    """Create one labeled issue on GitHub or GitLab and return its URL."""
    from forge import detect_forge, glab
    from shipping import gh

    fn, flag = (
        (glab, "--description") if detect_forge(root) == "gitlab" else (gh, "--body")
    )
    return fn(
        root, "issue", "create", "--label", label, "--title", title, flag, body
    ).strip()


def file_nightly_issues(
    root: Path, config: NightlyConfig, confirmed: Sequence[Finding]
) -> FilingResult:
    """List open issues, deduplicate by fingerprint, enforce persistent daily HE-SEND-LIMIT cap, and file."""
    from forge import detect_forge
    from shipping import gh

    label = config["label"]
    open_issues = list_open_nightly_issues(root, label)
    sent_today = _count_sent_today(root, label)
    plan = plan_issue_filings(
        confirmed,
        open_issues,
        max_new=config["max_issues_per_run"],
        already_sent=sent_today,
    )
    if plan.to_file and detect_forge(root) != "gitlab":
        desc = "Automated nightly staging E2E failure"
        gh(
            root,
            "label",
            "create",
            label,
            "--force",
            "--description",
            desc,
            "--color",
            "d93f0b",
        )
    filed = [
        (
            fp,
            create_nightly_issue(
                root, label, format_issue_title(it), format_issue_body(it)
            ),
        )
        for fp, it in plan.to_file
    ]
    return FilingResult(filed, plan.skipped_duplicates, plan.deferred_by_cap)


def _header_pairs(headers: HeadersInput) -> list[tuple[str, str]]:
    return list(headers.items()) if isinstance(headers, Mapping) else list(headers)


def _cors_header_dict(pairs: Sequence[tuple[str, str]]) -> dict[str, str]:
    grouped: dict[str, list[str]] = {}
    for k, v in pairs:
        if (lk := k.lower()) in CORS_HEADERS and (sv := v.strip()):
            grouped.setdefault(lk, []).append(sv)
    return {k: ", ".join(grouped[k]) for k in CORS_HEADERS if k in grouped}


def evaluate_cors_response(
    url: str,
    origin: str,
    status: int,
    headers: HeadersInput,
    *,
    serves_cors: bool = True,
    route: str | None = None,
) -> Finding | None:
    """Fail when a 4xx/429/5xx response on a CORS endpoint lacks a valid exact Access-Control-Allow-Origin."""
    if not serves_cors or not (400 <= status <= 599):
        return None
    pairs = _header_pairs(headers)
    acaos = [v.strip() for k, v in pairs if k.lower() == ACAO and v.strip()]
    acacs = [
        v.strip().lower()
        for k, v in pairs
        if k.lower() == "access-control-allow-credentials" and v.strip()
    ]
    expected = origin.rstrip("/")
    if not acaos:
        kind = "cors-missing-on-error"
        msg = f"HTTP {status} lacks Access-Control-Allow-Origin for {origin}; browsers turn this into an opaque network TypeError"
    elif len(acaos) > 1 or "," in acaos[0]:
        kind = "cors-invalid-on-error"
        msg = f"HTTP {status} returned duplicate Access-Control-Allow-Origin headers ({', '.join(acaos)!r}) for {origin}"
    else:
        acao, acac = acaos[0], acacs[0] if acacs else ""
        if (acao == "*" and acac != "true") or acao == expected:
            return None
        kind = "cors-invalid-on-error"
        msg = f"HTTP {status} returned invalid CORS headers (ACAO={acao!r}, ACAC={acac!r}) for {origin}"
    return Finding(
        normalize_route(route or url),
        kind,
        scrub_url(url),
        msg,
        status,
        _cors_header_dict(pairs),
    )


def _send_probe(
    req: Request, opener: HttpOpener | None, timeout: float
) -> tuple[int, list[tuple[str, str]]]:
    try:
        if opener is not None:
            status, hdrs = opener(req, timeout)
            return status, _header_pairs(hdrs)
        from https_open import open_https

        with open_https(req, timeout=timeout) as resp:
            return resp.status, list(resp.headers.items())
    except urllib.error.HTTPError as err:
        return err.code, (list(err.headers.items()) if err.headers else [])


def probe_cors_error_endpoint(
    base_url: str,
    spec: CorsProbeSpec,
    *,
    opener: HttpOpener | None = None,
    timeout: float = 15.0,
) -> Finding | None:
    """Probe one configured read-only endpoint for CORS headers on 4xx/429/5xx error responses."""
    path, method = spec["path"], spec.get("method", "GET")
    origin = spec.get("origin") or _origin_of(base_url)
    url = urlparse.urljoin(base_url.rstrip("/") + "/", path.lstrip("/"))
    serves = spec.get("serves_cors", True)
    try:
        status, resp_hdrs = _send_probe(
            Request(url, method=method, headers={"Origin": origin}), opener, timeout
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
            _cors_header_dict(resp_hdrs),
        )
    return None


def _parse_recorded_headers(raw_h: object) -> list[tuple[str, str]]:
    if isinstance(raw_h, dict):
        return [(str(k), str(v)) for k, v in raw_h.items()]
    if isinstance(raw_h, list) and all(
        isinstance(p, list) and len(p) == 2 for p in raw_h
    ):
        return [(str(p[0]), str(p[1])) for p in raw_h]
    raise TypeError("Recorded response headers must be an object or [name, value] list")


def evaluate_recorded_responses(
    entries: Sequence[object], default_origin: str | None
) -> list[Finding]:
    """Evaluate recorded HTTP responses JSON for CORS-on-error faults."""
    findings: list[Finding] = []
    for e in entries:
        if not isinstance(e, dict):
            raise TypeError("Recorded response entry must be a JSON object")
        url, status = str(e.get("url") or ""), e.get("status")
        if not url or not _is_int(status):
            raise ValueError("Recorded response needs nonempty url and integer status")
        hdrs = _parse_recorded_headers(e.get("headers") or {})
        if not (orig := str(e.get("origin") or default_origin or "").strip()):
            raise ValueError(
                "Recorded response requires an entry 'origin' or --origin flag"
            )
        serves = e.get("serves_cors", True) is not False
        route = r if isinstance(r := e.get("route"), str) else None
        if hit := evaluate_cors_response(
            url, orig, cast(int, status), hdrs, serves_cors=serves, route=route
        ):
            findings.append(hit)
    return findings


def _first_err_line(err: BaseException) -> str:
    return " ".join(str(err).strip().splitlines()[:1]) or type(err).__name__


def session_nightly_notice(root: Path, config: NightlyConfig) -> str:
    """Return a concise SessionStart notice listing open nightly-E2E issue numbers only."""
    label = config["label"]
    try:
        open_issues = list_open_nightly_issues(root, label)
    except (OSError, ValueError, subprocess.SubprocessError) as err:
        return f"Nightly E2E: could not check open `{label}` issues ({_first_err_line(err)}); inspect open issues before starting new feature work."
    if not open_issues:
        return ""
    preview = ", ".join(f"#{i.number}" for i in open_issues[:5])
    more = f" +{len(open_issues) - 5} more" if len(open_issues) > 5 else ""
    return f'Nightly E2E: {len(open_issues)} open `{label}` issue(s): {preview}{more}. Fix one first (`Closes #<n>`) or get explicit user deferral in the plan (`Nightly E2E: N/A — user, this session: <reason> (#<n>), "<user words>"`) before starting new feature work.'


def _branch_closing_issues(root: Path, base: str, texts: Sequence[str]) -> set[int]:
    closed: set[int] = set()
    if base and base != "HEAD":
        cmd = ["git", "log", "--reverse", "--format=%x1e%B", f"{base}..HEAD"]
        done = subprocess.run(
            cmd, cwd=root, capture_output=True, text=True, errors="replace", check=False
        )
        if done.returncode == 0:
            for chunk in done.stdout.split("\x1e"):
                if not (msg := chunk.strip()):
                    continue
                nums = {int(n) for n in CLOSES_ISSUE_RE.findall(msg)}
                (
                    closed.difference_update
                    if msg.splitlines()[0].lstrip().lower().startswith("revert ")
                    else closed.update
                )(nums)
    for text in texts:
        closed.update(int(n) for n in PLAN_CLOSES_RE.findall(text))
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

    if stage == "Draft":
        return None
    texts = [
        p.read_text(encoding="utf-8", errors="replace")
        for p in plan_paths
        if p.is_file()
    ]
    defers = [m.group(1) for t in texts for m in NIGHTLY_DEFER_RE.finditer(t)]
    quoted = [d for d in defers if PERSON_QUOTE.search(d)]
    label = config["label"]
    try:
        open_issues = list_open_nightly_issues(root, label)
    except (OSError, ValueError, subprocess.SubprocessError) as err:
        return (
            None
            if quoted
            else f"Nightly E2E repair-first gate: could not check open `{label}` issues ({_first_err_line(err)}); check connectivity or record an explicit user deferral"
        )
    if not open_issues:
        return None
    open_ids = {i.number for i in open_issues}
    if open_ids & _branch_closing_issues(root, base, texts):
        return None
    deferred_ids = {int(n) for d in quoted for n in ISSUE_REF_RE.findall(d)}
    uncovered = sorted(open_ids - deferred_ids)
    if quoted and not uncovered:
        return None
    listed = ", ".join(f"#{n}" for n in (uncovered if quoted else sorted(open_ids))[:5])
    hint = 'write `Nightly E2E: N/A — user, this session: <reason> (#<n>), "<user sentence>"` or fix an open issue (`Closes #<n>`)'
    if quoted:
        return f"Nightly E2E repair-first gate: open `{label}` issue(s) ({listed}) are not covered by the plan deferral; {hint}"
    if defers:
        return f"Nightly E2E repair-first gate: open `{label}` issues ({listed}) exist and the plan deferral does not quote the user's words; {hint}"
    return f"Nightly E2E repair-first gate: {len(open_issues)} open `{label}` issue(s) ({listed}) must be fixed before new feature work; {hint}"


def check_nightly_repair(
    root: Path, applicable: Sequence[Path], base: str, stage: str
) -> None:
    """Enforce repair-first gate for `root` when registered in `project_files.NIGHTLY_CONFIGS`."""
    from project_files import NIGHTLY_CONFIGS

    if (cfg := NIGHTLY_CONFIGS.get(root)) is not None and (
        problem := repair_first_problem(root, cfg, applicable, base, stage)
    ):
        raise ValueError(problem)


def _load_json_list(path: Path, key: str, flag: str) -> list[object]:
    raw = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, dict) or not isinstance(raw.get(key), list):
        raise TypeError(f"{flag} JSON must be an object {{{key!r}: [...]}}")
    return cast(list[object], raw[key])


def _finding_from_json(raw: object) -> tuple[Finding, bool]:
    if not isinstance(raw, dict):
        raise TypeError("Each finding entry must be a JSON object")
    route = str(raw.get("route") or raw.get("url") or "/")
    kind = str(raw.get("kind") or raw.get("rule") or "unknown")
    st, hdrs, errs, shot = (
        raw.get("status"),
        raw.get("cors_headers"),
        raw.get("console_errors"),
        raw.get("screenshot"),
    )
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
    return f, (raw.get("confirmed") is not True or raw.get("retry_passed") is True)


def _finding_to_dict(f: Finding, *, confirmed: bool) -> dict[str, object]:
    return {
        "fingerprint": failure_fingerprint(f.route, f.kind),
        "route": normalize_route(f.route),
        "kind": normalize_kind(f.kind),
        "url": scrub_url(f.url),
        "status": f.status,
        "cors_headers": {k: scrub_text(v) for k, v in f.cors_headers.items()},
        "console_errors": [scrub_text(e) for e in f.console_errors],
        "network_summary": scrub_text(f.network_summary),
        "screenshot": _safe_screenshot_url(f.screenshot),
        "detail": scrub_text(f.detail),
        "category": f.category,
        "confirmed": confirmed,
    }


def _require_config(root: Path) -> NightlyConfig:
    if (cfg := load_nightly_config(root)) is None:
        raise ValueError("nightly_e2e is not enabled in hard-eng.gates.json")
    return cfg


def _run_live_cors_probes(base: str, specs: Sequence[CorsProbeSpec]) -> ConfirmResult:
    pairs = [(s, h) for s in specs if (h := probe_cors_error_endpoint(base, s))]
    by_id = {id(h): s for s, h in pairs}
    return confirm_findings(
        [h for _, h in pairs], lambda it: probe_cors_error_endpoint(base, by_id[id(it)])
    )


def _cmd_cors_check(root: Path, args: Namespace) -> int:
    if args.responses is not None:
        raw = _load_json_list(Path(args.responses), "responses", "--responses")
        res = ConfirmResult(evaluate_recorded_responses(raw, args.origin), [], [])
    elif args.url:
        u = urlparse.urlsplit(args.url)
        if u.scheme != "https" or not u.netloc:
            raise ValueError("--url must be an https:// URL")
        base = f"{u.scheme}://{u.netloc}"
        path = (u.path or "/") + (f"?{u.query}" if u.query else "")
        res = _run_live_cors_probes(
            base, [{"path": path, "origin": args.origin or base}]
        )
    else:
        cfg = _require_config(root)
        res = _run_live_cors_probes(cfg["url"], cfg["cors_error_endpoints"])
    if args.out is not None:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        to_d = _finding_to_dict
        report = {
            "findings": [to_d(f, confirmed=True) for f in res.confirmed],
            "infra_failures": [to_d(f, confirmed=True) for f in res.infra_failures],
            "transient_blips": [to_d(f, confirmed=False) for f in res.transient_blips],
        }
        out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    failures = [*res.confirmed, *res.infra_failures]
    for it in failures:
        print(
            f"FAIL {normalize_route(it.route)} {normalize_kind(it.kind)}: {scrub_text(it.detail)}",
            file=sys.stderr,
        )
    if not failures:
        print("Nightly E2E CORS error check passed (0 confirmed findings).")
    return 1 if failures else 0


def _cmd_file_issues(root: Path, args: Namespace) -> int:
    raw_paths = args.findings
    paths = (
        [Path(raw_paths)]
        if isinstance(raw_paths, (str, Path))
        else [Path(p) for p in (raw_paths or ())]
    )
    if not paths:
        raise ValueError("nightly-e2e file-issues requires --findings <path>")
    cfg = _require_config(root)
    entries = [e for p in paths for e in _load_json_list(p, "findings", "--findings")]
    confirmed = [
        f
        for f, skip in (_finding_from_json(x) for x in entries)
        if not skip and not _is_infra(f)
    ]
    res = file_nightly_issues(root, cfg, confirmed)
    print(
        f"Nightly E2E issues: {len(res.filed)} filed, {len(res.skipped_duplicates)} duplicate(s) skipped, "
        f"{len(res.deferred_by_cap)} deferred by HE-SEND-LIMIT cap (max {cfg['max_issues_per_run']})."
    )
    for fp, url in res.filed:
        print(f"  {fp} -> {url}")
    return 0


def nightly_e2e_command(root: Path, args: Namespace) -> int:
    """CLI entry for `python3 .hooks/hard-eng.py nightly-e2e <action>`."""
    action = str(args.action)
    if action in ("render-workflow", "validate-workflow"):
        from nightly_e2e_workflow import workflow_command

        return workflow_command(root, _require_config(root), action, bool(args.write))
    return (
        _cmd_cors_check(root, args)
        if action == "cors-check"
        else _cmd_file_issues(root, args)
    )
