"""E2E cleanup: run-id tagging, leftovers check, local E2E port/teardown gate, and hosted E2E gate."""

import ast
import json
import os
import re
import secrets
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path, PurePosixPath

from comments import UNOWNED

E2E_CLEANUP_HEADER = "E2E-CLEANUP: Hosted E2E runs must tag created rows, restore mutated accounts in always-run blocks, and verify no leftovers remain:"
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
HOSTED_CONFIG_ENV = re.compile(
    r"\b(?:STAGING|PREVIEW|PROD|DEPLOYED|HOSTED)_\w*URL\b", re.IGNORECASE
)
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
CLEANUP_CMD_RE = re.compile(r"\bhard-eng\.py\s+e2e-cleanup\b")
ALWAYS_EXPR = re.compile(r"\balways\s*\(\s*\)", re.IGNORECASE)
TABLE_COUNT_LINE = re.compile(r"^\s*([A-Za-z_][\w.-]*)\s*[:=]\s*(\d+)\s*$")

EXPECT_LINE = re.compile(r"^\s*(?:await\s+)?(?:expect|assert)\b")
TRY_OPEN = re.compile(r"\btry\s*\{")
CATCH_OPEN = re.compile(r"\s*catch\b")
FINALLY_OPEN = re.compile(r"\s*finally\s*\{")
DESCRIBE_CALL = re.compile(
    r"\b(?:test\s*\.\s*)?(?:describe|context)(?:\s*\.\s*(?:only|skip|serial|parallel|configure))*\s*\("
)
AFTER_HOOK = re.compile(r"(?<!\.)\b(?:test\s*\.\s*)?(?:afterEach|afterAll|after)\s*\(")
PY_TEARDOWN_NAMES = frozenset(
    {
        "tearDown",
        "tearDownClass",
        "teardown_method",
        "teardown_class",
        "teardown_module",
        "teardown_function",
    }
)
ACCOUNT_MUTATIONS: dict[str, re.Pattern[str]] = {
    "password": re.compile(
        r"\b(?:update|change|reset|set|rotate)(?:_?user)?_?password\b"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;\n]*\bpassword\s*[:=]"
        r"|\b(?:post|put|patch)\s*\(\s*['\"`][^'\"`]*password[^'\"`]*['\"`]"
        r"|\bcy\.request\s*\(\s*['\"](?:POST|PUT|PATCH)['\"]\s*,\s*['\"`][^'\"`]*password[^'\"`]*['\"`]"
        r"|\.update\s*\(\s*\{[^}\n]*\bpassword(?:_hash)?\s*:"
        r"|\bUPDATE\s+\w+\s+SET\b[^;\n]*\bpassword\b"
        r"|['\"][^'\"\n]*(?:new[\s_-]+password|confirm[\s_-]+password|(?:change|update|reset|save)[\s_-]+password)[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
    "role": re.compile(
        r"\b(?:update|change|set|assign|revoke|grant|promote|demote)(?:_?(?:user|staff|member))?_?(?:roles?|permissions?|labels|membership)\b"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;\n]*\broles?\s*[:=]"
        r"|\b(?:post|put|patch|delete)\s*\(\s*['\"`][^'\"`]*/(?:roles?|permissions?|memberships?)\b"
        r"|\bcy\.request\s*\(\s*['\"](?:POST|PUT|PATCH|DELETE)['\"]\s*,\s*['\"`][^'\"`]*/(?:roles?|permissions?|memberships?)\b"
        r"|\.update\s*\(\s*\{[^}\n]*\broles?\s*:"
        r"|\bUPDATE\s+\w+\s+SET\b[^;\n]*\broles?\s*="
        r"|['\"][^'\"\n]*(?:change|update|set|assign|revoke)[\s_-]+role[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
    "session": re.compile(
        r"\b(?:delete|revoke|invalidate|terminate|expire|rotate|update|clear)_?sessions?\b"
        r"|\badmin\.sign_?out\b"
        r"|\bsign_?out\s*\([^)\n]*\bscope\s*[:=]\s*['\"](?:global|others)['\"]"
        r"|\b(?:delete|put|patch)\s*\(\s*['\"`][^'\"`]*/sessions?(?:/|\b)"
        r"|\bpost\s*\(\s*['\"`][^'\"`]*/sessions?/(?:revoke|invalidate|delete|terminate|expire|rotate)\b"
        r"|\bcy\.request\s*\(\s*['\"](?:DELETE|PUT|PATCH)['\"]\s*,\s*['\"`][^'\"`]*/sessions?(?:/|\b)"
        r"|\.from\s*\(\s*['\"]\w*sessions?\w*['\"]\s*\)\s*\.\s*(?:delete|update)\s*\("
        r"|\b(?:DELETE\s+FROM|UPDATE)\s+\w*sessions?\w*\b"
        r"|['\"][^'\"\n]*(?:(?:revoke|invalidate|end|terminate)[\s_-]+(?:all[\s_-]+)?sessions?|(?:sign|log)[\s_-]+out[\s_-]+(?:all|everywhere|other))[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
}
GENERIC_ACCOUNT_RESTORE = re.compile(
    r"\b(?:restore|reset|revert)(?:_?(?:account|user|staff|member|auth|credentials?|state))\b",
    re.IGNORECASE,
)
ACCOUNT_RESTORES: dict[str, re.Pattern[str]] = {
    "password": re.compile(
        r"\b(?:restore|reset|revert)(?:_?(?:user|staff))?_?password\b", re.IGNORECASE
    ),
    "role": re.compile(
        r"\b(?:restore|reset|revert)(?:_?(?:user|staff))?_?(?:roles?|permissions?|labels|membership)\b",
        re.IGNORECASE,
    ),
    "session": re.compile(
        r"\b(?:restore|reset|recreate|create|refresh)_?sessions?\b"
        r"|\b(?:sign_?in|log_?in|authenticate|reauthenticate)\w*\s*\(",
        re.IGNORECASE,
    ),
}
E2E_SPEC_EXT = re.compile(r"\.(?:e2e|cy)\.[^/]+$", re.IGNORECASE)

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


def _has_always(mapping: dict[object, object]) -> bool:
    cond = mapping.get("if")
    return isinstance(cond, str) and bool(ALWAYS_EXPR.search(cond))


def _step_runs_cleanup(step: object) -> bool:
    return (
        isinstance(step, dict)
        and isinstance(step.get("run"), str)
        and bool(CLEANUP_CMD_RE.search(step["run"]))
    )


def _job_has_cleanup(
    job: dict[object, object], *, require_step_always: bool = True
) -> bool:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return False
    for step in steps:
        if not _step_runs_cleanup(step):
            continue
        assert isinstance(step, dict)
        if require_step_always:
            if _has_always(step):
                return True
        elif "if" not in step or _has_always(step):
            return True
    return False


def _job_has_any_cleanup(job: dict[object, object]) -> bool:
    steps = job.get("steps")
    return isinstance(steps, list) and any(_step_runs_cleanup(step) for step in steps)


def _downstream_cleanup(
    jobs: dict[object, object], job_name: object, *, require_always: bool
) -> bool:
    for other in jobs.values():
        if not isinstance(other, dict):
            continue
        needs = other.get("needs")
        depends = needs == job_name or (isinstance(needs, list) and job_name in needs)
        if not depends:
            continue
        if require_always:
            if _has_always(other) and _job_has_cleanup(
                other, require_step_always=False
            ):
                return True
        elif _job_has_any_cleanup(other):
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


def _workflow_cleanup_hits(texts: dict[str, str]) -> tuple[list[str], bool]:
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
            if _job_has_cleanup(job, require_step_always=True) or _downstream_cleanup(
                jobs, job_name, require_always=True
            ):
                continue
            if _job_has_any_cleanup(job) or _downstream_cleanup(
                jobs, job_name, require_always=False
            ):
                found.append(
                    f"{name} job {job_name}: hosted E2E cleanup step must run with `if: always()`"
                )
            else:
                found.append(
                    f"{name} job {job_name}: hosted E2E job lacks an e2e-cleanup step; "
                    "add `python3 .hooks/hard-eng.py e2e-cleanup` (with `if: always()`)"
                )
    return found, has_hosted


def _has_hosted_config(texts: dict[str, str]) -> bool:
    for name, text in texts.items():
        if name.startswith(UNOWNED) or not _is_e2e_config(PurePosixPath(name)):
            continue
        code = _strip_comments(name, text)
        if (
            HOSTED_TARGET_WORD.search(name)
            or HOSTED_URL_RE.search(code)
            or HOSTED_CONFIG_ENV.search(code)
        ):
            return True
    return False


def _is_e2e_spec(name: str, text: str) -> bool:
    if name.startswith(UNOWNED):
        return False
    path = PurePosixPath(name)
    suffix = path.suffix.lower()
    if suffix not in JS_SUFFIXES | {".py"} or path.name.lower() == "conftest.py":
        return False
    if E2E_SPEC_EXT.search(path.name):
        return True
    if not SPEC_NAME.search(path.name):
        return False
    if any(part.lower() in E2E_FOLDERS for part in path.parts[:-1]):
        return True
    return "@playwright/test" in text or "cypress" in path.name.lower()


def _closing_delim(flat: str, start: int, opener: str, closer: str) -> int | None:
    depth = 0
    for index in range(start, len(flat)):
        if flat[index] == opener:
            depth += 1
        elif flat[index] == closer:
            depth -= 1
            if depth == 0:
                return index
    return None


def _skip_catch(flat: str, pos: int) -> int | None:
    catch = CATCH_OPEN.match(flat, pos)
    if catch is None:
        return pos
    pos = catch.end()
    while pos < len(flat) and flat[pos].isspace():
        pos += 1
    if flat[pos : pos + 1] == "(":
        paren_end = _closing_delim(flat, pos, "(", ")")
        if paren_end is None:
            return None
        pos = paren_end + 1
        while pos < len(flat) and flat[pos].isspace():
            pos += 1
    if flat[pos : pos + 1] != "{":
        return pos
    catch_end = _closing_delim(flat, pos, "{", "}")
    return None if catch_end is None else catch_end + 1


def _js_try_finally_spans(
    flat: str,
) -> list[tuple[tuple[int, int], tuple[int, int]]]:
    pairs: list[tuple[tuple[int, int], tuple[int, int]]] = []
    for match in TRY_OPEN.finditer(flat):
        try_brace = match.end() - 1
        try_end = _closing_delim(flat, try_brace, "{", "}")
        if try_end is None:
            continue
        pos = _skip_catch(flat, try_end + 1)
        if pos is None:
            continue
        if fin := FINALLY_OPEN.match(flat, pos):
            fin_brace = fin.end() - 1
            fin_end = _closing_delim(flat, fin_brace, "{", "}")
            if fin_end is not None:
                pairs.append(((try_brace, try_end + 1), (fin_brace, fin_end + 1)))
    return pairs


def _js_always_scopes(
    name: str, text: str
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], tuple[int, int]]]]:
    from source_scan import scan

    suffix = PurePosixPath(name).suffix.lower()
    masked = list(text)
    for _, start, close, _ in scan(text, suffix):
        masked[start:close] = " " * (close - start)
    flat = "".join(masked)
    pairs = _js_try_finally_spans(flat)
    always = [fin for _, fin in pairs]
    describes: list[tuple[int, int]] = []
    for match in DESCRIBE_CALL.finditer(flat):
        end = _closing_delim(flat, match.end() - 1, "(", ")")
        if end is not None:
            describes.append((match.start(), end + 1))
    for match in AFTER_HOOK.finditer(flat):
        end = _closing_delim(flat, match.end() - 1, "(", ")")
        if end is None:
            continue
        hook = (match.start(), end + 1)
        always.append(hook)
        enclosing = [d for d in describes if d[0] < match.start() < d[1]]
        scope = max(enclosing, key=lambda d: d[0]) if enclosing else (0, len(text))
        pairs.append((scope, hook))
    return always, pairs


def _py_always_scopes(
    text: str,
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], tuple[int, int]]]]:
    from clock_scope import Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return [], []
    offsets = Offsets(text)
    always: list[tuple[int, int]] = []
    pairs: list[tuple[tuple[int, int], tuple[int, int]]] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Try) and node.body and node.finalbody:
            try_span = (
                offsets.span(node.body[0])[0],
                offsets.span(node.body[-1])[1],
            )
            fin_span = (
                offsets.span(node.finalbody[0])[0],
                offsets.span(node.finalbody[-1])[1],
            )
            always.append(fin_span)
            pairs.append((try_span, fin_span))
        elif isinstance(node, ast.ClassDef):
            cls_span = offsets.span(node)
            for item in node.body:
                if (
                    isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
                    and item.name in PY_TEARDOWN_NAMES
                ):
                    td = offsets.span(item)
                    always.append(td)
                    pairs.append((cls_span, td))
    for item in tree.body:
        if (
            isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
            and item.name in PY_TEARDOWN_NAMES
        ):
            td = offsets.span(item)
            always.append(td)
            pairs.append(((0, len(text)), td))
    return always, pairs


def _restores_kind(block: str, kind: str) -> bool:
    return bool(
        GENERIC_ACCOUNT_RESTORE.search(block)
        or ACCOUNT_RESTORES[kind].search(block)
        or ACCOUNT_MUTATIONS[kind].search(block)
    )


def _uncovered_account_hits(
    name: str,
    code: str,
    always: list[tuple[int, int]],
    pairs: list[tuple[tuple[int, int], tuple[int, int]]],
) -> list[str]:
    hits: list[str] = []
    for kind, pattern in ACCOUNT_MUTATIONS.items():
        seen_lines: set[int] = set()
        for match in pattern.finditer(code):
            pos = match.start()
            if any(start <= pos < end for start, end in always):
                continue
            line_start = code.rfind("\n", 0, pos) + 1
            line_end = code.find("\n", pos)
            line_text = code[line_start : len(code) if line_end < 0 else line_end]
            if EXPECT_LINE.match(line_text):
                continue
            covered = any(
                scope[0] <= pos < scope[1]
                and _restores_kind(code[restore[0] : restore[1]], kind)
                for scope, restore in pairs
            )
            if covered:
                continue
            line_no = _line_of(code, pos)
            if line_no not in seen_lines:
                seen_lines.add(line_no)
                hits.append(
                    f"{name}:{line_no} mutates {kind} in a hosted E2E spec without restoring it in finally, afterEach or afterAll"
                )
    return hits


def _hosted_spec_hits(texts: dict[str, str], repo_hosted: bool) -> list[str]:
    hits: list[str] = []
    for name, text in sorted(texts.items()):
        if not _is_e2e_spec(name, text):
            continue
        code = _strip_comments(name, text)
        if not (
            repo_hosted or HOSTED_TARGET_WORD.search(name) or HOSTED_URL_RE.search(code)
        ):
            continue
        if not any(pattern.search(code) for pattern in ACCOUNT_MUTATIONS.values()):
            continue
        if name.endswith(".py"):
            always, pairs = _py_always_scopes(text)
        else:
            always, pairs = _js_always_scopes(name, text)
        hits += _uncovered_account_hits(name, code, always, pairs)
    return hits


def e2e_cleanup_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Fail when a hosted E2E workflow lacks `if: always()` cleanup or `e2e.leftovers`, or a hosted spec mutates account state without an always-run restore."""
    found, has_hosted = _workflow_cleanup_hits(texts)
    if has_hosted and _leftovers_command(root) is None:
        found.append(
            "hard-eng.gates.json: hosted E2E job found without `e2e.leftovers`; "
            'add `"e2e": {"leftovers": [<command>]}` that prints 0 when no tagged rows or changed accounts remain'
        )
    repo_hosted = has_hosted or _has_hosted_config(texts)
    found += _hosted_spec_hits(texts, repo_hosted)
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
        if not (
            isinstance(key, str) and isinstance(cmd, str) and E2E_SCRIPT_KEY.search(key)
        ):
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
        elif (url := LOCAL_PORT_URL.search(cmd)) and not _has_env_guard(
            cmd, url.start()
        ):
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
