"""A job whose environment expression reads the event name deploys to production on a pull request only when the expression can give a production name there."""

from pathlib import Path

import pytest
from release_deploys import release_hits
from release_fixture import released_root
from test_release_deploys import WORKFLOW, deploy

released = pytest.fixture(released_root)

PUSH_MAIN = "  push:\n    branches: [main]\n"
PUSH_MORE = "  push:\n    branches: [main, develop]\n"
REQUEST = "  pull_request:\n"
TARGET = "  pull_request_target:\n"
DISPATCH = "  workflow_dispatch:\n"
EVERY = PUSH_MORE + REQUEST + DISPATCH
DEV_PUSH = "a push to `develop`"
PULL = "a pull request"

MAIN = "github.ref == 'refs/heads/main'"
PUSH = "github.event_name == 'push'"
PR = "github.event_name == 'pull_request'"
NOT_PR = "github.event_name != 'pull_request'"
NOT_PUSH = "github.event_name != 'push'"
ALONE, AND_MAIN, OR_MAIN = "{}", "{} && " + MAIN, "({} || " + MAIN + ")"


def found(*ways: str) -> list[str]:
    return [
        f"{WORKFLOW}: job `ship` deploys to production on {way}; only a push to `main` may start it"
        for way in ways
    ]


def hits(root: Path, triggers: str, environment: str, condition: str = "") -> list[str]:
    text = deploy(triggers, condition, environment)
    return release_hits(root, {WORKFLOW: text})


# Refused at (develop push, request): where the test picks `production`, then `staging`.
TABLE = [
    (PUSH, ALONE, (True, False), (True, True)),
    (PUSH, AND_MAIN, (False, False), (True, True)),
    (PUSH, OR_MAIN, (False, False), (True, True)),
    (NOT_PR, ALONE, (True, False), (True, True)),
    (NOT_PR, AND_MAIN, (False, False), (True, True)),
    (NOT_PR, OR_MAIN, (False, False), (True, True)),
    (PR, ALONE, (True, True), (True, False)),
    (PR, AND_MAIN, (False, False), (True, True)),
    (PR, OR_MAIN, (False, False), (True, False)),
    (NOT_PUSH, ALONE, (True, True), (True, False)),
    (NOT_PUSH, AND_MAIN, (False, False), (True, True)),
    (NOT_PUSH, OR_MAIN, (False, False), (True, False)),
    ("vars.DEPLOY", ALONE, (False, False), (True, True)),
    ("vars.DEPLOY", AND_MAIN, (False, False), (True, True)),
    ("vars.DEPLOY", OR_MAIN, (False, False), (True, True)),
]


@pytest.mark.parametrize(("test", "join", "picks", "skips"), TABLE)
def test_an_environment_expression_table(
    released: Path,
    test: str,
    join: str,
    picks: tuple[bool, bool],
    skips: tuple[bool, bool],
) -> None:
    for names, (develop, request) in (
        (("production", "staging"), picks),
        (("staging", "production"), skips),
    ):
        first, other = names
        expression = f"${{{{ {join.format(test)} && '{first}' || '{other}' }}}}"
        ways = [DEV_PUSH] * develop + [PULL] * request
        assert hits(released, PUSH_MAIN, expression) == [], expression
        assert hits(released, DISPATCH, expression) == [], expression
        assert hits(released, PUSH_MORE, expression) == found(*ways[: int(develop)])
        assert hits(released, REQUEST, expression) == found(*[PULL] * request)
        assert hits(released, EVERY, expression) == found(*ways), expression


PICK = "'production' || 'staging' }}"
PROVEN = {
    "no spaces": (REQUEST, "${{ github.event_name=='push' && " + PICK),
    "either event": (
        REQUEST,
        "${{ (github.event_name == 'push' || github.event_name == 'workflow_dispatch') && "
        + PICK,
    ),
    "upper case event": (REQUEST, "${{ github.event_name == 'Push' && " + PICK),
    "quoted value": (REQUEST, f'"${{{{ {PUSH} && {PICK}"'),
    "name key": (
        REQUEST,
        f"\n      name: ${{{{ {PUSH} && {PICK}\n      url: https://a",
    ),
    "earlier arm": (
        REQUEST,
        f"${{{{ {PR} && 'staging' || github.run_attempt != '0' && {PICK}",
    ),
    "earlier alternatives": (
        REQUEST,
        f"${{{{ ({PR} || {MAIN}) && 'staging' || 'production' }}}}",
    ),
    "arm in brackets": (REQUEST, f"${{{{ ({PUSH} && 'production') || 'staging' }}}}"),
    "earlier arm in brackets": (
        REQUEST,
        f"${{{{ (({PR} || {MAIN}) && 'staging') || 'production' }}}}",
    ),
    "both request events": (REQUEST + TARGET, f"${{{{ {PUSH} && {PICK}"),
}


@pytest.mark.parametrize(("triggers", "environment"), PROVEN.values(), ids=PROVEN)
def test_a_pull_request_that_provably_gives_no_production_passes(
    released: Path, triggers: str, environment: str
) -> None:
    assert hits(released, triggers, environment) == []


def test_the_job_condition_and_the_environment_rule_events_out_together(
    released: Path,
) -> None:
    environment = f"${{{{ {NOT_PR} && {PICK}"
    condition = "github.event_name != 'pull_request_target'"
    assert hits(released, REQUEST + TARGET, environment, condition) == []
    assert hits(released, REQUEST + TARGET, environment) == found(PULL)


REFUSED = {
    "request picks production": f"${{{{ {PR} && {PICK}",
    "push picks staging": f"${{{{ {PUSH} && 'staging' || 'production' }}}}",
    "upper case request": "${{ github.event_name == 'Pull_Request' && " + PICK,
    "inside a call": f"${{{{ matrix.go == toJSON({PUSH}) && {PICK}",
    "compared again": f"${{{{ ({PUSH}) == false && {PICK}",
    "negated": f"${{{{ !({PUSH}) && {PICK}",
    "another name": f"${{{{ {PUSH} && 'production' || vars.TARGET }}}}",
    "second production arm": (
        f"${{{{ {PUSH} && 'production' || {PR} && 'Production' || 'staging' }}}}"
    ),
    "other event context": "${{ matrix.event_name == 'push' && " + PICK,
    "text after": f"${{{{ {PUSH} && {PICK}-${{{{ matrix.region }}}}",
    "quote in text": (
        '${{ matrix.text == \'"event_name != "pull_request"\' && ' + PICK
    ),
    "request arm in brackets": f"${{{{ ({PR} && 'production') || 'staging' }}}}",
    "empty arm in brackets": f"${{{{ ({PR} && '') || 'production' }}}}",
    "two groups": f"${{{{ ({PUSH}) && ({MAIN} && 'staging') || 'production' }}}}",
    "mixed earlier arm": (
        f"${{{{ {PR} && {MAIN} || {PUSH} && 'staging' || 'production' }}}}"
    ),
}


@pytest.mark.parametrize("environment", REFUSED.values(), ids=REFUSED)
def test_a_pull_request_that_may_give_production_is_refused(
    released: Path, environment: str
) -> None:
    assert hits(released, REQUEST, environment) == found(PULL)


OTHER_STARTS = (
    "pull_request_review",
    "pull_request_review_comment",
    "issue_comment",
    "merge_group",
    "workflow_run",
    "workflow_call",
    "check_suite",
)


@pytest.mark.parametrize("event", OTHER_STARTS)
def test_another_event_that_a_pull_request_can_start_must_be_ruled_out_too(
    released: Path, event: str
) -> None:
    triggers = f"{REQUEST}  {event}:\n"
    assert hits(released, triggers, f"${{{{ {NOT_PR} && {PICK}") == found(PULL)
    assert hits(released, triggers, f"${{{{ {PUSH} && {PICK}") == []


def test_a_called_workflow_has_the_event_name_of_its_caller(released: Path) -> None:
    triggers = REQUEST + "  workflow_call:\n"
    test = f"{NOT_PR} && github.event_name != 'workflow_call'"
    assert hits(released, triggers, f"${{{{ {test} && {PICK}") == found(PULL)


@pytest.mark.parametrize("event", [*OTHER_STARTS[:5], "pull_request_target"])
def test_a_called_workflow_that_picks_production_on_a_caller_event_is_refused(
    released: Path, event: str
) -> None:
    triggers = REQUEST + "  workflow_call:\n"
    environment = f"${{{{ github.event_name == '{event}' && {PICK}"
    assert hits(released, triggers, environment) == found(PULL)


@pytest.mark.parametrize(
    "event", ["workflow_dispatch", "schedule", "release", "repository_dispatch"]
)
def test_an_event_that_no_pull_request_starts_needs_no_test(
    released: Path, event: str
) -> None:
    triggers = f"{REQUEST}  {event}:\n"
    assert hits(released, triggers, f"${{{{ {NOT_PR} && {PICK}") == []


@pytest.mark.parametrize("name", ["prod", "prd-eu", "Live"])
def test_a_short_production_name_on_a_pull_request_stays_refused(
    released: Path, name: str
) -> None:
    environment = f"${{{{ {PUSH} && 'production' || '{name}' }}}}"
    assert hits(released, REQUEST, environment) == found(PULL)


@pytest.mark.parametrize("key", ["", "\n      name: "])
def test_a_name_that_goes_on_after_its_first_line_stays_refused(
    released: Path, key: str
) -> None:
    environment = f"{key}${{{{ {PUSH} && {PICK}\n        -production"
    assert hits(released, REQUEST, environment) == found(PULL)
