"""The production deploy rule gives a CI file one verdict, whatever style the file is written in."""

import sys
from pathlib import Path

import pytest
import yaml
from release_fixture import WORKFLOW, released_root
from test_production_conditions import (
    DEV_PUSH,
    DEV_REF,
    GITLAB,
    LAB_DEV,
    LAB_MAIN,
    MAIN_REF,
    PULL,
    REQUEST,
    ways,
)

released = pytest.fixture(released_root)
ANY = "a push to any branch"
TOPIC_REF = "github.ref == 'refs/heads/topic'"
TOPIC_PUSH = "a push to `topic`"
STYLES = ("block", "flow", "flow-wrapped", "below-its-key")


def written(document: dict[str, object], style: str) -> str:
    """The document as YAML text in one style."""
    if style == "below-its-key":
        return "".join(
            f"{yaml.safe_dump(key).splitlines()[0]}:\n  "
            + yaml.safe_dump(value, default_flow_style=True, width=30)
            .removesuffix("...\n")
            .strip()
            .replace("\n", "\n  ")
            + "\n"
            for key, value in document.items()
        )
    return yaml.safe_dump(
        document,
        default_flow_style=style != "block",
        sort_keys=False,
        width=20 if style == "flow-wrapped" else 1000,
    )


def github(on: object, **jobs: dict[str, object]) -> tuple[str, dict[str, object]]:
    return WORKFLOW, {"on": on, "jobs": jobs or {"ship": SHIP}}


def gitlab(**keys: object) -> tuple[str, dict[str, object]]:
    return GITLAB, keys


SHIP: dict[str, object] = {"environment": "production"}
BOTH = {"push": {"branches": ["main", "develop"]}}
DEPLOY = {"environment": "production", "script": "./deploy.sh"}
RULES_DEV = [{"if": LAB_DEV}]
PIPELINE_RULES = {"rules": [{"if": LAB_MAIN}, {"if": LAB_DEV}]}

TWINS: dict[str, tuple[tuple[str, dict[str, object]], list[str]]] = {
    "branches": (github(BOTH), [DEV_PUSH]),
    "release-only": (github({"push": {"branches": ["main"]}}), []),
    "events": (github(["push", "pull_request"]), [ANY, PULL]),
    "event": (github("push"), [ANY]),
    "request": (
        github({"push": {"branches": ["main"]}, "pull_request": {}}),
        [PULL],
    ),
    "ignored": (github({"push": {"branches-ignore": ["main"]}}), [ANY]),
    "tags": (github({"push": {"tags": ["v*"]}}), []),
    "manual": (github({"workflow_dispatch": None}), []),
    "verify": (
        github(BOTH, ship={"environment": {"name": "production", "action": "verify"}}),
        [],
    ),
    "named-environment": (
        github(BOTH, ship={"environment": {"name": "production", "url": "https://x"}}),
        [DEV_PUSH],
    ),
    "job-condition": (github(BOTH, ship={**SHIP, "if": MAIN_REF}), []),
    "disabled-need": (
        github(BOTH, build={"if": False}, ship={**SHIP, "needs": ["build"]}),
        [],
    ),
    "rules": (gitlab(ship={**DEPLOY, "rules": RULES_DEV}), [DEV_PUSH]),
    "release-rules": (gitlab(ship={**DEPLOY, "rules": [{"if": LAB_MAIN}]}), []),
    "closed-rules": (
        gitlab(
            ship={
                **DEPLOY,
                "rules": [{"if": LAB_DEV, "when": "never"}, {"if": LAB_MAIN}],
            }
        ),
        [],
    ),
    "only": (gitlab(ship={**DEPLOY, "only": ["main", "develop"]}), [DEV_PUSH]),
    "only-refs": (gitlab(ship={**DEPLOY, "only": {"refs": ["develop"]}}), [DEV_PUSH]),
    "except": (
        gitlab(ship={**DEPLOY, "only": ["main", "develop"], "except": ["develop"]}),
        [],
    ),
    "pipeline-rules": (gitlab(workflow=PIPELINE_RULES, ship=DEPLOY), [DEV_PUSH]),
    "no-rules": (gitlab(ship=DEPLOY), [ANY]),
}


@pytest.mark.parametrize("style", STYLES)
@pytest.mark.parametrize("label", TWINS)
def test_a_flow_style_file_gets_the_findings_of_its_block_twin(
    released: Path, label: str, style: str
) -> None:
    (name, document), found = TWINS[label]
    text = written(document, style)
    assert ways(released, (name, text)) == found, text


def chain(depth: int, head: str, tail: str) -> tuple[str, dict[str, object]]:
    """A production job `depth` steps of `needs` away from a job with the condition `head`."""
    jobs: dict[str, dict[str, object]] = {"job0": {"if": head} if head else {}}
    for step in range(1, depth):
        jobs[f"job{step}"] = {"needs": f"job{step - 1}"}
    gate = {"if": tail} if tail else {}
    jobs["ship"] = {**SHIP, **gate, "needs": ["lint", f"job{depth - 1}"]}
    return github(BOTH, lint={}, **jobs)


@pytest.mark.parametrize("style", STYLES)
@pytest.mark.parametrize("depth", [1, 2, 3, 5])
@pytest.mark.parametrize(
    ("head", "tail", "found"),
    [
        (MAIN_REF, "", []),
        (MAIN_REF, "success()", []),
        (MAIN_REF, "always()", [DEV_PUSH]),
        (MAIN_REF, "${{ !cancelled() }}", [DEV_PUSH]),
        ("github.event_name == 'workflow_dispatch'", "", []),
        (DEV_REF, "", [DEV_PUSH]),
        ("", "", [DEV_PUSH]),
    ],
)
def test_a_needs_chain_limits_a_job_at_any_depth(
    released: Path, depth: int, head: str, tail: str, found: list[str], style: str
) -> None:
    name, document = chain(depth, head, tail)
    assert ways(released, (name, written(document, style))) == found


def test_a_needs_loop_ends(released: Path) -> None:
    name, document = github(
        BOTH, build={"needs": "ship"}, ship={**SHIP, "needs": "build"}
    )
    assert ways(released, (name, written(document, "block"))) == [DEV_PUSH]


MANY = {"push": {"branches": ["main", "develop", "topic"]}, "pull_request": None}
NOT_MAIN = "github.ref != 'refs/heads/main'"


@pytest.mark.parametrize("style", STYLES)
@pytest.mark.parametrize(
    ("expression", "found"),
    [
        (f"{NOT_MAIN} && 'staging' || 'production'", []),
        (f"{DEV_REF} && 'staging' || 'production'", [TOPIC_PUSH, PULL]),
        (f"{NOT_MAIN} && 'production' || 'staging'", [DEV_PUSH, TOPIC_PUSH, PULL]),
        (
            f"({DEV_REF} || {TOPIC_REF}) && 'production' || 'staging'",
            [DEV_PUSH, TOPIC_PUSH],
        ),
        (f"({DEV_REF} || {TOPIC_REF}) && 'staging' || 'production'", [PULL]),
        (
            f"{DEV_REF} && 'staging' || {TOPIC_REF} && 'staging' || 'production'",
            [PULL],
        ),
        (
            f"{MAIN_REF} && 'production' || {DEV_REF} && 'staging' || 'preview'",
            [],
        ),
        (f"{REQUEST} && 'production' || 'staging'", [PULL]),
        (
            f"{NOT_MAIN} && vars.ENABLED == 'true' && 'staging' || 'production'",
            [DEV_PUSH, TOPIC_PUSH, PULL],
        ),
        (f"!({NOT_MAIN}) && 'staging' || 'production'", [DEV_PUSH, TOPIC_PUSH, PULL]),
        (f"({NOT_MAIN} || {DEV_REF}) && 'staging' || 'production'", []),
    ],
)
def test_an_environment_expression_skips_each_way_that_picks_another_name(
    released: Path, expression: str, found: list[str], style: str
) -> None:
    name, document = github(MANY, ship={"environment": f"${{{{ {expression} }}}}"})
    assert ways(released, (name, written(document, style))) == found


@pytest.mark.parametrize("style", STYLES)
@pytest.mark.parametrize(
    ("templates", "found"),
    [
        ({".base": {"rules": RULES_DEV}}, [DEV_PUSH]),
        ({".base": {"rules": [{"if": LAB_MAIN}]}}, []),
        (
            {".root": {"rules": RULES_DEV}, ".base": {"extends": ".root"}},
            [DEV_PUSH],
        ),
        ({".root": {"only": ["main"]}, ".base": {"extends": [".root"]}}, []),
        ({".base": {"environment": {"name": "production"}}}, [ANY]),
    ],
)
def test_a_template_gives_its_rules_in_both_styles(
    released: Path, templates: dict[str, object], found: list[str], style: str
) -> None:
    name, document = gitlab(**templates, ship={**DEPLOY, "extends": ".base"})
    assert ways(released, (name, written(document, style))) == found


def test_an_anchor_gives_the_rules_that_the_host_reads(released: Path) -> None:
    text = (
        f".rules: &dev\n  - if: {LAB_DEV}\n"
        "ship:\n  environment: production\n  rules: *dev\n"
    )
    assert ways(released, (GITLAB, text)) == [DEV_PUSH]


def test_a_list_inside_a_rules_list_reads_as_its_rules(released: Path) -> None:
    text = (
        f".rules: &dev\n  - if: {LAB_DEV}\n"
        "ship:\n  environment: production\n  rules: [*dev]\n"
    )
    assert ways(released, (GITLAB, text)) == [DEV_PUSH]


@pytest.mark.parametrize(
    "rules",
    ["[!reference [.gone, rules]]", "[!reference [.gone, rules], {if: x}]"],
)
def test_a_reference_that_does_not_resolve_adds_no_rule(
    released: Path, rules: str
) -> None:
    text = f"ship:\n  environment: production\n  rules: {rules}\n"
    expected = [ANY] if "if:" in rules else []
    assert ways(released, (GITLAB, text)) == expected


NUMBERS: list[tuple[str, list[str]]] = [
    ("on: {push: {branches: [1.10]}}", []),
    ("on:\n  push:\n    branches: [1.10]", ["a push to `1.10`"]),
    ("on:\n  push:\n    branches:\n    - 1.10", ["a push to `1.10`"]),
    ("on: {push: {branches: ['1.10']}}", ["a push to `1.10`"]),
    ("on: {push: {branches: [develop]}}\nenv: {VERSION: 1.10}", [DEV_PUSH]),
]


@pytest.mark.parametrize(("on", "found"), NUMBERS)
def test_a_number_in_a_field_the_rule_reads_keeps_the_line_reader_result(
    released: Path, on: str, found: list[str]
) -> None:
    text = f"{on}\njobs:\n  ship:\n    environment: production\n"
    assert ways(released, (WORKFLOW, text)) == found


def without_yaml(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)


@pytest.mark.parametrize("label", TWINS)
def test_the_block_twin_reads_the_same_without_yaml(
    released: Path, monkeypatch: pytest.MonkeyPatch, label: str
) -> None:
    (name, document), found = TWINS[label]
    text = written(document, "block")
    without_yaml(monkeypatch)
    assert ways(released, (name, text)) == found, text
