"""Report workflow cache settings and enforce CI mise token configuration."""

import json
import re
import sys
from collections.abc import Mapping
from pathlib import Path, PurePosixPath

VARIABLE_OR_SELF_HOSTED_CONDITION = re.compile(r"vars\.|self-hosted")

TOOL_DIRECTORIES = (
    "MISE_DATA_DIR",
    "MISE_CACHE_DIR",
    "MISE_STATE_DIR",
    "BUN_INSTALL_CACHE_DIR",
)


UNKEPT_DIRECTORY = re.compile(
    rf"\b({'|'.join(TOOL_DIRECTORIES)})(?:=|: *)"
    r"[^\n]*(?:RUNNER_TEMP|runner\.temp)"
)
BROWSER_CACHE = "ms-playwright"

MISE_TOKEN_HEADER = (
    "CI mise token: Each workflow `run:` step that invokes `mise` must set "
    "GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND "
    "(in workflow, job or step `env:`, or inline) so runners do not hit "
    "GitHub's anonymous API rate limit."
)
MISE_TOKEN_VARS = frozenset(
    {"GITHUB_TOKEN", "MISE_GITHUB_TOKEN", "MISE_GITHUB_CREDENTIAL_COMMAND"}
)
MISE_SUBCOMMANDS = frozenset(
    {
        "install",
        "i",
        "exec",
        "x",
        "use",
        "u",
        "upgrade",
        "up",
        "env",
        "run",
        "r",
        "ls-remote",
        "latest",
        "outdated",
        "plugins",
        "plugin",
        "registry",
        "self-update",
        "sync",
        "tool",
        "trust",
        "reshim",
    }
)
MISE_FLAGS_WITH_VALUE = frozenset(
    {"-C", "--cd", "-E", "--env", "--profile", "-j", "--jobs"}
)
SHELL_OPERATORS = frozenset({"&&", "||", ";", "|", "&", "(", ")"})
SHELL_KEYWORDS = frozenset({"if", "then", "elif", "else", "do", "fi", "!", "{"})
LAUNCHER_VALUE_FLAGS = frozenset({"-p", "--package", "-u", "--unset", "-C", "--cwd"})
ENV_ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
MISE_ARRAY_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=\([^)]*\bmise\b[^)]*\)$")
INLINE_MISE_TOKEN = re.compile(
    r"(?:^|[\s;&|(])(?:export\s+)?"
    r"(?:GITHUB_TOKEN|MISE_GITHUB_TOKEN|MISE_GITHUB_CREDENTIAL_COMMAND)=[^\s;&|]+"
)
GITHUB_ENV_MISE_TOKEN = re.compile(
    r"\b(?:GITHUB_TOKEN|MISE_GITHUB_TOKEN|MISE_GITHUB_CREDENTIAL_COMMAND)="
)
PLAYWRIGHT_INSTALL_WITH_DEPS = re.compile(
    r"\bplaywright\s+install\b[^\n]*--with-deps\b"
    r"|--with-deps\b[^\n]*\bplaywright\s+install\b"
)
PLAYWRIGHT_SHELL_GUARD = re.compile(
    r"\bcache[-_]?hit\b"
    r"|\[\s*!?\s*-[defxs]\b"
    r"|\btest\s+!?\s*-[defxs]\b"
    r"|\bif\b[^\n]*(?:ms-playwright|PLAYWRIGHT_BROWSERS_PATH|chromium|firefox|webkit|cache[-_]?hit|-[defxsz]\b)"
    r"|\|\|\s*[^\n]*\bplaywright\s+install\b",
    re.IGNORECASE,
)


def tool_directory_messages(relative: str, text: str) -> list[str]:
    """One message for the lines that set a tool directory from the runner temp folder, ignoring the runner's own value."""
    found = [
        (str(number), match[1])
        for number, line in enumerate(text.splitlines(), 1)
        if (match := UNKEPT_DIRECTORY.search(line)) and f"${{{match[1]}:-" not in line
    ]
    if not found:
        return []
    names = list(dict.fromkeys(name for _, name in found))
    step = "; ".join(
        f'echo "{name}=${{{name}:-$RUNNER_TEMP/hard-eng-tools/...}}"' for name in names
    )
    # shellcheck, which actionlint runs, refuses one redirect for each line (SC2129).
    step = step if len(names) == 1 else f"{{ {step}; }}"
    sets, lines = ("sets", "that line") if len(found) == 1 else ("set", "those lines")
    message = (
        f"CI tool directories: {relative}:{','.join(number for number, _ in found)} "
        f"{sets} {', '.join(names)} from the runner temp folder, so a runner that "
        "exports its own value is ignored and every run downloads the tools again. "
        f'Replace {lines} with a step whose `run: |` block holds {step} >> "$GITHUB_ENV"; '
        "then remove an `env:` key that has no lines left; "
        "a job env mapping cannot read the runner's value."
    )
    return [message]


def _is_playwright_cache_step(step: dict[str, object]) -> bool:
    uses = str(step.get("uses", ""))
    if not uses.startswith(("actions/cache@", "actions/cache/restore@")):
        return False
    raw_with = step.get("with")
    path = str(raw_with.get("path", "")) if isinstance(raw_with, dict) else ""
    return BROWSER_CACHE in path or "PLAYWRIGHT_BROWSERS_PATH" in path


def browser_cache_messages(relative: str, text: str) -> list[str]:
    """Playwright cache steps whose default folder is missing when the runner sets its own browser path."""
    import yaml

    if "PLAYWRIGHT_BROWSERS_PATH" in text:
        return []
    try:
        jobs = yaml.safe_load(text).get("jobs")
    except (yaml.YAMLError, AttributeError):
        return []
    messages = []
    for job_name, job in (jobs if isinstance(jobs, dict) else {}).items():
        if not isinstance(job, dict) or not VARIABLE_OR_SELF_HOSTED_CONDITION.search(
            json.dumps(job.get("runs-on"))
        ):
            continue
        for step in job.get("steps") or []:
            if not isinstance(step, dict):
                continue
            path = str((step.get("with") or {}).get("path", ""))
            if (
                str(step.get("uses", "")).startswith("actions/cache@")
                and BROWSER_CACHE in path
            ):
                messages.append(
                    f"CI browser cache: {relative} job {job_name} caches {path.strip()}, "
                    "which does not exist when the runner sets PLAYWRIGHT_BROWSERS_PATH, so "
                    "the cache is never saved. Add a step before it with echo "
                    '"PLAYWRIGHT_BROWSERS_PATH=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/'
                    'ms-playwright}" >> "$GITHUB_ENV" and cache ${{ env.PLAYWRIGHT_BROWSERS_PATH }}.'
                )
    return messages


def _non_comment_lines(script: str) -> list[str]:
    return [
        stripped
        for raw in script.splitlines()
        if (stripped := raw.strip()) and not stripped.startswith("#")
    ]


def _playwright_step_guarded(
    step: dict[str, object], cache_ids: set[str], active_text: str
) -> bool:
    condition = str(step.get("if", ""))
    if "cache-hit" in condition.lower():
        return True
    if any(f"steps.{cache_id}.outputs" in condition for cache_id in cache_ids):
        return True
    return bool(PLAYWRIGHT_SHELL_GUARD.search(active_text))


def _job_playwright_install_messages(
    relative: str, job_name: object, job: dict[str, object]
) -> list[str]:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return []
    cache_steps = [
        step
        for step in steps
        if isinstance(step, dict) and _is_playwright_cache_step(step)
    ]
    if not cache_steps:
        return []
    cache_ids = {str(step["id"]) for step in cache_steps if step.get("id")}
    messages: list[str] = []
    for step in steps:
        if not isinstance(step, dict) or not isinstance(step.get("run"), str):
            continue
        active = "\n".join(_non_comment_lines(step["run"]))
        if not PLAYWRIGHT_INSTALL_WITH_DEPS.search(active):
            continue
        if _playwright_step_guarded(step, cache_ids, active):
            continue
        messages.append(
            f"CI Playwright install: {relative} job {job_name} runs `playwright install --with-deps` "
            "unconditionally alongside a Playwright browser cache step, so every run reinstalls "
            "browsers even on a cache hit. Guard browser installation on "
            "`steps.<cache-id>.outputs.cache-hit != 'true'` (or an existing browser directory check) "
            "and run only `playwright install-deps` on a cache hit."
        )
    return messages


def playwright_install_messages(relative: str, text: str) -> list[str]:
    """Warn when a job caches Playwright browsers yet runs `playwright install --with-deps` unconditionally."""
    import yaml

    lowered = text.lower()
    if "playwright" not in lowered or "cache" not in lowered:
        return []
    try:
        loaded = yaml.safe_load(text)
    except yaml.YAMLError:
        return []
    jobs = loaded.get("jobs") if isinstance(loaded, dict) else None
    if not isinstance(jobs, dict):
        return []
    return [
        message
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        for message in _job_playwright_install_messages(relative, job_name, job)
    ]


def _flush_word(word: list[str], segment: list[str]) -> None:
    if word:
        segment.append("".join(word))
        word.clear()


def _consume_quoted(line: str, index: int, quote: str, word: list[str]) -> int:
    index += 1
    while index < len(line):
        char = line[index]
        if char == "\\" and quote == '"' and index + 1 < len(line):
            word.append(line[index + 1])
            index += 2
            continue
        if char == quote:
            return index + 1
        word.append(char)
        index += 1
    return index


def _split_shell_segments(line: str) -> list[list[str]]:
    segments: list[list[str]] = []
    segment: list[str] = []
    word: list[str] = []
    index = 0
    while index < len(line):
        char = line[index]
        if char in {"'", '"'}:
            index = _consume_quoted(line, index, char, word)
            continue
        if char == "\\" and index + 1 < len(line):
            word.append(line[index + 1])
            index += 2
            continue
        if char == "#" and not word:
            break
        if char.isspace() or char in SHELL_OPERATORS:
            _flush_word(word, segment)
            if char in SHELL_OPERATORS and segment:
                segments.append(segment)
                segment = []
        else:
            word.append(char)
        index += 1
    _flush_word(word, segment)
    if segment:
        segments.append(segment)
    return segments


def _skip_flags(tokens: list[str], index: int) -> int:
    while index < len(tokens) and tokens[index].startswith("-"):
        flag = tokens[index]
        index += 2 if flag in LAUNCHER_VALUE_FLAGS else 1
    return index


def _skip_launcher_prefix(tokens: list[str]) -> list[str]:
    index = 0
    while index < len(tokens):
        word = tokens[index]
        if word in SHELL_KEYWORDS or ENV_ASSIGN.match(word):
            index += 1
            continue
        base = PurePosixPath(word).name
        if base in {"env", "command", "exec", "time", "sudo", "nohup"}:
            index = _skip_flags(tokens, index + 1)
            continue
        if base in {"bunx", "npx"}:
            index = _skip_flags(tokens, index + 1)
            continue
        if index + 1 < len(tokens) and (base, tokens[index + 1]) in {
            ("bun", "x"),
            ("pnpm", "dlx"),
        }:
            index = _skip_flags(tokens, index + 2)
            continue
        break
    return tokens[index:]


def _is_mise_head(word: str, mise_vars: set[str]) -> bool:
    if PurePosixPath(word).name == "mise":
        return True
    return any(
        word in {f"${var}", f"${{{var}}}", f"${{{var}[@]}}"} for var in mise_vars
    )


def _segment_invokes_mise(segment: list[str], mise_vars: set[str]) -> bool:
    args = _skip_launcher_prefix(segment)
    if not args:
        return False
    if PurePosixPath(args[0]).name in {"sh", "bash"} and "-c" in args[1:]:
        pos = args.index("-c")
        if pos + 1 < len(args):
            return _line_invokes_mise(args[pos + 1], mise_vars)
    if not _is_mise_head(args[0], mise_vars):
        return False
    index = 1
    while index < len(args) and args[index].startswith("-"):
        flag = args[index]
        index += 2 if flag in MISE_FLAGS_WITH_VALUE else 1
    return index < len(args) and args[index] in MISE_SUBCOMMANDS


def _line_invokes_mise(line: str, mise_vars: set[str]) -> bool:
    return any(
        _segment_invokes_mise(segment, mise_vars)
        for segment in _split_shell_segments(line)
    )


def _first_mise_line(script: str) -> tuple[int, str] | None:
    mise_vars: set[str] = set()
    for offset, raw in enumerate(script.splitlines()):
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if match := MISE_ARRAY_ASSIGN.match(stripped):
            mise_vars.add(match[1])
            continue
        if _line_invokes_mise(stripped, mise_vars):
            return offset, stripped
    return None


def _merged_env(*mappings: object) -> dict[str, object]:
    merged: dict[str, object] = {}
    for mapping in mappings:
        if isinstance(mapping, Mapping):
            for key, value in mapping.items():
                if isinstance(key, str):
                    merged[key] = value
    return merged


def _env_has_mise_token(env: Mapping[str, object]) -> bool:
    return any(
        (value := env.get(name)) is not None and str(value).strip() != ""
        for name in MISE_TOKEN_VARS
    )


def _script_sets_mise_token(script: str, up_to_offset: int) -> bool:
    for offset, raw in enumerate(script.splitlines()):
        if offset > up_to_offset:
            break
        stripped = raw.strip()
        if (
            stripped
            and not stripped.startswith("#")
            and INLINE_MISE_TOKEN.search(stripped)
        ):
            return True
    return False


def _script_exports_to_github_env(script: str) -> bool:
    lines = _non_comment_lines(script)
    if not any("GITHUB_ENV" in line for line in lines):
        return False
    return any(GITHUB_ENV_MISE_TOKEN.search(line) for line in lines)


def _step_line_number(text: str, needle: str, fallback: str) -> int:
    for target in (needle, fallback):
        if target and (pos := text.find(target)) >= 0:
            return text.count("\n", 0, pos) + 1
    return 1


def _job_mise_token_hits(
    name: str,
    text: str,
    job_name: object,
    job: dict[str, object],
    workflow_env: object,
) -> list[str]:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return []
    hits: list[str] = []
    github_env_token = False
    for index, step in enumerate(steps, 1):
        if not isinstance(step, dict) or not isinstance(step.get("run"), str):
            continue
        run_text = step["run"]
        if found := _first_mise_line(run_text):
            offset, hit_line = found
            merged = _merged_env(workflow_env, job.get("env"), step.get("env"))
            if not (
                _env_has_mise_token(merged)
                or github_env_token
                or _script_sets_mise_token(run_text, offset)
            ):
                first_line = next(iter(_non_comment_lines(run_text)), "")
                line_no = _step_line_number(text, hit_line, first_line)
                label = step.get("name") or f"#{index}"
                hits.append(
                    f"{name}:{line_no} job {job_name} step {label!r} invokes mise "
                    "without GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND"
                )
        if _script_exports_to_github_env(run_text):
            github_env_token = True
    return hits


def mise_token_hits(name: str, text: str) -> list[str]:
    """Refuse workflow `run:` steps invoking `mise` without a GitHub token mise reads."""
    if "mise" not in text:
        return []
    try:
        import yaml
    except ImportError:
        return []
    try:
        data = yaml.safe_load(text)
    except yaml.YAMLError:
        return []
    if not isinstance(data, dict):
        return []
    jobs = data.get("jobs")
    if not isinstance(jobs, dict):
        return []
    workflow_env = data.get("env")
    return [
        hit
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        for hit in _job_mise_token_hits(name, text, job_name, job, workflow_env)
    ]


def report_cache_problems(root: Path, changes: dict[str, str]) -> None:
    for path in sorted((root / ".github/workflows").glob("*")):
        if path.is_file() and path.suffix in {".yml", ".yaml"}:
            relative = path.relative_to(root).as_posix()
            text = changes.get(relative, path.read_text())
            for message in (
                *tool_directory_messages(relative, text),
                *browser_cache_messages(relative, text),
                *playwright_install_messages(relative, text),
            ):
                print(message, file=sys.stderr)
