"""Write the local stack CI job for a hosted app with a backend (HE-ENV-CONFIG local stack)."""

from __future__ import annotations

import math
import re
import sys
from pathlib import Path

from local_stack import (
    CI_RUN,
    code_lines,
    e2e_suite,
    project_backends,
    runs_local_e2e,
)

JOB_NAME = "  local-stack:\n"
TOOL_STEPS = re.compile(
    r"(?ms)^    env:\n      EXTRA_SDK_TOOLS:.*?^          bun-version: [^\n]*\n"
)
TOP_LEVEL_AFTER_JOBS = re.compile(r"(?m)^\S")
STACK_START_MINUTES = 10
RUN_E2E = (
    "      - name: Start the local stack and run the E2E suite on environments/local.json\n"
    "        if: steps.impact.outputs.proven != 'true' && steps.changed.outputs.run == 'true'\n"
    "        env:\n"
    "          SDK_TOOLS: ${{ steps.impact.outputs.tools || '%s' }}\n"
    "        run: |\n"
    '          read -r -a tools <<< "$SDK_TOOLS ${EXTRA_SDK_TOOLS:-}"\n'
    '          bun x --package="$MISE_PACKAGE" mise --no-config install "${tools[@]}" &&\n'
    '          bun x --package="$MISE_PACKAGE" mise --no-config exec "${tools[@]}" -- %s\n'
)
CHANGED = (
    "      - name: Find whether backend, environment, app or E2E files changed\n"
    "        id: changed\n"
    "        env:\n"
    "          BASE_SHA: ${{ inputs.base_sha || github.event.pull_request.base.sha || github.event.before }}\n"
    '        run: python3 .hooks/hard-eng.py local-stack changed --base "$BASE_SHA" >> "$GITHUB_OUTPUT"\n'
)


def local_stack_backends(root: Path) -> list[str]:
    """The tracked backend services of a project that declares environments; empty otherwise."""
    from env_config import ENV_DIR, activation_state, read_env_policy
    from whole_project import listed_names

    if not (root / ENV_DIR).exists() and not read_env_policy(root)[1]:
        return []
    names = listed_names(root)
    active, _, _, early = activation_state(root, names)
    return project_backends(names) if active and not early else []


def local_stack_job(root: Path, template: str) -> str | None:
    """The job: the main job's tool steps, the change filter, then the script's E2E mode; None when the template has no tool steps."""
    from ci_jobs import LINUX_HEADER
    from ci_setup import BOOTSTRAP_TOOLS
    from shipping import load_policy

    tools = TOOL_STEPS.search(template)
    if tools is None:
        return None
    policy = load_policy(root, required=False)
    minutes = (
        math.ceil(policy["ci_seconds"] / 60) + STACK_START_MINUTES if policy else 30
    )
    return (
        f"{JOB_NAME}    name: local-stack\n{LINUX_HEADER}    timeout-minutes: {minutes}\n"
        + tools[0]
        + CHANGED
        + RUN_E2E % (" ".join(BOOTSTRAP_TOOLS), CI_RUN)
    )


def _ci_texts(root: Path) -> dict[str, str]:
    files = [
        *sorted((root / ".github/workflows").glob("*.y*ml")),
        root / ".gitlab-ci.yml",
    ]
    return {
        path.relative_to(root).as_posix(): path.read_text()
        for path in files
        if path.is_file()
    }


def add_local_stack_job(
    root: Path, template: str, content: str, config: dict[str, object]
) -> str:
    """Add the job once to the generated workflow, as a required check; never beside a job that already runs the stack or the E2E suite."""
    if not local_stack_backends(root):
        return content
    if CI_RUN not in content:
        texts = _ci_texts(root)
        if runs_local_e2e(list(texts), texts):
            return content
        suite, _ = e2e_suite(*project_files(root))
        if suite and any(suite.command in code_lines(text) for text in texts.values()):
            print(
                f"Local stack: a CI job already runs `{suite.command}`; make it run `{CI_RUN}` instead of adding a second E2E job.",
                file=sys.stderr,
            )
            return content
        job = local_stack_job(root, template)
        if job is None:
            print(
                "Local stack: CI job not added: the workflow has no Hard Eng tool steps to reuse.",
                file=sys.stderr,
            )
            return content
        jobs = content.index("\njobs:\n") + len("\njobs:\n")
        after = TOP_LEVEL_AFTER_JOBS.search(content, jobs)
        end = after.start() if after else len(content)
        tail = "\n" + content[end:] if after else ""
        content = content[:end].rstrip("\n") + "\n\n" + job + tail
    shipping = config.get("shipping")
    checks = shipping.get("checks") if isinstance(shipping, dict) else None
    if isinstance(checks, list) and "local-stack" not in checks:
        checks.append("local-stack")
    return content


def project_files(root: Path) -> tuple[list[str], dict[str, str]]:
    """The listed names and the package.json texts that the E2E suite finder reads."""
    from whole_project import listed_names

    names = listed_names(root)
    return names, {
        name: (root / name).read_text()
        for name in names
        if Path(name).name == "package.json" and (root / name).is_file()
    }


SKIPPED_FOLDERS = ("docs/", "features/", ".hooks/", ".agents/", ".claude/", ".codex/")
SKIPPED_FILES = frozenset({"hard-eng.gates.json", "hard-eng.shard-times.json"})


def needs_stack(root: Path, base: str) -> bool:
    """Whether the change since `base` touches backend, environment or app files; an unknown base runs the stack."""
    import subprocess

    try:
        changed = subprocess.run(
            ["git", "diff", "--name-only", base, "HEAD"],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
            timeout=120,
        ).stdout.splitlines()
    except (OSError, subprocess.SubprocessError):
        return True
    return any(
        not name.endswith(".md")
        and not name.startswith(SKIPPED_FOLDERS)
        and name not in SKIPPED_FILES
        for name in changed
    )


def changed_command(root: Path, base: str) -> int:
    print(f"run={str(needs_stack(root, base)).lower()}")
    return 0
