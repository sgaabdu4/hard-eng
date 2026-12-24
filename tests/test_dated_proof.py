"""A plan whose one open row is a real-service run with a due date passes at a push and in its PR, and nowhere else."""

import json
import os
from pathlib import Path
from unittest.mock import Mock

import ci_usage
import local_ui_proof
import plans
import push_text
import pytest
import ship_scope
from conftest import commit, git, plan_document
from shipping import ShippingError, ShippingPolicy, load_policy

CALLS = "records backend: one create and update on the test project"
NO_SERVICE = "Real service: N/A — the fixture command calls no outside service."
PLACES = ("push", "pull request", "merge request")
TODAY = "2027-01-15"
DAY_BEFORE = "2027-01-14"


def dated(due: str = TODAY, *, row: str = "") -> str:
    """A finished plan with the run still open; `due` is the text after the calls."""
    line = row or f"Real service: Required — {CALLS}, due {due}"
    plan = plan_document()
    assert NO_SERVICE in plan
    before, found, after = plan.rpartition("Result: Passed")
    assert found
    plan = before + "Result: Pending" + after
    return (
        plan.replace(NO_SERVICE, line).replace("Status: Complete", "Status: Ready")
        + "Delivery target: Merge\n"
    )


def work(root: Path, plan: str, name: str = "PLAN.md") -> str:
    """A branch off `develop` that changes code and holds the plan; the commit it left."""
    root.mkdir(exist_ok=True)
    git(root, "init", "-q", "-b", "develop")
    git(root, "config", "user.email", "test@example.invalid")
    git(root, "config", "user.name", "Dated Test")
    policy: dict[str, object] = {
        "base": "develop",
        "checks": ["build"],
        "ui_paths": ["src/*.tsx"],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "packages": [], "shared": [], "shipping": policy})
    )
    (root / "a.py").write_text("one = 1\n")
    base = commit(root, "base")
    git(root, "switch", "-qc", "task")
    (root / "a.py").write_text("one = 2\n")
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(plan)
    commit(root, "work")
    return base


def stand(place: str, monkeypatch: pytest.MonkeyPatch) -> None:
    """Set what a run at this place sees in its environment."""
    monkeypatch.setattr("gate_cache.today", lambda: TODAY)
    for name in (
        "CI",
        "GITHUB_ACTIONS",
        "GITHUB_EVENT_NAME",
        "GITHUB_BASE_REF",
        "GITLAB_CI",
        "CI_MERGE_REQUEST_IID",
        "CI_MERGE_REQUEST_EVENT_TYPE",
        "HARD_ENG_PUSH_REF",
        "HARD_ENG_PUSH_REMOTE_REF",
    ):
        monkeypatch.delenv(name, raising=False)
    github = {"CI": "true", "GITHUB_ACTIONS": "true"}
    request = github | {"GITHUB_EVENT_NAME": "pull_request"}
    values = {
        "push": {
            "HARD_ENG_PUSH_REF": "refs/heads/task",
            "HARD_ENG_PUSH_REMOTE_REF": "refs/heads/task",
        },
        "pull request": request | {"GITHUB_BASE_REF": "develop"},
        "merge request": {
            "CI": "true",
            "GITLAB_CI": "true",
            "CI_MERGE_REQUEST_IID": "7",
            "CI_MERGE_REQUEST_TARGET_BRANCH_NAME": "develop",
        },
        "merge train": {
            "CI": "true",
            "GITLAB_CI": "true",
            "CI_MERGE_REQUEST_IID": "7",
            "CI_MERGE_REQUEST_TARGET_BRANCH_NAME": "develop",
            "CI_MERGE_REQUEST_EVENT_TYPE": "merge_train",
        },
        "local": dict[str, str](),
        "release or hotfix": request | {"GITHUB_BASE_REF": "main"},
        "push to the base": github
        | {"GITHUB_EVENT_NAME": "push", "GITHUB_REF_NAME": "develop"},
        "merge queue": github | {"GITHUB_EVENT_NAME": "merge_group"},
        "push setting in CI": github
        | {
            "GITHUB_EVENT_NAME": "push",
            "HARD_ENG_PUSH_REF": "refs/heads/task",
            "HARD_ENG_PUSH_REMOTE_REF": "refs/heads/task",
        },
    }[place]
    for name, value in values.items():
        monkeypatch.setenv(name, value)


@pytest.mark.parametrize("place", PLACES)
@pytest.mark.parametrize("due", [TODAY, "2027-02-01"])
def test_a_dated_run_as_the_only_open_row_passes_at_a_push_and_in_a_pr(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str, due: str
) -> None:
    base = work(tmp_path, dated(due))
    stand(place, monkeypatch)
    assert plans.validate_plans(tmp_path, base) == "Complete"
    assert plans.validate_plans(tmp_path, base, "Complete") == "Complete"


NO_DATE = "its open Real service row needs `, due YYYY-MM-DD` at the end"
REFUSED = "plan is Ready; this check requires Complete"


@pytest.mark.parametrize(
    ("plan", "reason"),
    [
        (dated(row=f"Real service: Required — {CALLS}"), NO_DATE),
        (dated("next week"), NO_DATE),
        (dated("2027-02-30"), NO_DATE),
        (dated("20270201"), NO_DATE),
        (dated("2027-W05-1"), NO_DATE),
        (dated("2027-02-01."), NO_DATE),
        (dated("2027-02-01, or later"), NO_DATE),
        (dated(DAY_BEFORE), f"its Real service run was due {DAY_BEFORE}"),
        (
            dated().replace("- [x]", "- [ ]"),
            "complete plan has unchecked requirements",
        ),
        (
            dated().replace(
                "E2E: Passed", "E2E: Required — the fixture journey.\nWas: Passed"
            ),
            "complete plan E2E is still Required",
        ),
        (
            dated().replace("Blockers: None", "Blockers: no staging access"),
            "unresolved Blockers",
        ),
        (
            dated().replace(
                "N/A — fixture plan has no product test", "`tests/test_a.py::test_gone`"
            ),
            "tests/test_a.py::test_gone",
        ),
        (
            dated().replace("Delivery target: Merge\n", ""),
            "Delivery target",
        ),
        (dated(row=f"Real service: Required — a run, due {TODAY}"), "name of the"),
    ],
    ids=[
        "no-date",
        "words",
        "no-such-day",
        "no-dashes",
        "a-week-date",
        "a-full-stop",
        "more-words",
        "past",
        "open-box",
        "open-e2e",
        "blocker",
        "missing-test",
        "no-target",
        "no-service-name",
    ],
)
@pytest.mark.parametrize("place", PLACES)
def test_any_other_open_row_or_date_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str, plan: str, reason: str
) -> None:
    base = work(tmp_path, plan)
    stand(place, monkeypatch)
    with pytest.raises(ValueError, match="PLAN.md: ") as refused:
        plans.validate_plans(tmp_path, base)
    assert reason in str(refused.value)


@pytest.mark.parametrize(
    "place",
    [
        "local",
        "release or hotfix",
        "push to the base",
        "merge queue",
        "merge train",
        "push setting in CI",
    ],
)
def test_the_dated_plan_is_refused_at_every_other_place(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str
) -> None:
    base = work(tmp_path, dated())
    stand(place, monkeypatch)
    for stage in (None, "Complete"):
        with pytest.raises(ValueError, match=REFUSED) as refused:
            plans.validate_plans(tmp_path, base, stage)
        assert "due" not in str(refused.value)


def test_a_dated_plan_of_other_work_covers_no_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work(tmp_path, dated())
    base = git(tmp_path, "rev-parse", "HEAD")
    git(tmp_path, "branch", "-f", "develop")
    (tmp_path / "a.py").write_text("".join(f"n{n} = {n}\n" for n in range(400)))
    commit(tmp_path, "other work")
    stand("push", monkeypatch)
    with pytest.raises(ValueError, match=REFUSED):
        plans.validate_plans(tmp_path, base)


def test_a_dated_step_lets_its_open_parent_ride_along(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """As a Complete step does; an unrelated Ready plan beside it is refused."""
    parent = dated(row="Real service: N/A — the steps hold the runs.").replace(
        "- [x]", "- [ ]"
    )
    step = dated().replace("Status: Ready", "Status: Ready\nParent: features/a/PLAN.md")
    base = work(tmp_path, step, "features/a/one/PLAN.md")
    (tmp_path / "features/a/PLAN.md").write_text(parent)
    commit(tmp_path, "parent")
    stand("push", monkeypatch)
    assert plans.validate_plans(tmp_path, base) == "Complete"
    (tmp_path / "features/b").mkdir()
    (tmp_path / "features/b/PLAN.md").write_text(parent)
    commit(tmp_path, "unrelated")
    with pytest.raises(ValueError, match=f"features/b/PLAN.md: {REFUSED}"):
        plans.validate_plans(tmp_path, base)


@pytest.mark.parametrize(
    ("shipping_base", "remote", "passes"),
    [
        ("develop", "refs/heads/task", True),
        ("develop", "refs/heads/other-name", True),
        ("develop", "refs/heads/develop", False),
        ("develop", "refs/tags/v1", False),
        ("develop", "", False),
        ("develop", None, False),
        ("main", "refs/heads/task", True),
        ("main", "refs/heads/main", False),
    ],
)
def test_a_local_push_reads_where_the_commit_goes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    shipping_base: str,
    remote: str | None,
    passes: bool,
) -> None:
    base = work(tmp_path, dated())
    gates = tmp_path / "hard-eng.gates.json"
    gates.write_text(gates.read_text().replace('"develop"', f'"{shipping_base}"'))
    git(tmp_path, "branch", "-f", "main", base)
    (tmp_path / "a.py").write_text("one = 3\n")
    commit(tmp_path, "name the shipping base")
    stand("push", monkeypatch)
    monkeypatch.delenv("HARD_ENG_PUSH_REMOTE_REF")
    if remote is not None:
        monkeypatch.setenv("HARD_ENG_PUSH_REMOTE_REF", remote)
    if passes:
        assert plans.validate_plans(tmp_path, base) == "Complete"
        return
    with pytest.raises(ValueError, match=REFUSED):
        plans.validate_plans(tmp_path, base)


@pytest.mark.parametrize("target", ["task", "other-name"])
def test_the_checks_of_a_push_know_the_remote_ref(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, target: str
) -> None:
    import ship_actions
    from test_push_check import project, push_input, stub_snapshot

    root = project(tmp_path)
    parent = git(root, "rev-parse", "HEAD").strip()
    (root / "change.txt").write_text("change")
    revision = commit(root, "change")
    monkeypatch.setenv("HARD_ENG_PUSH_REMOTE_REF", "refs/heads/of-the-caller")
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, f"refs/heads/task {revision} refs/heads/{target} {parent}")
    assert ship_actions.pre_push(root) == 0
    seen = hard_eng.call_args.args[2]["HARD_ENG_PUSH_REMOTE_REF"]
    assert seen == f"refs/heads/{target}"


@pytest.mark.parametrize("place", PLACES)
@pytest.mark.parametrize("step", ["Draft", "Ready", "Complete"])
def test_a_dated_plan_with_steps_never_passes_by_its_date(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str, step: str
) -> None:
    """The change holds the parent and a Draft step, or the parent and code beside a step that the base holds."""
    stepped = plan_document().replace(
        "Status: Complete", f"Status: {step}\nParent: features/a/PLAN.md"
    )
    if step != "Complete":
        stepped = stepped.replace("- [x]", "- [ ]")
    base = work(tmp_path, dated(), "features/a/PLAN.md")
    path = tmp_path / "features/a/one/PLAN.md"
    path.parent.mkdir()
    path.write_text(stepped + "Delivery target: Merge\n")
    held = commit(tmp_path, "the step")
    if step != "Draft":
        git(tmp_path, "branch", "-f", "develop", held)
        base = held
        parent = tmp_path / "features/a/PLAN.md"
        parent.write_text(parent.read_text() + "\nThe last box is ticked.\n")
        (tmp_path / "a.py").write_text("one = 3\n")
        commit(tmp_path, "the parent and code")
    stand(place, monkeypatch)
    with pytest.raises(ValueError, match=f"features/a/PLAN.md: {REFUSED}") as refused:
        plans.validate_plans(tmp_path, base)
    assert "due" not in str(refused.value)


@pytest.mark.parametrize(
    ("plan", "judged"),
    [
        (dated(), True),
        (dated(DAY_BEFORE), True),
        (dated(row=f"Real service: Required — {CALLS}"), False),
    ],
    ids=["dated", "past", "no-date"],
)
def test_the_push_review_and_the_look_proof_read_a_dated_plan(
    tmp_path: Path, plan: str, judged: bool
) -> None:
    base = work(tmp_path, plan)
    span = (base, "HEAD")
    status = git(tmp_path, "diff", "--name-status", "-z", base, "HEAD").split("\0")
    assert push_text._complete_push_plan(tmp_path, span, status, ()) is judged
    active = local_ui_proof._active_plan_texts(tmp_path, base, {"PLAN.md", "a.py"})
    assert active == ({"PLAN.md": plan} if judged else {})


def small(_root: Path, _hotfix: str | None = None) -> tuple[bool, str]:
    return True, "few lines"


def small_policy(root: Path, monkeypatch: pytest.MonkeyPatch) -> ShippingPolicy:
    """The shipping policy, in a branch that ship reads as a small change."""
    monkeypatch.setattr(ship_scope, "ship_size", small)
    policy = load_policy(root)
    assert policy is not None
    return policy


@pytest.mark.parametrize("due", [TODAY, DAY_BEFORE])
@pytest.mark.parametrize("infer", [True, False])
@pytest.mark.parametrize("named", [True, False])
def test_ship_refuses_a_branch_with_a_dated_run_still_open(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, due: str, infer: bool, named: bool
) -> None:
    base = work(tmp_path, dated(due), "features/open/PLAN.md")
    done = tmp_path / "features/done/PLAN.md"
    done.parent.mkdir()
    done.write_text(plan_document() + "Delivery target: Merge\n")
    commit(tmp_path, "a finished plan beside it")
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", base)
    policy = small_policy(tmp_path, monkeypatch)
    pull = Mock(head_ref="task", merged=False)
    with pytest.raises(ShippingError) as refused:
        ship_scope.resolve_scope(
            tmp_path, done if named else None, policy, lambda: pull, infer
        )
    assert str(refused.value) == (
        "features/open/PLAN.md: the Real service run is still open. Do the run, write "
        "Passed and set the plan to Complete, then run ship again (HE-REAL-SERVICE-RUN)"
    )


def test_ship_on_gitlab_refuses_a_branch_with_a_dated_run_still_open(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gitlab_ship import _resolve_gitlab_scope

    base = work(tmp_path, dated())
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", base)
    policy = small_policy(tmp_path, monkeypatch)
    pull = Mock(head_ref="task", merged=False)
    with pytest.raises(ShippingError, match="PLAN.md: the Real service run is still"):
        _resolve_gitlab_scope(tmp_path, None, pull, policy, True, None)


@pytest.mark.parametrize("squash", [False, True], ids=["merge-commit", "squash"])
@pytest.mark.parametrize(
    "state",
    ["open", "passed-later", "parent", "unknown-base", "no-base", "unknown-passed"],
)
def test_ship_delivered_reads_the_plans_of_the_merged_request(
    tmp_path: Path, state: str, squash: bool
) -> None:
    """The checkout and the fetched base stand at the merge, so the branch point shows no plan."""
    base = work(tmp_path, dated(), "features/open/PLAN.md")
    if state == "parent":
        step = tmp_path / "features/open/one/PLAN.md"
        step.parent.mkdir()
        step.write_text(
            plan_document().replace(
                "Status: Complete", "Status: Complete\nParent: features/open/PLAN.md"
            )
        )
        commit(tmp_path, "a finished step")
    head = git(tmp_path, "rev-parse", "HEAD")
    git(tmp_path, "switch", "-q", "develop")
    if squash:
        git(tmp_path, "merge", "-q", "--squash", "task")
        commit(tmp_path, "squashed")
    else:
        git(tmp_path, "merge", "-q", "--no-ff", "-m", "merged", "task")
    if state in {"passed-later", "unknown-passed"}:
        (tmp_path / "features/open/PLAN.md").write_text(plan_document())
        commit(tmp_path, "the run passed")
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", "HEAD")
    lost = "0" * 40 if state != "no-base" else None
    known = state in {"open", "passed-later", "parent"}
    pull = Mock(
        merged=True,
        base_ref="develop",
        base_sha=base if known else lost,
        head_sha=head,
    )
    assert ship_scope.branch_plans(tmp_path) == []
    refusal = (
        "features/open/PLAN.md: the Real service run is still open on develop. Do the "
        "run, write Passed and set the plan to Complete, merge that plan change into "
        "develop through a PR, then run ship again for this PR (HE-REAL-SERVICE-RUN)"
    )
    found = ship_scope.deferred_problem(tmp_path, None, pull)
    if state in {"unknown-base", "no-base"}:
        assert found is not None
        assert found.startswith(
            "features/open/PLAN.md: the Real service run is still open on develop, and "
            "this clone lacks a commit of this request"
        )
        assert head in found
        return
    assert found == (refusal if state == "open" else None)


def test_no_earlier_pass_covers_a_dated_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """The push run after a merge reuses the PR's pass, and a release PR reuses that push run; neither may carry an open run."""
    base = work(tmp_path, dated())
    stand("push to the base", monkeypatch)
    monkeypatch.setenv("GITHUB_REF", "refs/heads/develop")

    def covered(*_: object) -> str:
        return "covered"

    monkeypatch.setattr(ci_usage, "_covering_head", covered)
    assert ci_usage.reused_pull_request(tmp_path, base) is None
    assert capsys.readouterr().out == (
        "Running the checks again; no earlier pass covers PLAN.md, whose Real service "
        "run is still open.\n"
    )
    (tmp_path / "PLAN.md").write_text(plan_document() + "Delivery target: Merge\n")
    commit(tmp_path, "the run passed")
    assert ci_usage.reused_pull_request(tmp_path, base) == "covered"


def test_the_guide_names_the_form_that_the_check_reads() -> None:
    from conftest import SOURCE
    from plan_runs import due_date

    guide = (SOURCE / ".agents/skills/he/references/plan-checks.md").read_text()
    form = "Real service: Required — <service>: <the calls that will run>, due <YYYY-MM-DD>"
    assert f"`{form}`" in guide
    assert due_date(form.replace("<YYYY-MM-DD>", TODAY)) == TODAY


@pytest.mark.parametrize(
    "folder", ["r\u00e9sum\u00e9", "\u65e5\u672c", 'a "quoted" name']
)
def test_an_open_run_counts_in_a_plan_with_any_letter_in_its_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, folder: str
) -> None:
    """Git quotes such a name in a plain listing, so the name then matches no plan."""
    name = f"features/{folder}/PLAN.md"
    base = work(tmp_path, dated(), name)
    head = git(tmp_path, "rev-parse", "HEAD")
    assert ci_usage._open_run(tmp_path, base)
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", base)
    assert ship_scope.branch_plans(tmp_path) == [tmp_path / name]
    policy = small_policy(tmp_path, monkeypatch)
    pull = Mock(head_ref="task", merged=False)
    with pytest.raises(ShippingError, match="the Real service run is still open"):
        ship_scope.resolve_scope(tmp_path, None, policy, lambda: pull, True)
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", head)
    for base_sha in (base, None):
        merged = Mock(merged=True, base_ref="develop", base_sha=base_sha, head_sha=head)
        found = ship_scope.deferred_problem(tmp_path, None, merged)
        assert found is not None
        assert found.startswith(f"{name}: the Real service run is still open")


def test_a_file_name_that_is_not_utf_8_does_not_stop_the_search_for_plans(
    tmp_path: Path,
) -> None:
    from plan_runs import changed_plan_names

    base = work(tmp_path, dated(), "features/open/PLAN.md")
    held = git(tmp_path, "rev-parse", "HEAD:features/open/PLAN.md")
    entry = f"100644,{held}," + os.fsdecode(b"caf\xe9.txt")
    git(tmp_path, "update-index", "--add", "--cacheinfo", entry)
    git(
        tmp_path,
        "commit",
        "-qm",
        "an odd name, which not each system can write to disk",
    )
    assert changed_plan_names(tmp_path, "ACMR", base, "HEAD") == [
        "features/open/PLAN.md"
    ]


@pytest.mark.parametrize("named", [True, False])
def test_ship_delivered_passes_after_a_squash_when_the_run_passed_later(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, named: bool
) -> None:
    """The task branch still holds the open plan, because a squash merge leaves its commits outside the base."""
    base = work(tmp_path, dated(), "features/open/PLAN.md")
    done = tmp_path / "features/done/PLAN.md"
    done.parent.mkdir()
    done.write_text(plan_document() + "Delivery target: Merge\n")
    head = commit(tmp_path, "a finished plan beside it")
    git(tmp_path, "switch", "-q", "develop")
    git(tmp_path, "merge", "-q", "--squash", "task")
    commit(tmp_path, "squashed")
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", "HEAD")
    pull = Mock(
        head_ref="task", merged=True, base_ref="develop", base_sha=base, head_sha=head
    )
    problem = ship_scope.deferred_problem(tmp_path, None, pull)
    assert problem is not None and "still open on develop" in problem
    (tmp_path / "features/open/PLAN.md").write_text(plan_document())
    commit(tmp_path, "the run passed")
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", "HEAD")
    git(tmp_path, "switch", "-q", "task")
    policy = small_policy(tmp_path, monkeypatch)
    plan = done if named else None
    found = ship_scope.resolve_scope(tmp_path, plan, policy, lambda: pull, False)
    assert found == (plan, "Merge", pull)
    assert ship_scope.deferred_problem(tmp_path, None, pull) is None


@pytest.mark.parametrize(
    ("place", "target", "passes"),
    [
        ("push", "develop", False),
        ("push", "main", False),
        ("push", "task", True),
        ("pull request", "develop", False),
        ("pull request", "main", False),
    ],
)
def test_a_commit_that_renames_the_shipping_base_does_not_open_the_old_one(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    place: str,
    target: str,
    passes: bool,
) -> None:
    """The remote tips of `develop` and `main` still name `develop` as the base."""
    base = work(tmp_path, dated())
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", base)
    git(tmp_path, "update-ref", "refs/remotes/origin/main", base)
    gates = tmp_path / "hard-eng.gates.json"
    gates.write_text(gates.read_text().replace('"develop"', '"main"'))
    commit(tmp_path, "rename the shipping base")
    stand(place, monkeypatch)
    monkeypatch.setenv(
        *(
            ("HARD_ENG_PUSH_REMOTE_REF", f"refs/heads/{target}")
            if place == "push"
            else ("GITHUB_BASE_REF", target)
        )
    )
    if passes:
        assert plans.validate_plans(tmp_path, base) == "Complete"
        return
    with pytest.raises(ValueError, match=REFUSED):
        plans.validate_plans(tmp_path, base)


def test_a_passed_check_of_a_dated_plan_does_not_say_ready_for_ship(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    from project_files import keeping

    base = work(tmp_path, dated())
    stand("push", monkeypatch)
    with keeping("references"):
        stage = plans.validate_plans(tmp_path, base)
        capsys.readouterr()
        plans.report_stage(False, stage, [])
    assert capsys.readouterr().out == (
        "Hard Eng: build checks passed, and the Real service run of PLAN.md is still "
        "open. `ship` refuses the merge until that run is Passed.\n"
    )
    plans.report_stage(False, stage, [])
    assert "ready for ship" in capsys.readouterr().out


def test_no_earlier_pass_covers_a_dated_run_on_gitlab(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = work(tmp_path, dated())
    stand("local", monkeypatch)
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setattr(
        "gitlab_tools.gitlab_reused_pull_request", Mock(return_value="covered")
    )
    assert ci_usage.reused_pull_request(tmp_path, base) is None
    (tmp_path / "PLAN.md").write_text(plan_document() + "Delivery target: Merge\n")
    commit(tmp_path, "the run passed")
    assert ci_usage.reused_pull_request(tmp_path, base) == "covered"


@pytest.mark.parametrize("forge", ["github", "gitlab"])
def test_each_delivered_check_asks_for_an_open_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge: str
) -> None:
    from gitlab_ship import _verify_gitlab_files

    base = work(tmp_path, dated())
    head = git(tmp_path, "rev-parse", "HEAD")
    git(tmp_path, "update-ref", "refs/remotes/origin/develop", head)
    policy = load_policy(tmp_path)
    assert policy is not None
    pull = Mock(merged=True, base_ref="develop", base_sha=base, head_sha=head)
    monkeypatch.setattr(ship_scope, "delivered_files", Mock(return_value=[]))
    with pytest.raises(ShippingError, match="PLAN.md: the Real service run is still"):
        if forge == "github":
            ship_scope.verify_stage_files_and_checks(
                tmp_path,
                pull,
                ("acme", "widget", 7),
                policy,
                None,
                "delivered",
                "acme/widget",
                head,
                head,
                "origin",
            )
        else:
            _verify_gitlab_files(
                tmp_path,
                pull,
                policy,
                None,
                "delivered",
                "git.example.test",
                "acme/widget",
                7,
                [],
                head,
            )
