"""HE-ENV-CONFIG local stack: a hosted app with a backend starts it in Docker with one command, and CI runs its E2E suite on local.json."""

from __future__ import annotations

import json
import re
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING, NamedTuple

if TYPE_CHECKING:
    from gate_config import JsonObject

SCRIPT = "scripts/local-stack.sh"
MCP_MODE = '[ "${1:-}" = mcp ]'
START = f"sh {SCRIPT}"
CI_RUN = f"{START} e2e"
CI_STOP = f"{START} stop"
JOB = "local-stack"
E2E_STEP = "Start the local stack and run the E2E suite on environments/local.json"
SMOKE_RUN = ".hooks/hard-eng.py local-stack smoke"
LOCAL_FILE = "environments/local.json"
APPWRITE_CONFIGS = frozenset({"appwrite.json", "appwrite.config.json"})
SUPABASE_CONFIGS = frozenset({"config.toml", "config.jsonc"})
TOOL_FOLDERS = frozenset({".agents", ".claude", ".hooks"})
EXACT = r"\d+\.\d+\.\d+"
EXACT_VERSION = re.compile(EXACT)
SUPABASE_STEPS = {
    "supabase start": "starts the Supabase stack in Docker and applies migrations and seed data to a new database",
    "supabase migration up": "applies new migrations to a database that already exists",
}
CLI_PINS = {
    "Supabase": (
        re.compile(rf"aqua:supabase/cli@{EXACT}\b|(?<![\w/:-])supabase@{EXACT}\b"),
        re.compile(
            rf'(?m)^\s*"?(?:aqua:supabase/cli|supabase)"?\s*=\s*(?:"{EXACT}"|{{[^}}\n]*version\s*=\s*"{EXACT}")'
        ),
        "supabase",
    ),
    "Appwrite": (
        re.compile(rf"appwrite-cli@{EXACT}\b"),
        re.compile(
            rf'(?m)^\s*"?npm:appwrite-cli"?\s*=\s*(?:"{EXACT}"|{{[^}}\n]*version\s*=\s*"{EXACT}")'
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
E2E_FOLDERS = frozenset({"e2e", "integration_test"})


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


def is_e2e_test(path: str) -> bool:
    """A test in the E2E suite that the local stack runs: under an `e2e` or `integration_test` folder."""
    return bool(E2E_FOLDERS & set(PurePosixPath(path).parts[:-1]))


def runs_local_e2e(names: list[str], texts: dict[str, str], line: str = CI_RUN) -> bool:
    """A CI file of either forge holds an uncommented line that runs the local stack's E2E mode (or `line`)."""
    return any(
        (name == ".gitlab-ci.yml" or CI_FILE.match(name))
        and line in code_lines(texts.get(name, ""))
        for name in names
    )


def local_stack_findings(names: list[str], texts: dict[str, str]) -> list[str]:
    """Findings for a project whose environments are active; empty when it tracks no backend config."""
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
    elif not runs_local_e2e(names, texts, CI_STOP):
        findings.append(
            f"no CI step runs `{CI_STOP}` after the E2E run; run it in an `if: always()` step so the job removes its stack"
        )
    return findings


def local_appwrite_server(root: Path) -> JsonObject | None:
    """The start script's `mcp` mode, which reads the key from the owner-only `.local-stack/appwrite-key`, so no key reaches the MCP config."""
    script = root / SCRIPT
    if not script.is_file() or MCP_MODE not in script.read_text():
        return None
    return {"command": "sh", "args": [SCRIPT, "mcp"]}
