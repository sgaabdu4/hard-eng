"""HE-ENV-CONFIG local stack: a hosted app with a backend starts it in Docker with one command, and CI runs its E2E suite on local.json."""

from __future__ import annotations

import json
import re
from pathlib import Path, PurePosixPath
from typing import NamedTuple

from local_stack_layout import LOCAL_FILE, SCRIPT

START = f"sh {SCRIPT}"
CI_RUN = f"{START} e2e"
CI_STOP = f"{START} stop"
JOB = "local-stack"
E2E_STEP = "Start the local stack and run the E2E suite on environments/local.json"
SMOKE_RUN = ".hooks/hard-eng.py local-stack smoke"
APPWRITE_CONFIGS = frozenset({"appwrite.json", "appwrite.config.json"})
SUPABASE_CONFIGS = frozenset({"config.toml", "config.jsonc"})
TOOL_FOLDERS = frozenset({".agents", ".claude", ".hooks"})
EXACT = r"\d+\.\d+\.\d+"
EXACT_VERSION = re.compile(EXACT)
QUOTE = "[\"']"
SUPABASE_STEPS = {
    "supabase start": "starts the Supabase stack in Docker and applies migrations and seed data to a new database",
    "supabase migration up": "applies new migrations to a database that already exists",
}
CLI_PINS = {
    "Supabase": (
        re.compile(rf"aqua:supabase/cli@{EXACT}\b|(?<![\w/:-])supabase@{EXACT}\b"),
        re.compile(
            rf"(?m)^\s*{QUOTE}?(?:aqua:supabase/cli|supabase){QUOTE}?\s*=\s*(?:{QUOTE}({EXACT}){QUOTE}|{{[^}}\n]*version\s*=\s*{QUOTE}({EXACT}){QUOTE})"
        ),
        "supabase",
    ),
    "Appwrite": (
        re.compile(rf"appwrite-cli@{EXACT}\b"),
        re.compile(
            rf"(?m)^\s*{QUOTE}?npm:appwrite-cli{QUOTE}?\s*=\s*(?:{QUOTE}({EXACT}){QUOTE}|{{[^}}\n]*version\s*=\s*{QUOTE}({EXACT}){QUOTE})"
        ),
        "appwrite-cli",
    ),
}
COMPOSE_FILE = re.compile(
    r"\bdocker[ -]compose\b[^\n]*?\s(?:-f|--file)[ =]?[\"']?([^\s\"']+)"
)
IMAGE = re.compile(r"(?m)^\s*image:\s*[\"']?([^\s\"'#]+)")
PINNED_IMAGE = re.compile(r"@sha256:[0-9a-f]{64}$|:[^/:@]*\d[^/:@]*$")
FIXED_NAME = re.compile(
    r"(?m)^(?:  [^\s#][^\n]*:\n(?:    [^\n]*\n)*?    name:[ \t]*\S|\s+container_name:[ \t]*\S)"
)
STOP_MODE = "= stop"
CI_FILE = re.compile(r"^(?:\.github/workflows/[^/]+|\.gitlab/.+)\.ya?ml$")
E2E_SCRIPTS = ("test:e2e", "e2e")
OUTPUT = "test-results"
WRITE_RUN = "python3 .hooks/hard-eng.py local-stack write"
RECORDING_FIX = {
    "github": (
        f"run `{WRITE_RUN}` for the job that Hard Eng writes, or add a step after the E2E step with "
        f"`if: failure()`, `uses: actions/upload-artifact` and `with: path: {OUTPUT}` (the suite's output folder)"
    ),
    "gitlab": (
        f"run `{WRITE_RUN}` for a .gitlab-ci.yml that Hard Eng manages, or give the job "
        f"`artifacts:` with `when: on_failure` and `paths: [{OUTPUT}]` (the suite's output folder)"
    ),
}
SECRET_FIX = (
    "a job that reads a secret may not upload browser output (CI secret upload rule), so move "
    "the steps that read it to a job that uploads nothing, then keep the recording of this job"
)


def project_backends(names: list[str]) -> list[str]:
    """The backend services whose config the project tracks, outside tests and tool folders."""
    from gate_config import nonproduction_source

    found: set[str] = set()
    for name in names:
        path = PurePosixPath(name)
        if path.name not in APPWRITE_CONFIGS | SUPABASE_CONFIGS:
            continue
        if TOOL_FOLDERS & set(path.parts) or nonproduction_source(Path(name)):
            continue
        if path.name in APPWRITE_CONFIGS:
            found.add("Appwrite")
        elif len(path.parts) >= 2 and path.parts[-2] == "supabase":
            found.add("Supabase")
    return sorted(found)


def code_lines(text: str) -> str:
    return "\n".join(
        line for line in text.splitlines() if not line.lstrip().startswith("#")
    )


def _package_pin(texts: dict[str, str], package: str) -> bool:
    for name, text in texts.items():
        if PurePosixPath(name).name != "package.json":
            continue
        try:
            manifest = json.loads(text)
        except ValueError:
            continue
        for section in ("dependencies", "devDependencies"):
            pins = manifest.get(section) if isinstance(manifest, dict) else None
            if isinstance(pins, dict) and EXACT_VERSION.fullmatch(
                str(pins.get(package))
            ):
                return True
    return False


def _pinned(backend: str, script: str, texts: dict[str, str]) -> bool:
    inline, mise, package = CLI_PINS[backend]
    return bool(
        inline.search(script)
        or mise.search(texts.get("mise.toml", ""))
        or _package_pin(texts, package)
    )


def _compose_findings(script: str, texts: dict[str, str]) -> list[str]:
    files = list(dict.fromkeys(COMPOSE_FILE.findall(script)))
    if not files:
        return [
            f"{SCRIPT}:1 does not start a pinned self-hosted compose file (`docker compose -f <file> up`) for Appwrite"
        ]
    findings: list[str] = []
    for name in files:
        compose = texts.get(name.removeprefix("./"))
        if compose is None:
            findings.append(
                f"{SCRIPT}:1 starts {name}, which the project does not track"
            )
            continue
        findings.extend(
            f"{SCRIPT}:1 starts {name}, whose image {image} has no pinned version"
            for image in IMAGE.findall(code_lines(compose))
            if not PINNED_IMAGE.search(image) or image.endswith(":latest")
        )
        if FIXED_NAME.search(code_lines(compose)):
            findings.append(
                f"{name}:1 fixes a container, network or volume name; remove `container_name:` and fixed `name:` lines so each checkout's stack gets its own names"
            )
    return findings


def _script_findings(
    script: str, backends: list[str], names: list[str], texts: dict[str, str]
) -> list[str]:
    code = code_lines(script)
    findings: list[str] = []
    if "Supabase" in backends:
        findings.extend(
            f"{SCRIPT}:1 does not run `{step}`, which {why}"
            for step, why in SUPABASE_STEPS.items()
            if step not in code
        )
    if "Appwrite" in backends:
        findings.extend(_compose_findings(code, texts))
    findings.extend(
        f"{SCRIPT}:1 runs the {backend} CLI without a pinned version; name an exact version in the script, mise.toml or package.json"
        for backend in backends
        if not _pinned(backend, code, texts)
    )
    if LOCAL_FILE not in code:
        findings.append(f"{SCRIPT}:1 does not serve the app with {LOCAL_FILE}")
    if STOP_MODE not in code:
        findings.append(
            f"{SCRIPT}:1 does not stop the stack when called as `{CI_STOP}`"
        )
    if SMOKE_RUN not in code:
        findings.append(
            f"{SCRIPT}:1 does not run `python3 {SMOKE_RUN}` when called as `{CI_RUN}`"
        )
    suite, _ = e2e_suite(names, texts)
    if suite is not None and suite.command not in code:
        findings.append(
            f"{SCRIPT}:1 does not run the E2E suite (`{suite.command}`) when called as `{CI_RUN}`"
        )
    return findings


class Suite(NamedTuple):
    """One runnable E2E suite: its command, the package folder it runs in ("" for the root) and its kind (bun, flutter or drive)."""

    command: str
    package: str
    kind: str


def _scripts(text: str) -> dict[str, object]:
    try:
        manifest = json.loads(text)
    except ValueError:
        return {}
    scripts = manifest.get("scripts") if isinstance(manifest, dict) else None
    return scripts if isinstance(scripts, dict) else {}


def _folder(path: PurePosixPath) -> str:
    return "" if str(path) == "." else str(path)


def _packages(names: list[str], texts: dict[str, str]) -> dict[str, dict[str, object]]:
    return {
        _folder(PurePosixPath(name).parent): _scripts(texts.get(name, ""))
        for name in sorted(names)
        if PurePosixPath(name).name == "package.json"
        and not TOOL_FOLDERS & set(PurePosixPath(name).parts)
        and "node_modules" not in PurePosixPath(name).parts
    }


def _bun_suite(packages: dict[str, dict[str, object]]) -> tuple[Suite | None, str]:
    named = [
        (folder, next(script for script in E2E_SCRIPTS if script in scripts))
        for folder, scripts in packages.items()
        if any(script in scripts for script in E2E_SCRIPTS)
    ]
    root = [script for folder, script in named if folder == ""]
    if root:
        return Suite(f"bun run {root[0]}", "", "bun"), ""
    if len(named) == 1:
        folder, script = named[0]
        return Suite(f"bun run {script}", folder, "bun"), ""
    if named:
        places = ", ".join(f"{folder}/package.json" for folder, _ in named)
        return None, (
            f"several packages have an E2E script ({places}); add a root `test:e2e` "
            f"script that runs the ones that work against {LOCAL_FILE}"
        )
    for folder, scripts in packages.items():
        variants = sorted(
            name
            for name in scripts
            if any(name.startswith(f"{script}:") for script in E2E_SCRIPTS)
        )
        if variants:
            where = f"{folder}/package.json" if folder else "package.json"
            return None, (
                f"{where} has E2E scripts ({', '.join(variants)}) but none named "
                f"`test:e2e`; add `test:e2e` that runs the ones that work against {LOCAL_FILE}"
            )
    return None, ""


def _flutter_suite(names: list[str]) -> tuple[Suite | None, str]:
    pubspecs = {
        _folder(PurePosixPath(name).parent)
        for name in names
        if PurePosixPath(name).name == "pubspec.yaml"
    }

    def package(path: PurePosixPath) -> str | None:
        return next(
            (_folder(parent) for parent in path.parents if _folder(parent) in pubspecs),
            None,
        )

    folders: dict[str, set[str]] = {}
    drivers: dict[str, set[str]] = {}
    for name in names:
        path = PurePosixPath(name)
        if path.suffix != ".dart" or (owner := package(path)) is None:
            continue
        inside = path.relative_to(owner) if owner else path
        if "integration_test" in inside.parts[:-1] and path.name.endswith("_test.dart"):
            folder = inside.parts[: inside.parts.index("integration_test") + 1]
            folders.setdefault(owner, set()).add(str(PurePosixPath(*folder)))
        elif inside.parts[0] == "test_driver":
            drivers.setdefault(owner, set()).add(str(inside))
    for found, kind in ((folders, "flutter"), (drivers, "drive")):
        if len(found) > 1:
            return None, (
                f"several Flutter packages have E2E tests ({', '.join(sorted(found))}); "
                f"the local stack runs one suite against {LOCAL_FILE}"
            )
        if found:
            owner, paths = next(iter(found.items()))
            command = (
                "flutter test " + " ".join(sorted(paths))
                if kind == "flutter"
                else "flutter drive"
            )
            return Suite(command, owner, kind), ""
    return None, ""


def e2e_suite(names: list[str], texts: dict[str, str]) -> tuple[Suite | None, str]:
    """The project's E2E suite, or None and a finding that names what the project has instead."""
    packages = _packages(names, texts)
    suite, finding = _bun_suite(packages)
    if suite is not None or finding:
        return suite, finding
    suite, finding = _flutter_suite(names)
    if suite is not None or finding:
        return suite, finding
    folders = sorted(
        {
            str(PurePosixPath(name).parent)
            for name in names
            if "e2e" in PurePosixPath(name).parts[:-1]
            and not TOOL_FOLDERS & set(PurePosixPath(name).parts)
        }
    )
    if folders:
        return None, (
            f"{folders[0]} holds E2E tests, but no package script named `test:e2e` runs "
            f"them; add one that runs them against {LOCAL_FILE}"
        )
    return None, (
        f"no E2E suite found: add a `test:e2e` script to package.json or Flutter tests in "
        f"integration_test/; the local stack runs it against {LOCAL_FILE}"
    )


def ci_file(name: str) -> bool:
    """A GitHub workflow or a GitLab pipeline file."""
    return name == ".gitlab-ci.yml" or bool(CI_FILE.match(name))


def runs_local_e2e(names: list[str], texts: dict[str, str], line: str = CI_RUN) -> bool:
    """A CI file of either forge holds an uncommented line that runs the local stack's E2E mode (or `line`)."""
    return any(
        ci_file(name) and line in code_lines(texts.get(name, "")) for name in names
    )


def _upload_problem(paths: list[str]) -> str | None:
    from ci_secret_upload import browser_output

    if not paths:
        return f"runs `{CI_RUN}` but keeps no recording when it fails"
    for path in paths:
        first = browser_output(path)
        if first is not None and "$" not in first:
            return None
    shown = " ".join(paths[0].split())
    if any("$" in path for path in paths):
        return f"uploads `{shown}` when it fails, which the check cannot read as a literal folder"
    return f"uploads `{shown}` when it fails, which holds no E2E output folder such as `{OUTPUT}`"


def _github_recording(name: str, text: str) -> list[str]:
    from ci_cache import step_line, workflow_parts
    from ci_secret_upload import github_secret_names, uploads_on_failure

    data, jobs = workflow_parts(text)
    if not jobs:
        return [
            f"{name}:1 holds `{CI_RUN}` but the check cannot read it as a workflow, so it cannot tell whether the job keeps a recording when it fails"
        ]
    hits: list[str] = []
    for job_name, job in jobs.items():
        steps = job.get("steps") if isinstance(job, dict) else None
        if not isinstance(steps, list):
            continue
        runs = [
            index
            for index, step in enumerate(steps, 1)
            if isinstance(step, dict) and CI_RUN in code_lines(str(step.get("run", "")))
        ]
        if not runs:
            continue
        where = f"{name}:{step_line(text, job_name, runs[0], (CI_RUN,))} job {job_name}"
        if secrets := github_secret_names(data.get("env"), job):
            hits.append(
                f"{where} runs `{CI_RUN}` and reads {', '.join(secrets)}; {SECRET_FIX}"
            )
            continue
        paths = [
            str(step["with"].get("path", ""))
            if isinstance(step.get("with"), dict)
            else ""
            for step in steps[runs[0] :]
            if isinstance(step, dict)
            and "upload-artifact" in str(step.get("uses", ""))
            and uploads_on_failure(str(step.get("if", "")))
        ]
        if problem := _upload_problem(paths):
            hits.append(f"{where} {problem}; {RECORDING_FIX['github']}")
    return hits


def _gitlab_recording(name: str, text: str) -> list[str]:
    from ci_secret_upload import effective, gitlab_default, gitlab_job_reads, key_line
    from gitlab_ci import gitlab_pipeline, gitlab_script

    pipeline = gitlab_pipeline(text)
    if pipeline is None:
        return [
            f"{name}:1 holds `{CI_RUN}` but the check cannot read it as a pipeline, so it cannot tell whether the job keeps a recording when it fails"
        ]
    data, jobs = pipeline
    default = gitlab_default(data)
    hits: list[str] = []
    for job_name, job in jobs.items():
        script = gitlab_script(
            effective(job, default, "before_script"), job.get("script")
        )
        if CI_RUN not in code_lines(script):
            continue
        where = f"{name}:{key_line(text, job_name)} job {job_name}"
        if reads := gitlab_job_reads(data, job, default):
            shown = ", ".join(f"${read}" for read in reads)
            hits.append(f"{where} runs `{CI_RUN}` and reads {shown}; {SECRET_FIX}")
            continue
        artifacts = effective(job, default, "artifacts")
        kept = isinstance(artifacts, dict) and str(artifacts.get("when")) in {
            "on_failure",
            "always",
        }
        paths = (
            [gitlab_script(artifacts.get("paths"))]
            if kept and isinstance(artifacts, dict)
            else []
        )
        if problem := _upload_problem(paths):
            hits.append(f"{where} {problem}; {RECORDING_FIX['gitlab']}")
    return hits


def recording_findings(names: list[str], texts: dict[str, str]) -> list[str]:
    """#1536: each CI job that runs the local stack's E2E mode keeps a readable recording when it fails, and reads no secret."""
    findings: list[str] = []
    for name in names:
        text = texts.get(name, "")
        if not ci_file(name) or CI_RUN not in code_lines(text):
            continue
        gitlab = name == ".gitlab-ci.yml" or name.startswith(".gitlab/")
        findings.extend(
            (_gitlab_recording if gitlab else _github_recording)(name, text)
        )
    return findings


def local_stack_findings(
    names: list[str], texts: dict[str, str], recording: bool = True
) -> list[str]:
    """Findings for a project whose environments are active; empty when it tracks no backend config. `recording` reads the CI jobs' recording on failure."""
    backends = project_backends(names)
    if not backends:
        return []
    script = texts.get(SCRIPT)
    if script is None:
        services = " and ".join(backends)
        missing = (
            f"{SCRIPT}:1 is missing; add the local start command `{START}`: it starts the {services} "
            f"backend in Docker with a pinned CLI, applies migrations and seed data, and serves "
            f"the app with {LOCAL_FILE}; with `e2e` it runs the E2E suite instead"
        )
        findings = [missing]
    else:
        findings = _script_findings(script, backends, names, texts)
    readme = next((name for name in names if name.lower() == "readme.md"), "README.md")
    if SCRIPT not in texts.get(readme, ""):
        findings.append(
            f"{readme}:1 does not name `{START}`; name the local start command in its run section"
        )
    suite, missing_suite = e2e_suite(names, texts)
    if suite is None:
        findings.append(missing_suite)
    if not runs_local_e2e(names, texts):
        findings.append(
            f"no CI job runs `{CI_RUN}`; it starts the local stack and runs the E2E suite against {LOCAL_FILE}"
        )
        return findings
    if not runs_local_e2e(names, texts, CI_STOP):
        findings.append(
            f"no CI step runs `{CI_STOP}` after the E2E run; run it in an `if: always()` step so the job removes its stack"
        )
    if recording:
        findings.extend(recording_findings(names, texts))
    return findings
