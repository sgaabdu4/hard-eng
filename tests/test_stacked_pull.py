"""#1596: a refused pull request names the requirement that is unmet, and the stack that brings the rules of another base."""

from pathlib import Path

import pytest
import review_bypass
import shipping
from test_review_bypass import protection, required_rule
from test_shipping import (
    _PR_URL,
    FakeGitHub,
    Fixture,
    _check,
    _contexts,
    _fixture,
    _patch_gh,
    _pull,
    _review,
    _run,
)

RELEASE_SOURCE = _contexts(_run(1), _run(2, "FAILURE", name="release source"))
UNSTACK = (
    "take it out of the stack with `gh api --method POST "
    "repos/acme/widget/stacks/<stack number>/unstack`, then run this stage again; "
    "if the PR is still not clean, push a new head commit"
)
ALSO_STACKED = (
    "the PR is also in a stack with base release, not main: "
    f"if the block comes from the rules of release, {UNSTACK}"
)
ONLY_STACKED = (
    "the PR is in a stack with base release, not main, and GitHub reports "
    f"no other unmet requirement that this command reads: {UNSTACK}"
)
NO_CAUSE = (
    "the block is not an outstanding required review, "
    "and GitHub reports no other unmet requirement that this command reads"
)
STACKED: dict[str, object] = {"base": {"ref": "release"}}


def refusal(
    fixture: Fixture,
    monkeypatch: pytest.MonkeyPatch,
    pull: dict[str, object],
    review: dict[str, object],
) -> tuple[str | None, str | None, int]:
    """What `ship` and `update-pr` say about one blocked PR, with the number of GitHub calls that `ship` made."""
    fake = FakeGitHub(
        _pull(fixture, mergeable_state="blocked", **pull), [_check(fixture.head)]
    )
    fake.review = _review(fixture.head, **review)
    _patch_gh(monkeypatch, fake)
    said = None
    try:
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    except shipping.ShippingError as error:
        said = str(error).splitlines()[0]
    calls = len(fake.calls)
    update = review_bypass.author_only_review_block(fixture.root, _PR_URL, fixture.head)
    return said, update, calls


@pytest.mark.parametrize(
    ("review", "problem"),
    [
        (
            {
                "viewerCanMergeAsAdmin": False,
                "reviewDecision": None,
                "rollup": "FAILURE",
                "contexts": RELEASE_SOURCE,
            },
            f"not every head check succeeded: release source; {ALSO_STACKED}",
        ),
        (
            {"viewerCanMergeAsAdmin": False},
            f"the author cannot bypass the review requirement; {ALSO_STACKED}",
        ),
        ({"reviewDecision": None}, ONLY_STACKED),
        ({"reviewDecision": "APPROVED"}, ONLY_STACKED),
        ({"reviewDecision": None, "viewerDidAuthor": False}, ONLY_STACKED),
    ],
)
def test_a_blocked_pull_in_a_stack_names_the_stack_base_and_the_unstack_step(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    review: dict[str, object],
    problem: str,
) -> None:
    said, update, _ = refusal(
        _fixture(tmp_path), monkeypatch, {"stack": STACKED}, review
    )
    assert said == f"PR mergeability is not clean: blocked: {problem}"
    assert update == problem


@pytest.mark.parametrize("decision", [None, "APPROVED"])
@pytest.mark.parametrize("admin", [True, False])
@pytest.mark.parametrize("author", [True, False])
@pytest.mark.parametrize(
    ("review", "problem"),
    [
        (
            {"rollup": "FAILURE", "contexts": RELEASE_SOURCE},
            "not every head check succeeded: release source",
        ),
        ({"isMergeQueueEnabled": True}, "the base branch may require a merge queue"),
        (
            {"rollup": "PENDING"},
            "a head check still runs: build; wait for it, then run this stage again",
        ),
        ({}, NO_CAUSE),
        ({"baseRef": required_rule("build", True)}, NO_CAUSE),
        ({"baseRef": protection(requiresStrictStatusChecks=True)}, NO_CAUSE),
        (
            {"baseRef": protection(lockBranch=True)},
            "branch protection has another merge requirement",
        ),
        (
            {"baseRef": required_rule("security", True)},
            "a required check has not passed: security",
        ),
    ],
)
def test_a_block_with_no_outstanding_review_names_the_unmet_requirement(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    decision: str | None,
    admin: bool,
    author: bool,
    review: dict[str, object],
    problem: str,
) -> None:
    facts = {
        "viewerCanMergeAsAdmin": admin,
        "reviewDecision": decision,
        "viewerDidAuthor": author,
    }
    said, update, _ = refusal(_fixture(tmp_path), monkeypatch, {}, {**review, **facts})
    assert said == f"PR mergeability is not clean: blocked: {problem}"
    assert update == problem


@pytest.mark.parametrize(
    ("review", "problem"),
    [
        (
            {"viewerCanMergeAsAdmin": False},
            "the author cannot bypass the review requirement",
        ),
        (
            {"viewerCanMergeAsAdmin": False, "reviewDecision": "CHANGES_REQUESTED"},
            "the author cannot bypass the review requirement",
        ),
        (
            {"reviewDecision": "CHANGES_REQUESTED"},
            "the block is not an outstanding required review",
        ),
        ({"viewerDidAuthor": False}, "the viewer did not author the PR"),
        (
            {"rollup": "PENDING", "viewerCanMergeAsAdmin": False},
            "a head check still runs: build; wait for it, then run this stage again",
        ),
    ],
)
def test_a_stack_that_changes_nothing_keeps_the_refusal_and_the_calls(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    review: dict[str, object],
    problem: str,
) -> None:
    pulls: list[dict[str, object]] = [
        {},
        {"stack": None},
        {"stack": "release"},
        {"stack": {"number": 7}},
        {"stack": {"base": "release"}},
        {"stack": {"base": {"ref": 7}}},
        {"stack": {"base": {"ref": ""}}},
        {"stack": {"base": {"ref": "main"}}},
    ]
    if "still runs" in problem:
        pulls.append({"stack": STACKED})
    fixture = _fixture(tmp_path)
    found = [refusal(fixture, monkeypatch, pull, review) for pull in pulls]
    said = f"PR mergeability is not clean: blocked: {problem}"
    assert found == [(said, problem, found[0][2])] * len(pulls)


def test_a_stack_does_not_stop_a_bypass_that_was_allowed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path)
    alone = refusal(fixture, monkeypatch, {}, {})
    stacked = refusal(fixture, monkeypatch, {"stack": STACKED}, {})
    assert alone == stacked == (None, None, alone[2])
