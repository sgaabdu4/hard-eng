"""Refuse a CI job that keeps browser test output after a failure while it reads a secret, in a GitHub workflow or a GitLab pipeline."""

import re
from collections.abc import Iterable

SECRET_UPLOAD_HEADER = (
    "CI secret upload: A job that reads a secret must not upload browser test output "
    "(test results, reports, traces, screenshots, videos) when it fails or always runs, "
    "because that output can hold the secret. Remove the upload, or move the steps "
    "that read the secret to a job that uploads nothing."
)
BROWSER_OUTPUT = (
    "test-results",
    "playwright-report",
    "blob-report",
    "traces",
    "trace.zip",
    "screenshots",
    "videos",
)
WORKSPACE = r"\.|\./|\$\{\{\s*github\.workspace\s*\}\}"
WHOLE_WORKSPACE = re.compile(WORKSPACE)
WORKSPACE_LINE = re.compile(rf"(?m)^[\s-]*(?:path:\s*)?['\"]?(?:{WORKSPACE})['\"]?\s*$")
AFTER_FAILURE = re.compile(r"(?<!!)\b(?:failure|always)\(\)|!cancelled\(\)")
SUCCESS_ONLY = re.compile(r"(?<!!)\bsuccess\(\)|!failure\(\)")
EXPRESSION = re.compile(r"\$\{\{(.*?)\}\}", re.DOTALL)
SECRET_READ = re.compile(
    r"\bsecrets\.([A-Za-z_][\w-]*)"
    r"|\bsecrets\[\s*['\"]([^'\"]+)['\"]\s*\]"
    r"|\bsecrets\s*(\[)",
    re.IGNORECASE,
)
ALL_SECRETS = re.compile(r"toJSON\(\s*secrets\s*\)", re.IGNORECASE)
ASSIGNED = re.compile(
    r"(?:^|[\s;&|(])(?:export\s+|local\s+)?([A-Za-z_]\w*)=(\S*)", re.MULTILINE
)
LOOP_VARIABLE = re.compile(r"\bfor\s+([A-Za-z_]\w*)\s+in\b")
VARIABLE_READ = re.compile(r"\$(?:\{[#!]?([A-Za-z_]\w*)|([A-Za-z_]\w*))")
PREDEFINED_VARIABLES = ("CI_", "GITLAB_", "RUNNER_")
SHELL_VARIABLES = frozenset(
    ("CI", "HOME", "PATH", "PWD", "OLDPWD", "USER", "SHELL", "TMPDIR", "TERM", "LANG")
)


def browser_output(paths: str) -> str | None:
    """The first upload path line that holds browser test output or the whole workspace, or None. Only literal path lines are read: a line that starts with `!` excludes, and `env` values, `artifacts: exclude` and other computed forms are not."""
    for line in (line.strip() for line in paths.splitlines()):
        lowered = line.lower()
        if not line.startswith("!") and (
            WHOLE_WORKSPACE.fullmatch(line) or any(w in lowered for w in BROWSER_OUTPUT)
        ):
            return line
    return None


def _alternatives(condition: str) -> list[str]:
    parts, depth, start = [], 0, 0
    for at, char in enumerate(condition):
        depth += (char == "(") - (char == ")")
        if depth == 0 and condition.startswith("||", at):
            parts.append(condition[start:at])
            start = at + 2
    return [*parts, condition[start:]]


def uploads_on_failure(condition: str) -> bool:
    """Whether a GitHub `if:` text lets a step run after a failure: some `||` branch holds `failure()`, `always()` or `!cancelled()` and no `success()` or `!failure()` next to it. Status function names ignore letter case."""
    plain = "".join(condition.lower().split())
    return any(
        AFTER_FAILURE.search(branch) and not SUCCESS_ONLY.search(branch)
        for branch in _alternatives(plain)
    )


def _all_strings(value: object) -> list[str]:
    if isinstance(value, str):
        return [value]
    if isinstance(value, dict):
        return [text for item in value.values() for text in _all_strings(item)]
    if isinstance(value, list):
        return [text for item in value for text in _all_strings(item)]
    return []


def github_secret_names(*parts: object) -> list[str]:
    """The secrets other than GITHUB_TOKEN that these workflow parts read."""
    names: set[str] = set()
    for part in parts:
        for text in _all_strings(part):
            for expression in EXPRESSION.findall(text):
                for dotted, indexed, _ in SECRET_READ.findall(expression):
                    names.add(dotted or indexed or "secrets[...]")
                if ALL_SECRETS.search(expression):
                    names.add("secrets")
    return sorted(name for name in names if name.upper() != "GITHUB_TOKEN")


def variable_reads(script: str, set_here: Iterable[str] = ()) -> list[str]:
    """The variables a GitLab script reads that GitLab does not define: not `CI_`, `GITLAB_` or `RUNNER_`, not a shell name, not set in the script and not in `set_here`."""
    text = script.replace("$$", "")
    assigned = {
        name
        for name, value in ASSIGNED.findall(text)
        if not re.search(rf"\$\{{?{name}\b", value)
    } | set(LOOP_VARIABLE.findall(text))
    read = {braced or bare for braced, bare in VARIABLE_READ.findall(text)}
    known = assigned | SHELL_VARIABLES | set(set_here)
    return sorted(
        name for name in read - known if not name.startswith(PREDEFINED_VARIABLES)
    )


def _line_of(text: str, needle: str) -> int:
    at = text.find(needle) if needle else -1
    return text.count("\n", 0, at) + 1 if at >= 0 else 1


def _github_upload_hits(name: str, text: str) -> list[str]:
    from ci_cache import workflow_parts

    data, jobs = workflow_parts(text)
    hits: list[str] = []
    for job_name, job in jobs.items():
        if not isinstance(job, dict) or not isinstance(steps := job.get("steps"), list):
            continue
        secrets = github_secret_names(data.get("env"), job)
        for index, step in enumerate(steps, 1):
            if not isinstance(step, dict) or "upload-artifact" not in str(
                step.get("uses", "")
            ):
                continue
            with_block = step.get("with")
            path = (
                str(with_block.get("path", "")) if isinstance(with_block, dict) else ""
            )
            when = str(step.get("if", ""))
            first = browser_output(path)
            if not (secrets and first and uploads_on_failure(when)):
                continue
            label = step.get("name") or f"#{index}"
            hits.append(
                f"{name}:{_line_of(text, first)} job {job_name} step {label!r} uploads "
                f"{first} when the job fails or always runs, and the job reads "
                f"{', '.join(secrets)}"
            )
    return hits


def _gitlab_upload_hits(name: str, text: str) -> list[str]:
    from gitlab_ci import gitlab_pipeline, gitlab_script

    pipeline = gitlab_pipeline(text)
    if pipeline is None:
        return []
    data, jobs = pipeline
    default = data.get("default")
    shared = [data.get("before_script"), data.get("after_script")]
    own = [data.get("variables")]
    if isinstance(default, dict):
        shared += [default.get("before_script"), default.get("after_script")]
        own.append(default.get("variables"))
    hits: list[str] = []
    for job_name, job in jobs.items():
        artifacts = job.get("artifacts")
        if not isinstance(artifacts, dict) or str(artifacts.get("when")) not in {
            "on_failure",
            "always",
        }:
            continue
        paths = gitlab_script(artifacts.get("paths"))
        variables = job.get("variables")
        script = gitlab_script(
            *shared,
            job.get("before_script"),
            job.get("script"),
            job.get("after_script"),
        )
        script += "\n" + "\n".join(
            str(value)
            for holder in (*own, variables)
            if isinstance(holder, dict)
            for value in holder.values()
        )
        set_here = {
            str(key)
            for holder in (*own, variables)
            if isinstance(holder, dict)
            for key in holder
        }
        reads = variable_reads(script, set_here)
        if (first := browser_output(paths)) and reads:
            hits.append(
                f"{name}:{_line_of(text, job_name + ':')} job {job_name} keeps {first} "
                f"when it fails or always runs, and its scripts read "
                f"{', '.join('$' + read for read in reads)}"
            )
    return hits


def secret_upload_hits(name: str, text: str) -> list[str]:
    """Findings for browser test output kept after a failure by a job that reads a secret."""
    if browser_output(text) is None and not WORKSPACE_LINE.search(text):
        return []
    if name.endswith(".gitlab-ci.yml"):
        return _gitlab_upload_hits(name, text)
    return _github_upload_hits(name, text)
