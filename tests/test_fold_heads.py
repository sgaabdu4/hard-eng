from collections.abc import Callable
from pathlib import Path

import local_ui_proof
import plan_parent
import pytest
from conftest import commit, git
from plan_hotfix import hotfix_problem
from plan_order import order_problem
from test_plan_hotfix import (
    FIXED,
    FOLLOW,
    HOTFIX,
    QUOTE,
    follow_up,
    hotfix,
    hotfix_branch,
)
from test_plan_order import (
    ASKED,
    FIX,
    PLAN,
    PROPOSED,
    SCREEN,
    TEST,
    fix_plan,
    plan,
    screen_project,
    write,
)
from test_row_rule_invariants import ROW as TICKED

STEP = "features/effort/step/PLAN.md"
ODD = 'src/odd"name.py'
CAPTURE = "features/login-fix/after.png"
UNCHANGED = "N/A — unchanged: ![Before](b.png) ![After](a.png) — `/` at rest"
OTHER = "features/other/PLAN.md"
GROWN = "".join(f"x = {number}\n" for number in range(400))
type Changes = dict[str, str | None]


def fix_branch(root: Path, text: str | None = None) -> str:
    base = git(root, "rev-parse", "HEAD")
    write(root, PLAN, fix_plan() if text is None else text)
    commit(root, "plan first")
    write(root, TEST, "def test_tax():\n    assert True\n")
    commit(root, "test")
    write(root, FIX, "TOTAL = 1\n")
    commit(root, "fix")
    return base


def rowless_branch(root: Path) -> str:
    return fix_branch(root, fix_plan(""))


def grown_branch(root: Path) -> str:
    return hotfix_branch(root, 400)


def odd_name_branch(root: Path) -> str:
    base = hotfix_branch(root)
    write(root, ODD, GROWN[: len(GROWN) // 3])
    commit(root, "odd name")
    return base


def captured_branch(root: Path) -> str:
    base = hotfix_branch(root)
    write(root, CAPTURE, "capture")
    commit(root, "capture")
    return base


def unchanged_branch(root: Path) -> str:
    base = screen_project(root)
    hidden = "N/A — fixture commands have no visual interface."
    write(root, PLAN, plan().replace(hidden, UNCHANGED))
    commit(root, "plan first")
    write(root, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(root, "screen")
    return base


def followed_branch(root: Path) -> str:
    hotfix_branch(root)
    point = git(root, "rev-parse", "HEAD")
    write(root, FIXED, "x = 'more'\n")
    commit(root, "more")
    return point


def step_plan(parent: str) -> str:
    return plan().replace("Status: Ready", f"Status: Ready{parent}", 1)


def step_branch(root: Path) -> str:
    screen_project(root)
    write(root, PLAN, plan(PROPOSED, ASKED))
    base = commit(root, "parent plan")
    write(root, STEP, step_plan(f"\nParent: {PLAN}"))
    commit(root, "step plan")
    write(root, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(root, "screen")
    return base


CASES: dict[str, tuple[Callable[[Path], str], Changes]] = {
    "a row is removed": (fix_branch, {PLAN: fix_plan("")}),
    "a plan is added": (fix_branch, {OTHER: fix_plan("")}),
    "a plan is removed": (rowless_branch, {PLAN: None}),
    "the Hotfix line is removed": (
        grown_branch,
        {HOTFIX: hotfix().replace(f"{QUOTE}\n", "")},
    ),
    "code outside the steps": (hotfix_branch, {"src/audit.py": "full = True\n"}),
    "the hotfix grows over its cap": (hotfix_branch, {FIXED: GROWN}),
    "a file that Git quotes grows": (odd_name_branch, {ODD: GROWN}),
    "the follow-up is complete": (followed_branch, {FOLLOW: follow_up("Complete")}),
    "the step loses its parent": (step_branch, {STEP: step_plan("")}),
}


def apply(root: Path, changes: Changes) -> None:
    for name, text in changes.items():
        if text is None:
            (root / name).unlink()
        else:
            write(root, name, text)


def verdict(root: Path, point: str, head: str) -> list[str]:
    found = []
    for rule in plan_parent.history_jobs(root, point, head):
        try:
            rule()
            found.append("")
        except ValueError as error:
            found.append(str(error))
    return found


@pytest.mark.parametrize("where", ["in an unnamed commit", "uncommitted"])
@pytest.mark.parametrize("case", CASES)
def test_a_check_of_a_head_reads_nothing_from_the_checkout(
    repository: Path, case: str, where: str
) -> None:
    build, changes = CASES[case]
    point = build(repository)
    old = git(repository, "rev-parse", "HEAD")
    before = verdict(repository, point, old)
    git(repository, "switch", "-qc", "judged")
    apply(repository, changes)
    judged = commit(repository, "judged")
    reference = verdict(repository, point, judged)
    git(repository, "switch", "-q", "-")
    assert reference != before
    if where == "uncommitted":
        apply(repository, changes)
        assert verdict(repository, point, old) == before
    else:
        assert verdict(repository, point, judged) == reference


@pytest.mark.parametrize(
    "build",
    [unchanged_branch, step_branch, hotfix_branch, followed_branch, captured_branch],
)
def test_a_check_of_a_head_needs_no_plan_file_in_the_checkout(
    repository: Path, build: Callable[[Path], str]
) -> None:
    point = build(repository)
    head = git(repository, "rev-parse", "HEAD")
    before = verdict(repository, point, head)
    for name in git(repository, "ls-files", "*PLAN.md").split():
        (repository / name).unlink()
    assert verdict(repository, point, head) == before


def test_the_screen_rule_asks_the_format_gate_about_the_head_it_judges(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    head = commit(repository, "screen")
    asked: list[str | None] = []
    real = local_ui_proof.format_only_names

    def spy(
        root: Path, point: str, names: list[str], judged: str | None = None
    ) -> frozenset[str]:
        asked.append(judged)
        return real(root, point, names, judged)

    monkeypatch.setattr(local_ui_proof, "format_only_names", spy)
    with pytest.raises(ValueError, match="mock first"):
        order_problem(repository, base, head)
    assert asked == [head]


def test_a_ticked_row_reads_the_files_of_the_head_it_judges(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for name in ("GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    point = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan(TICKED))
    commit(repository, "plan first")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    commit(repository, "test")
    git(repository, "switch", "-qc", "side", point)
    write(repository, "docs/side.md", "x\n")
    commit(repository, "side")
    git(repository, "switch", "-q", "-")
    old = git(repository, "rev-parse", "HEAD")
    git(repository, "switch", "-qc", "judged")
    git(repository, "merge", "-q", "--no-ff", "--no-commit", "side")
    write(repository, FIX, "TOTAL = 1\n")
    judged = commit(repository, "merge side")
    git(repository, "switch", "-q", "-")
    assert git(repository, "rev-parse", "HEAD") == old
    assert verdict(repository, point, judged) == ["", ""]


def crlf_hotfix_plans(root: Path) -> str:
    """The base commit, with a Hotfix plan and its follow-up written with CRLF line ends and not committed."""
    write(root, FIXED, "x = 0\n")
    base = commit(root, "app")
    write(root, HOTFIX, hotfix().replace("\n", "\r\n"))
    write(root, FOLLOW, follow_up().replace("\n", "\r\n"))
    return base


def test_a_crlf_hotfix_plan_reads_the_same_at_a_named_commit(repository: Path) -> None:
    base = crlf_hotfix_plans(repository)
    write(repository, FIXED, "x = 1\n")
    head = commit(repository, "hotfix")
    hotfix_problem(repository, base, "HEAD")
    hotfix_problem(repository, base, head)
