"""The texts on the real run send an agent to the project's own test project before the person (#1798)."""

import pytest
from conftest import SOURCE
from plan_runs import REAL_HELP, skip_cases

SKILLS = SOURCE / ".agents/skills"
RULE = (SKILLS / "he/references/real-service-run.md").read_text()
OWN = (
    "the project's own test or staging project: one that `environments/`, the "
    "project's rules or its documents on the base branch name for tests"
)
NO_APPROVAL = "A name that your own change adds is no approval"


@pytest.mark.parametrize(
    ("text", "asks"),
    [
        (REAL_HELP, "ask the user for one"),
        (skip_cases("Real service"), "ask the person for a test account"),
        (RULE, "ask the user for one"),
    ],
    ids=["plan-check", "stop", "rule"],
)
def test_each_text_names_the_projects_own_test_project_first(
    text: str, asks: str
) -> None:
    assert text.count(OWN) == 1
    assert text.index(OWN) < text.index(NO_APPROVAL) < text.index(asks)


def test_the_messages_ask_the_person_only_when_no_project_is_named() -> None:
    assert (
        f"do the run in {OWN}. {NO_APPROVAL}. Only when none of these names one, ask "
        "the person for a test account."
    ) in skip_cases("Real service")
    assert (
        f"Do the run in {OWN}. {NO_APPROVAL}. With no approved test account, keep "
        "Required, set the plan to Draft and ask the user for one."
    ) in REAL_HELP


def test_the_rule_names_the_way_for_a_new_field() -> None:
    assert (
        "The run needs a new optional database field that the test project gets only "
        "through a deploy: ship the field first, in a small change with no code that "
        "uses it. After its deploy, make the real run there, then push the code."
    ) in RULE
