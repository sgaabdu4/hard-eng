"""The Hard Eng workflow must block: each step that calls the hooks is a generated one, and nothing in its job turns a failure into a pass."""

import re
from pathlib import Path, PurePosixPath

TOOLS = r'(?:bun x --package="\$MISE_PACKAGE" mise|"\$\{mise_command\[@\]\}")'
CHECK_COMMAND = (
    r"(?:MISE_FETCH_REMOTE_VERSIONS_CACHE=\w+ )?"
    rf"(?:{TOOLS} --no-config exec (?:[\w@.-]+ |\"\$\{{tools\[@\]\}}\" )+-- uv run --no-project --with pyyaml python"
    r"|python3(?: -B)?)"
    r' \.hooks/hard-eng\.py (?:check|impact) --base "\$BASE_SHA"'
    r"(?: --(?:only|skip)-language \w+)?"
    r'(?: --shard (?:rest|merge|"\$SHARD"))?'
    r'(?: >> "\$GITHUB_OUTPUT" \|\| (?:echo docs_only=false|printf \'runner=[\w.-]+\\napple=(?:true|false)\\n\') >> "\$GITHUB_OUTPUT")?'
)
LAUNCHER = re.compile(
    r'if \[\[ -n "\$(?P<name>[A-Z_]+)" \]\]; then mise_command=\("\$(?P=name)"\); fi'
)
LANGUAGE_FLAG = re.compile(r"--(only|skip)-language (\w+)")
GENERATED_LINES = [
    re.compile(pattern)
    for pattern in (
        CHECK_COMMAND,
        r"\{",
        r'\} >> "\$GITHUB_ENV"',
        r'echo "(?:MISE_DATA_DIR|MISE_CACHE_DIR|MISE_STATE_DIR|BUN_INSTALL_CACHE_DIR)=\$\{\w+:-\$RUNNER_TEMP/hard-eng-tools/[\w/]+\}"',
        r'echo "MISE_PACKAGE=@jdxcode/mise-\$\(uname -s \| tr \'\[:upper:\]\' \'\[:lower:\]\'\)-\$\(echo "\$RUNNER_ARCH" \| tr \'\[:upper:\]\' \'\[:lower:\]\'\)@[\w.+-]+"',
        r'read -r -a tools <<< "\$SDK_TOOLS \$\{EXTRA_SDK_TOOLS:-\}"',
        r'SDK_TOOLS="\$\{SDK_TOOLS//[\w@.-]+/\}"',
        r'if \[ "\$CHECKS" != success \] \|\| \[ "\$TESTS" != success \]; then',
        r'echo "checks: \$CHECKS, tests: \$TESTS"',
        r"exit 1",
        r"fi",
        r'mise_command=\(bun x --package="\$MISE_PACKAGE" mise\)',
        LAUNCHER.pattern,
        rf"{TOOLS} --no-config install (?:[\w@.-]+ |\"\$\{{tools\[@\]\}}\" )+&&",
        r'python3 \.hooks/hard-eng\.py local-stack changed --base "\$BASE_SHA" >> "\$GITHUB_OUTPUT"',
    )
]
STEP_IF = re.compile(
    r"(?:steps\.impact\.outputs\.proven != 'true' && )?"
    r"steps\.impact\.outputs\.docs_only (?:==|!=) 'true'"
    r"(?: && needs\.[\w-]+\.result == '(?:skipped|success)')?"
)
JOB_IF = re.compile(r"\$\{\{ !cancelled\(\) \}\}")
APPLE_IF = re.compile(r"\$\{\{ needs\.impact\.outputs\.apple != 'false' \}\}")
STEP_ENV = {
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "MISE_GITHUB_TOKEN",
    "BASE_SHA",
    "SDK_TOOLS",
    "PNPM_CONFIG_STORE_DIR",
    "PNPM_CONFIG_CACHE_DIR",
    "CHECKS",
    "TESTS",
    "EXTRA_SDK_TOOLS",
    "HARD_ENG_NATIVE_DATA_DIR",
}
BASE_VALUES = {
    "${{ inputs.base_sha || github.event.pull_request.base.sha || github.event.before }}",
    "${{ github.event.pull_request.base.sha || github.event.before }}",
}
SPACES = re.compile(r"\s+")
SAFE_FALSE = {False, "false", "${{ false }}"}
CACHE_HIT_GUARD = '{ [ "$MISE_CACHE_HIT" = true ] || '
CACHE_HIT_VALUE = "${{ steps.mise-cache.outputs.cache-hit }}"
TRIGGERS = {"pull_request", "workflow_call"}
FIX = "the Hard Eng job and its check steps must be blocking and must be the steps that setup generates; restore the generated step or run setup again"


def hard_eng_workflow(name: str, root: Path | None = None) -> bool:
    if not name.endswith(("hard-eng.yml", ".gitlab-ci.yml")):
        return False
    path = PurePosixPath(name)
    if path.name == "hard-eng.yml" and ".github" in path.parts:
        return True
    if name != ".gitlab-ci.yml":
        return False
    if root is None:
        return True
    from forge import detect_forge

    return detect_forge(root) == "gitlab"


def _valid_mise_cache_producer(job: dict[str, object]) -> bool:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return False
    producers = [
        step
        for step in steps
        if isinstance(step, dict) and step.get("id") == "mise-cache"
    ]
    if len(producers) != 1:
        return False
    step = producers[0]
    params = step.get("with")
    if not (
        str(step.get("uses", "")).startswith(
            ("actions/cache@", "actions/cache/restore@")
        )
        and isinstance(params, dict)
        and not step.get("env")
        and not step.get("working-directory")
        and str(params.get("path", "")).strip() == "${{ env.MISE_DATA_DIR }}/installs"
        and "restore-keys" not in params
        and not params.get("lookup-only")
    ):
        return False
    key = str(params.get("key", ""))
    return all(
        token in key
        for token in (
            "runner.os",
            "runner.arch",
            "env.MISE_PACKAGE",
            "steps.impact.outputs.tools",
        )
    )


def step_hits(step: dict[str, object], *, valid_cache: bool = True) -> list[str]:
    hits = []
    for key in ("shell", "working-directory"):
        if key in step:
            hits.append(f"the check step sets {key}")
    if step.get("continue-on-error", False) not in SAFE_FALSE:
        hits.append("the check step sets continue-on-error")
    if "if" in step and not STEP_IF.fullmatch(str(step["if"]).strip()):
        hits.append(f"the check step runs only when {step['if']!r}")
    hits += env_hits(step)
    env = step.get("env")
    has_cache_hit = (
        valid_cache
        and isinstance(env, dict)
        and str(env.get("MISE_CACHE_HIT", "")).strip() == CACHE_HIT_VALUE
        and (
            "SDK_TOOLS" not in env
            or "steps.impact.outputs.tools" in str(env["SDK_TOOLS"])
        )
    )
    for line in str(step.get("run", "")).splitlines():
        text = SPACES.sub(" ", line.strip())
        if (
            has_cache_hit
            and text.startswith(CACHE_HIT_GUARD)
            and text.endswith("; } &&")
            and " --no-config install " in text
        ):
            text = text.removeprefix(CACHE_HIT_GUARD).removesuffix("; } &&") + " &&"
        if text and not any(form.fullmatch(text) for form in GENERATED_LINES):
            hits.append(f"the check step holds {text!r}")
    return hits


def env_hits(step: dict[str, object]) -> list[str]:
    hits = []
    env = step.get("env")
    for key, value in (env if isinstance(env, dict) else {}).items():
        if key not in STEP_ENV and not key.startswith("MISE_"):
            hits.append(f"the check step sets the variable {key}")
        elif key == "BASE_SHA" and str(value).strip() not in BASE_VALUES:
            hits.append(f"the check step sets BASE_SHA to {value!r}")
        elif key == "MISE_CACHE_HIT" and str(value).strip() != CACHE_HIT_VALUE:
            hits.append(f"the check step sets MISE_CACHE_HIT to {value!r}")
    for name in sorted(launcher_names(step)):
        if name == "CI" or name.startswith(("GITHUB_", "RUNNER_")):
            hits.append(
                f"the check step runs ${name}, which the runner sets, as the Mise launcher"
            )
        if isinstance(env, dict) and name in env:
            hits.append(f"the check step sets the launcher variable {name}")
    return hits


def launcher_names(step: dict[str, object]) -> set[str]:
    return {
        match["name"]
        for line in str(step.get("run", "")).splitlines()
        if (match := LAUNCHER.fullmatch(SPACES.sub(" ", line.strip())))
    }


def job_hits(
    job: dict[str, object],
    workflow: dict[str, object],
    names: set[str],
    job_id: object,
) -> list[str]:
    hits = []
    if job.get("continue-on-error", False) not in SAFE_FALSE:
        hits.append("the job sets continue-on-error")
    allowed = APPLE_IF if job_id == "apple" else JOB_IF
    if "if" in job and not allowed.fullmatch(str(job["if"]).strip()):
        hits.append(f"the job runs only when {job['if']!r}, so it can be skipped")
    for scope, holder in (("job", job), ("workflow", workflow)):
        defaults = holder.get("defaults")
        run = defaults.get("run") if isinstance(defaults, dict) else None
        for key in ("shell", "working-directory"):
            if isinstance(run, dict) and key in run:
                hits.append(f"the {scope} defaults set {key}")
        env = holder.get("env")
        for key in ("BASE_SHA", "PATH", "MISE_CACHE_HIT", *sorted(names)):
            if isinstance(env, dict) and key in env:
                hits.append(f"the {scope} sets the variable {key}")
    return hits


def trigger_hits(name: str, data: dict[object, object]) -> list[str]:
    triggers = data.get("on", data.get(True))
    events = (
        {triggers}
        if isinstance(triggers, str)
        else set(triggers)
        if isinstance(triggers, (list, dict))
        else set()
    )
    if not events & TRIGGERS:
        return [f"{name}:1 runs on {sorted(map(str, events))} only: {FIX}"]
    return [
        f"{name}:1 filters pull_request by {key}, so some pull requests get no check: {FIX}"
        for key in sorted(narrowing_filters(triggers))
    ]


def narrowing_filters(triggers: object) -> set[str]:
    event = triggers.get("pull_request") if isinstance(triggers, dict) else None
    if not isinstance(event, dict):
        return set()
    return {
        str(key)
        for key, value in event.items()
        if key != "branches" or not covers_every_branch(value)
    }


def covers_every_branch(patterns: object) -> bool:
    """A branches list with `**` and no `!` entry matches every pull request."""
    names = [patterns] if isinstance(patterns, str) else patterns
    return (
        isinstance(names, list)
        and "**" in names
        and not any(str(name).startswith("!") for name in names)
    )


type Place = tuple[object, int, str]


def line_of(
    text: str, place: Place, spans: "dict[tuple[str, int], tuple[int, int, int]]"
) -> int:
    """The step's line; the scan's first finding reads the step spans into `spans` for the rest."""
    from ci_cache import step_line, step_spans

    if not spans:
        spans.update(step_spans(text))
    job_id, index, first = place
    return step_line(text, job_id, index, (first,), spans)


def skip_hits(
    name: str,
    text: str,
    words: list[tuple[str, str, Place]],
    spans: "dict[tuple[str, int], tuple[int, int, int]]",
) -> list[str]:
    only = {language for kind, language, _ in words if kind == "only"}
    return [
        f"{name}:{line_of(text, place, spans)} skips {language} with no job that checks only {language}: {FIX}"
        for kind, language, place in words
        if kind == "skip" and language not in only
    ]


def skippable_jobs(jobs: dict[object, object]) -> set[object]:
    """The jobs a condition can skip: each job with a condition other than the run-after-any-result one, and every job that needs a skipped job and does not run after any result."""
    skipped = {
        name
        for name, job in jobs.items()
        if isinstance(job, dict)
        and "if" in job
        and not JOB_IF.fullmatch(str(job["if"]).strip())
    }
    while True:
        more = {
            name
            for name, job in jobs.items()
            if isinstance(job, dict)
            and name not in skipped
            and not JOB_IF.fullmatch(str(job.get("if", "")).strip())
            and skipped.intersection(waited(job))
        }
        if not more:
            return skipped
        skipped |= more


def waited(job: dict[object, object]) -> list[object]:
    needs = job.get("needs")
    return (
        [needs] if isinstance(needs, str) else needs if isinstance(needs, list) else []
    )


def check_steps(job: dict[str, object]) -> list[tuple[int, dict[str, object]]]:
    steps = job.get("steps")
    return [
        (index, step)
        for index, step in enumerate(steps if isinstance(steps, list) else [], 1)
        if isinstance(step, dict) and ".hooks/hard-eng.py" in str(step.get("run", ""))
    ]


def step_findings(
    name: str,
    text: str,
    job_id: object,
    job: dict[str, object],
    spans: "dict[tuple[str, int], tuple[int, int, int]]",
) -> tuple[list[str], list[tuple[str, str, Place]]]:
    found: list[str] = []
    words: list[tuple[str, str, Place]] = []
    valid_cache = _valid_mise_cache_producer(job)
    for index, step in check_steps(job):
        first = next(iter(str(step["run"]).strip().splitlines()), "").strip()
        place = (job_id, index, first)
        words += [
            (match[1], match[2], place)
            for match in LANGUAGE_FLAG.finditer(str(step["run"]))
        ]
        if hits := step_hits(step, valid_cache=valid_cache):
            line = line_of(text, place, spans)
            found += [f"{name}:{line} {hit}: {FIX}" for hit in hits]
    return found, words


def workflow_hits(name: str, text: str) -> list[str]:
    """Findings for a Hard Eng workflow, read as YAML: only the steps that call the hooks and their job are judged."""
    if name == ".gitlab-ci.yml":
        from gitlab_ci import gitlab_workflow_hits

        return gitlab_workflow_hits(name, text)
    return _github_workflow_hits(name, text)


def _github_workflow_hits(name: str, text: str) -> list[str]:
    try:
        import yaml
    except ImportError:
        return []
    try:
        data = yaml.safe_load(text)
    except yaml.YAMLError:
        return [f"{name}:1 cannot be read as YAML: {FIX}"]
    if not isinstance(data, dict):
        return [f"{name}:1 is not a workflow: {FIX}"]
    found: list[str] = trigger_hits(name, data)
    jobs = data.get("jobs")
    checks = 0
    words: list[tuple[str, str, Place]] = []
    spans: dict[tuple[str, int], tuple[int, int, int]] = {}
    skipped = skippable_jobs(jobs) if isinstance(jobs, dict) else set()
    for job_id, job in (jobs if isinstance(jobs, dict) else {}).items():
        if not isinstance(job, dict):
            continue
        steps = [step for _, step in check_steps(job)]
        if not steps:
            continue
        if job_id not in skipped:
            checks += sum(" check " in str(step["run"]) for step in steps)
        launchers = set().union(*map(launcher_names, steps))
        found += [
            f"{name}:1 {hit}: {FIX}" for hit in job_hits(job, data, launchers, job_id)
        ]
        step_found, step_words = step_findings(name, text, job_id, job, spans)
        found += step_found
        words += step_words
    found += skip_hits(name, text, words, spans)
    if not checks:
        found.append(f"{name}:1 holds no generated check step: {FIX}")
    return found
