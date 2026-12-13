"""Check that the updated hooks accept the project's gates file, and skip freshness on the update branch."""

import subprocess
import sys
from pathlib import Path

from gate_config import LANGUAGES, LOCKFILES, Group, changed_files

GATE_CHECK = """import sys
sys.path.insert(0, sys.argv[1])
from gate_config import parse_config
from gitleaks_scan import validate_current_files_gate
config = parse_config(sys.stdin.read())
gates = config['shared'] + [gate for group in config['packages'] for gate in group['checks']]
for gate in gates:
    validate_current_files_gate(gate.get('role'), gate['command'])
"""


def validate_gates(root: Path, source: Path, changes: dict[str, str | None]) -> None:
    """Upstream CI proved the hooks; pre-push and CI run the project's gates on the commit."""
    name = "hard-eng.gates.json"
    result = subprocess.run(
        [sys.executable, "-I", "-c", GATE_CHECK, str(source / ".hooks")],
        input=changes.get(name) or (root / name).read_text(),
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )
    if result.returncode:
        sys.stderr.write(result.stderr)
        reason = (result.stderr.strip().splitlines() or [f"exit {result.returncode}"])[
            -1
        ]
        raise ValueError(f"the updated hooks reject {name}: {reason}")


def _calls_hard_eng(text: str, workflow: str) -> bool:
    import yaml

    try:
        loaded = yaml.safe_load(text)
    except yaml.YAMLError:
        return True
    jobs = loaded.get("jobs") if isinstance(loaded, dict) else None
    return isinstance(jobs, dict) and any(
        isinstance(job, dict) and job.get("uses") == workflow for job in jobs.values()
    )


def _unproven_caller(root: Path, base: str, name: str) -> bool:
    from ci_mise_cache import CALLER_WORKFLOW, is_caller_workflow
    from debt import git_file

    if not is_caller_workflow(root, base, name):
        return False
    target = root / name
    head = (
        target.read_text(errors="replace")
        if target.is_file() and not target.is_symlink()
        else ""
    )
    return any(
        CALLER_WORKFLOW in text and _calls_hard_eng(text, CALLER_WORKFLOW)
        for text in (git_file(root, base, name) or "", head)
    )


def without_freshness_for_update(
    root: Path, base: str, groups: list[Group]
) -> list[Group]:
    """The Hard Eng update branch, judged from the default branch as CI does, skips freshness."""
    from plans import default_branch_point
    from update import installed_update_paths, is_sibling_workflow

    point = default_branch_point(root)
    judged = base
    installed = installed_update_paths(root, base)
    if not installed and point is not None and point != base:
        judged = point
        installed = installed_update_paths(root, point)
    if not installed:
        return groups
    names = changed_files(root, judged)
    if names is None:
        return groups
    extra = names - installed
    manifests = set(LANGUAGES) | {name for v in LOCKFILES.values() for name in v}
    if any(Path(name).name in manifests for name in extra):
        return groups
    if any(
        is_sibling_workflow(name) and _unproven_caller(root, judged, name)
        for name in extra
    ):
        return groups
    print("Hard Eng update matches its verified release; skipping freshness.")
    return [
        {**x, "checks": [g for g in x["checks"] if g.get("role") != "freshness"]}
        for x in groups
    ]
