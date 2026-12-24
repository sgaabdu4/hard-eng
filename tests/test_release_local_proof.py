"""A local check of a release head asks for no local plan proof, as `ship` and CI ask for none; every other head still needs it."""

import json
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, default_policy, git
from local_ui_proof import local_ui_proof_problem
from plan_order import order_problem
from plans import default_branch_point
from project_files import keeping
from real_service import record_problems
from test_plan_order import GRANTED, PLAN, PROPOSED, SCREEN, plan, write

PAY = "features/pay/PLAN.md"
PASSED = "Real service: Passed — svc: called create, got 201\n"
PAID = f"# Pay\n\nStatus: Complete\n\n## Verification\n\n{PASSED}"
POLICY = {**default_policy(), "base": "develop", "ui_paths": ["src/**"]}
REASON = "Hard Eng: skipped the local plan proof"


@pytest.fixture
def merged(repository: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A develop checkout after a screen change whose mock picture, captures and Real service record stayed on another machine; origin/develop holds it and origin/main does not."""
    for name in ("GITHUB_ACTIONS", "CI"):
        monkeypatch.delenv(name, raising=False)
    write(repository, "hard-eng.gates.json", json.dumps({"shipping": POLICY}))
    write(repository, ".gitignore", "previews/\n.hard-eng/\n")
    main = commit(repository, "the last release")
    git(repository, "update-ref", "refs/remotes/origin/main", main)
    git(repository, "switch", "-qC", "develop")
    write(repository, PLAN, plan(PROPOSED, GRANTED))
    write(repository, PAY, PAID)
    commit(repository, "the plans")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    head = commit(repository, "the screen")
    git(repository, "update-ref", "refs/remotes/origin/develop", head)
    return repository


def missing(root: Path, base: str | None) -> list[str]:
    """The kinds of local plan proof that the full check asks for."""
    found = []
    with keeping("references", "listings", "records"):
        try:
            order_problem(root, base or default_branch_point(root))
        except ValueError as error:
            assert "is not on this machine" in str(error)
            found.append("picture")
        if any("no record of this run" in item for item in record_problems(root, base)):
            found.append("real service")
        if problem := local_ui_proof_problem(root, base):
            assert "no measured capture" in problem
            found.append("captures")
    return found


ALL = ["picture", "real service", "captures"]


@pytest.mark.parametrize("base", ["main", "origin/main"])
def test_a_release_head_needs_no_local_plan_proof(
    merged: Path, capsys: pytest.CaptureFixture[str], base: str
) -> None:
    git(merged, "branch", "-f", "main", "origin/main")
    assert missing(merged, base) == []
    said = capsys.readouterr().err
    assert said.count(REASON) == 1 and len(said.splitlines()) == 1
    assert f"{git(merged, 'rev-parse', 'HEAD')[:12]} is a release" in said
    assert "origin/develop" in said and "`ship` and CI" in said


def ordinary_work(root: Path) -> str:
    git(root, "switch", "-qc", "feat/more")
    write(root, SCREEN, "export const Page = () => <main>More</main>;\n")
    commit(root, "a screen that no pull request showed")
    return "origin/main"


def release_branch(root: Path) -> str:
    git(root, "switch", "-qc", "release/1", "origin/main")
    git(root, "merge", "-q", "--no-ff", "-m", "release 1", "origin/develop")
    return "origin/main"


def release_notes(root: Path) -> str:
    release_branch(root)
    write(root, "CHANGELOG.md", "1.0\n")
    commit(root, "release 1.0 notes")
    return "origin/main"


def moved_policy(root: Path) -> str:
    git(root, "switch", "-qc", "feat/x")
    moved = {"shipping": {**POLICY, "base": "feat/x"}}
    write(root, "hard-eng.gates.json", json.dumps(moved))
    write(root, SCREEN, "export const Page = () => <main>More</main>;\n")
    head = commit(root, "a screen and another shipping base")
    git(root, "update-ref", "refs/remotes/origin/feat/x", head)
    return "origin/main"


def unmerged_develop(root: Path) -> str:
    git(root, "update-ref", "refs/remotes/origin/develop", "origin/main")
    return "origin/main"


def uncommitted_edit(root: Path) -> str:
    write(root, SCREEN, "export const Page = () => <main>More</main>;\n")
    return "origin/main"


def new_file(root: Path) -> str:
    write(root, "src/New.tsx", "export const New = () => <main>New</main>;\n")
    return "origin/main"


def hotfix(root: Path) -> str:
    git(root, "switch", "-qc", "hotfix/screen")
    return "origin/main"


def no_remote_base(root: Path) -> str:
    git(root, "update-ref", "-d", "refs/remotes/origin/develop")
    return "origin/main"


def commit_as_base(root: Path) -> str:
    return git(root, "rev-parse", "origin/main")


def shipping_base(root: Path) -> str:
    git(root, "update-ref", "refs/remotes/origin/develop", "origin/main")
    return "origin/develop"


@pytest.mark.parametrize(
    "head",
    [
        ordinary_work,
        release_notes,
        moved_policy,
        unmerged_develop,
        uncommitted_edit,
        new_file,
        hotfix,
        no_remote_base,
        commit_as_base,
        shipping_base,
    ],
)
def test_other_heads_still_need_the_local_plan_proof(
    merged: Path, capsys: pytest.CaptureFixture[str], head: Callable[[Path], str]
) -> None:
    assert missing(merged, head(merged)) == ALL
    assert REASON not in capsys.readouterr().err


def test_a_release_branch_with_no_own_work_needs_no_local_plan_proof(
    merged: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = release_branch(merged)
    assert missing(merged, base) == []
    said = capsys.readouterr().err
    assert said.count(REASON) == 1 and len(said.splitlines()) == 1
    assert "has the same files as origin/develop" in said


def test_a_moved_shipping_base_keeps_the_proof_measured_from_develop(
    merged: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    moved_policy(merged)
    assert missing(merged, "origin/develop") == ["captures"]
    assert REASON not in capsys.readouterr().err


def test_another_judged_head_keeps_its_mock_proof(merged: Path) -> None:
    ordinary_work(merged)
    feature = git(merged, "rev-parse", "HEAD")
    git(merged, "switch", "-q", "develop")
    refused = pytest.raises(ValueError, match="is not on this machine")
    with keeping("references", "listings", "records"), refused:
        order_problem(merged, "origin/main", feature)


@pytest.mark.parametrize("head", [None, release_branch])
def test_a_release_head_with_no_base_argument_changes_nothing(
    merged: Path,
    capsys: pytest.CaptureFixture[str],
    head: Callable[[Path], str] | None,
) -> None:
    if head:
        head(merged)
    assert missing(merged, None) == []
    assert REASON not in capsys.readouterr().err


def test_new_work_with_no_base_argument_still_needs_the_proof(merged: Path) -> None:
    ordinary_work(merged)
    assert missing(merged, None) == ["captures"]
