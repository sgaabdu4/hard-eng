"""The Hard Eng workflow must block: each step that calls the hooks is a generated one, and nothing in its job turns a failure into a pass."""

import re
from collections.abc import Container, Iterable, Mapping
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
JOIN_CONDITION = "if: ${{ !cancelled() }}"
GUARD_BLOCK = [
    'if [ "$CHECKS" != success ] || [ "$TESTS" != success ]; then',
    'echo "checks: $CHECKS, tests: $TESTS"',
    "exit 1",
    "fi",
]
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


def join_edits(
    rest: list[object],
    named: Container[object],
    needs: str,
    condition: list[str],
    guards: Iterable[str] = (),
) -> list[str]:
    """What a person must write so that a join cannot end green when a job of `rest`, the jobs that together run every rest gate, did not succeed. The forge file gives the jobs that the join names, and the edits for the `needs`, the condition and the guards that it lacks."""
    unnamed = any(job not in named for job in rest)
    return [*([needs] if unnamed else []), *condition, *guards]


def join_lines(
    name: str, joins: dict[object, list[list[str]]], reasons: Mapping[object, str]
) -> list[str]:
    """One line for each join that no complete set of rest jobs makes safe; `reasons` holds the words of a forge that needs other ones."""
    lines = []
    shortest = {job: min(choices, key=len) for job, choices in joins.items()}
    for job, edits in shortest.items():
        if len(edits) > 1:
            edits = [f"({place}) {edit}" for place, edit in enumerate(edits, 1)]
        if edits:
            reason = reasons.get(
                job,
                "can end green without a successful `check --shard rest` of the same run",
            )
            lines.append(f"{name}:1 job `{job}` {reason}: {', '.join(edits)}")
    return lines


def needs_edit(join: object, *jobs: list[object]) -> str:
    names = ", ".join(dict.fromkeys(str(job) for part in jobs for job in part))
    return f"set `needs: [{names}]` in job `{join}`"


def either(jobs: list[object]) -> str:
    return " or ".join(f"job `{job}`" for job in jobs)


def has_shards(config: str | Path | None) -> bool:
    """A gate of the project's config is sharded; a path is read only here, after an unsafe join is found."""
    import json

    from ci_jobs import is_sharded

    if isinstance(config, Path):
        config = config.read_text() if config.is_file() else None
    try:
        data = json.loads(config or "{}")
    except ValueError:
        return False
    return isinstance(data, dict) and is_sharded(data)


def _guards(step: object, job: object) -> bool:
    """One of the three closed forms of a step that fails when `job` did not succeed."""
    if not isinstance(step, dict):
        return False
    result, run = f"needs.{job}.result", str(step.get("run")).strip()
    keys = {key for key in step if key != "name"}
    if keys == {"if", "run"}:
        return run == "exit 1" and str(step["if"]) == f"{result} != 'success'"
    if keys == {"run"}:
        return run == f'test "${{{{ {result} }}}}" = success'
    env = step.get("env")
    return (
        keys == {"env", "run"}
        and isinstance(env, dict)
        and [" ".join(line.split()) for line in run.splitlines()[:4]] == GUARD_BLOCK
        and f"${{{{ {result} }}}}" in (env.get("CHECKS"), env.get("TESTS"))
    )


def _scopes(job: object) -> set[str]:
    from ci_jobs import HARD_ENG_CHECK_COMMAND, check_scope

    return {
        check_scope(command[0])
        for _, step in (check_steps(job) if isinstance(job, dict) else [])
        for command in HARD_ENG_CHECK_COMMAND.finditer(str(step["run"]))
    }


def _all_languages(job: dict[str, object]) -> dict[str, object]:
    """The job with no language flag in its check commands, to ask what its steps cover."""
    return {
        **job,
        "steps": [
            {**step, "run": LANGUAGE_FLAG.sub("", str(step["run"]))}
            for _, step in check_steps(job)
        ],
    }


def _rest_sets(jobs: dict[object, object]) -> list[list[object]]:
    """Each set of jobs that runs every rest gate in each run: one job, or the jobs that split the check by language."""
    from ci_jobs import job_covers

    def covers(name: object, job: dict[str, object]) -> bool:
        return any(job_covers(name, job, jobs, scope) for scope in ("rest", ""))

    alone: list[list[object]] = []
    split: list[object] = []
    flags: set[tuple[str, str]] = set()
    for name, job in jobs.items():
        if not isinstance(job, dict):
            continue
        languages = set(
            LANGUAGE_FLAG.findall("\n".join(str(s["run"]) for _, s in check_steps(job)))
        )
        if not languages and covers(name, job):
            alone.append([name])
        elif languages and covers(name, _all_languages(job)):
            split.append(name)
            flags |= languages
    skipped = {language for kind, language in flags if kind == "skip"}
    complete = skipped and skipped <= {lang for kind, lang in flags if kind == "only"}
    return [*alone, split] if complete else alone


def _missing_rest(jobs: dict[object, object]) -> tuple[object, str]:
    """The job that runs the rest check only under a condition, or a new one, and the edit that completes it."""
    from ci_jobs import job_always_runs, skips_a_run, step_runs_check

    for name, job in jobs.items():
        if not job_always_runs(name, jobs) or not isinstance(job, dict):
            continue
        for _, step in check_steps(job):
            if skips_a_run({**step}) and step_runs_check(job, step, "rest"):
                return (
                    name,
                    f"remove the line `if: {step['if']}` from the `check --shard rest` step of job `{name}`",
                )
    new = "rest"
    while new in jobs:
        new += "-checks"
    return (
        new,
        f'add a job `{new}` with the runner, the tools and the `BASE_SHA` of your other check jobs, and with this step: `- run: python3 .hooks/hard-eng.py check --base "$BASE_SHA" --shard rest`',
    )


def github_joins(jobs: dict[object, object]) -> dict[object, list[list[str]]]:
    """For each join, the edits that make it safe with each set of jobs that runs every rest gate."""
    scopes = {name: _scopes(job) for name, job in jobs.items()}
    parts = [name for name, found in scopes.items() if "part" in found]
    joins = [name for name, found in scopes.items() if "merge" in found]
    if not joins:
        return {}
    sets = _rest_sets(jobs)
    missing: list[str] = []
    if not sets:
        new, edit = _missing_rest(jobs)
        sets, missing = [[new]], [edit]
    found: dict[object, list[list[str]]] = {}
    for name in joins:
        job = jobs[name]
        if not isinstance(job, dict):
            continue
        runs = JOB_IF.fullmatch(str(job.get("if", "")).strip())
        steps = job.get("steps")
        found[name] = [
            [
                *missing,
                *join_edits(
                    rest,
                    waited(job),
                    needs_edit(name, waited(job), parts, rest),
                    []
                    if runs
                    else [
                        f"set `{JOIN_CONDITION}` on job `{name}`, because a join that GitHub skips after a failed {either(rest)} counts as passed"
                    ],
                    [
                        f"add this as the first step of job `{name}`: `- {{if: needs.{other}.result != 'success', run: exit 1}}`"
                        for other in rest
                        if not any(
                            _guards(step, other)
                            for step in (steps if isinstance(steps, list) else [])
                        )
                    ],
                ),
            ]
            for rest in sets
        ]
    return found


def pipeline_lines(
    name: str,
    facts: Mapping[str, tuple[set[str], object, list[str]]],
    config: str | Path | None,
) -> list[str]:
    """The lines for the joins of a GitLab pipeline, from what each job checks, its `needs` and the places that run it after a failed job. A `config` of None means that the caller knows the project is sharded."""
    parts: list[object] = [job for job, fact in facts.items() if "part" in fact[0]]
    rests = [job for job, fact in facts.items() if fact[0] & {"", "rest"}]
    joins: dict[object, list[list[str]]] = {}
    reasons: dict[object, str] = {}
    for job, (scopes, needs, late) in facts.items():
        if "merge" not in scopes:
            continue
        entries = needs if isinstance(needs, list) else []
        named = [
            entry.get("job") if isinstance(entry, dict) else entry
            for entry in entries
            if not isinstance(entry, dict)
            or not ("pipeline" in entry or "project" in entry)
        ]
        mapped = any(isinstance(entry, dict) for entry in entries)
        joins[job] = [
            join_edits(
                [rest],
                named,
                f"add `- {rest}` to `needs` of job `{job}`"
                if mapped
                else needs_edit(job, named, parts, [rest]),
                [
                    f"set `when: on_success` in {place}job `{job}`, so that it does not run when job `{rest}` fails"
                    for place in late
                ],
            )
            for rest in rests
        ]
        if late:
            reasons[job] = (
                "can end green without a successful `check --shard rest` of the same pipeline"
            )
            if len(min(joins[job], key=len)) > 1:
                reasons[job] += ", so make each of these changes"
        else:
            rest = rests[0]
            check = "check --shard rest" if "rest" in facts[rest][0] else "check"
            reasons[job] = (
                f"does not name job `{rest}` of the same pipeline in `needs`, so Hard Eng cannot prove that job `{job}` ends green only after a successful `{check}` in job `{rest}`"
            )
    lines = join_lines(name, joins, reasons)
    return lines if lines and (config is None or has_shards(config)) else []


def _only_calls(workflow: object) -> dict[object, object]:
    """The workflow with no steps: it runs no check, and it still calls other workflows."""
    from ci_jobs import workflow_jobs

    jobs = {
        name: {key: value for key, value in job.items() if key != "steps"}
        for name, job in workflow_jobs(workflow).items()
        if isinstance(job, dict)
    }
    return {**(workflow if isinstance(workflow, dict) else {}), "jobs": jobs}


def policy_gap(texts: Mapping[str, str], sharded: bool) -> str | None:
    """Why no workflow of a GitHub project runs the check on every pull request with a join that is safe, or None when one does."""
    from ci_jobs import parse_workflows, workflow_gap, workflow_jobs

    loaded = parse_workflows(dict(texts))
    gap = workflow_gap(loaded, sharded)
    if gap is not None or not sharded:
        return gap
    unsafe = {
        name: lines[0]
        for name, workflow in loaded.items()
        if (lines := join_lines(name, github_joins(workflow_jobs(workflow)), {}))
    }
    safe = {
        name: _only_calls(data) if name in unsafe else data
        for name, data in loaded.items()
    }
    if workflow_gap(safe, sharded) is None:
        return None
    return next(
        line
        for name, line in unsafe.items()
        if workflow_gap({**safe, name: loaded[name]}, sharded) is None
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


def workflow_hits(name: str, text: str, config: str | Path | None = None) -> list[str]:
    """Findings for a Hard Eng workflow, read as YAML: only the steps that call the hooks and their job are judged. `config` is the text or the path of the project's gates file; with a sharded gate the join is judged too."""
    if name == ".gitlab-ci.yml":
        from gitlab_ci import gitlab_workflow_hits

        return gitlab_workflow_hits(name, text, config=config)
    return _github_workflow_hits(name, text, config)


def _github_workflow_hits(name: str, text: str, config: str | Path | None) -> list[str]:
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
    if found or config is None or "--shard" not in text or not isinstance(jobs, dict):
        return found
    lines = join_lines(name, github_joins(jobs), {})
    return lines if lines and has_shards(config) else []
