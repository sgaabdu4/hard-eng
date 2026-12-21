import re
from collections.abc import Iterator

from ci_jobs import workflow_events, workflow_jobs
from workflow_blocking import TOOLS

REUSE_HEADER = "CI reuse: Keep the steps that did the work visible in the job record."
JOB_KEYS = {
    "name",
    "runs-on",
    "needs",
    "permissions",
    "timeout-minutes",
    "env",
    "defaults",
    "concurrency",
    "outputs",
    "container",
    "services",
    "steps",
}
STEP_KEYS = {
    "name",
    "id",
    "uses",
    "with",
    "run",
    "shell",
    "working-directory",
    "env",
    "timeout-minutes",
    "if",
}
MISE = (
    r"(?:MISE_FETCH_REMOTE_VERSIONS_CACHE=1h )?"
    rf"{TOOLS} --no-config exec "
    r'(?:uv@\d+\.\d+\.\d+|"\$\{tools\[@\]\}") -- '
)
LAUNCH = re.compile(
    rf"(?:python3(?: -B)?|(?:{MISE})?uv run --no-project --with pyyaml python)"
    r" \.hooks/hard-eng\.py reuse(?: (.*))?"
)
HARD_ENG = re.compile(r"(?<![\w.-])hard-eng\.py(?![\w.-])")
REUSE_COMMAND = re.compile(
    r"""(?<![\w.-])hard-eng\.py["']?(?:[ \t]|\\\r?\n)+["']?reuse(?![\w.-])"""
)
EXTRA = re.compile(r"--job [\w-]+(?:[;|&>]|\s+(?!--job\b))")
GATE = re.compile(r"steps\.([A-Za-z_][\w-]*)\.outputs\.reused\s*!=\s*'true'")
SECRET = "remove outside secrets or run this job without reuse."
OUTSIDE = re.compile(r"(?!secrets\.GITHUB_TOKEN(?![\w.-]))(?i:\bsecrets\b)")
Node = dict[object, object]


def _strings(*values: object) -> Iterator[str]:
    pending = list(values)
    seen: set[int] = set()
    while pending:
        item = pending.pop()
        if isinstance(item, str):
            yield item
        elif isinstance(item, (dict, list)) and id(item) not in seen:
            seen.add(id(item))
            pending.extend(item.values() if isinstance(item, dict) else item)


def _outside_secret(*values: object) -> bool:
    return any(OUTSIDE.search(text) for text in _strings(*values))


def _launch_error(run: str, job: str) -> str | None:
    match = LAUNCH.fullmatch(run.strip())
    plain = "write the reuse step in the plain form."
    if not match:
        return plain
    args = match[1] or ""
    expected = f"--job {job}"
    if args == expected:
        return None
    if EXTRA.match(args):
        return plain
    return f"pass --job {job} exactly once as a literal."


def _gated(value: object, step_id: str) -> bool:
    if not isinstance(value, str):
        return False
    text = value.strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    match = GATE.fullmatch(text)
    return match is not None and match[1] == step_id


def _keys(where: str, node: Node, allowed: set[str]) -> list[str]:
    return [
        f"{where}: remove {key} or run this job without reuse."
        for key in node
        if key not in allowed
    ]


def _step_hits(where: str, step: Node, offset: int, step_id: str) -> list[str]:
    hits = _keys(where, step, STEP_KEYS)
    if _outside_secret(step):
        hits.append(f"{where}: {SECRET}")
    if offset and HARD_ENG.search(str(step.get("run", ""))):
        hits.append(f"{where}: move other hard-eng.py commands to a job without reuse.")
    if offset <= 0 and "if" in step:
        position = "before" if offset < 0 else "from"
        hits.append(f"{where}: remove if {position} the reuse step.")
    if offset > 0 and step_id and not _gated(step.get("if"), step_id):
        hits.append(f"{where}: use only if: steps.{step_id}.outputs.reused != 'true'.")
    return hits


def _job_hits(
    where: str, key: str, job: Node, workflow: Node, steps: list[Node], asks: list[int]
) -> list[str]:
    first = asks[0]
    at = f"{where} step {first + 1}"
    if len(asks) > 1:
        return [f"{where} step {i + 1}: keep only one reuse step." for i in asks[1:]]
    hits = _keys(where, job, JOB_KEYS)
    if job.get("name", key) != key:
        hits.append(f"{where}: omit name or set it to {key} as plain text.")
    if "workflow_call" in workflow_events(workflow):
        hits.append(f"{at}: move reuse to a workflow without workflow_call.")
    if _outside_secret(
        workflow.get("env"), *(v for k, v in job.items() if k != "steps")
    ):
        hits.append(f"{where}: {SECRET}")
    step = steps[first]
    if error := _launch_error(str(step["run"]), key):
        hits.append(f"{at}: {error}")
    step_id = step.get("id")
    if not isinstance(step_id, str) or not step_id.strip():
        hits.append(f"{at}: give the reuse step an id.")
        step_id = ""
    if first == len(steps) - 1:
        hits.append(f"{at}: put at least one gated work step after reuse.")
    for index, item in enumerate(steps):
        hits.extend(
            _step_hits(f"{where} step {index + 1}", item, index - first, step_id)
        )
    return hits


def _github_hits(name: str, workflow: Node) -> list[str]:
    jobs = workflow_jobs(workflow)
    hits: list[str] = []
    found = False
    for key, job in jobs.items():
        if not isinstance(job, dict) or not isinstance(raw := job.get("steps"), list):
            continue
        steps: list[Node] = [s if isinstance(s, dict) else {} for s in raw]
        asks = [
            i
            for i, step in enumerate(steps)
            if isinstance(run := step.get("run"), str) and REUSE_COMMAND.search(run)
        ]
        if not asks:
            continue
        found = True
        if isinstance(key, str):
            hits.extend(_job_hits(f"{name} job {key}", key, job, workflow, steps, asks))
    if found:
        hits.extend(
            f"{name} job {key}: quote the job key so YAML reads it as text."
            for key in jobs
            if not isinstance(key, str)
        )
    return hits


def _gitlab_hits(name: str, pipeline: Node) -> list[str]:
    from gitlab_ci import gitlab_script

    for key, job in pipeline.items():
        if key in ("before_script", "after_script"):
            where, script = str(key), gitlab_script(job)
        elif isinstance(job, dict):
            where = f"job {key}"
            script = gitlab_script(
                job.get("before_script"), job.get("script"), job.get("after_script")
            )
        else:
            continue
        if REUSE_COMMAND.search(script):
            return [f"{name} {where}: remove reuse. It works only on GitHub Actions."]
    return []


def reuse_hits(name: str, text: str) -> list[str]:
    try:
        import yaml
    except ImportError:
        return [f"{name}: run check with PyYAML to verify reuse."]
    try:
        workflow = yaml.safe_load(text)
    except yaml.YAMLError:
        return [f"{name}: fix the YAML before using reuse."]
    if not isinstance(workflow, dict):
        return []
    if name == ".gitlab-ci.yml":
        return _gitlab_hits(name, workflow)
    return _github_hits(name, workflow)
