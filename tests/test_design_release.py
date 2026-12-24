"""HE-UI-SOURCE: a release range reads the yes of a landed DESIGN.md change from the plans of its own range, on GitHub and on GitLab; work that the shipping base lacks still needs its own yes."""

import json
from pathlib import Path

import pytest
from comments import validate_suppressions
from conftest import commit, git, init
from test_design_edit import DESIGN, EDITS, PLAN, POLICY, YES
from test_plan_order_gitlab_release import gitlab_push, gitlab_request
from test_plan_order_release import ci_target

NO_YES = "- Colours: In scope — the ink colour is darker"
TASK = "features/ink/PLAN.md"


def tip(root: Path, branch: str, revision: str = "HEAD") -> str:
    made = git(root, "rev-parse", revision)
    git(root, "update-ref", f"refs/remotes/origin/{branch}", made)
    return made


def write_plan(root: Path, name: str, row: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(PLAN.format(row=row))


def merge_into(root: Path, main: str, develop: str) -> str:
    """The merge commit that a release request checks out and that its merge puts on main."""
    git(root, "switch", "-q", "--detach", main)
    git(root, "merge", "-q", "--no-ff", "-m", "Merge develop into main", develop)
    return git(root, "rev-parse", "HEAD")


def released(root: Path) -> tuple[str, str]:
    """The tips of main and develop after a first release whose plan holds a yes; main has a merge commit that develop lacks."""
    init(root)
    (root / "DESIGN.md").write_text(DESIGN)
    policy = POLICY | {"base": "develop"}
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    start = commit(root, "start")
    write_plan(root, "features/old/PLAN.md", YES)
    develop = commit(root, "an earlier feature with its own yes")
    tip(root, "develop")
    return merge_into(root, start, develop), develop


def landed(root: Path, develop: str, row: str) -> str:
    """A feature that edits DESIGN.md, landed on develop."""
    git(root, "switch", "-q", "--detach", develop)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    write_plan(root, TASK, row)
    commit(root, "a darker ink colour")
    return tip(root, "develop")


def run_as(monkeypatch: pytest.MonkeyPatch, forge: str, event: str, main: str) -> None:
    if forge == "github":
        ci_target(monkeypatch, event)
    elif event == "push":
        gitlab_push(monkeypatch, "main", main)
    else:
        gitlab_request(monkeypatch)


@pytest.mark.parametrize("flow", ["feature into develop", "develop into main"])
def test_a_landed_design_yes_counts_in_the_release(tmp_path: Path, flow: str) -> None:
    root = tmp_path / "repo"
    _, develop = released(root)
    head = landed(root, develop, YES)
    if flow == "feature into develop":
        tip(root, "develop", develop)
    assert git(root, "rev-parse", "HEAD") == head
    assert "DESIGN.md" in validate_suppressions(root, develop)


@pytest.mark.parametrize("event", ["pull_request", "push"])
@pytest.mark.parametrize("forge", ["github", "gitlab"])
def test_a_release_request_and_the_push_after_it_read_the_landed_design_yes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge: str, event: str
) -> None:
    root = tmp_path / "repo"
    main, develop = released(root)
    head = merge_into(root, main, landed(root, develop, YES))
    tip(root, "main", head if event == "push" else main)
    run_as(monkeypatch, forge, event, main)
    assert "DESIGN.md" in validate_suppressions(root, main)


@pytest.mark.parametrize("event", ["pull_request", "push"])
@pytest.mark.parametrize("forge", ["github", "gitlab"])
def test_a_release_with_no_yes_of_its_own_range_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge: str, event: str
) -> None:
    """The plan of the earlier release holds a yes, which records no answer for this change."""
    root = tmp_path / "repo"
    main, develop = released(root)
    head = merge_into(root, main, landed(root, develop, NO_YES))
    tip(root, "main", head if event == "push" else main)
    run_as(monkeypatch, forge, event, main)
    with pytest.raises(ValueError, match="record their yes"):
        validate_suppressions(root, main)


@pytest.mark.parametrize("row", [NO_YES, YES], ids=["no-yes", "own-yes"])
def test_an_edit_that_the_shipping_base_lacks_needs_its_own_yes_in_a_release(
    tmp_path: Path, row: str
) -> None:
    """A landed yes does not cover a later DESIGN.md edit that only the release branch holds."""
    root = tmp_path / "repo"
    main, develop = released(root)
    landed(root, develop, YES)
    (root / "DESIGN.md").write_text(EDITS["a text line"])
    write_plan(root, "features/late/PLAN.md", row)
    commit(root, "a late edit on the release branch")
    if row == YES:
        assert "DESIGN.md" in validate_suppressions(root, main)
    else:
        with pytest.raises(ValueError, match="record their yes"):
            validate_suppressions(root, main)
