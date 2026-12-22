"""Small sharded workflows, one for each cell of the table that decides if the join can end green without a successful rest job."""

import json
from itertools import product
from pathlib import Path
from typing import NamedTuple

import ci_jobs
from shipping import ShippingError
from whole_project import switch_offs

GITHUB = ".github/workflows/hard-eng.yml"
GITLAB = ".gitlab-ci.yml"
GATES = "hard-eng.gates.json"
OTHER_NAME = ".github/workflows/ci.yml"
FILE, POLICY = "file", "policy"
CHECK = 'python3 .hooks/hard-eng.py check --base "$BASE_SHA"'
BASE = "${{ inputs.base_sha || github.event.pull_request.base.sha || github.event.before }}"
NOT_CANCELLED = "    if: ${{ !cancelled() }}\n"


class Cell(NamedTuple):
    wait: str
    condition: str
    guard: str
    rest: str


def step(command: str, condition: str = "", env: str = "") -> str:
    head = f"      - if: {condition}\n        env:\n" if condition else "      - env:\n"
    lines = "".join(f"          {line}\n" for line in command.splitlines())
    return f"{head}          BASE_SHA: {BASE}\n{env}        run: |\n{lines}"


DOCS = "steps.impact.outputs.docs_only"
REST = f"{CHECK} --shard rest"
GITHUB_REST = {
    "covers": step(REST),
    "paired": step(REST, f"{DOCS} == 'true'") + step(REST, f"{DOCS} != 'true'"),
    "unpaired": step(REST, f"{DOCS} != 'true'"),
    "absent": "      - run: echo built\n",
    "skippable": step(REST),
    "may-fail": step(REST),
}
REST_HEAD = {
    "skippable": "    if: github.actor != 'x'\n",
    "may-fail": "    continue-on-error: true\n",
}
GITHUB_WAIT = {
    "direct": "    needs: [parts, checks]\n",
    "none": "    needs: parts\n",
    "through-plain": "    needs: [parts, middle]\n",
    "through-any-result": "    needs: [parts, middle]\n",
}
GITHUB_CONDITION = {
    "none": "",
    "any-result": NOT_CANCELLED,
    "always": "    if: always()\n",
    "failure": "    if: failure()\n",
    "skips": "    if: needs.checks.result == 'success'\n",
}
BLOCK = 'if [ "$CHECKS" != success ] || [ "$TESTS" != success ]; then\n  echo "checks: $CHECKS, tests: $TESTS"\n  exit 1\nfi\n'
RESULTS = "          CHECKS: ${{ needs.checks.result }}\n          TESTS: ${{ needs.parts.result }}\n"
LINE = "      - {if: needs.checks.result != 'success', run: exit 1}\n"
TEST = '      - run: test "${{ needs.checks.result }}" = success\n'
GITHUB_GUARD = {
    "absent": "",
    "generated-block": "",
    "block-with-no-exit": "",
    "one-line": LINE,
    "shell-test": TEST,
    "other-job": '      - run: test "${{ needs.parts.result }}" = success\n',
    "failure-only": "      - if: needs.checks.result == 'failure'\n        run: exit 1\n",
    "skippable": TEST.replace("- run", "- if: github.actor != 'x'\n        run"),
    "may-fail": TEST.replace("- run", "- continue-on-error: true\n        run"),
}


def github_text(cell: Cell) -> str:
    condition = NOT_CANCELLED if cell.wait == "through-any-result" else ""
    middle = (
        f"  middle:\n    runs-on: x\n    needs: checks\n{condition}    steps:\n      - run: echo built\n"
        if cell.wait.startswith("through")
        else ""
    )
    merge = f"{CHECK} --shard merge"
    block = {
        "generated-block": BLOCK,
        "block-with-no-exit": BLOCK.replace("  exit 1\n", ""),
    }.get(cell.guard, "")
    return (
        "on:\n  pull_request:\njobs:\n"
        f"  checks:\n    runs-on: x\n{REST_HEAD.get(cell.rest, '')}    steps:\n{GITHUB_REST[cell.rest]}"
        "  parts:\n    runs-on: x\n    strategy:\n      matrix:\n        shard: [1, 2]\n    steps:\n"
        + step(f'{CHECK} --shard "$SHARD"')
        + middle
        + f"  join:\n    runs-on: x\n{GITHUB_WAIT[cell.wait]}{GITHUB_CONDITION[cell.condition]}    steps:\n"
        + GITHUB_GUARD[cell.guard]
        + step(block + merge, env=RESULTS if block else "")
    )


MERGE_REQUEST = '$CI_PIPELINE_SOURCE == "merge_request_event"'
GITLAB_WAIT = {
    "direct": ("merge", "  needs: [parts, checks]\n"),
    "mapping": ("merge", "  needs:\n    - parts\n    - job: checks\n"),
    "optional": (
        "merge",
        "  needs:\n    - parts\n    - job: checks\n      optional: true\n",
    ),
    "none": ("merge", "  needs: [parts]\n"),
    "empty": ("merge", "  needs: []\n"),
    "later-stage": ("merge", ""),
    "same-stage": ("verify", ""),
    "through-plain": ("merge", "  needs: [parts, middle]\n"),
    "through-any-result": ("merge", "  needs: [parts, middle]\n"),
}


def rule(when: str) -> str:
    return f"  rules:\n    - if: '{MERGE_REQUEST}'\n      when: {when}\n"


GITLAB_CONDITION = {
    "none": "",
    "on-success": "  when: on_success\n",
    "always": "  when: always\n",
    "rule-always": rule("always"),
    "rule-on-success": rule("on_success"),
    "failure": "  when: on_failure\n",
    "manual": "  when: manual\n",
    "rule-never": rule("never"),
}
GITLAB_GUARD = {
    "absent": "",
    "own-file": "    - test -f coverage/shards/rest.ok\n",
    "skippable": "    - test -f coverage/shards/rest.ok || true\n",
}
GITLAB_REST = {
    "covers": f"    - {REST}\n",
    "absent": "    - echo built\n",
    "may-fail": f"    - {REST}\n  allow_failure: true\n",
    "rule-may-fail": f"    - {REST}\n{rule('on_success')}      allow_failure: true\n",
    "filtered": f"    - {REST}\n{rule('on_success')}      changes: [src/**]\n",
    "shell-condition": f"    - if [ -f flag ]; then {REST}; fi\n",
}


def gitlab_text(cell: Cell) -> str:
    stage, needs = GITLAB_WAIT[cell.wait]
    middle = (
        "middle:\n  stage: verify\n  needs: [checks]\n"
        + ("  when: always\n" if cell.wait == "through-any-result" else "")
        + "  script:\n    - echo built\n"
        if cell.wait.startswith("through")
        else ""
    )
    return (
        "workflow:\n  rules:\n"
        f"    - if: '{MERGE_REQUEST}'\n"
        "stages: [verify, merge]\n"
        f"checks:\n  stage: verify\n  script:\n{GITLAB_REST[cell.rest]}"
        f'parts:\n  stage: verify\n  parallel: 2\n  script:\n    - {CHECK} --shard "$CI_NODE_INDEX"\n'
        + middle
        + f"join:\n  stage: {stage}\n{needs}{GITLAB_CONDITION[cell.condition]}  script:\n"
        + GITLAB_GUARD[cell.guard]
        + f"    - {CHECK} --shard merge\n"
    )


SAFE_GITHUB = Cell("direct", "any-result", "generated-block", "covers")
SAFE_GITLAB = Cell("direct", "none", "absent", "covers")
GITHUB_CELLS = [
    *(
        Cell(*facts)
        for facts in product(
            GITHUB_WAIT,
            ("none", "any-result"),
            GITHUB_GUARD,
            ("covers", "paired", "unpaired", "absent"),
        )
    ),
    *(SAFE_GITHUB._replace(condition=c) for c in ("always", "failure", "skips")),
    *(SAFE_GITHUB._replace(rest=r) for r in ("skippable", "may-fail")),
]
GITLAB_CELLS = [
    *(
        Cell(*facts, "covers")
        for facts in product(
            GITLAB_WAIT,
            ("none", "on-success", "rule-on-success", "always", "rule-always"),
            GITLAB_GUARD,
        )
    ),
    *(SAFE_GITLAB._replace(condition=c) for c in ("failure", "manual", "rule-never")),
    *(
        SAFE_GITLAB._replace(wait=wait, rest=rest)
        for wait in ("direct", "optional")
        for rest in GITLAB_REST
        if rest != "covers"
    ),
]


def gates(policy: str, forge: str, *, sharded: bool = True) -> str:
    """The config of a project with one tests gate; `policy` is its `pre_push_checks`."""
    tests: dict[str, object] = {"name": "tests"}
    if sharded:
        tests["shards"] = 2
    nothing: list[str] = []
    history = {"name": "history", "role": "secrets-history", "command": ["gitleaks"]}
    shipping = {
        "base": "main",
        "checks": ["join"],
        "ui_paths": nothing,
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": nothing,
        "pre_push_checks": policy,
        "forge": forge,
    }
    return json.dumps(
        {
            "packages": [{"path": ".", "checks": [tests]}],
            "shared": [history],
            "shipping": shipping,
        }
    )


def refusals(
    root: Path, name: str, text: str, entry: str, *, sharded: bool = True
) -> list[str]:
    """What one of the two checks says: the scan of the workflow file, which runs with each policy, or the shipping policy `ci`, which reads a GitHub workflow of any name."""
    forge = "gitlab" if name == GITLAB else "github"
    config = gates("ci" if entry == POLICY else "local", forge, sharded=sharded)
    if entry == FILE:
        (root / GATES).write_text(config)
        return switch_offs(root, {name: text, GATES: config}, set())
    path = root / (OTHER_NAME if name == GITHUB else name)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    (root / GATES).write_text(config)
    try:
        ci_jobs.load_checked_policy(root, json.loads(config))
    except ShippingError as error:
        return [str(error)]
    return []


def numbered(*edits: str) -> str:
    if len(edits) < 2:
        return "".join(edits)
    return ", ".join(f"({place}) {edit}" for place, edit in enumerate(edits, 1))
