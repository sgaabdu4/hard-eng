"""E2E cleanup: run-id tagging, leftovers check, local E2E port/teardown gate, and hosted E2E gate."""

import json
import os
import re
import secrets
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path, PurePosixPath

from comments import UNOWNED

E2E_CLEANUP_HEADER = "E2E-CLEANUP: Hosted E2E runs must tag created rows and verify no tagged leftovers remain:"
E2E_PORT_HEADER = "E2E-PORTS: Local E2E configs and scripts must take a server port from the environment or a free-port helper, and stop only the process they started:"
DEFAULT_PREFIX = "he-e2e"
E2E_JOB_RE = re.compile(r"\b(?:playwright|cypress|e2e)\b", re.IGNORECASE)
HOSTED_URL_RE = re.compile(
    r"https?://(?!(?:localhost|127\.0\.0\.1|0\.0\.0\.0)\b)[^\s'\"`]+"
)
LOCAL_URL_RE = re.compile(
    r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0)\b", re.IGNORECASE
)
TARGET_KEY = re.compile(
    r"(?:^|_)(?:BASE_?URL|APP_URL|SITE_URL|TARGET_URL)$|^(?:E2E|PLAYWRIGHT|CYPRESS)_\w*URL$",
    re.IGNORECASE,
)
TARGET_FLAG = re.compile(r"--(?:base-?url|baseURL)[= ]+(\S+)", re.IGNORECASE)
HOSTED_TARGET_WORD = re.compile(r"staging|preview|prod|deployed", re.IGNORECASE)
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
CLEANUP_CMD_RE = re.compile(r"\bhard-eng\.py\s+e2e-cleanup\b")
TABLE_COUNT_LINE = re.compile(r"^\s*([A-Za-z_][\w.-]*)\s*[:=]\s*(\d+)\s*$")

JS_SUFFIXES = frozenset(
    {".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"}
)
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
    r"|\bportfinder\b|\.listen\s*\(\s*0\b|\.bind\s*\([^)]*,\s*0\s*\)",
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


def run_tag(run_id: str | None = None, *, prefix: str = DEFAULT_PREFIX) -> str:
    """Return a run-scoped tag for E2E-created rows."""
    resolved = (
        run_id
        or os.environ.get("HARD_ENG_E2E_RUN_ID")
        or os.environ.get("GITHUB_RUN_ID")
        or os.environ.get("CI_PIPELINE_ID")
        or f"{datetime.now(UTC).strftime('%Y%m%dT%H%M%SZ')}-{secrets.token_hex(4)}"
    )
    return f"{prefix}-{resolved}"


def is_older_tag(
    tag: str, current_run_id: str, *, prefix: str = DEFAULT_PREFIX
) -> bool:
    """True when `tag` is a run tag created by an earlier E2E run."""
    lead = f"{prefix}-"
    if not tag.startswith(lead):
        return False
    other = tag[len(lead) :]
    if not other or other == current_run_id:
        return False
    if other.isdigit() and current_run_id.isdigit():
        return int(other) < int(current_run_id)
    return other != current_run_id


def _leftovers_command(root: Path) -> list[str] | None:
    path = root / "hard-eng.gates.json"
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError):
        return None
    e2e = data.get("e2e") if isinstance(data, dict) else None
    cmd = e2e.get("leftovers") if isinstance(e2e, dict) else None
    if (
        isinstance(cmd, list)
        and cmd
        and all(isinstance(part, str) and part for part in cmd)
    ):
        return list(cmd)
    return None


def _is_int(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _parse_json_leftovers(parsed: object) -> list[tuple[str, int]] | int | None:
    if _is_int(parsed):
        return int(parsed)  # type: ignore[arg-type]
    if isinstance(parsed, dict) and all(_is_int(v) for v in parsed.values()):
        return [(str(k), int(v)) for k, v in parsed.items()]
    if isinstance(parsed, list) and all(
        isinstance(e, dict)
        and isinstance(e.get("table"), str)
        and _is_int(e.get("count"))
        for e in parsed
    ):
        return [(e["table"], int(e["count"])) for e in parsed]
    return None


def _parse_leftovers_output(text: str) -> list[tuple[str, int]] | int | None:
    stripped = text.strip()
    if not stripped:
        return None
    if stripped.isdigit():
        return int(stripped)
    try:
        return _parse_json_leftovers(json.loads(stripped))
    except json.JSONDecodeError:
        pass
    rows: list[tuple[str, int]] = []
    for line in stripped.splitlines():
        if not line.strip():
            continue
        match = TABLE_COUNT_LINE.match(line)
        if not match:
            return None
        rows.append((match[1], int(match[2])))
    return rows or None


def check_leftovers(root: Path, run_id: str | None = None) -> list[str]:
    """Run the project's `e2e.leftovers` command and fail if any tagged rows remain."""
    command = _leftovers_command(root)
    if not command:
        return [
            "hard-eng.gates.json: e2e.leftovers is missing; declare the command that prints 0 when no tagged E2E leftovers remain"
        ]
    env = dict(os.environ)
    if run_id:
        env["HARD_ENG_E2E_RUN_ID"] = run_id
    done = subprocess.run(
        command,
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip() or f"exit {done.returncode}"
        return [f"e2e.leftovers command failed: {detail}"]
    parsed = _parse_leftovers_output(done.stdout)
    if parsed is None:
        return [
            f"e2e.leftovers must print 0 or table counts, got: {done.stdout.strip()!r}"
        ]
    if isinstance(parsed, int):
        if parsed == 0:
            return []
        return [f"e2e leftovers remain: {parsed} tagged rows"]
    nonzero = [(table, count) for table, count in parsed if count > 0]
    if not nonzero:
        return []
    detail = ", ".join(f"{table}: {count}" for table, count in nonzero)
    return [f"e2e leftovers remain: {detail}"]


def _job_has_cleanup(job: dict[object, object]) -> bool:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return False
    for step in steps:
        if (
            isinstance(step, dict)
            and isinstance(step.get("run"), str)
            and CLEANUP_CMD_RE.search(step["run"])
        ):
            return True
    return False


def _job_targets(job: dict[object, object]) -> list[str]:
    """The settings that name where an E2E job's tests go: URL-like env values, base URL flags and the deploy environment."""
    listed = job.get("steps")
    steps = (
        [s for s in listed if isinstance(s, dict)] if isinstance(listed, list) else []
    )
    found = [
        str(value)
        for env in (job.get("env"), *(step.get("env") for step in steps))
        if isinstance(env, dict)
        for key, value in env.items()
        if TARGET_KEY.search(str(key))
    ]
    found += [
        flag
        for step in steps
        if isinstance(run := step.get("run"), str)
        for flag in TARGET_FLAG.findall(run)
    ]
    environment = job.get("environment")
    if isinstance(environment, dict):
        environment = environment.get("name")
    return [*found, *([str(environment)] if environment else [])]


def _job_is_hosted_e2e(job_name: str, job: dict[object, object]) -> bool:
    serialized = json.dumps(job, default=str)
    if not (E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)):
        return False
    if LOCAL_STACK_E2E.search(serialized):
        return False
    return any(
        not LOCAL_URL_RE.search(target)
        and bool(HOSTED_URL_RE.search(target) or HOSTED_TARGET_WORD.search(target))
        for target in _job_targets(job)
    )


def e2e_cleanup_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Fail when a hosted E2E workflow job lacks `e2e.leftovers` config or an `e2e-cleanup` step."""
    import yaml

    found: list[str] = []
    has_hosted = False
    for name, text in sorted(texts.items()):
        if not (
            name.startswith(".github/workflows/") and name.endswith((".yml", ".yaml"))
        ):
            continue
        if not E2E_JOB_RE.search(text):
            continue
        try:
            workflow = yaml.safe_load(text)
        except yaml.YAMLError:
            continue
        jobs = workflow.get("jobs") if isinstance(workflow, dict) else None
        if not isinstance(jobs, dict):
            continue
        for job_name, job in jobs.items():
            if not isinstance(job, dict) or not _job_is_hosted_e2e(str(job_name), job):
                continue
            has_hosted = True
            has_step = _job_has_cleanup(job) or any(
                isinstance(other, dict)
                and _job_has_cleanup(other)
                and (
                    other.get("needs") == job_name
                    or (
                        isinstance(other.get("needs"), list)
                        and job_name in other["needs"]
                    )
                )
                for other in jobs.values()
            )
            if not has_step:
                found.append(
                    f"{name} job {job_name}: hosted E2E job lacks an e2e-cleanup step; "
                    "add `python3 .hooks/hard-eng.py e2e-cleanup` (with `if: always()`)"
                )
    if has_hosted and _leftovers_command(root) is None:
        found.append(
            "hard-eng.gates.json: hosted E2E job found without `e2e.leftovers`; "
            'add `"e2e": {"leftovers": [<command>]}` that prints 0 when no tagged rows remain'
        )
    return found


def _strip_hash_comment(line: str) -> str:
    quote = ""
    escaped = False
    for index, ch in enumerate(line):
        if escaped:
            escaped = False
        elif ch == "\\" and quote != "'":
            escaped = True
        elif quote:
            if ch == quote:
                quote = ""
        elif ch in ("'", '"'):
            quote = ch
        elif ch == "#" and (index == 0 or line[index - 1].isspace()):
            return line[:index]
    return line


def _strip_comments(name: str, text: str) -> str:
    suffix = PurePosixPath(name).suffix.lower()
    if suffix in JS_SUFFIXES:
        from source_scan import code_without_comments

        return code_without_comments(text, suffix)
    if suffix in SHELL_SUFFIXES or suffix == ".py":
        return "\n".join(_strip_hash_comment(line) for line in text.splitlines())
    return text


def _is_e2e_config(path: PurePosixPath) -> bool:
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
    if _is_e2e_config(path) or _is_e2e_script(path):
        return True
    suffix = path.suffix.lower()
    return suffix in JS_SUFFIXES | SHELL_SUFFIXES | {".py"} and any(
        part.lower() in E2E_FOLDERS for part in path.parts[:-1]
    )


def _line_of(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


def _statement_prefix(text: str, pos: int) -> str:
    start = max(text.rfind(ch, 0, pos) for ch in (";", "}")) + 1
    brace = text.rfind("{", start, pos)
    while brace > 0 and text[brace - 1] == "$":
        brace = text.rfind("{", start, brace)
    if brace >= 0:
        start = brace + 1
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
            line = _line_of(code, match.start())
            if line not in seen_lines:
                seen_lines.add(line)
                hits.append(
                    f"{name}:{line} hard-codes localhost port {match[1]}; read the port or base URL from an env var or a free-port helper"
                )
    if is_js:
        hits += _js_port_prop_hits(name, code, has_file_port_source, seen_lines)
    hits += _command_port_hits(name, code, seen_lines)
    return hits


def _js_port_prop_hits(
    name: str, code: str, has_file_port_source: bool, seen_lines: set[int]
) -> list[str]:
    hits: list[str] = []
    for match in PORT_PROP.finditer(code):
        value = match[1].strip()
        if ENV_PORT_VAR.search(value) or FREE_PORT_HELPER.search(value):
            continue
        if FREE_PORT_HELPER.search(_line_before(code, match.start())):
            continue
        literal = POS_PORT_LITERAL.match(value) or COND_PORT_LITERAL.search(value)
        if literal:
            line = _line_of(code, match.start())
            if line not in seen_lines:
                seen_lines.add(line)
                hits.append(
                    f"{name}:{line} hard-codes server port {literal[1]}; read the port from an env var or a free-port helper"
                )
    if not has_file_port_source:
        for match in FIXED_PORT_CONST.finditer(code):
            line = _line_of(code, match.start())
            if line not in seen_lines:
                seen_lines.add(line)
                hits.append(
                    f"{name}:{line} hard-codes constant port {match[1]} without an env var or free-port helper"
                )
    return hits


def _command_port_hits(name: str, code: str, seen_lines: set[int]) -> list[str]:
    hits: list[str] = []
    for line_no, line in enumerate(code.splitlines(), 1):
        if line_no in seen_lines:
            continue
        port = _fixed_command_port(line)
        if port:
            seen_lines.add(line_no)
            hits.append(
                f"{name}:{line_no} hard-codes server port {port}; read the port from an env var or a free-port helper"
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
        if not (isinstance(key, str) and isinstance(cmd, str) and E2E_SCRIPT_KEY.search(key)):
            continue
        quoted = f'"{key}"'
        line_no = next((n for n, line in enumerate(lines, 1) if quoted in line), 1)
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


def e2e_port_hits(texts: dict[str, str]) -> list[str]:
    """Fail when an E2E config or script hard-codes a localhost port or kills servers by port or name."""
    found: list[str] = []
    for name, text in sorted(texts.items()):
        if name.startswith(UNOWNED):
            continue
        path = PurePosixPath(name)
        if path.name == "package.json":
            found += _package_e2e_hits(name, text)
            continue
        check_ports = _is_e2e_config(path) or _is_e2e_script(path)
        check_teardown = _is_e2e_teardown_file(path)
        if not (check_ports or check_teardown):
            continue
        code = _strip_comments(name, text)
        if check_ports:
            found += _port_hits_in_text(
                name, code, is_js=path.suffix.lower() in JS_SUFFIXES
            )
        if check_teardown:
            found += _teardown_kill_hits(name, code)
    return found


def run_cli(root: Path, *, tag_only: bool, run_id: str | None) -> int:
    if tag_only:
        print(run_tag(run_id))
        return 0
    findings = check_leftovers(root, run_id=run_id)
    if findings:
        print("\n".join(findings), file=sys.stderr)
        return 1
    return 0
