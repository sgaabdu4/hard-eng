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


def mise_token_hits(name: str, text: str) -> list[str]:
    """Refuse workflow `run:` steps invoking `mise` without a GitHub token mise reads."""
    from workflow_shell import mise_token_hits as _mise_token_hits

    return _mise_token_hits(name, text)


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
