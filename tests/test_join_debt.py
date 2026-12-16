"""#1286: pure joins of the default branch into the shipping base keep schedules and handle lines already fixed on the base without weakening HE-DEBT-SHRINK-ONLY."""

import builtins
import json
import os
import subprocess
from collections import Counter
from pathlib import Path
from unittest import mock

import challenge
import debt
import debt_change
import debt_update
import forge
import pytest
import ship_record
from conftest import commit, default_policy, git
from gate_config import Gate, Group
from test_debt_hop import pins, rule_blocks, todos
from test_debt_schedule import NEW, install, project, schedules, updated
from test_ship_routes import JoinPull

__all__ = ["project"]

LINT: Gate = {"name": "lint", "role": "lint", "command": ["ruff", "check"]}
GROUP: Group = {"path": ".", "checks": [LINT]}
GROUPS: list[Group] = [GROUP]
ONE_LINT = "a.py:1:1: F1 bad\n"
TWO_LINT = ONE_LINT + "b.py:1:1: F2 bad\n"
NEW_LINT = "c.py:1:1: F3 new\n"
TIMER_LINT = "a.py:1:1: next-frame-call-javascript bad\n"


def update_origin(root: Path, branch: str, ref: str = "HEAD") -> str:
    sha = git(root, "rev-parse", ref)
    git(root, "update-ref", f"refs/remotes/origin/{branch}", sha)
    return sha


def write_gates(root: Path, base_branch: str) -> None:
    gates: dict[str, object] = {
        "version": 1,
        "shared": [LINT],
        "packages": [],
        "shipping": {**default_policy(), "base": base_branch},
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))


def setup_join_repo(
    root: Path,
    develop_todos: int = 10,
    *,
    develop_clear_page: bool = False,
    develop_same_rev: bool = False,
    main_extra_file: bool = False,
    main_waiting_mark: bool = False,
    fork_base: str = "develop",
) -> tuple[str, str]:
    """Build main + develop with origin refs; main holds a Hard Eng update and debt record, develop forked earlier."""
    todos(root, 10)
    (root / ".hooks").mkdir(exist_ok=True)
    pins(root, "1.0", "1.0")
    write_gates(root, fork_base)
    commit(root, "base gates and markers")

    git(root, "switch", "-qc", "develop")
    if fork_base != "develop":
        write_gates(root, "develop")
    (root / "develop.txt").write_text("develop work\n")
    if develop_todos:
        todos(root, develop_todos)
    else:
        (root / "src/many.py").write_text("value0 = 0\n")
    if develop_clear_page:
        (root / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    if develop_same_rev:
        install(root, NEW)
        pins(root, "2.0", "1.0")
    develop = commit(root, "develop diverges")
    update_origin(root, "develop", develop)

    git(root, "switch", "-q", "main")
    if main_extra_file:
        write_gates(root, "main")
        (root / "src/extra.py").write_text("extra0 = 0  # TODO fix\n")
        update_origin(root, "main", commit(root, "extra file on main"))
    if main_waiting_mark:
        updated(root, NEW)
        main = commit(root, "Update Hard Eng on main")
    else:
        install(root, NEW)
        pins(root, "2.0", "1.0")
        commit(root, "Update Hard Eng on main")
        assert (
            debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}, update=True)
            == 0
        )
        main = amend_debt(root)
    update_origin(root, "main", main)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    return develop, main


def ci_env(tmp_path: Path, ci_forge: str, *, push: bool = False) -> dict[str, str]:
    if ci_forge == "gitlab":
        if push:
            return {
                "CI": "true",
                "GITLAB_CI": "true",
                "CI_COMMIT_BRANCH": "develop",
                "CI_DEFAULT_BRANCH": "main",
            }
        return {
            "CI": "true",
            "GITLAB_CI": "true",
            "CI_MERGE_REQUEST_IID": "7",
            "CI_MERGE_REQUEST_EVENT_TYPE": "merged_result",
            "CI_DEFAULT_BRANCH": "main",
        }
    event = tmp_path / "event.json"
    event.write_text(json.dumps({"repository": {"default_branch": "main"}}))
    return {
        "CI": "true",
        "GITHUB_ACTIONS": "true",
        "GITHUB_EVENT_NAME": "push" if push else "pull_request",
        "GITHUB_EVENT_PATH": str(event),
    }


def merge_commit(root: Path, branch: str, onto: str = "origin/develop") -> None:
    git(root, "switch", "-qc", branch, onto)
    git(root, "merge", "-q", "--no-ff", "--no-edit", "origin/main")


def amend_debt(root: Path) -> str:
    git(root, "add", "-A", "--", debt.DEBT_FILE)
    git(root, "commit", "-q", "--amend", "--no-edit")
    return git(root, "rev-parse", "HEAD")


def synthetic_ci_merge(root: Path, base: str, head: str) -> None:
    git(root, "switch", "-q", "--detach", base)
    git(root, "merge", "-q", "--no-ff", "--no-edit", head)


@pytest.mark.parametrize("fixed", ["none", "some", "all"])
def test_sync_join_into_base_without_debt_file_keeps_schedules_and_drops_fixed_lines(
    project: Path, fixed: str
) -> None:
    develop_todos = {"none": 10, "some": 8, "all": 0}[fixed]
    develop, _ = setup_join_repo(
        project,
        develop_todos=develop_todos,
        develop_clear_page=fixed == "all",
    )
    merge_commit(project, "chore/join-main")
    lint_out = {"none": TWO_LINT, "some": ONE_LINT, "all": ""}[fixed]
    failed = {"./lint"} if lint_out else set()
    outputs: dict[str, str] = {"./lint": lint_out} if lint_out else {}

    if fixed == "none":
        debt.require_shrink(project, "origin/develop", full=True)
    else:
        assert debt.judge(project, GROUP, LINT, bool(lint_out), lint_out) is True
        assert debt.record(project, GROUPS, failed, outputs) == 0
        if fixed == "all":
            assert not (project / debt.DEBT_FILE).exists()
        else:
            record = debt.load_record(project)
            assert record is not None
            assert (record.schedules, record.lines()) == ([(14, 0)], 11)
        amend_debt(project)
        debt.require_shrink(project, "origin/develop", full=True)

    head = git(project, "rev-parse", "HEAD")
    assert debt.judge(project, GROUP, LINT, bool(lint_out), lint_out) is False
    assert rule_blocks(project, "origin/develop") == []
    assert (
        debt_update.judge_update(
            project, "origin/develop", (GROUPS, GROUPS), (failed, outputs)
        )
        == 0
    )
    assert ship_record.is_join(project, JoinPull(head), "main")
    assert challenge.checked_review(project, head, point=develop) is None


def step_branch_prs(
    root: Path,
    branch: str,
    steps: list[tuple[int, str, str]],
    *,
    bump_prs: bool = False,
) -> str:
    """Land counted PRs on `branch` so each parent record passes its own full check."""
    git(root, "switch", "-q", branch)
    for prs, (count, page, lint_out) in enumerate(steps, 1):
        todos(root, count)
        (root / "app/blog/[slug]/page2.py").write_text(page)
        commit(root, f"{branch} fix to {count}")
        assert debt.record(root, GROUPS, {"./lint"}, {"./lint": lint_out}) == 0
        if bump_prs:
            rec = json.loads((root / debt.DEBT_FILE).read_text())
            rec["schedules"] = [{"total": 14, "prs": prs}]
            (root / debt.DEBT_FILE).write_text(json.dumps(rec))
        commit(root, f"{branch} count")
        debt.require_shrink(root, f"origin/{branch}", full=True)
        update_origin(root, branch)
    return git(root, "rev-parse", "HEAD")


def setup_independent_updates(
    root: Path, same_total: bool, *, develop_fixes: int = 0
) -> str:
    """Neither branch has debt at the fork; both independently adopt an update with unique findings."""
    todos(root, 10)
    (root / ".hooks").mkdir(exist_ok=True)
    pins(root, "1.0", "1.0")
    write_gates(root, "main")
    commit(root, "shared fork without debt")
    git(root, "switch", "-qc", "develop")
    write_gates(root, "develop")
    (root / "src/dev_only.py").write_text("dev0 = 0  # TODO dev\n")
    update_origin(root, "develop", commit(root, "develop file before update"))
    install(root, NEW)
    pins(root, "2.0", "1.0")
    commit(root, "develop adopts update")
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}, update=True) == 0
    develop = amend_debt(root)
    update_origin(root, "develop", develop)
    if develop_fixes:
        todos(root, 10 - develop_fixes)
        commit(root, "develop fixes shared findings before join")
        assert debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
        develop = amend_debt(root)
        debt.require_shrink(root, "origin/develop", full=True)
        update_origin(root, "develop", develop)
    git(root, "switch", "-q", "main")
    extra = "main0 = 0  # TODO m0\n"
    if not same_total:
        extra += "main1 = 1  # TODO m1\n"
    (root / "src/main_only.py").write_text(extra)
    update_origin(root, "main", commit(root, "main file before update"))
    install(root, NEW)
    pins(root, "2.0", "1.0")
    commit(root, "main adopts update")
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}, update=True) == 0
    update_origin(root, "main", amend_debt(root))
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    return develop


def clear_main_debt_and_stage_update(root: Path, message: str) -> None:
    commit(root, message)
    assert debt.record(root, GROUPS, set(), {}) == 0
    assert not (root / debt.DEBT_FILE).exists()
    update_origin(root, "main", commit(root, "main clears debt"))
    install(root, "c" * 40)
    pins(root, "3.0", "1.0")


def setup_main_reset_then_update(root: Path) -> str:
    """Both branches start with shared debt; main pays off all debt and starts a fresh update while develop keeps the old schedule and also adopts the update."""
    setup_join_repo(root, develop_todos=10)
    merge_commit(root, "sync-init")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "sync-init")
    update_origin(root, "develop")
    install(root, "c" * 40)
    pins(root, "3.0", "1.0")
    commit(root, "develop later update")
    assert (
        debt.record(
            root, GROUPS, {"./lint"}, {"./lint": TWO_LINT + NEW_LINT}, update=True
        )
        == 0
    )
    develop = amend_debt(root)
    update_origin(root, "develop", develop)
    git(root, "switch", "-q", "main")
    (root / "src/many.py").write_text("value0 = 0\n")
    (root / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    clear_main_debt_and_stage_update(root, "main fixes all old findings")
    (root / debt.DEBT_FILE).write_text(
        debt.Record({"./lint": Counter({"m.py:N:N: FN fresh": 1})}, {}, [(1, 0)]).text()
    )
    assert schedules(root) == [(1, 0)]
    update_origin(root, "main", commit(root, "main fresh update after reset"))
    return develop


def setup_main_reset_equal_total(root: Path) -> str:
    """Both branches share a 1-line schedule; main clears debt and later adopts one different finding with the same starting total."""
    init_clean_fork(root, "main", "clean base")
    install(root, NEW)
    pins(root, "2.0", "1.0")
    commit(root, "shared update with one finding")
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": ONE_LINT}, update=True) == 0
    shared = amend_debt(root)
    git(root, "branch", "-f", "develop", shared)
    update_origin(root, "develop", shared)
    update_origin(root, "main", shared)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    git(root, "switch", "-q", "develop")
    write_gates(root, "develop")
    (root / "develop.txt").write_text("develop work\n")
    develop = update_origin(root, "develop", commit(root, "develop keeps old schedule"))

    git(root, "switch", "-q", "main")
    (root / "fixed.py").write_text("fixed = 1\n")
    clear_main_debt_and_stage_update(root, "main fixes its only finding")
    commit(root, "main fresh update with equal total")
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": NEW_LINT}, update=True) == 0
    assert schedules(root) == [(1, 0)]
    update_origin(root, "main", amend_debt(root))
    return develop


def setup_shared_debt_repo(root: Path, scenario: str) -> str:
    """Build divergent develop + main parent records that each pass their own checks."""
    if scenario == "main-reset-equal-total":
        return setup_main_reset_equal_total(root)
    if scenario == "main-reset-then-update":
        return setup_main_reset_then_update(root)
    if scenario in ("independent-diff", "independent-same", "independent-shrunk"):
        return setup_independent_updates(
            root,
            same_total=scenario != "independent-diff",
            develop_fixes=2 if scenario == "independent-shrunk" else 0,
        )
    if scenario == "main-no-debt":
        setup_join_repo(root, develop_todos=10)
        git(root, "switch", "-q", "develop")
        assert debt.record(root, [], set(), {}) == 0
        recorded = json.loads((root / debt.DEBT_FILE).read_text())
        recorded["schedules"] = [{"total": 12, "prs": 2}]
        (root / debt.DEBT_FILE).write_text(json.dumps(recorded))
        develop = commit(root, "develop holds debt")
        update_origin(root, "develop", develop)
        git(root, "switch", "-q", "main")
        (root / debt.DEBT_FILE).unlink()
        (root / "hotfix.py").write_text("hotfix = 1\n")
        update_origin(root, "main", commit(root, "main hotfix without debt"))
        return develop

    setup_join_repo(root, develop_todos=10)
    merge_commit(root, "sync-init")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "sync-init")
    update_origin(root, "develop")
    page_two = "value0 = 0  # TODO fix\nvalue1 = 1  # TODO fix\n"
    if scenario == "both-moved":
        develop = step_branch_prs(
            root, "develop", [(8, page_two, TWO_LINT), (7, page_two, TWO_LINT)]
        )
        page_one = "value0 = 0  # TODO fix\n"
        step_branch_prs(
            root,
            "main",
            [
                (9, page_one, TWO_LINT),
                (8, page_one, ONE_LINT),
                (7, page_one, ONE_LINT),
            ],
            bump_prs=True,
        )
        return develop

    develop = step_branch_prs(root, "develop", [(8, page_two, TWO_LINT)])
    git(root, "switch", "-q", "main")
    install(root, "c" * 40)
    pins(root, "3.0", "1.0")
    commit(root, "main later update")
    assert (
        debt.record(
            root, GROUPS, {"./lint"}, {"./lint": TWO_LINT + NEW_LINT}, update=True
        )
        == 0
    )
    update_origin(root, "main", amend_debt(root))
    return develop


def finish_join_merge(root: Path, conflicted_merge: bool) -> str:
    git(root, "add", "-A", "--", debt.DEBT_FILE)
    if conflicted_merge:
        git(root, "commit", "-q", "--no-edit")
    else:
        git(root, "commit", "-q", "--amend", "--no-edit")
    return git(root, "rev-parse", "HEAD")


def assert_second_independent_sync(project: Path) -> None:
    git(project, "switch", "-q", "main")
    for count in (8, 6):
        todos(project, count)
        commit(project, f"main shrinks shared todos to {count}")
        assert debt.record(project, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
        update_origin(project, "main", amend_debt(project))
    assert schedules(project) == [(15, 2)]
    git(project, "switch", "-qc", "chore/join-main-2", "origin/develop")
    merged2 = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"],
        cwd=project,
        capture_output=True,
        check=False,
    )
    git(project, "checkout", "origin/main", "--", "src/many.py")
    git(project, "add", "src/many.py")
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    assert schedules(project) == [(15, 2), (1, 1)]
    head2 = finish_join_merge(project, merged2.returncode != 0)
    debt.require_shrink(project, "origin/develop", full=True)
    update_origin(project, "develop", head2)
    git(project, "switch", "-qc", "feature/after-second-sync", "origin/develop")
    (project / "next2.py").write_text("value = 2\n")
    commit(project, "next feature after second sync")
    with pytest.raises(ValueError, match="at most 10 lines"):
        debt.require_shrink(project, "origin/develop", full=True)


@pytest.mark.parametrize(
    "scenario",
    [
        "both-moved",
        "main-later-update",
        "main-no-debt",
        "independent-diff",
        "independent-same",
        "independent-shrunk",
        "main-reset-then-update",
        "main-reset-equal-total",
    ],
)
def test_sync_join_into_base_with_existing_debt_file_combines_without_counting_a_pr(
    project: Path, scenario: str
) -> None:
    develop = setup_shared_debt_repo(project, scenario)
    git(project, "switch", "-qc", "chore/join-main", "origin/develop")
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"],
        cwd=project,
        capture_output=True,
        text=True,
        check=False,
    )
    if scenario == "main-no-debt":
        assert merged.returncode == 0
        debt.require_shrink(project, "origin/develop", full=True)
        assert debt.record(project, [], set(), {}) == 0
        assert schedules(project) == [(12, 2)]
        return

    lint_out = {
        "both-moved": ONE_LINT,
        "main-later-update": TWO_LINT + NEW_LINT,
        "independent-diff": TWO_LINT,
        "independent-same": TWO_LINT,
        "independent-shrunk": TWO_LINT,
        "main-reset-then-update": NEW_LINT + "m.py:1:1: F9 fresh\n",
        "main-reset-equal-total": NEW_LINT,
    }[scenario]
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": lint_out}) == 0
    expected = {
        "both-moved": [(14, 3)],
        "main-later-update": [(14, 1), (1, 0)],
        "independent-diff": [(16, 0), (1, 0)],
        "independent-same": [(15, 0), (1, 0)],
        "independent-shrunk": [(15, 1), (1, 0)],
        "main-reset-then-update": [(1, 0), (1, 0)],
        "main-reset-equal-total": [(1, 0)],
    }[scenario]
    assert schedules(project) == expected
    if scenario.startswith("independent-"):
        text = (project / debt.DEBT_FILE).read_text()
        assert "src/dev_only.py" in text and "src/main_only.py" in text
    if scenario == "main-reset-then-update":
        text = (project / debt.DEBT_FILE).read_text()
        assert "m.py:N:N: FN fresh" in text and "c.py:N:N: FN new" in text
    if scenario == "main-reset-equal-total":
        assert "c.py:N:N: FN new" in (project / debt.DEBT_FILE).read_text()
    head = finish_join_merge(project, merged.returncode != 0)
    for full in (False, True):
        debt.require_shrink(project, "origin/develop", full=full)
    assert debt.judge(project, GROUP, LINT, True, lint_out) is False
    assert rule_blocks(project, "origin/develop") == []
    assert ship_record.is_join(project, JoinPull(head), "main")
    if merged.returncode:
        with pytest.raises(ValueError, match="has no independent review"):
            challenge.checked_review(project, head, point=develop)
    else:
        assert challenge.checked_review(project, head, point=develop) is None

    if scenario in ("independent-same", "independent-shrunk"):
        cap = 12 if scenario == "independent-shrunk" else 13
        update_origin(project, "develop", head)
        git(project, "switch", "-qc", "feature/after-independent", "origin/develop")
        (project / "next_feature.py").write_text("value = 1\n")
        commit(project, "next feature without shrinking")
        with pytest.raises(ValueError, match=f"at most {cap} lines"):
            debt.require_shrink(project, "origin/develop", full=True)

    if scenario == "independent-shrunk":
        assert_second_independent_sync(project)

    if scenario == "both-moved":
        rolled = json.loads((project / debt.DEBT_FILE).read_text())
        rolled["schedules"] = [{"total": 14, "prs": 2}]
        (project / debt.DEBT_FILE).write_text(json.dumps(rolled))
        with pytest.raises(ValueError, match="keeps the joined schedules"):
            debt.require_shrink(project, "origin/develop", full=True)


@pytest.mark.parametrize("ci_forge", ["github", "gitlab"])
@pytest.mark.parametrize(
    ("same_rev", "extra_file"),
    [(False, False), (False, True), (True, True)],
    ids=["sole-update", "update-with-file", "same-revision"],
)
def test_direct_main_to_develop_pr_passes_with_lines_already_fixed_on_develop(
    project: Path, tmp_path: Path, ci_forge: str, same_rev: bool, extra_file: bool
) -> None:
    develop, main = setup_join_repo(
        project,
        develop_todos=8,
        develop_same_rev=same_rev,
        main_extra_file=extra_file,
    )
    fork = git(project, "merge-base", develop, main)
    git(project, "symbolic-ref", "-d", "refs/remotes/origin/HEAD")
    with mock.patch.dict(os.environ, {"CI_DEFAULT_BRANCH": "main"}, clear=False):
        assert forge.release_branch(project) == ""
    synthetic_ci_merge(project, develop, main)
    pr_base = fork if ci_forge == "gitlab" else develop
    for push in (False, True):
        base = develop if push else pr_base
        with mock.patch.dict(
            os.environ, ci_env(tmp_path, ci_forge, push=push), clear=False
        ):
            debt.require_shrink(project, base, full=True)
            assert debt.judge(project, GROUP, LINT, True, ONE_LINT) is False
            assert rule_blocks(project, base) == []
            if not same_rev and not extra_file:
                if push or ci_forge == "github":
                    assert debt_change.judged_update(project, base)
                assert (
                    debt_update.judge_update(
                        project,
                        base,
                        (GROUPS, GROUPS),
                        ({"./lint"}, {"./lint": ONE_LINT}),
                    )
                    == 0
                )
    if ci_forge == "github" and not same_rev and not extra_file:
        assert_clean_merged_debt_push(project, tmp_path)


def assert_clean_merged_debt_push(root: Path, tmp_path: Path) -> None:
    """When two passing parent trees edit non-overlapping sections of hard-eng.debt.json, both PR CI and landed push CI pass on git's clean 3-way merge."""
    five_lint = (
        "a.py:1:1: F1 bad\n"
        "b.py:1:1: F2 bad\n"
        "c.py:1:1: F3 bad\n"
        "d.py:1:1: F4 bad\n"
        "e.py:1:1: F5 bad\n"
    )
    four_lint = five_lint.split("\n", 1)[1]
    extra_lint = "f.py:1:1: F6 new\n"

    git(root, "switch", "-q", "main")
    todos(root, 8)
    (root / "package.json").write_text('{"dependencies": {"pkg": "1.0.0"}}\n')
    update_origin(root, "main", commit(root, "add requirements and align todos"))
    merge_commit(root, "sync-reqs")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "sync-reqs")
    update_origin(root, "develop")

    git(root, "switch", "-q", "main")
    install(root, "c" * 40)
    pins(root, "2.5", "1.0")
    commit(root, "baseline five lint findings")
    assert (
        debt.record(root, GROUPS, {"./lint"}, {"./lint": five_lint}, update=True) == 0
    )
    update_origin(root, "main", amend_debt(root))
    merge_commit(root, "sync-base")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "sync-base")
    prev_develop = update_origin(root, "develop")

    git(root, "switch", "-q", "main")
    prev_main = git(root, "rev-parse", "HEAD")
    install(root, "d" * 40)
    pins(root, "3.0", "1.0")
    commit(root, "main update detects extra lint debt")
    assert (
        debt.record(
            root, GROUPS, {"./lint"}, {"./lint": five_lint + extra_lint}, update=True
        )
        == 0
    )
    main = amend_debt(root)
    debt.require_shrink(root, prev_main, full=True)
    assert rule_blocks(root, prev_main) == []
    update_origin(root, "main", main)

    git(root, "switch", "-q", "develop")
    (root / "package.json").write_text('{"dependencies": {"pkg": "2.0.0"}}\n')
    commit(root, "develop dependency bump fixes a.py")
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": four_lint}) == 0
    develop = amend_debt(root)
    debt.require_shrink(root, prev_develop, full=True)
    assert rule_blocks(root, prev_develop) == []
    update_origin(root, "develop", develop)

    synthetic_ci_merge(root, develop, main)
    assert git(root, "show", f"HEAD:{debt.DEBT_FILE}") != git(
        root, "show", f"{main}:{debt.DEBT_FILE}"
    )
    for push in (False, True):
        with mock.patch.dict(
            os.environ, ci_env(tmp_path, "github", push=push), clear=False
        ):
            debt.require_shrink(root, develop, full=True)
            assert debt.judge(root, GROUP, LINT, True, four_lint + extra_lint) is False
            assert rule_blocks(root, develop) == []


def test_join_still_refuses_new_findings_and_debt_growth_and_code_edits(
    project: Path, tmp_path: Path
) -> None:
    develop, main = setup_join_repo(project, develop_todos=8)
    merge_commit(project, "chore/join-main")
    (project / "src/conflict.py").write_text("bad = 1  # TODO conflict\n")
    assert (
        debt.record(project, GROUPS, {"./lint"}, {"./lint": ONE_LINT + NEW_LINT}) == 0
    )
    record = debt.load_record(project)
    assert record is not None
    assert "c.py:N:N: FN new" not in record.gates.get("./lint", {})
    assert debt.judge(project, GROUP, LINT, True, ONE_LINT + NEW_LINT) is True
    assert "src/conflict.py:1 holds a TODO marker" in "\n".join(
        rule_blocks(project, "origin/develop")
    )
    (project / "src/conflict.py").unlink()

    kept = (project / debt.DEBT_FILE).read_text()
    grown = json.loads(kept)
    grown["gates"]["./lint"]["c.py:N:N: FN new"] = 1
    (project / debt.DEBT_FILE).write_text(json.dumps(grown))
    with pytest.raises(ValueError, match="grew for ./lint"):
        debt.require_shrink(project, "origin/develop", full=True)

    tampered = json.loads(kept)
    tampered["schedules"] = [{"total": 20, "prs": 0}]
    (project / debt.DEBT_FILE).write_text(json.dumps(tampered))
    with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY"):
        debt.require_shrink(project, "origin/develop", full=True)

    faked = json.loads(kept)
    faked["pending"] = "develop"
    (project / debt.DEBT_FILE).write_text(json.dumps(faked))
    with pytest.raises(ValueError, match="only a Hard Eng update marks"):
        debt.require_shrink(project, "origin/develop", full=True)
    with pytest.raises(ValueError, match="only a Hard Eng update marks"):
        debt_update.judge_update(
            project,
            "origin/develop",
            (GROUPS, GROUPS),
            ({"./lint"}, {"./lint": ONE_LINT}),
        )

    (project / debt.DEBT_FILE).write_text(kept)
    (project / "src/hand_edit.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    git(project, "add", "src/hand_edit.py", debt.DEBT_FILE)
    git(project, "commit", "-q", "--amend", "--no-edit")
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(
            project, git(project, "rev-parse", "HEAD"), point=develop
        )

    synthetic_ci_merge(project, develop, main)
    with mock.patch.dict(os.environ, ci_env(tmp_path, "github"), clear=False):
        assert debt.judge(project, GROUP, LINT, True, ONE_LINT + NEW_LINT) is True
        with pytest.raises(ValueError, match="lacks 1"):
            debt_update.judge_update(
                project,
                develop,
                (GROUPS, GROUPS),
                ({"./lint"}, {"./lint": ONE_LINT + NEW_LINT}),
            )
        with pytest.raises(ValueError, match="can never record"):
            debt_update.judge_update(
                project,
                develop,
                (GROUPS, GROUPS),
                ({"./lint"}, {"./lint": ONE_LINT + TIMER_LINT}),
            )
        (project / "src/off.py").write_text("import os  # no" + "qa: F401\n")
        with pytest.raises(
            ValueError, match=r"rule HE-NO-SWITCH-OFF.*can never record"
        ):
            debt_update.judge_update(
                project,
                develop,
                (GROUPS, GROUPS),
                ({"./lint"}, {"./lint": ONE_LINT}),
            )
        (project / "src/off.py").unlink()


def assert_feature_counts(root: Path) -> None:
    with pytest.raises(ValueError, match="at most 12 lines"):
        debt.require_shrink(root, "origin/develop", full=True)
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    assert schedules(root) == [(14, 1)]


def test_ordinary_feature_pr_merging_main_still_counts_and_shrinks_debt(
    project: Path,
) -> None:
    setup_join_repo(project, develop_todos=10, develop_same_rev=True)
    git(project, "switch", "-qc", "hotfix/local", "origin/main")
    todos(project, 9)
    assert debt.judge(project, GROUP, LINT, True, ONE_LINT) is True
    assert "recorded rule lines are fixed" in "\n".join(
        rule_blocks(project, "origin/develop")
    )
    git(project, "checkout", "--", "src/many.py")

    git(project, "switch", "-qc", "feature/own-work", "origin/develop")
    (project / "feature.py").write_text("value = 1\n")
    commit(project, "own feature commit")
    git(project, "merge", "-q", "--no-ff", "--no-edit", "origin/main")
    assert_feature_counts(project)
    assert debt.judge(project, GROUP, LINT, True, ONE_LINT) is True
    commit(project, "count feature")

    merge_commit(project, "chore/join-main")
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", "chore/join-main")
    update_origin(root=project, branch="develop")
    git(project, "switch", "-qc", "feature/after-join", "origin/develop")
    (project / "after.py").write_text("value = 2\n")
    commit(project, "feature after join")
    assert_feature_counts(project)


def test_join_preserves_foreign_waiting_mark_on_direct_pr(
    project: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    develop, _ = setup_join_repo(
        project, develop_todos=8, main_waiting_mark=True, fork_base="main"
    )
    fork = git(project, "merge-base", develop, "main")
    git(project, "switch", "-qc", "hotfix/earlier", fork)
    install(project, "9" * 40)
    (project / debt.DEBT_FILE).write_text(debt.Record({}, {}, [(2, 0)]).text())
    commit(project, "earlier hotfix with debt")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--no-ff", "-X", "ours", "--no-edit", "hotfix/earlier")
    updated(project, "c" * 40)
    main = update_origin(project, "main", commit(project, "later waiting mark on main"))

    for ci_forge in ("github", "gitlab"):
        synthetic_ci_merge(project, develop, main)
        base = fork if ci_forge == "gitlab" else develop
        with mock.patch.dict(os.environ, ci_env(tmp_path, ci_forge), clear=False):
            debt.require_shrink(project, base, full=True)
            assert debt_update.judge_update(project, base, ([], []), (set(), {})) == 0
            tampered = json.loads((project / debt.DEBT_FILE).read_text())
            tampered["schedules"].append({"total": 5, "prs": 0})
            (project / debt.DEBT_FILE).write_text(json.dumps(tampered))
            with pytest.raises(ValueError, match="waits for a PR into main"):
                debt.require_shrink(project, base, full=True)
            git(project, "checkout", "--", debt.DEBT_FILE)

    merge_commit(project, "chore/delete-mark")
    (project / debt.DEBT_FILE).unlink()
    amend_debt(project)
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt.require_shrink(project, "origin/develop", full=True)
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt_update.judge_update(project, "origin/develop", ([], []), (set(), {}))
    assert (
        challenge.checked_review(
            project, git(project, "rev-parse", "HEAD"), point=develop
        )
        is None
    )

    git(project, "switch", "-qc", "develop-marked", develop)
    (project / debt.DEBT_FILE).write_text(
        git(project, "show", f"{main}:{debt.DEBT_FILE}")
    )
    base_marked = commit(project, "develop holds foreign mark")
    current = debt.load_record(project)
    assert current is not None
    monkeypatch.setattr(
        debt_change, "received_record", mock.Mock(side_effect=AssertionError)
    )
    monkeypatch.setattr(
        debt_change, "join_source", mock.Mock(side_effect=AssertionError)
    )
    assert debt_change.kept_mark(project, base_marked, current) == []


def test_landed_push_distinguishes_direct_join_retries_from_feature_merges(
    project: Path, tmp_path: Path
) -> None:
    develop, main = setup_join_repo(project, develop_todos=8)
    synthetic_ci_merge(project, develop, main)
    landed_join = git(project, "rev-parse", "HEAD")

    git(project, "switch", "-q", "main")
    (project / "hotfix2.py").write_text("hotfix = 2\n")
    update_origin(project, "main", commit(project, "main moves ahead after join"))
    git(project, "switch", "-q", "--detach", landed_join)
    with (
        mock.patch.dict(os.environ, ci_env(tmp_path, "github", push=True), clear=False),
        mock.patch.object(
            builtins, "__import__", wraps=builtins.__import__
        ) as imported,
    ):
        debt.require_shrink(project, develop, full=True)
        assert debt.judge(project, GROUP, LINT, True, ONE_LINT) is False
        assert rule_blocks(project, develop) == []
    assert "challenge_tree" not in {call.args[0] for call in imported.call_args_list}

    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", landed_join)
    develop_synced = update_origin(project, "develop")

    git(project, "switch", "-qc", "feature/with-main", develop_synced)
    (project / "feature.py").write_text("feature = 1\n")
    commit(project, "own feature commit")
    git(project, "merge", "-q", "--no-ff", "--no-edit", "origin/main")
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": ONE_LINT}) == 0
    feature_head = commit(project, "count feature after merging main")

    git(project, "switch", "-q", "develop")
    (project / "develop2.txt").write_text("other develop commit\n")
    develop2 = update_origin(project, "develop", commit(project, "develop advances"))
    synthetic_ci_merge(project, develop2, feature_head)
    landed_feature = git(project, "rev-parse", "HEAD")

    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--no-ff", "--no-edit", landed_feature)
    update_origin(project, "main")

    git(project, "switch", "-q", "--detach", landed_feature)
    with mock.patch.dict(
        os.environ, ci_env(tmp_path, "github", push=True), clear=False
    ):
        assert debt_change.join_source(project, develop2) is None
        assert not debt_change.direct_join(project, develop2)
        debt.require_shrink(project, develop2, full=True)


def merge_discarding_foreign_mark(
    root: Path, branch: str, onto: str, *, keep_base_debt: bool
) -> None:
    git(root, "switch", "-qc", branch, onto)
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"],
        cwd=root,
        capture_output=True,
        check=False,
    )
    if keep_base_debt:
        git(root, "checkout", "origin/develop", "--", debt.DEBT_FILE)
        git(root, "add", debt.DEBT_FILE)
    else:
        git(root, "rm", "-qf", "--", debt.DEBT_FILE)
    git(root, "checkout", "origin/develop", "--", "hard-eng.gates.json")
    git(root, "add", "hard-eng.gates.json")
    git(
        root,
        "commit",
        "-q",
        *([] if merged.returncode != 0 else ["--amend"]),
        "--no-edit",
    )
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt.require_shrink(root, "origin/develop", full=True)


def test_sync_cannot_replace_foreign_mark_with_base_debt_and_debt_free_skips_probes(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    setup_join_repo(project, develop_todos=10)
    merge_commit(project, "sync-debt")
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", "sync-debt")
    update_origin(project, "develop")

    git(project, "switch", "-q", "main")
    write_gates(project, "main")
    update_origin(project, "main", commit(project, "main policy"))
    updated(project, "c" * 40)
    mark = debt.load_record(project)
    assert mark is not None and mark.pending == "main"
    update_origin(project, "main", commit(project, "main foreign waiting mark"))

    merge_discarding_foreign_mark(
        project, "chore/drop-foreign-mark", "origin/develop", keep_base_debt=True
    )
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt_update.judge_update(
            project,
            "origin/develop",
            (GROUPS, GROUPS),
            ({"./lint"}, {"./lint": TWO_LINT}),
        )

    git(project, "switch", "-qc", "debt-free-base", "origin/develop")
    prev_dev = git(project, "rev-parse", "HEAD")
    (project / "src/many.py").write_text("value0 = 0\n")
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    commit(project, "develop fixes all debt findings")
    assert debt.record(project, GROUPS, set(), {}) == 0
    assert not (project / debt.DEBT_FILE).exists()
    debt.require_shrink(project, prev_dev, full=True)
    assert rule_blocks(project, prev_dev) == []
    update_origin(project, "develop", commit(project, "develop clears debt"))
    install(project, "c" * 40)
    clean_base = commit(project, "develop installs same release cleanly")
    debt.require_shrink(project, "origin/develop", full=True)
    assert rule_blocks(project, "origin/develop") == []
    update_origin(project, "develop", clean_base)
    merge_discarding_foreign_mark(
        project, "chore/drop-same-rev-mark", clean_base, keep_base_debt=False
    )
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt.require_shrink(project, None, full=True)

    git(project, "switch", "-qc", "feature/debt-free", clean_base)
    (project / "ok.py").write_text("ok = 1\n")
    commit(project, "ordinary debt-free feature")
    monkeypatch.setattr(
        debt_change, "merged_record", mock.Mock(side_effect=AssertionError)
    )
    monkeypatch.setattr(
        debt_change, "join_source", mock.Mock(side_effect=AssertionError)
    )
    debt.require_shrink(project, clean_base, full=True)


def init_clean_fork(root: Path, base_branch: str, message: str = "clean fork") -> str:
    todos(root, 0)
    (root / "src/many.py").write_text("value0 = 0\n")
    (root / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    (root / ".hooks").mkdir(exist_ok=True)
    pins(root, "1.0", "1.0")
    write_gates(root, base_branch)
    return commit(root, message)


def test_gitlab_merged_result_uses_target_parent_for_waiting_marks_and_rules(
    project: Path, tmp_path: Path
) -> None:
    fork = init_clean_fork(project, "develop", "shared fork")
    git(project, "branch", "-f", "develop", fork)

    git(project, "switch", "-q", "develop")
    install(project, NEW)
    pins(project, "2.0", "1.0")
    (project / debt.DEBT_FILE).write_text(debt.Record({}, {}, [], "develop").text())
    develop_mark = update_origin(
        project, "develop", commit(project, "develop empty waiting mark")
    )

    git(project, "switch", "-q", "main")
    (project / "hotfix.py").write_text("hotfix = 1\n")
    main = update_origin(project, "main", commit(project, "main hotfix"))
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    synthetic_ci_merge(project, develop_mark, main)
    with (
        mock.patch.dict(os.environ, ci_env(tmp_path, "gitlab"), clear=False),
        pytest.raises(ValueError, match="marked hard-eng.debt.json as waiting"),
    ):
        debt.require_shrink(project, fork, full=True)

    git(project, "switch", "-q", "develop")
    (project / debt.DEBT_FILE).unlink()
    (project / "src/dev_after_fork.py").write_text("dev = 1  # TODO dev\n")
    update_origin(project, "develop", commit(project, "develop file after fork"))
    install(project, "c" * 40)
    pins(project, "3.0", "1.0")
    commit(project, "develop update records post-fork rule")
    assert debt.record(project, [], set(), {}, update=True) == 0
    assert "src/dev_after_fork.py" in (project / debt.DEBT_FILE).read_text()
    develop_recorded = update_origin(project, "develop", amend_debt(project))

    synthetic_ci_merge(project, develop_recorded, main)
    with mock.patch.dict(os.environ, ci_env(tmp_path, "gitlab"), clear=False):
        debt.require_shrink(project, fork, full=True)
        assert rule_blocks(project, fork) == []
