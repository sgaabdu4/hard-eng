"""Local E2E server port and teardown checks: require env or free ports and own-process teardown."""

import json
import re
from pathlib import PurePosixPath

from comments import UNOWNED

E2E_PORT_HEADER = "E2E-PORTS: Local E2E configs and scripts must take a server port from the environment or a free-port helper, and stop only the process they started:"
JS_SUFFIXES = frozenset({".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"})
SHELL_SUFFIXES = frozenset({".sh", ".bash", ".zsh"})
E2E_FOLDERS = frozenset({"e2e", "playwright", "cypress"})
E2E_CONFIG_NAME = re.compile(
    r"^(?:playwright|cypress)(?:\.[A-Za-z0-9_-]+)?\.config\.[^/]+$", re.IGNORECASE
)
E2E_SCRIPT_STEM = re.compile(r"(?:^|[-_.])e2e(?:[-_.]|$)", re.IGNORECASE)
E2E_SCRIPT_KEY = re.compile(r"(?:^|[:_-])e2e(?:[:_-]|$)", re.IGNORECASE)
SPEC_NAME = re.compile(
    r"\.(?:spec|test|cy|e2e)\.[^/]+$|^test_.*\.py$|_test\.py$|^conftest\.py$",
    re.IGNORECASE,
)
HASH_COMMENT = re.compile(r"('[^']*'|\"(?:\\.|[^\"\\])*\")|((?:^|(?<=\s))#.*)")
LOCAL_PORT_URL = re.compile(
    r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\]):([1-9]\d{1,4})\b",
    re.IGNORECASE,
)
PORT_PROP = re.compile(r"(?<![\w$])port\s*:\s*([^,\n};]+)")
POS_PORT_LITERAL = re.compile(r"^['\"]?([1-9]\d{1,4})['\"]?$")
COND_PORT_LITERAL = re.compile(
    r"\?\s*['\"]?([1-9]\d{1,4})['\"]?\s*:\s*['\"]?([1-9]\d{1,4})['\"]?"
)
ENV_PORT_VAR = re.compile(
    r"(?:process\.env|Bun\.env|Deno\.env\.get|import\.meta\.env|os\.environ(?:\.get)?|os\.getenv)"
    r"\s*(?:\.\s*|\[\s*['\"]|\(\s*['\"])?\w*(?:PORT|URL|HOST|ORIGIN|ENDPOINT|SERVER)\w*"
    r"|\$\{\s*\w*(?:PORT|URL|HOST|ORIGIN|ENDPOINT|SERVER)\w*\s*(?::[-=?+]|[-=?+])",
    re.IGNORECASE,
)
ENV_DESTRUCTURE = re.compile(
    r"\{\s*[^}\n]*\b\w*(?:PORT|URL|HOST|ORIGIN|ENDPOINT|SERVER)\w*\s*=[^}\n]*\}\s*=\s*(?:process|Bun)\.env\b",
    re.IGNORECASE,
)
FREE_PORT_HELPER = re.compile(
    r"\b(?:get|find|allocate|pick|next|choose)?_?(?:free_?)?port(?:s|Promise|Sync|Numbers)?\s*\("
    r"|\bportfinder\b|\.listen\s*\(\s*0\b|\.bind\s*\([^)]*,\s*0\s*\)|(?<![\w$])port\s*:\s*0\b",
    re.IGNORECASE,
)
FIXED_PORT_CONST = re.compile(
    r"\b(?:const|let|var)\s+\w*port\w*\s*=\s*['\"]?([1-9]\d{1,4})['\"]?\s*(?:[;\n]|$)",
    re.IGNORECASE,
)
FIXED_PORT_ASSIGN = re.compile(
    r"(?<![\w$])(?:export\s+)?(?:E2E_|APP_|SERVER_|WEB_|DEV_)?PORT=['\"]?([1-9]\d{1,4})['\"]?(?=\s|$|[;&|])"
)
FIXED_PORT_FLAG = re.compile(
    r"--port(?:=|\s+)([1-9]\d{1,4})\b"
    r"|\bhttp\.server\s+([1-9]\d{1,4})\b"
    r"|\brunserver\s+(?:(?:localhost|127\.0\.0\.1|0\.0\.0\.0):)?([1-9]\d{1,4})\b"
)
SERVER_WORD = re.compile(
    r"\b(?:vite|next|nuxt|astro|serve|dev|preview|start|uvicorn|gunicorn|flask|rails|http-server|server|bun|npm|pnpm|yarn|npx|node|python3?)\b",
    re.IGNORECASE,
)
SHORT_PORT_FLAG = re.compile(r"(?<!\w)-p(?:=|\s+)([1-9]\d{2,4})\b")
KILL_BY_NAME = re.compile(
    r"\b(?:pkill|killall)\b"
    r"|\btaskkill\b[^\n;|&]*/im\b"
    r"|\bpgrep\b[^\n]*\bkill\b"
    r"|\bps\b[^\n]*\|\s*grep\b[^\n]*\bkill\b",
    re.IGNORECASE,
)
KILL_BY_PORT = re.compile(
    r"\bfuser\b[^\n;|&]*(?:-k\b|--kill\b)"
    r"|\blsof\b[^\n]*\bkill\b"
    r"|\bkill\b[^\n]*\blsof\b"
    r"|\bkill-port\b"
    r"|\bkillPort\s*\("
    r"|\b(?:ss|netstat)\b[^\n]*\bkill\b",
    re.IGNORECASE,
)


def strip_comments(name: str, text: str) -> str:
    suffix = PurePosixPath(name).suffix.lower()
    if suffix in JS_SUFFIXES:
        from source_scan import code_without_comments

        return code_without_comments(text, suffix)
    if suffix in SHELL_SUFFIXES or suffix == ".py":
        return "\n".join(
            HASH_COMMENT.sub(lambda match: match[1] or "", line)
            for line in text.splitlines()
        )
    return text


def is_e2e_config(path: PurePosixPath) -> bool:
    return bool(E2E_CONFIG_NAME.match(path.name)) or path.name.lower() == "cypress.json"


def _is_e2e_script(path: PurePosixPath) -> bool:
    suffix = path.suffix.lower()
    if suffix not in JS_SUFFIXES | SHELL_SUFFIXES | {".py"}:
        return False
    if SPEC_NAME.search(path.name):
        return False
    if E2E_SCRIPT_STEM.search(path.stem):
        return True
    return any(part.lower() in E2E_FOLDERS for part in path.parts[:-1])


def _is_e2e_teardown_file(path: PurePosixPath) -> bool:
    if is_e2e_config(path) or _is_e2e_script(path):
        return True
    suffix = path.suffix.lower()
    return suffix in JS_SUFFIXES | SHELL_SUFFIXES | {".py"} and any(
        part.lower() in E2E_FOLDERS for part in path.parts[:-1]
    )


def line_of(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


def _statement_prefix(text: str, pos: int) -> str:
    paren = 0
    start = 0
    for index in range(pos - 1, -1, -1):
        ch = text[index]
        if ch == ")":
            paren += 1
        elif ch == "(" and paren > 0:
            paren -= 1
        elif paren == 0 and (
            ch in (";", "}") or (ch == "{" and text[index - 1 : index] != "$")
        ):
            start = index + 1
            break
    segment = text[start:pos]
    comma = segment.rfind(",")
    if comma >= 0 and "os.environ.get(" not in segment and "os.getenv(" not in segment:
        segment = segment[comma + 1 :]
    return segment


def _has_env_guard(text: str, pos: int) -> bool:
    prefix = _statement_prefix(text, pos)
    if ENV_PORT_VAR.search(prefix) or FREE_PORT_HELPER.search(prefix):
        return True
    line_start = text.rfind("\n", 0, pos) + 1
    line_end = text.find("\n", pos)
    line = text[line_start : len(text) if line_end < 0 else line_end]
    return bool(ENV_DESTRUCTURE.search(line))


def _line_before(text: str, pos: int) -> str:
    return text[text.rfind("\n", 0, pos) + 1 : pos]


def _port_prop_literal(code: str, match: re.Match[str]) -> str | None:
    value = match[1].strip()
    if ENV_PORT_VAR.search(value) or FREE_PORT_HELPER.search(value):
        return None
    if FREE_PORT_HELPER.search(_line_before(code, match.start())):
        return None
    literal = POS_PORT_LITERAL.match(value) or COND_PORT_LITERAL.search(value)
    return None if literal is None else literal[1]


def _js_port_prop_hits(
    name: str, code: str, has_file_port_source: bool, seen_lines: set[int]
) -> list[str]:
    hits: list[str] = []
    for match in PORT_PROP.finditer(code):
        if (port := _port_prop_literal(code, match)) and (
            line := line_of(code, match.start())
        ) not in seen_lines:
            seen_lines.add(line)
            hits.append(
                f"{name}:{line} hard-codes server port {port}; read the port from an env var or a free-port helper"
            )
    if has_file_port_source:
        return hits
    for match in FIXED_PORT_CONST.finditer(code):
        if (line := line_of(code, match.start())) not in seen_lines:
            seen_lines.add(line)
            hits.append(
                f"{name}:{line} hard-codes constant port {match[1]} without an env var or free-port helper"
            )
    return hits


def _fixed_command_port(line: str) -> str | None:
    if assign := FIXED_PORT_ASSIGN.search(line):
        return assign[1]
    if flag := FIXED_PORT_FLAG.search(line):
        return next(group for group in flag.groups() if group)
    if SERVER_WORD.search(line) and (short := SHORT_PORT_FLAG.search(line)):
        return short[1]
    return None


def _command_port_hits(name: str, code: str, seen_lines: set[int]) -> list[str]:
    hits: list[str] = []
    for line_no, line in enumerate(code.splitlines(), 1):
        if line_no in seen_lines:
            continue
        if port := _fixed_command_port(line):
            seen_lines.add(line_no)
            hits.append(
                f"{name}:{line_no} hard-codes server port {port}; read the port from an env var or a free-port helper"
            )
    return hits


def _port_hits_in_text(name: str, code: str, *, is_js: bool) -> list[str]:
    hits: list[str] = []
    seen_lines: set[int] = set()
    has_file_port_source = bool(
        ENV_PORT_VAR.search(code)
        or ENV_DESTRUCTURE.search(code)
        or FREE_PORT_HELPER.search(code)
    )
    for match in LOCAL_PORT_URL.finditer(code):
        if not _has_env_guard(code, match.start()):
            line = line_of(code, match.start())
            if line not in seen_lines:
                seen_lines.add(line)
                hits.append(
                    f"{name}:{line} hard-codes localhost port {match[1]}; read the port or base URL from an env var or a free-port helper"
                )
    if is_js:
        hits += _js_port_prop_hits(name, code, has_file_port_source, seen_lines)
    return hits + _command_port_hits(name, code, seen_lines)


def _teardown_kill_hits(name: str, code: str) -> list[str]:
    hits: list[str] = []
    for line_no, line in enumerate(code.splitlines(), 1):
        if KILL_BY_PORT.search(line):
            hits.append(
                f"{name}:{line_no} kills servers by port; stop only the PID or process group started by this run"
            )
        elif KILL_BY_NAME.search(line):
            hits.append(
                f"{name}:{line_no} kills servers by process name; stop only the PID or process group started by this run"
            )
    return hits


def _package_script_hits(name: str, lines: list[str], key: str, cmd: str) -> list[str]:
    quoted = f'"{key}"'
    line_no = next((n for n, line in enumerate(lines, 1) if quoted in line), 1)
    hits: list[str] = []
    if KILL_BY_PORT.search(cmd) or KILL_BY_NAME.search(cmd):
        hits.append(
            f"{name}:{line_no} script `{key}` kills servers by port or name; stop only the process started by this run"
        )
    if port := _fixed_command_port(cmd):
        hits.append(
            f"{name}:{line_no} script `{key}` hard-codes server port {port}; read the port from an env var or a free-port helper"
        )
    elif (url := LOCAL_PORT_URL.search(cmd)) and not _has_env_guard(cmd, url.start()):
        hits.append(
            f"{name}:{line_no} script `{key}` hard-codes localhost port {url[1]}; read the port from an env var or a free-port helper"
        )
    return hits


def _package_e2e_hits(name: str, text: str) -> list[str]:
    try:
        manifest = json.loads(text)
    except ValueError:
        return []
    scripts = manifest.get("scripts") if isinstance(manifest, dict) else None
    if not isinstance(scripts, dict):
        return []
    lines = text.splitlines()
    hits: list[str] = []
    for key, cmd in scripts.items():
        if isinstance(key, str) and isinstance(cmd, str) and E2E_SCRIPT_KEY.search(key):
            hits += _package_script_hits(name, lines, key, cmd)
    return hits


def _file_port_and_teardown_hits(name: str, text: str) -> list[str]:
    if name.startswith(UNOWNED):
        return []
    path = PurePosixPath(name)
    if path.name == "package.json":
        return _package_e2e_hits(name, text)
    check_ports = is_e2e_config(path) or _is_e2e_script(path)
    check_teardown = _is_e2e_teardown_file(path)
    if not (check_ports or check_teardown):
        return []
    code = strip_comments(name, text)
    hits = (
        _port_hits_in_text(name, code, is_js=path.suffix.lower() in JS_SUFFIXES)
        if check_ports
        else []
    )
    return hits + (_teardown_kill_hits(name, code) if check_teardown else [])


def e2e_port_hits(texts: dict[str, str]) -> list[str]:
    """Fail when an E2E config or script hard-codes a localhost port or kills servers by port or name."""
    hits: list[str] = []
    for name, text in sorted(texts.items()):
        hits += _file_port_and_teardown_hits(name, text)
    return hits
