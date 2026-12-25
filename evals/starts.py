"""Proves that every task starts clean: an arm's full check finds nothing on the project before the agent starts.

A fault in the start costs only the arm that sees it, so the comparison would measure our fault.
"""

from __future__ import annotations

import re
import shutil
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import execute
import sandbox
from arms import ARMS, Arm

# A full check asks for scanners and advisories: on a shared address GitHub refuses a caller with no name.
NETWORK = (
    "HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "no_proxy",
    "NODE_EXTRA_CA_CERTS", "SSL_CERT_FILE", "MISE_GITHUB_TOKEN",
)  # fmt: skip


def _judge(work: Path, bun: Path, task, arm: Arm) -> str | None:
    spec = execute.Spec(work, task, arm, 0, "start", {"model": "none", "pass_env": NETWORK}, "none", bun, 0.0)
    try:
        project, _, env, _ = execute.prepare(spec)
        done = sandbox.run(list(arm.full), project.root, env, 1800)
    except Exception as error:
        return f"{task.id} on {arm.name}: {type(error).__name__}: {error}"
    finally:
        shutil.rmtree(spec.folder, ignore_errors=True)
    failures = re.findall(r"^  (?:gate failed|rule refusal|plan fault): (.+)$", done.out + done.err, re.MULTILINE)
    if not done.timed_out and (done.code == 0 or failures and task.known and all(task.known in one for one in failures)):
        return None
    lines = [line for line in (done.err + done.out).splitlines() if not line.startswith("mise ")]
    said = "\n".join(lines[-40:])
    return f"{task.id} on {arm.name}: the start fails the full check, exit {done.code}\n{said}"


def _told(work: Path, bun: Path, task, arm: Arm) -> str | None:
    fault = _judge(work, bun, task, arm)
    print(fault or f"{task.id} on {arm.name}: clean", flush=True)
    return fault


def _different(tasks: list) -> list:
    """Many tasks start from the same project: one of each kind of start is enough."""
    kinds: dict[str, object] = {}
    for task in tasks:
        kinds.setdefault(repr((sorted(task.seed.items()), task.edits, sorted(task.branch.items()))), task)
    return list(kinds.values())


def run(work: Path, tasks: list, bun: Path, jobs: int) -> int:
    arms = [arm for arm in ARMS.values() if arm.full and (work / "base" / arm.name).is_dir()]
    if not arms:
        print("no arm with a full check is prepared in this folder")
        return 1
    with ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        said = list(pool.map(lambda pair: _told(work, bun, *pair), [(task, arm) for arm in arms for task in _different(tasks)]))
    faults = [one for one in said if one]
    print(f"starts: {len(said)} starts, {len(faults)} with a fault of their own")
    return 1 if faults else 0
