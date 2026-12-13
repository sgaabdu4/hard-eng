"""#1286: pure joins of the default branch into the shipping base keep schedules and handle lines already fixed on the base without weakening HE-DEBT-SHRINK-ONLY."""

import json
import os
import subprocess
from pathlib import Path
from unittest import mock

import debt
import debt_update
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


def update_origin(root: Path, branch: str, ref: str = "HEAD") -> str:
    sha = git(root, "rev-parse", ref)
    git(root, "update-ref", f"refs/remotes/origin/{branch}", sha)
    return sha


def setup_join_repo(
    root: Path,
    develop_todos: int = 10,
    *,
    develop_clear_page: bool = False,
    develop_same_rev: bool = False,
    main_extra_file: bool = False,
    main_waiting_mark: bool = False,
) -> tuple[str, str]:
    """Build main + develop with origin refs; main holds a Hard Eng update and debt record, develop forked earlier."""
    todos(root, 10)
    (root / ".hooks").mkdir(exist_ok=True)
    pins(root, "1.0", "1.0")
    shipping = {**default_policy(), "base": "develop"}
    gates: dict[str, object] = {
        "version": 1,
        "shared": [LINT],
        "packages": [],
        "shipping": shipping,
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    commit(root, "base gates and markers")

    git(root, "switch", "-qc", "develop")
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
        main_gates = {**gates, "shipping": {**default_policy(), "base": "main"}}
        (root / "hard-eng.gates.json").write_text(json.dumps(main_gates))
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


def ci_env(tmp_path: Path, forge: str) -> dict[str, str]:
    if forge == "gitlab":
        return {
            "CI": "true",
            "CI_MERGE_REQUEST_EVENT_TYPE": "merged_result",
            "CI_DEFAULT_BRANCH": "main",
        }
    event = tmp_path / "event.json"
    event.write_text(json.dumps({"repository": {"default_branch": "main"}}))
    return {
        "CI": "true",
        "GITHUB_ACTIONS": "true",
        "GITHUB_EVENT_NAME": "pull_request",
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
    assert ship_record.joins_cleanly(project, head, develop)


def setup_shared_debt_repo(root: Path, scenario: str) -> str:
    """Both develop and main start from a synced debt record, then diverge per scenario."""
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
    if scenario == "both-moved":
        todos(root, 8)
        commit(root, "fix two markers on develop")
        assert debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
        rec = json.loads((root / debt.DEBT_FILE).read_text())
        rec["schedules"] = [{"total": 14, "prs": 2}]
        (root / debt.DEBT_FILE).write_text(json.dumps(rec))
        develop = commit(root, "develop debt prs 2")
        update_origin(root, "develop", develop)
        git(root, "switch", "-q", "main")
        (root / "app/blog/[slug]/page2.py").write_text("value0 = 0  # TODO fix\n")
        commit(root, "fix page marker on main")
        assert debt.record(root, GROUPS, {"./lint"}, {"./lint": ONE_LINT}) == 0
        rec_m = json.loads((root / debt.DEBT_FILE).read_text())
        rec_m["schedules"] = [{"total": 14, "prs": 3}]
        (root / debt.DEBT_FILE).write_text(json.dumps(rec_m))
        update_origin(root, "main", commit(root, "main debt prs 3"))
        return develop

    todos(root, 8)
    commit(root, "develop pr1")
    assert debt.record(root, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    develop = commit(root, "develop counts pr1")
    update_origin(root, "develop", develop)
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


@pytest.mark.parametrize(
    "scenario", ["both-moved", "main-later-update", "main-no-debt"]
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

    lint_out = ONE_LINT if scenario == "both-moved" else TWO_LINT + NEW_LINT
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": lint_out}) == 0
    expected = [(14, 3)] if scenario == "both-moved" else [(14, 1), (1, 0)]
    assert schedules(project) == expected
    git(project, "add", "-A", "--", debt.DEBT_FILE)
    if merged.returncode != 0:
        git(project, "commit", "-q", "--no-edit")
    else:
        git(project, "commit", "-q", "--amend", "--no-edit")
    head = git(project, "rev-parse", "HEAD")
    for full in (False, True):
        debt.require_shrink(project, "origin/develop", full=full)
    assert debt.judge(project, GROUP, LINT, True, lint_out) is False
    assert rule_blocks(project, "origin/develop") == []
    assert ship_record.is_join(project, JoinPull(head), "main")
    assert ship_record.joins_cleanly(project, head, develop)


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize(
    ("same_rev", "extra_file"),
    [(False, False), (False, True), (True, True)],
    ids=["sole-update", "update-with-file", "same-revision"],
)
def test_direct_main_to_develop_pr_passes_with_lines_already_fixed_on_develop(
    project: Path, tmp_path: Path, forge: str, same_rev: bool, extra_file: bool
) -> None:
    develop, main = setup_join_repo(
        project,
        develop_todos=8,
        develop_same_rev=same_rev,
        main_extra_file=extra_file,
    )
    git(project, "symbolic-ref", "-d", "refs/remotes/origin/HEAD")
    synthetic_ci_merge(project, develop, main)
    with mock.patch.dict(os.environ, ci_env(tmp_path, forge), clear=False):
        debt.require_shrink(project, develop, full=True)
        assert debt.judge(project, GROUP, LINT, True, ONE_LINT) is False
        assert rule_blocks(project, develop) == []
        if not same_rev and not extra_file:
            assert debt.judged_update(project, develop)
            assert (
                debt_update.judge_update(
                    project,
                    develop,
                    (GROUPS, GROUPS),
                    ({"./lint"}, {"./lint": ONE_LINT}),
                )
                == 0
            )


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

    (project / debt.DEBT_FILE).write_text(kept)
    (project / "develop.txt").write_text("hand edited merge\n")
    git(project, "add", "develop.txt", debt.DEBT_FILE)
    git(project, "commit", "-q", "--amend", "--no-edit")
    assert not ship_record.joins_cleanly(
        project, git(project, "rev-parse", "HEAD"), develop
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


def test_ordinary_feature_pr_merging_main_still_counts_and_shrinks_debt(
    project: Path,
) -> None:
    setup_join_repo(project, develop_todos=10)
    git(project, "switch", "-qc", "feature/own-work", "origin/develop")
    (project / "feature.py").write_text("value = 1\n")
    commit(project, "own feature commit")
    git(project, "merge", "-q", "--no-ff", "--no-edit", "origin/main")

    with pytest.raises(ValueError, match="at most 12 lines"):
        debt.require_shrink(project, "origin/develop", full=True)
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    assert schedules(project) == [(14, 1)]
    assert debt.judge(project, GROUP, LINT, True, ONE_LINT) is True
    commit(project, "count feature")

    merge_commit(project, "chore/join-main")
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", "chore/join-main")
    update_origin(root=project, branch="develop")
    git(project, "switch", "-qc", "feature/after-join", "origin/develop")
    (project / "after.py").write_text("value = 2\n")
    commit(project, "feature after join")
    with pytest.raises(ValueError, match="at most 12 lines"):
        debt.require_shrink(project, "origin/develop", full=True)
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    assert schedules(project) == [(14, 1)]


def test_join_preserves_foreign_waiting_mark_on_direct_pr(
    project: Path, tmp_path: Path
) -> None:
    develop, main = setup_join_repo(project, develop_todos=8, main_waiting_mark=True)
    synthetic_ci_merge(project, develop, main)
    with mock.patch.dict(os.environ, ci_env(tmp_path, "github"), clear=False):
        debt.require_shrink(project, develop, full=True)
        assert debt_update.judge_update(project, develop, ([], []), (set(), {})) == 0
        tampered = json.loads((project / debt.DEBT_FILE).read_text())
        tampered["schedules"].append({"total": 5, "prs": 0})
        (project / debt.DEBT_FILE).write_text(json.dumps(tampered))
        with pytest.raises(ValueError, match="waits for a PR into main"):
            debt.require_shrink(project, develop, full=True)
