"""Report workflow cache settings and delegate CI mise token enforcement."""

import json
import re
import sys
from pathlib import Path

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
IMMUTABLE_IF_CONTEXTS = ("github.", "matrix.", "runner.", "inputs.")
SIMPLE_IF_CMP = re.compile(
    r"^\s*([A-Za-z_][A-Za-z0-9_.-]*)\s*(==|!=)\s*('(?:[^']|'')*'|true|false|-?\d+)\s*$",
    re.IGNORECASE,
)


def _parse_simple_comparison(
    cond: str | None,
) -> tuple[str, str, tuple[str, str]] | None:
    text = cond.strip() if cond else ""
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    if not (m := SIMPLE_IF_CMP.match(text)):
        return None
    lhs, op, raw = m[1].lower(), m[2], m[3]
    if not lhs.startswith(IMMUTABLE_IF_CONTEXTS):
        return None
    if raw.startswith("'"):
        lit = ("str", raw[1:-1].replace("''", "'").lower())
    elif raw.lower() in {"true", "false"}:
        lit = ("bool", raw.lower())
    else:
        lit = ("int", str(int(raw)))
    return lhs, op, lit


def _conditions_disjoint(left: str | None, right: str | None) -> bool:
    first, second = _parse_simple_comparison(left), _parse_simple_comparison(right)
    if first is None or second is None or first[0] != second[0]:
        return False
    if first[1] == "==" and second[1] == "==":
        return first[2] != second[2]
    return first[1] != second[1] and first[2] == second[2]


def inherited_github_env(
    events_by_var: dict[str, list[tuple[str | None, bool]]], cond: str | None
) -> dict[str, str]:
    """Compute token variables inherited from prior steps' $GITHUB_ENV writes."""
    env: dict[str, str] = {}
    for var, events in events_by_var.items():
        for event_cond, is_add in events:
            if is_add:
                if event_cond is None or (cond is not None and event_cond == cond):
                    env[var] = "<github_env>"
            elif not _conditions_disjoint(event_cond, cond):
                env[var] = ""
    return env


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
            "unconditionally alongside a Playwright browser cache step, so every run repeats OS "
            "package installation even on a cache hit. Cache the browser directory keyed by "
            "Playwright version and browser set, guard only browser downloads (`playwright install`) "
            "on a cache miss (`steps.<cache-id>.outputs.cache-hit != 'true'`), and install OS "
            "libraries separately with `playwright install-deps` (or omit `--with-deps` when "
            "system libraries are already baked into the runner image)."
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


MISE_TOKEN_HEADER = (
    "CI mise token: Each workflow `run:` step that invokes `mise` must set "
    "GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND "
    "(in workflow, job or step `env:`, or inline) so runners do not hit "
    "GitHub's anonymous API rate limit."
)


def _job_mise_token_hits(
    name: str, text: str, job_name: object, job: dict[str, object], wf_env: object
) -> list[str]:
    from workflow_shell import (
        effective_env_tokens,
        first_unauthenticated_mise,
        script_github_env_tokens,
    )

    if not isinstance(steps := job.get("steps"), list):
        return []
    hits: list[str] = []
    events_by_var: dict[str, list[tuple[str | None, bool]]] = {}
    for index, step in enumerate(steps, 1):
        if not isinstance(step, dict) or not isinstance(
            run_text := step.get("run"), str
        ):
            continue
        cond = (str(v).strip() or None) if (v := step.get("if")) is not None else None
        env = inherited_github_env(events_by_var, cond)
        tokens = effective_env_tokens(wf_env, job.get("env"), env, step.get("env"))
        if found := first_unauthenticated_mise(run_text, tokens):
            offset, hit_line = found
            raw_lines = run_text.splitlines()
            raw_hit = raw_lines[offset].strip() if offset < len(raw_lines) else hit_line
            first = next((s for r in raw_lines if (s := r.strip()) and s[0] != "#"), "")
            targets = (raw_hit, first)
            pos = next((p for t in targets if t and (p := text.find(t)) >= 0), -1)
            line_no = text.count("\n", 0, pos) + 1 if pos >= 0 else 1
            label = step.get("name") or f"#{index}"
            hits.append(
                f"{name}:{line_no} job {job_name} step {label!r} invokes mise "
                "without GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND"
            )
        step_added, step_cleared = script_github_env_tokens(run_text)
        for is_add, names in ((False, step_cleared), (True, step_added)):
            for var in names:
                events_by_var.setdefault(var, []).append((cond, is_add))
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
    jobs = data.get("jobs") if isinstance(data, dict) else None
    if not isinstance(jobs, dict):
        return []
    return [
        hit
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        for hit in _job_mise_token_hits(name, text, job_name, job, data.get("env"))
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
