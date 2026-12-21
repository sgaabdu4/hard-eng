"""The release, hotfix and join pull requests pass ship with a merge commit; every other pull request into the default branch stays refused."""

import json
import subprocess
from dataclasses import dataclass, replace
from pathlib import Path

import challenge
import challenge_host
import gitlab_ship
import push_text
import pytest
import ship_actions
import ship_scope
import ship_status
import shipping
from conftest import SOURCE, commit, default_policy, git, record_challenge
from gate_config import JsonValue
from test_challenge_host import ASKER, CODEX, session, token_in
from test_dependency_versions import uv_lock
from test_gate_speed import counted_git
from test_push_check import project
from test_shipping import (
    _PR_URL,
    FakeGitHub,
    Fixture,
    _check,
    _fixture,
    _patch_gh,
    _pull,
    patch_remote_tip,
)


def develop_policy(
    tmp_path: Path, branch: str, big: bool = True, ui_paths: list[str] | None = None
) -> Fixture:
    fixture = _fixture(tmp_path, ui_paths=ui_paths)
    git(fixture.root, "branch", "-M", branch)
    gates = json.loads((fixture.root / "hard-eng.gates.json").read_text())
    gates["shipping"]["base"] = "develop"
    (fixture.root / "hard-eng.gates.json").write_text(json.dumps(gates))
    git(fixture.root, "commit", "-qam", "base is develop")
    if big:
        (fixture.root / "added.txt").write_text("a big change\n")
        git(fixture.root, "add", "added.txt")
        git(fixture.root, "commit", "-qm", "big change")
    return fixture


def develop_with_hooks(
    fixture: Fixture,
    start: str,
    files: dict[str, str] | None = None,
    hooks: bool = True,
) -> None:
    """origin/develop: `start` with Hard Eng's real hooks and these file edits, as a project's develop branch holds them."""
    root = fixture.root
    branch = git(root, "branch", "--show-current")
    git(root, "switch", "-qc", "develop", start)
    if hooks:
        (root / ".hooks").symlink_to(SOURCE / ".hooks")
    for name, text in (files or {}).items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    git(root, "add", "-A")
    git(root, "commit", "-q", "--allow-empty", "-m", "develop moves on")
    git(root, "switch", "-q", branch)
    git(root, "update-ref", "refs/remotes/origin/develop", "develop")


def _route_pull(
    fixture: Fixture,
    head_ref: str,
    base_ref: str,
    commits: int,
    base_sha: str | None = None,
) -> dict[str, object]:
    head = git(fixture.root, "rev-parse", "HEAD")
    repo = {"full_name": "acme/widget", "default_branch": "main"}
    pull = _pull(fixture, commits=commits, rebaseable=commits < 100)
    resolved = base_sha
    if resolved is None:
        found = subprocess.run(
            [
                "git",
                "rev-parse",
                "--verify",
                "--quiet",
                f"refs/remotes/origin/{base_ref}",
            ],
            cwd=fixture.root,
            capture_output=True,
            text=True,
            check=False,
        )
        resolved = found.stdout.strip() or "a" * 40
    pull["head"] = {"ref": head_ref, "sha": head, "repo": repo}
    pull["base"] = {"ref": base_ref, "sha": resolved, "repo": repo}
    return pull


def _ship(
    monkeypatch: pytest.MonkeyPatch,
    fixture: Fixture,
    pull: dict[str, object],
    behind: int = 0,
    plan: Path | None = None,
) -> shipping.Shipment:
    fake = FakeGitHub(pull, [_check(git(fixture.root, "rev-parse", "HEAD"))])
    fake.comparison = {"behind_by": behind}
    _patch_gh(monkeypatch, fake)
    patch_remote_tip(monkeypatch, git(fixture.root, "rev-parse", "HEAD"))
    return shipping.verify(fixture.root, plan, _PR_URL, "ready")


def _origin_refs(fixture: Fixture, tip: str) -> None:
    """origin/develop at the first commit; origin/main at the head, at its parent or on a side commit that the head lacks."""
    first = git(fixture.root, "rev-list", "--max-parents=0", "HEAD")
    tree = git(fixture.root, "rev-parse", "HEAD^{tree}")
    side = git(fixture.root, "commit-tree", tree, "-p", first, "-m", "main tip")
    tips = {"head": "HEAD", "parent": "HEAD~1", "side": side}
    git(fixture.root, "update-ref", "refs/remotes/origin/develop", first)
    git(
        fixture.root,
        "update-ref",
        "refs/remotes/origin/main",
        git(fixture.root, "rev-parse", tips[tip]),
    )


@pytest.mark.parametrize(
    ("head_ref", "base_ref", "behind", "method"),
    [("develop", "main", 0, "merge"), ("chore/join-main-hotfix", "develop", 4, "join")],
    ids=["release", "join"],
)
def test_a_release_or_join_passes_ship_with_a_merge_commit_beyond_the_commit_limit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    head_ref: str,
    base_ref: str,
    behind: int,
    method: str,
) -> None:
    fixture = develop_policy(tmp_path, head_ref)
    _origin_refs(fixture, "head")
    pull = _route_pull(fixture, head_ref, base_ref, 156)
    shipment = _ship(monkeypatch, fixture, pull, behind)
    assert shipment.method == method


def test_a_release_needs_no_screens_but_a_hotfix_does(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "develop", ui_paths=["src/**"])
    screen: list[dict[str, object]] = [
        {"filename": "src/App.ts", "patch": "@@ -1 +1 @@\n-a\n+b"}
    ]
    fake = FakeGitHub(
        _route_pull(fixture, "develop", "main", 3),
        [_check(git(fixture.root, "rev-parse", "HEAD"))],
        screen,
    )
    _patch_gh(monkeypatch, fake)
    assert shipping.verify(fixture.root, None, _PR_URL, "ready").method == "merge"
    (tmp_path / "hotfix").mkdir()
    hotfix = develop_policy(tmp_path / "hotfix", "hotfix/repair", ui_paths=["src/**"])
    pull = _route_pull(hotfix, "hotfix/repair", "main", 3)
    fake = FakeGitHub(pull, [_check(git(hotfix.root, "rev-parse", "HEAD"))], screen)
    _patch_gh(monkeypatch, fake)
    with pytest.raises(shipping.ShippingError, match="UI"):
        shipping.verify(hotfix.root, hotfix.plan, _PR_URL, "ready")


def test_a_task_branch_into_the_base_that_lacks_the_default_tip_is_not_a_join(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "chore/join-main-hotfix")
    _origin_refs(fixture, "side")
    pull = _route_pull(fixture, "chore/join-main-hotfix", "develop", 156)
    with pytest.raises(shipping.ShippingError, match="HE-PR-COMMITS"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)
    small = _route_pull(fixture, "chore/join-main-hotfix", "develop", 1)
    assert _ship(monkeypatch, fixture, small, plan=fixture.plan).method == "rebase"


def test_a_task_branch_with_its_own_commit_that_merged_the_default_branch_is_not_a_join(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "feature/merged-main")
    _origin_refs(fixture, "parent")
    pull = _route_pull(fixture, "feature/merged-main", "develop", 156)
    with pytest.raises(shipping.ShippingError, match="HE-PR-COMMITS"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)
    small = _route_pull(fixture, "feature/merged-main", "develop", 1)
    with pytest.raises(shipping.ShippingError, match="big change needs a plan"):
        _ship(monkeypatch, fixture, small)


def test_a_hotfix_passes_ship_with_a_merge_commit_and_keeps_its_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "hotfix/repair")
    _origin_refs(fixture, "head")
    develop_with_hooks(fixture, "HEAD")
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    pull["rebaseable"] = False
    shipment = _ship(monkeypatch, fixture, pull, plan=fixture.plan)
    assert shipment.method == "merge"


def test_a_big_hotfix_with_no_plan_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "hotfix/repair")
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    with pytest.raises(shipping.ShippingError, match="big change needs a plan"):
        _ship(monkeypatch, fixture, pull)


def hotfix_bump(
    tmp_path: Path,
    earlier: tuple[str, str],
    bump: tuple[str, str],
    fix: bool = True,
    plan: bool = False,
) -> tuple[Fixture, str, str]:
    """develop holds uv 0.28.0; main holds an earlier hotfix that develop lacks, with uv at `earlier` and, with `fix`, a file, with `plan`, its own plan; the hotfix head moves uv to `bump`."""
    fixture = develop_policy(tmp_path, "hotfix/bump", big=False)
    (fixture.root / "uv.lock").write_text(uv_lock("0.28.0"))
    develop = commit(fixture.root, "lock on both branches").strip()
    if fix:
        (fixture.root / "fixed.txt").write_text("an earlier hotfix\n")
    if plan:
        earlier_plan = fixture.root / "features/earlier/PLAN.md"
        earlier_plan.parent.mkdir(parents=True)
        earlier_plan.write_text(fixture.plan.read_text())
    (fixture.root / "uv.lock").write_text(uv_lock(earlier[0], digest=earlier[1]))
    main = commit(fixture.root, "earlier hotfix, not yet on develop").strip()
    (fixture.root / "uv.lock").write_text(uv_lock(bump[0], digest=bump[1]))
    head = commit(fixture.root, "bump").strip()
    develop_with_hooks(fixture, develop)
    git(fixture.root, "update-ref", "refs/remotes/origin/main", main)
    return fixture, main, head


def test_a_hotfix_hash_change_at_the_version_main_holds_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = hotfix_bump(tmp_path, ("0.28.1", "b"), ("0.28.1", "c"), fix=False)
    pull = _route_pull(fixture, "hotfix/bump", "main", 1)
    with pytest.raises(shipping.ShippingError, match="a big change needs a plan"):
        _ship(monkeypatch, fixture, pull)


def test_a_stale_origin_main_does_not_waive_a_hotfix_hash_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, main, _ = hotfix_bump(
        tmp_path, ("0.28.1", "b"), ("0.28.1", "c"), fix=False
    )
    stale = git(fixture.root, "rev-parse", "HEAD~2").strip()
    git(fixture.root, "update-ref", "refs/remotes/origin/main", stale)
    _patch_gh(
        monkeypatch,
        FakeGitHub(_route_pull(fixture, "hotfix/bump", "main", 1, base_sha=main), []),
    )
    policy = shipping.load_policy(fixture.root, required=True)
    assert policy is not None
    pull = shipping._pull(fixture.root, *shipping._pr_url(_PR_URL))
    point = ship_scope.hotfix_point(fixture.root, pull, "develop")
    assert point == main
    with pytest.raises(shipping.ShippingError, match="a big change needs a plan"):
        gitlab_ship._resolve_gitlab_scope(fixture.root, None, pull, policy, True, point)


def hotfix_pull(
    monkeypatch: pytest.MonkeyPatch, fixture: Fixture
) -> tuple[shipping._PullRequest, shipping.ShippingPolicy]:
    _patch_gh(
        monkeypatch, FakeGitHub(_route_pull(fixture, "hotfix/bump", "main", 1), [])
    )
    policy = shipping.load_policy(fixture.root, required=True)
    assert policy is not None
    return shipping._pull(fixture.root, *shipping._pr_url(_PR_URL)), policy


def test_a_hotfix_does_not_take_the_plan_of_an_earlier_hotfix(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = hotfix_bump(
        tmp_path, ("0.28.1", "b"), ("0.28.1", "c"), fix=False, plan=True
    )
    pull, policy = hotfix_pull(monkeypatch, fixture)
    point = ship_scope.hotfix_point(fixture.root, pull, "develop")
    with pytest.raises(shipping.ShippingError, match="a big change needs a plan"):
        ship_scope.plan_scope(fixture.root, None, policy, pull, point, True)


def test_a_merged_version_only_hotfix_is_judged_against_main_before_the_merge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, main, head = hotfix_bump(tmp_path, ("0.28.0", "a"), ("0.28.1", "b"))
    root = fixture.root
    tree = git(root, "rev-parse", "HEAD^{tree}")
    merged = git(root, "commit-tree", tree, "-p", main, "-p", head, "-m", "merge")
    git(root, "update-ref", "refs/remotes/origin/main", merged)
    fetched, policy = hotfix_pull(monkeypatch, fixture)
    pull = replace(fetched, merged=True, merge_commit_sha=merged)
    point = ship_scope.hotfix_point(root, pull, "develop")
    assert point == main
    assert ship_scope.plan_scope(root, None, policy, pull, point, False) == (
        None,
        "Merge",
    )


def test_a_version_only_hotfix_is_judged_against_its_target(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, main, _ = hotfix_bump(tmp_path, ("0.28.0", "a"), ("0.28.1", "b"))
    shipment = _ship(
        monkeypatch, fixture, _route_pull(fixture, "hotfix/bump", "main", 1)
    )
    assert (shipment.plan, shipment.method) == (None, "merge")
    assert ship_scope.review_point(shipment) == main
    ship_actions.pass_review(shipment)
    record = json.loads((fixture.root / ".git/hard-eng/ship/1.json").read_text())
    assert record["result"] == "passed"
    pull = shipping._pull(fixture.root, *shipping._pr_url(_PR_URL))
    policy = shipping.load_policy(fixture.root, required=True)
    assert policy is not None
    point = ship_scope.hotfix_point(fixture.root, pull, "develop")
    assert gitlab_ship._resolve_gitlab_scope(
        fixture.root, None, pull, policy, True, point
    ) == (None, "Merge")


def test_a_hotfix_over_the_commit_limit_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "hotfix/repair")
    pull = _route_pull(fixture, "hotfix/repair", "main", 156)
    with pytest.raises(shipping.ShippingError, match="HE-PR-COMMITS"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


def test_a_task_pull_request_into_the_default_branch_stays_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "feature/shipping")
    pull = _route_pull(fixture, "feature/shipping", "main", 1)
    with pytest.raises(shipping.ShippingError, match="base branch does not match"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


def test_a_rebase_pull_request_still_holds_the_commit_limit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "feature/shipping")
    pull = _route_pull(fixture, "feature/shipping", "develop", 156)
    with pytest.raises(shipping.ShippingError, match="HE-PR-COMMITS"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


def test_the_base_branch_into_a_branch_that_is_not_the_default_stays_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = develop_policy(tmp_path, "develop")
    pull = _route_pull(fixture, "develop", "staging", 1)
    with pytest.raises(shipping.ShippingError, match="base branch does not match"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


@dataclass(frozen=True)
class JoinPull:
    head_sha: str
    head_ref: str = "chore/join-main-hotfix"
    base_ref: str = "develop"
    rebaseable: bool | None = True
    default_branch: str | None = "main"
    merge_commit_sha: str | None = None


def join_graph(tmp_path: Path) -> tuple[Path, str, str, str, str]:
    """A develop tip, the main tip that develop lacks, and a join head that holds both."""
    fixture = develop_policy(tmp_path, "chore/join-main-hotfix")
    root = fixture.root
    develop = git(root, "rev-parse", "HEAD")
    first = git(root, "rev-list", "--max-parents=0", "HEAD")
    tree = git(root, "rev-parse", "HEAD^{tree}")
    main = git(root, "commit-tree", tree, "-p", first, "-m", "main tip")
    join = git(root, "commit-tree", tree, "-p", develop, "-p", main, "-m", "join")
    return root, develop, tree, main, join


def test_a_merged_join_keeps_its_route_when_the_base_already_holds_the_default_tip(
    tmp_path: Path,
) -> None:
    from ship_record import base_before_merge, route

    root, develop, tree, main, join = join_graph(tmp_path)
    merged = git(root, "commit-tree", tree, "-p", develop, "-p", join, "-m", "merge")
    git(root, "update-ref", "refs/remotes/origin/main", main)
    git(root, "update-ref", "refs/remotes/origin/develop", merged)
    pull = JoinPull(join, merge_commit_sha=merged)
    before = base_before_merge(root, join, merged)
    assert before == develop
    assert route(root, pull, "develop") is None
    assert route(root, pull, "develop", before) == "join"

    own = git(root, "commit-tree", tree, "-p", develop, "-m", "own work")
    feature = git(root, "commit-tree", tree, "-p", own, "-p", main, "-m", "main in")
    after = git(root, "commit-tree", tree, "-p", develop, "-p", feature, "-m", "merge")
    git(root, "update-ref", "refs/remotes/origin/develop", after)
    task = JoinPull(feature, head_ref="feature/own-work", merge_commit_sha=after)
    assert route(root, task, "develop", base_before_merge(root, feature, after)) is None
    assert base_before_merge(root, join, after) is None


def test_the_delivered_stage_needs_no_plan_for_a_merged_join_but_asks_for_one_otherwise(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof

    root, develop, tree, main, join = join_graph(tmp_path)
    work = git(root, "commit-tree", tree, "-p", develop, "-m", "own work")
    own = git(root, "commit-tree", tree, "-p", work, "-p", main, "-m", "main in")
    git(root, "update-ref", "refs/remotes/origin/main", main)

    def listed(*_: object) -> list[dict[str, JsonValue]]:
        return [{"filename": "features/x/PLAN.md"}]

    monkeypatch.setattr(ui_proof, "changed_files", listed)
    policy = shipping.load_policy(root)
    assert policy is not None
    policy["ui_paths"] = []
    identity = ("acme", "widget", 7)
    for head, ref, expect in (
        (join, "chore/join-main", False),
        (own, "feature/x", True),
    ):
        merged = git(root, "commit-tree", tree, "-p", develop, "-p", head, "-m", "m")
        git(root, "update-ref", "refs/remotes/origin/develop", merged)
        pull = shipping._PullRequest(
            state="closed",
            draft=False,
            head_ref=ref,
            head_sha=head,
            head_repository="acme/widget",
            base_ref="develop",
            base_repository="acme/widget",
            body="",
            mergeable=None,
            mergeable_state=None,
            merged=True,
            merged_at="2026-11-24T00:00:00Z",
            merge_commit_sha=merged,
            commits=1,
            rebaseable=False,
            default_branch="main",
        )
        args = (root, pull, identity, policy, None, "delivered")
        if expect:
            with pytest.raises(shipping.ShippingError, match="--plan is missing"):
                ship_scope.delivered_files(*args)
        else:
            assert ship_scope.delivered_files(*args) == []


@pytest.mark.parametrize(
    "join",
    [
        "clean",
        "fast forward",
        "findings record",
        "edited merge",
        "inherited plan",
        "own commit",
        "resolved conflict",
    ],
)
def test_a_clean_join_of_the_default_branch_needs_no_review(
    tmp_path: Path, completed_plan: str, join: str
) -> None:
    root = project(tmp_path, base="develop")
    git(root, "switch", "-qc", "develop")
    (root / "develop.txt").write_text("develop work\n")
    develop = commit(root, "develop work").strip()
    git(root, "switch", "-q", "main")
    if join == "fast forward":
        git(root, "merge", "-q", "--ff-only", "develop")
    if join == "resolved conflict":
        (root / "develop.txt").write_text("main work\n")
    (root / "features/hotfix").mkdir(parents=True)
    (root / "features/hotfix/PLAN.md").write_text(completed_plan)
    (root / "app.py").write_text("x = 1\n")
    main = commit(root, "reviewed hotfix").strip()
    for name, tip in (("develop", develop), ("main", main)):
        git(root, "update-ref", f"refs/remotes/origin/{name}", tip)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    git(root, "switch", "-qc", "join/main", develop)
    how = "--ff-only" if join == "fast forward" else "--no-ff"
    merge = ["git", "merge", "-q", how, "main", "-m", "Join main"]
    subprocess.run(
        merge, cwd=root, capture_output=True, check=join != "resolved conflict"
    )
    if join == "resolved conflict":
        (root / "develop.txt").write_text("develop work\nmain work\n" * 21)
        git(root, "add", "develop.txt")
        git(root, "commit", "-q", "--no-edit")
    if join in ("edited merge", "inherited plan"):
        (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
        git(root, "commit", "-qa", "--amend", "--no-edit")
    if join in ("edited merge", "resolved conflict"):
        (root / "features/hotfix/PLAN.md").write_text(
            completed_plan + "\nJoin evidence.\n"
        )
        git(root, "commit", "-qa", "--amend", "--no-edit")
    if join == "own commit":
        (root / "extra.py").write_text("y = 1\n")
        commit(root, "own work")
    head = git(root, "rev-parse", "HEAD").strip()
    policy = default_policy()
    policy["base"] = "develop"
    target = "refs/heads/join/main"
    if join == "findings record":
        found = "app.py:1 leaks a handle\nVERDICT: findings\n"
        record_challenge(root, head, develop, "findings", found)
    if join in ("clean", "fast forward", "findings record", "inherited plan"):
        push_text.enforce_push_challenge(root, head, target, policy, develop)
        assert ship_status.reviewed(root, head) is (join != "inherited plan")
        return
    with pytest.raises(ValueError, match="has no independent review"):
        push_text.enforce_push_challenge(root, head, target, policy, develop)
    assert not ship_status.reviewed(root, head)


@pytest.fixture
def review_join(tmp_path: Path) -> tuple[Path, str]:
    root = project(tmp_path, base="develop")
    (root / "app.py").write_text("value = 1\n")
    (root / "hard-eng.debt.json").write_text('{"version": 1}\n')
    commit(root, "installed project")
    git(root, "switch", "-qc", "develop")
    (root / "develop.txt").write_text("develop work\n")
    develop = commit(root, "develop work")
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "switch", "-q", "main")
    (root / ".hooks/hard-eng.py").write_text("print('updated')\n")
    main = commit(root, "update installed files")
    git(root, "update-ref", "refs/remotes/origin/main", main)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    git(root, "switch", "-qc", "join/main", develop)
    git(root, "merge", "-q", "--no-ff", "--no-edit", main)
    return root, develop


@pytest.fixture
def edited_join(review_join: tuple[Path, str]) -> tuple[Path, str]:
    root, _ = review_join
    (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    git(root, "commit", "-qa", "--amend", "-m", "join with an app edit")
    return root, git(root, "rev-parse", "HEAD")


def test_a_plan_only_join_amend_keeps_the_clean_review(
    edited_join: tuple[Path, str],
    completed_plan: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, old = edited_join
    _, covers = challenge.covered_point(root, None, old)
    challenge.save(
        root, (old, covers), "codex", ("clean", "VERDICT: clean"), closing=[]
    )
    (root / "PLAN.md").write_text(completed_plan)
    git(root, "add", "PLAN.md")
    git(root, "commit", "-q", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")

    assert ship_status.reviewed(root, head)
    capsys.readouterr()
    assert challenge_host.shown(root, head) == 0
    assert f"Carried from the clean review at {old}" in capsys.readouterr().out


@pytest.mark.parametrize("scope_changed", [False, True])
def test_an_equal_tree_join_rewrite_keeps_the_clean_review(
    edited_join: tuple[Path, str], scope_changed: bool
) -> None:
    root, old = edited_join
    _, covers = challenge.covered_point(root, None, old)
    challenge.save(
        root, (old, covers), "codex", ("clean", "VERDICT: clean"), closing=[]
    )
    git(root, "commit", "-q", "--amend", "--no-edit", "--date=2001-01-01T00:00:00Z")
    head = git(root, "rev-parse", "HEAD")
    assert head != old
    assert git(root, "rev-parse", f"{old}^{{tree}}") == git(
        root, "rev-parse", "HEAD^{tree}"
    )
    if scope_changed:
        tip = git(root, "rev-parse", "origin/main")
        tree = git(root, "rev-parse", "origin/main^{tree}")
        moved = git(root, "commit-tree", tree, "-p", tip, "-m", "advance main")
        git(root, "update-ref", "refs/remotes/origin/main", moved)
        assert not ship_status.reviewed(root, head)
    else:
        assert ship_status.reviewed(root, head)


def test_a_join_review_uses_an_explicit_reviewed_base(
    edited_join: tuple[Path, str],
) -> None:
    root, old = edited_join
    _, scope = challenge.covered_point(root, None, old)
    record_challenge(root, old, scope)
    (root / "extra.py").write_text("extra = 1\n")
    git(root, "add", "extra.py")
    git(root, "commit", "-q", "--amend", "--no-edit")
    prompt = prompt_from_join_review(root, old, scope)
    assert "diff --git a/extra.py b/extra.py" in prompt
    assert "diff --git a/app.py b/app.py" not in prompt


def prompt_from_join_review(root: Path, old: str, scope: str | None) -> str:
    head = git(root, "rev-parse", "HEAD")
    start, covers = challenge.covered_point(root, old, head)
    assert (start, covers) == (old, scope)
    return challenge.prompt_for(root, old, head, branch=covers)


def refresh_edited_join(root: Path) -> str:
    git(root, "switch", "-q", "develop")
    (root / "develop.txt").write_text("newly carried develop work\n")
    develop = commit(root, "advance develop")
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "switch", "-q", "join/main")
    git(root, "merge", "-q", "--no-ff", "--no-commit", develop)
    (root / "extra.py").write_text("extra = 1\n")
    return commit(root, "refresh the join and add an edit")


def test_an_open_join_review_keeps_the_previous_round_focus(
    edited_join: tuple[Path, str],
) -> None:
    root, old = edited_join
    _, scope = challenge.covered_point(root, None, old)
    challenge.save(root, (old, scope), "codex", ("clean", "VERDICT: clean"), closing=[])
    head = refresh_edited_join(root)
    start, refreshed_scope = challenge.covered_point(root, None, head)
    assert refreshed_scope != scope
    assert start is not None
    prompt = challenge.prompt_for(root, start, head, branch=refreshed_scope)
    assert "diff --git a/extra.py b/extra.py" in prompt
    assert "diff --git a/app.py b/app.py" not in prompt
    assert "newly carried develop work" not in prompt
    assert "refresh the join and add an edit" in prompt
    assert "join with an app edit" not in prompt


def test_a_join_review_includes_its_own_merge_message(
    edited_join: tuple[Path, str],
) -> None:
    root, head = edited_join
    develop = git(root, "rev-parse", "origin/develop")
    prompt = challenge.prompt_for(root, develop, head)
    assert "join with an app edit" in prompt
    assert "update installed files" not in prompt
    assert "develop work" not in prompt


def test_join_review_lists_both_paths_of_a_rename(
    review_join: tuple[Path, str],
) -> None:
    root, develop = review_join
    git(root, "config", "diff.renames", "true")
    git(root, "mv", "app.py", "moved.py")
    git(root, "commit", "-q", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")
    prompt = challenge.prompt_for(root, develop, head)
    assert "diff --git a/app.py b/app.py" in prompt
    assert "diff --git a/moved.py b/moved.py" in prompt


@pytest.mark.parametrize("via", ["", "host session"])
@pytest.mark.parametrize("refreshed", [False, True])
def test_a_second_join_review_with_findings_prints_the_round_guidance(
    edited_join: tuple[Path, str],
    capsys: pytest.CaptureFixture[str],
    via: str,
    refreshed: bool,
) -> None:
    root, old = edited_join
    _, covers = challenge.covered_point(root, None, old)
    first = ("findings", "app.py:2 handle an empty list\nVERDICT: findings")
    challenge.save(root, (old, covers), "codex", first, via=via, closing=[])
    if refreshed:
        head = refresh_edited_join(root)
    else:
        (root / "extra.py").write_text("extra = 1\n")
        git(root, "add", "extra.py")
        git(root, "commit", "-q", "--amend", "--no-edit")
        head = git(root, "rev-parse", "HEAD")
    _, covers = challenge.covered_point(root, None, head)
    capsys.readouterr()
    second = ("findings", "extra.py:1 use the correct value\nVERDICT: findings")
    challenge.save(root, (head, covers), "codex", second, via=via, closing=[])
    if via:
        assert challenge_host.shown(root, head) == 1
    assert (
        "This change has had 2 review rounds with findings." in capsys.readouterr().out
    )


def test_a_join_that_only_amends_debt_needs_no_review(
    review_join: tuple[Path, str],
) -> None:
    root, develop = review_join
    (root / "hard-eng.debt.json").write_text('{"version": 1, "schedules": []}\n')
    git(root, "commit", "-qa", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")
    assert challenge.checked_review(root, head, point=develop) is None


@pytest.mark.parametrize("base_moved", [False, True])
def test_a_join_review_covers_only_the_hand_edit(
    review_join: tuple[Path, str], base_moved: bool
) -> None:
    root, develop = review_join
    (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    git(root, "commit", "-qa", "--amend", "--no-edit")
    if base_moved:
        git(root, "switch", "-q", "develop")
        (root / "develop.txt").write_text("develop moved\n")
        develop = commit(root, "move the shipping base")
        git(root, "update-ref", "refs/remotes/origin/develop", develop)
        git(root, "switch", "-q", "join/main")
        git(root, "merge", "-q", "--no-ff", "--no-edit", develop)
    head = git(root, "rev-parse", "HEAD")
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(root, head, point=develop)

    prompt = challenge.prompt_for(root, develop, head)
    assert [line for line in prompt.splitlines() if line.startswith("diff --git ")] == [
        "diff --git a/app.py b/app.py"
    ]
    assert "update installed files" not in prompt
    _, covers = challenge.covered_point(root, None, head)
    challenge.save(
        root, (head, covers), "codex", ("clean", "VERDICT: clean"), closing=[]
    )
    assert ship_status.reviewed(root, head)


def test_a_non_join_review_covers_the_whole_branch(
    review_join: tuple[Path, str],
) -> None:
    root, develop = review_join
    (root / "app.py").write_text("value = 2\n")
    head = commit(root, "change the app")
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(root, head, point=develop)

    prompt = challenge.prompt_for(root, develop, head)
    assert "diff --git a/.hooks/hard-eng.py b/.hooks/hard-eng.py" in prompt
    assert "diff --git a/app.py b/app.py" in prompt
    assert "update installed files" in prompt


def request_join_review(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> str:
    with (root / ".git/info/exclude").open("a") as ignored:
        ignored.write(".hard-eng/\n")
    session(monkeypatch, ASKER)
    assert challenge_host.ask(root, None, None) == 1
    return token_in(capsys.readouterr().out)


def test_a_join_review_still_covers_only_its_edits_if_the_default_tip_moves(
    edited_join: tuple[Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, head = edited_join
    develop = git(root, "rev-parse", "origin/develop")
    token = request_join_review(root, monkeypatch, capsys)
    main = git(root, "rev-parse", "origin/main")
    tree = git(root, "rev-parse", "origin/main^{tree}")
    moved = git(root, "commit-tree", tree, "-p", main, "-m", "main moves")
    git(root, "update-ref", "refs/remotes/origin/main", moved)

    session(monkeypatch, CODEX)
    assert challenge_host.task(root, token) == 0
    prompt = capsys.readouterr().out
    assert "diff --git a/app.py b/app.py" in prompt
    assert "diff --git a/.hooks/hard-eng.py b/.hooks/hard-eng.py" not in prompt
    assert "join with an app edit" in prompt
    assert "update installed files" not in prompt
    assert challenge_host.answer(root, token, "VERDICT: clean") == 0
    with pytest.raises(ValueError, match="does not cover the whole branch"):
        challenge.checked_review(root, head, point=develop)


def set_join_tips(root: Path, develop: str, main: str) -> None:
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "update-ref", "refs/remotes/origin/main", main)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")


def test_a_modify_delete_resolution_keeps_its_review(tmp_path: Path) -> None:
    root = project(tmp_path, base="develop")
    app = root / "app.py"
    app.write_text("value = 1\n")
    commit(root, "seed a source file")
    git(root, "switch", "-qc", "develop")
    app.write_text("value = 2\n")
    develop = commit(root, "edit on develop")
    git(root, "switch", "-q", "main")
    app.unlink()
    (root / "hotfix.py").write_text("carried_hotfix = 1\n")
    main = commit(root, "delete on main")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    merge = subprocess.run(
        ["git", "merge", "--no-ff", "--no-edit", main],
        cwd=root,
        capture_output=True,
        check=False,
    )
    assert merge.returncode == 1
    head = commit(root, "resolve by keeping the edit")
    assert git(root, "diff", "--name-only", develop, head) == "hotfix.py"
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(root, head, point=develop)
    prompt = challenge.prompt_for(root, develop, head)
    assert "app.py" in prompt and "value = 2" in prompt
    assert "carried_hotfix" not in prompt


def test_a_refreshed_debt_only_join_keeps_its_review_waiver(tmp_path: Path) -> None:
    root = project(tmp_path, base="develop")
    gates = root / "hard-eng.gates.json"
    policy = json.loads(gates.read_text())
    debt = root / "hard-eng.debt.json"
    debt.write_text('{"count": 1}\n')
    commit(root, "seed debt")
    policy["shipping"]["ci_seconds"] = 500
    git(root, "switch", "-qc", "develop")
    gates.write_text(json.dumps(policy))
    develop = commit(root, "change setting on develop")
    git(root, "switch", "-q", "main")
    gates.write_text(json.dumps(policy))
    main = commit(root, "make the same change on main")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    git(root, "merge", "-q", "--no-ff", "--no-commit", main)
    debt.write_text('{"count": 0}\n')
    git(root, "add", debt.name)
    git(root, "commit", "-qm", "join and shrink debt")
    git(root, "switch", "-q", "develop")
    policy["shipping"]["ci_seconds"] = 600
    gates.write_text(json.dumps(policy))
    develop = commit(root, "change the setting again")
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "switch", "-q", "join/main")
    git(root, "merge", "-q", "--no-ff", "--no-edit", develop)
    head = git(root, "rev-parse", "HEAD")
    assert challenge.checked_review(root, head, point=develop) is None


@pytest.mark.parametrize("edit", ["absorbed", "surviving", "dropped block"])
def test_a_clean_refresh_with_a_disputed_edit_keeps_its_review(
    review_join: tuple[Path, str], edit: str
) -> None:
    root, develop = review_join
    app = root / "app.py"
    git(root, "switch", "-q", "main")
    block = "\n\n" + "other_value = 4\n" * 30 if edit == "dropped block" else ""
    app.write_text("value = 2\n" + block)
    main = commit(root, "change app on main")
    git(root, "switch", "-qc", "join/app", develop)
    git(root, "merge", "-q", "--no-ff", "--no-commit", main)
    app.write_text("value = 3\n")
    commit(root, "edit app while joining main")
    git(root, "switch", "-q", "develop")
    app.write_text("value = 3\n")
    develop = commit(root, "choose the same app value on develop")
    set_join_tips(root, develop, main)
    git(root, "switch", "-q", "join/app")
    git(root, "merge", "-q", "--no-ff", "--no-edit", develop)
    with pytest.raises(subprocess.CalledProcessError) as tip_merge:
        git(root, "merge-tree", "--write-tree", develop, main)
    assert tip_merge.value.returncode == 1
    if edit == "surviving":
        app.write_text("values = [\n" + "    4,\n" * 21 + "]\n")
        git(root, "commit", "-qa", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")
    if edit != "surviving":
        assert git(root, "diff", develop, head, "--", app.name) == ""
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(root, head, point=develop)


@pytest.mark.parametrize("ci_fallback", [False, True])
def test_pre_push_refuses_a_whole_branch_record_for_an_edited_join(
    review_join: tuple[Path, str],
    completed_plan: str,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    ci_fallback: bool,
) -> None:
    root, develop = review_join
    if ci_fallback:
        git(root, "update-ref", "--no-deref", "refs/remotes/origin/HEAD", develop)
        event = tmp_path / "event.json"
        event.write_text(json.dumps({"repository": {"default_branch": "main"}}))
        monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    (root / "PLAN.md").write_text(completed_plan)
    git(root, "add", "app.py", "PLAN.md")
    git(root, "commit", "-q", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")
    main = git(root, "rev-parse", "origin/main")
    git(root, "update-ref", "-d", "refs/remotes/origin/main")
    _, covers = challenge.covered_point(root, None, head)
    assert covers == develop
    record_challenge(root, head, covers)
    git(root, "update-ref", "refs/remotes/origin/main", main)
    policy = default_policy()
    policy["base"] = "develop"
    with pytest.raises(ValueError, match="does not cover the join's edits"):
        push_text.enforce_push_challenge(
            root, head, "refs/heads/join/main", policy, develop
        )


@pytest.mark.parametrize("first_push", [False, True])
def test_pre_push_reviews_a_join_that_restores_a_complete_plan(
    tmp_path: Path, completed_plan: str, first_push: bool
) -> None:
    root = project(tmp_path, base="develop")
    plan = root / "PLAN.md"
    plan.write_text(completed_plan)
    develop = commit(root, "complete a plan")
    git(root, "branch", "develop")
    plan.write_text(completed_plan + "\nNew evidence on main.\n")
    main = commit(root, "update plan evidence")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    git(root, "merge", "-q", "--no-ff", "--no-commit", main)
    plan.write_text(completed_plan)
    (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    head = commit(root, "restore the plan and edit the integration")
    assert git(root, "diff", "--name-only", develop, head) == "app.py"
    policy = default_policy()
    policy["base"] = "develop"
    with pytest.raises(ValueError, match="has no independent review"):
        push_text.enforce_push_challenge(
            root,
            head,
            "refs/heads/join/main",
            policy,
            develop,
            first_push_tip=develop if first_push else None,
        )


@pytest.mark.parametrize("cached", [False, True])
def test_small_complete_push_uses_no_extra_git_starts(
    tmp_path: Path, completed_plan: str, cached: bool
) -> None:
    root = project(tmp_path, base="develop")
    app = root / "app.py"
    app.write_text("value = 1\n")
    point = commit(root, "seed a source file")
    tree = git(root, "rev-parse", "HEAD^{tree}")
    main = git(root, "commit-tree", tree, "-p", point, "-m", "existing main work")
    set_join_tips(root, point, main)
    git(root, "switch", "-qc", "feature")
    app.write_text("value = 2\n")
    (root / "PLAN.md").write_text(completed_plan)
    revision = commit(root, "small change with a Complete plan")
    if cached:
        record_challenge(root, revision, point)
    policy = default_policy()
    policy["base"] = "develop"
    with counted_git() as starts:
        push_text.enforce_push_challenge(
            root, revision, "refs/heads/feature", policy, point
        )
    assert len(starts) <= (1 if cached else 4), starts
