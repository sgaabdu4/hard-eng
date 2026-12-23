"""Secret keys, values and home paths that must stay out of published text."""

from __future__ import annotations

import json
import re
from collections.abc import Iterable
from pathlib import Path
from urllib.parse import parse_qsl, unquote, urlsplit

CAMEL_SPLIT_RE = re.compile(r"(?<=[a-z0-9])(?=[A-Z])|[._/-]+")

B64URL_SEG_RE = re.compile(r"^[A-Za-z0-9_-]+$")

ALWAYS_SECRET_WORDS = frozenset(
    [
        "secret",
        "secrets",
        "password",
        "passwords",
        "passwd",
        "pwd",
        "credential",
        "credentials",
        "bearer",
        "hmac",
    ]
)

SENSITIVE_ANCESTOR_WORDS = frozenset(
    ["servicerole", "private", "credentials", "credential", "secrets", "secret"]
)

_SECRET_COMPOUND_ROOTS = [
    "privatekey",
    "servicerole",
    "servicerolekey",
    "apikey",
    "databaseurl",
    "dburl",
    "connectionstring",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "authkey",
    "accesskey",
    "certkey",
    "webhookkey",
]

SECRET_COMPOUNDS = frozenset(
    word for root in _SECRET_COMPOUND_ROOTS for word in (root, f"{root}s")
)

PUBLIC_API_QUALIFIERS = frozenset(
    ["public", "publishable", "site", "vapid", "firebase"]
)

NON_SECRET_TOKEN_PREFIXES = frozenset(
    [
        "max",
        "min",
        "budget",
        "context",
        "input",
        "output",
        "prompt",
        "completion",
        "window",
        "chunk",
        "total",
    ]
)

URL_SUFFIXES = frozenset({"url", "uri", "endpoint"})

METADATA_SUFFIXES = frozenset(
    [
        "url",
        "uri",
        "endpoint",
        "issuer",
        "ttl",
        "seconds",
        "ms",
        "minutes",
        "hours",
        "days",
        "header",
        "headername",
        "name",
        "prefix",
        "type",
        "claim",
        "expiry",
        "lifetime",
        "length",
        "minlength",
        "maxlength",
        "algorithm",
        "alg",
        "policy",
        "format",
        "version",
    ]
)

AUTH_WRAPPER_RE = re.compile(r"^(?:Bearer|Basic|Token)\s+(\S+)$", re.IGNORECASE)

SECRET_VALUE_RE = re.compile(
    r"(?:sk_(?:live|test)_|rk_(?:live|test)_|whsec_|sb_secret_|sbp_|gh[pousr]_|"
    r"github_pat_|glpat-|gloas-|glrt-|xox[bpas]-|(?:AKIA|ASIA)[0-9A-Z]{16}|"
    r"SG\.[A-Za-z0-9_-]{10,}|re_[A-Za-z0-9_-]{16,}|"
    r"-----BEGIN\s+(?:[A-Z0-9 ]+\s+)?PRIVATE\s+KEY(?:\s+BLOCK)?-----)"
)

SECRET_WEBHOOK_URL_RE = re.compile(
    r"^https?://(?:[^/@\s]*@)?(?:"
    r"hooks\.slack(?:-gov)?\.com(?::\d+)?/services/[A-Za-z0-9]+/[A-Za-z0-9]+/[A-Za-z0-9_-]{8,}|"
    r"(?:(?:ptb|canary)\.)?discord(?:app)?\.com(?::\d+)?/api(?:/v\d+)?/webhooks/\d+/[A-Za-z0-9_-]{16,}|"
    r"api\.telegram\.org(?::\d+)?/bot\d+:[A-Za-z0-9_-]{20,}|"
    r"webhook\.office\.com(?::\d+)?/webhookb2/[0-9a-f-]+@[0-9a-f-]+/IncomingWebhook/[0-9a-f]+/[0-9a-f-]+)",
    re.IGNORECASE,
)

GOOGLE_API_KEY_RE = re.compile(r"^AIza[0-9A-Za-z_-]{20,}$")

SCHEME_RE = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*://")

WEB_SCHEME_COLON_RE = re.compile(r"^(?:https?|wss?):", re.IGNORECASE)

HOST_REQUIRED_SCHEMES = frozenset({"http", "https", "ws", "wss", "ftp"})

URL_CREDENTIAL_PARAM_KEYS = frozenset(
    [
        "sig",
        "signature",
        "sas",
        "sastoken",
        "sharedaccesssignature",
        "x-amz-signature",
        "x-amz-credential",
        "x-amz-security-token",
        "x-goog-signature",
        "x-goog-credential",
        "x-vercel-protection-bypass",
    ]
)

BAD_HOST_CHARS = frozenset('#?%[]<>"{}|^`\\/@ ')

type KeyPath = tuple[str, ...]


def key_words(text: str) -> list[str]:
    return [word.lower() for word in CAMEL_SPLIT_RE.split(text) if word]


def _is_metadata_leaf(words: list[str]) -> bool:
    if len(words) < 2:
        return False
    return words[-1] in METADATA_SUFFIXES or "".join(words[-2:]) in METADATA_SUFFIXES


def _ends_with_secret_compound(words: list[str]) -> bool:
    tails = {"".join(words[-size:]) for size in (2, 3)}
    return bool((tails & SECRET_COMPOUNDS) - {"apikey", "apikeys"})


def _is_setting_leaf(leaf_words: list[str]) -> bool:
    """True for a leaf that names a setting of a secret (length, algorithm, ttl), never a URL."""
    if not leaf_words or leaf_words[-1] in URL_SUFFIXES:
        return False
    return (
        leaf_words[-1] in METADATA_SUFFIXES
        or "".join(leaf_words[-2:]) in METADATA_SUFFIXES
    )


def _is_sensitive_ancestor(anc_words: list[str], leaf_words: list[str]) -> bool:
    if not anc_words or _is_metadata_leaf(anc_words) or _is_setting_leaf(leaf_words):
        return False
    if _ends_with_secret_compound(anc_words):
        return True
    joined = "".join(anc_words)
    is_public_api = bool(set(anc_words) & PUBLIC_API_QUALIFIERS)
    if joined in {"apikey", "apikeys"} and is_public_api:
        return False
    if (
        set(anc_words) & ALWAYS_SECRET_WORDS
        or joined in SENSITIVE_ANCESTOR_WORDS
        or joined in SECRET_COMPOUNDS
    ):
        return True
    if "private" in anc_words and ("key" in anc_words or "keys" in anc_words):
        return True
    if anc_words[-2:] in (["api", "key"], ["api", "keys"]) and not is_public_api:
        return True
    if anc_words[-1] in {"token", "tokens"}:
        return len(anc_words) < 2 or anc_words[-2] not in NON_SECRET_TOKEN_PREFIXES
    return False


def _is_secret_leaf_words(leaf_words: list[str]) -> bool:
    if _is_metadata_leaf(leaf_words):
        return False
    if set(leaf_words) & ALWAYS_SECRET_WORDS:
        return True
    if "private" in leaf_words and ("key" in leaf_words or "keys" in leaf_words):
        return True
    if leaf_words[-2:] in (["api", "key"], ["api", "keys"]) and not (
        set(leaf_words) & PUBLIC_API_QUALIFIERS
    ):
        return True
    if (
        leaf_words[-1] == "tokens"
        and len(leaf_words) >= 2
        and leaf_words[-2] in NON_SECRET_TOKEN_PREFIXES
    ):
        return False
    return leaf_words[-1] in {"token", "tokens"}


def is_secret_key(key_path: KeyPath) -> bool:
    """True when a key path or sensitive ancestor section names a secret."""
    if not key_path:
        return False
    if any(is_secret_value(part) for part in key_path):
        return True
    leaf_words = key_words(key_path[-1])
    if any(
        _is_sensitive_ancestor(key_words(part), leaf_words) for part in key_path[:-1]
    ):
        return True
    if not leaf_words:
        return False
    joined_leaf = "".join(leaf_words)
    if joined_leaf in SECRET_COMPOUNDS:
        parent_firebase = len(key_path) >= 2 and "firebase" in key_words(key_path[-2])
        return not (
            joined_leaf in {"apikey", "apikeys"}
            and (parent_firebase or bool(set(leaf_words) & PUBLIC_API_QUALIFIERS))
        )
    return _ends_with_secret_compound(leaf_words) or _is_secret_leaf_words(leaf_words)


def _decode_b64url_json_obj(segment: str) -> dict[str, object] | None:
    if len(segment) < 2 or not B64URL_SEG_RE.fullmatch(segment):
        return None
    import base64

    padded = segment + ("=" * (-len(segment) % 4))
    try:
        raw = base64.urlsafe_b64decode(padded.encode("ascii"))
        parsed = json.loads(raw.decode("utf-8"))
    except (ValueError, RecursionError):
        return None
    return parsed if isinstance(parsed, dict) else None


def is_jwt_token(text: str) -> bool:
    parts = text.split(".")
    if len(parts) != 3:
        return False
    header_seg, payload_seg, sig_seg = parts
    header = _decode_b64url_json_obj(header_seg)
    if header is None or not isinstance(header.get("alg"), str):
        return False
    if _decode_b64url_json_obj(payload_seg) is None:
        return False
    if header["alg"].lower() == "none" and sig_seg == "":
        return True
    return len(sig_seg) >= 8 and bool(B64URL_SEG_RE.fullmatch(sig_seg))


def _token_is_secret(text: str, *, allow_google_key: bool = False) -> bool:
    if SECRET_VALUE_RE.match(text) or is_jwt_token(text):
        return True
    if (match := AUTH_WRAPPER_RE.match(text)) and len(match.group(1)) >= 8:
        return True
    return not allow_google_key and bool(GOOGLE_API_KEY_RE.fullmatch(text))


def parse_url_safe(
    text: str,
) -> tuple[str | None, str | None, int | None, str | None, str | None, bool]:
    """Return `(scheme, host, port, username, password, malformed)` using stdlib `urlsplit`."""
    if not (SCHEME_RE.match(text) or text.startswith("//")):
        if WEB_SCHEME_COLON_RE.match(text):
            return None, None, None, None, None, True
        return None, None, None, None, None, False
    if any(ch.isspace() or ord(ch) < 0x20 for ch in text):
        return None, None, None, None, None, True
    candidate = f"https:{text}" if text.startswith("//") else text
    try:
        parsed = urlsplit(candidate)
        port = parsed.port
    except ValueError:
        return None, None, None, None, None, True
    scheme = parsed.scheme.lower()
    host = parsed.hostname
    if not host:
        malformed = scheme in HOST_REQUIRED_SCHEMES or text.startswith("//")
        return scheme, None, port, parsed.username, parsed.password, malformed
    if any(ch in BAD_HOST_CHARS for ch in host):
        return scheme, None, port, parsed.username, parsed.password, True
    return scheme, host.lower(), port, parsed.username, parsed.password, False


def _url_query_has_secret(text: str, *, allow_google_key: bool) -> bool:
    candidate = f"https:{text}" if text.startswith("//") else text
    try:
        parsed = urlsplit(candidate)
    except ValueError:
        return False
    return any(
        (param.lower() in URL_CREDENTIAL_PARAM_KEYS and len(raw_val.strip()) >= 8)
        or _token_is_secret(raw_val.strip(), allow_google_key=allow_google_key)
        for param, raw_val in parse_qsl(parsed.query, keep_blank_values=False)
    )


def is_secret_value(value: object, key_path: KeyPath = ()) -> bool:
    """True when a leaf holds a known secret prefix, auth header, JWT, webhook secret, or URL credential."""
    if not isinstance(value, str) or not (text := value.strip()):
        return False
    words = {word for part in key_path for word in key_words(part)}
    allow_google_key = bool(words & {"firebase", "public", "publishable"})
    if _token_is_secret(
        text, allow_google_key=allow_google_key
    ) or SECRET_WEBHOOK_URL_RE.search(text):
        return True
    scheme, _, _, username, password, _ = parse_url_safe(text)
    if password or (
        username and _token_is_secret(unquote(username).strip(), allow_google_key=False)
    ):
        return True
    return scheme is not None and _url_query_has_secret(
        text, allow_google_key=allow_google_key
    )


KEY_HEADER = 'A changed line holds a provider secret value in one piece, which GitHub push protection refuses even when it is fake; write it in parts, such as "sk_" + "live_" + "...":'
KEY_LENGTH = 20
KEY_TAIL = frozenset("_.+/=-")


def one_piece_at(line: str, start: int) -> bool:
    """A provider value of at least KEY_LENGTH characters starts at `start`; a quoted private key header alone holds no key."""
    hit = SECRET_VALUE_RE.match(line, start)
    if hit is None or hit[0].startswith("-"):
        return False
    end = hit.end()
    while end < len(line) and (line[end].isalnum() or line[end] in KEY_TAIL):
        end += 1
    return end - start >= KEY_LENGTH


def quote_places(line: str) -> list[int]:
    places: list[int] = []
    for quote in "\"'`":
        at = line.find(quote)
        while at != -1:
            places.append(at + 1)
            at = line.find(quote, at + 1)
    return places


def one_piece_keys(
    added: dict[str, list[tuple[int, str]]], unowned: tuple[str, ...]
) -> list[str]:
    """The refusal of each changed line outside the `unowned` folders that holds a quoted provider value in one piece, named by its place, never its words."""
    found = [
        f"  {name}:{number} adds a secret value in one piece"
        for name, lines in added.items()
        if not name.startswith(unowned)
        for number, line in lines
        if any(one_piece_at(line, at) for at in quote_places(line))
    ]
    return ["\n".join([KEY_HEADER, *found])] if found else []


HOME_PATH_RE: re.Pattern[str] | None = None
COMMIT_WORD_RE: re.Pattern[str] | None = None
PLACEHOLDER_ACCOUNTS = frozenset({"user", "username", "you", "yourname", "name"})
DOCUMENT_SUFFIXES = (".md", ".markdown", ".mdx")
PLAN_MARKS = (
    (
        r"(?<![\w.~-])(?:/private)?(?:/tmp|/var/folders)/[A-Za-z0-9_]",
        "holds a temp-folder path; write the path relative to the project, or as `$TMPDIR/…`",
    ),
    (
        r"(?i)(?<![a-z0-9])(?:(?:session|cse)_01[a-z0-9]{20,}|task_[a-z]_[0-9a-f]{32})"
        r"|(?<![a-z])(?:task|thread|session)s?(?:[ _-]?id)?[\s:=#\"'`(\[/_-]{1,4}"
        r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}",
        "holds an agent task, thread or session ID; remove it, or name the work in words",
    ),
)


def home_paths(
    name: str, lines: Iterable[tuple[int, str]], placeholders: bool = False
) -> list[str]:
    """The refusal of each line that holds a home-folder path; `placeholders` passes a path whose account is a placeholder name."""
    global HOME_PATH_RE
    if HOME_PATH_RE is None:
        from source_scan import HOME_ROOTS

        roots = "|".join(map(re.escape, HOME_ROOTS[:2]))
        windows = r"(?<![A-Za-z0-9_])[A-Za-z]:\\{1,2}Users\\{1,2}"
        HOME_PATH_RE = re.compile(
            rf"(?:(?<![\w.~-])(?:{roots})|{windows})([A-Za-z0-9_][A-Za-z0-9._-]*)"
        )
    return [
        f"{name}:{number} holds a home-folder path; write the path relative to the project, or as `~/…`"
        for number, line in lines
        if any(
            not (placeholders and found[1].rstrip(".") in PLACEHOLDER_ACCOUNTS)
            for found in HOME_PATH_RE.finditer(line)
        )
    ]


def plan_marks(name: str, lines: list[tuple[int, str]]) -> list[str]:
    return [
        f"{name}:{number} {words}"
        for number, line in lines
        for pattern, words in PLAN_MARKS
        if re.search(pattern, line)
    ]


def replaced_commits(
    root: Path, added: dict[str, list[tuple[int, str]]], point: str
) -> list[str]:
    """The refusal of each plan word that Git resolves to a commit which neither HEAD nor the base reaches; one Git call, and none without a hex word."""
    global COMMIT_WORD_RE
    if COMMIT_WORD_RE is None:
        COMMIT_WORD_RE = re.compile(r"(?<![\w-])[0-9a-f]{7,40}(?![\w-])")
    cited = [
        (name, number, word)
        for name, lines in added.items()
        for number, line in lines
        for word in COMMIT_WORD_RE.findall(line)
    ]
    if not cited:
        return []
    import subprocess

    from plans import release_references

    words = sorted({word for _, _, word in cited})
    listed = subprocess.check_output(
        ["git", "rev-list", "--ignore-missing", *words]
        + ["--not", "HEAD", point, *release_references(root)],
        cwd=root,
        text=True,
    ).split()
    lost = {word for word in words if any(c.startswith(word) for c in listed)}
    return [
        f"{name}:{number} names commit {word}, which HEAD and the base do not reach; "
        "cite a commit that one of them holds, or name the change in words"
        for name, number, word in cited
        if word in lost
    ]


def private_text(
    root: Path,
    added: dict[str, list[tuple[int, str]]],
    candidates: set[str],
    point: str,
) -> list[str]:
    """The refusals of added lines that hold what a tracked plan or Markdown document must not publish; `candidates` are the files with a home root on an added line."""
    from plans import is_plan_path
    from project_files import UNOWNED

    problems: list[str] = []
    plans: dict[str, list[tuple[int, str]]] = {}
    for name, lines in sorted(added.items()):
        if is_plan_path(Path(name)):
            plans[name] = lines
            if name in candidates:
                problems += home_paths(name, lines)
            problems += plan_marks(name, lines)
        elif (
            name in candidates
            and name.lower().endswith(DOCUMENT_SUFFIXES)
            and not name.startswith(UNOWNED)
        ):
            problems += home_paths(name, lines, True)
    return problems + replaced_commits(root, plans, point)
