"""A plan's E2E line may cite the CI run of the full suite; the run is proof only for the commit it tested."""

import json
from pathlib import Path

import plan_ci_run
import plans
import pytest
import shipping
from conftest import commit, git, plan_document
from local_stack import E2E_STEP

RUN = "https://github.com/acme/widget/actions/runs/777"
POLICY: dict[str, object] = {
    "base": "main",
    "checks": ["hard-eng"],
    "ui_paths": list[str](),
    "ci_seconds": 600,
    "pre_push_seconds": 180,
    "delivery": list[str](),
}


class Ci:
    """The GitHub answers for one run and its check runs, served at the gh command boundary."""

    def __init__(self, sha: str) -> None:
        self.sha = sha
        self.run: dict[str, object] = {
            "id": 777,
            "head_sha": sha,
            "status": "completed",
            "conclusion": "success",
        }
        self.check: dict[str, object] = {
            "id": 5,
            "name": "hard-eng",
            "status": "completed",
            "conclusion": "success",
            "head_sha": sha,
            "started_at": "2026-12-05T10:00:00Z",
            "completed_at": "2026-12-05T10:05:00Z",
        }
        self.calls: list[str] = []
        self.checks: list[dict[str, object]] = []
        self.steps: dict[str, object] = {"name": E2E_STEP, "conclusion": "success"}
        self.job: dict[str, object] = {
            "name": "local-stack",
            "conclusion": "success",
            "steps": [self.steps],
        }

    def gh(self, _root: Path, *args: str) -> str:
        endpoint = args[-1]
        self.calls.append(endpoint)
        if endpoint == "repos/acme/widget/actions/runs/777":
            return json.dumps(self.run)
        if endpoint == "repos/acme/widget/actions/runs/777/jobs?per_page=100":
            return json.dumps([{"jobs": [self.job], "total_count": 1}])
        if "/check-runs" in endpoint:
            checks = self.checks or [self.check]
            return json.dumps([{"check_runs": checks, "total_count": len(checks)}])
        raise shipping.ShippingError(f"unexpected {endpoint}")


@pytest.fixture
def project(repository: Path) -> Path:
    git(repository, "remote", "add", "origin", "https://github.com/acme/widget.git")
    (repository / "hard-eng.gates.json").write_text(json.dumps({"shipping": POLICY}))
    (repository / "src.py").write_text("x = 1\n")
    commit(repository, "code")
    return repository


def served(monkeypatch: pytest.MonkeyPatch, sha: str) -> Ci:
    ci = Ci(sha)
    monkeypatch.setattr(shipping, "gh", ci.gh)
    return ci


def line(sha: str, run: str = RUN) -> str:
    return f"CI {run} on {sha}: the checkout journey passed in the browser suite"


def head(root: Path) -> str:
    return git(root, "rev-parse", "HEAD")


def test_a_passing_run_on_the_head_commit_is_accepted(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    served(monkeypatch, sha)
    assert plan_ci_run.ci_run_errors(project, line(sha)) == []


def test_a_passing_run_is_accepted_when_only_plan_files_changed_after_it(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tested = head(project)
    (project / "features/x").mkdir(parents=True)
    (project / "features/x/PLAN.md").write_text("# plan\n")
    commit(project, "record the result")
    served(monkeypatch, tested)
    assert plan_ci_run.ci_run_errors(project, line(tested)) == []


def test_a_run_on_another_commit_is_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tested = head(project)
    (project / "src.py").write_text("x = 2\n")
    commit(project, "change the code after the run")
    served(monkeypatch, tested)
    errors = plan_ci_run.ci_run_errors(project, line(tested))
    assert len(errors) == 1
    assert "src.py" in errors[0]


def test_a_run_that_tested_a_different_commit_than_the_one_cited_is_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    ci = served(monkeypatch, "1" * 40)
    ci.run["head_sha"] = "1" * 40
    errors = plan_ci_run.ci_run_errors(project, line(sha))
    assert len(errors) == 1
    assert "another commit" in errors[0]


@pytest.mark.parametrize(
    ("change", "reason"),
    [
        ({"conclusion": "failure"}, "did not pass"),
        ({"conclusion": "cancelled"}, "did not pass"),
        ({"status": "in_progress", "conclusion": None}, "not finished"),
    ],
    ids=["failed", "cancelled", "unfinished"],
)
def test_a_run_that_did_not_pass_is_refused(
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    change: dict[str, object],
    reason: str,
) -> None:
    sha = head(project)
    ci = served(monkeypatch, sha)
    ci.run |= change
    errors = plan_ci_run.ci_run_errors(project, line(sha))
    assert len(errors) == 1
    assert reason in errors[0]


@pytest.mark.parametrize("conclusion", ["skipped", "failure"])
def test_a_run_whose_required_check_was_skipped_or_failed_is_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch, conclusion: str
) -> None:
    sha = head(project)
    ci = served(monkeypatch, sha)
    ci.check["conclusion"] = conclusion
    errors = plan_ci_run.ci_run_errors(project, line(sha))
    assert len(errors) == 1
    assert "hard-eng" in errors[0]


def test_a_run_of_another_repository_is_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    served(monkeypatch, sha)
    other = RUN.replace("acme/widget", "acme/other")
    errors = plan_ci_run.ci_run_errors(project, line(sha, other))
    assert len(errors) == 1
    assert "origin" in errors[0]


def test_a_run_link_without_the_commit_is_refused_and_a_line_without_a_run_asks_nothing(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ci = served(monkeypatch, head(project))
    assert plan_ci_run.ci_run_errors(project, f"see {RUN}") != []
    assert plan_ci_run.ci_run_errors(project, "the journey passed locally") == []
    assert ci.calls == []


def write_plan(root: Path, text: str) -> Path:
    path = root / "features/x/PLAN.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        plan_document().replace(
            "E2E: Passed — fixture command is invoked through the native CLI and its exit is asserted.",
            f"E2E: Passed — {text}",
        )
    )
    return path


def test_a_complete_plan_is_judged_on_the_run_it_cites(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    ci = served(monkeypatch, sha)
    path = write_plan(project, line(sha))
    ci.run["conclusion"] = "failure"
    with pytest.raises(ValueError, match="did not pass"):
        plans.validate_plan(path)
    assert plans.validate_plan(path, changed=False) == "Complete"
    ci.run["conclusion"] = "success"
    assert plans.validate_plan(path) == "Complete"


def test_a_passing_proof_is_kept_so_the_next_check_asks_nothing(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    ci = served(monkeypatch, sha)
    assert plan_ci_run.ci_run_errors(project, line(sha)) == []
    asked = len(ci.calls)
    assert asked > 0
    assert plan_ci_run.ci_run_errors(project, line(sha)) == []
    assert len(ci.calls) == asked


def test_a_failed_proof_is_asked_again_each_time(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    ci = served(monkeypatch, sha)
    ci.run["conclusion"] = "failure"
    assert plan_ci_run.ci_run_errors(project, line(sha)) != []
    ci.run["conclusion"] = "success"
    assert plan_ci_run.ci_run_errors(project, line(sha)) == []


def test_a_run_that_github_cannot_answer_is_refused_not_trusted(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def no_token(_root: Path, *_args: str) -> str:
        raise shipping.ShippingError("gh query failed: no token")

    monkeypatch.setattr(shipping, "gh", no_token)
    errors = plan_ci_run.ci_run_errors(project, line(head(project)))
    assert len(errors) == 1
    assert "no token" in errors[0]


def test_inside_ci_a_cited_run_is_not_asked_about(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(project)
    ci = served(monkeypatch, sha)
    ci.run["conclusion"] = "failure"
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    path = write_plan(project, line(sha))
    assert plans.validate_plan(path) == "Complete"
    assert ci.calls == []


@pytest.fixture
def stacked(project: Path) -> Path:
    (project / ".github/workflows").mkdir(parents=True)
    (project / ".github/workflows/ci.yml").write_text(
        f"jobs:\n  local-stack:\n    steps:\n      - name: {E2E_STEP}\n"
    )
    commit(project, "local stack job")
    return project


@pytest.mark.parametrize(
    ("job", "step", "reason"),
    [
        ({"conclusion": "skipped", "steps": []}, None, "`local-stack` job did not run"),
        ({}, {"conclusion": "skipped"}, "skipped its step"),
        ({"name": "build"}, None, "has no `local-stack` job"),
    ],
    ids=["job-skipped", "impact-proven-step-skipped", "no-job"],
)
def test_a_run_whose_local_stack_e2e_step_did_not_run_is_refused(
    stacked: Path,
    monkeypatch: pytest.MonkeyPatch,
    job: dict[str, object],
    step: dict[str, object] | None,
    reason: str,
) -> None:
    sha = head(stacked)
    ci = served(monkeypatch, sha)
    ci.job |= job
    ci.steps |= step or {}
    errors = plan_ci_run.ci_run_errors(stacked, line(sha))
    assert len(errors) == 1
    assert reason in errors[0]
    assert "local-stack" in errors[0]


def test_a_required_local_stack_check_with_a_renamed_step_is_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    policy = {**POLICY, "checks": ["hard-eng", "local-stack"]}
    (project / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    commit(project, "require the local stack job")
    sha = head(project)
    ci = served(monkeypatch, sha)
    ci.check["name"] = "local-stack"
    ci.checks = [dict(ci.check, name="hard-eng"), ci.check]
    ci.steps["name"] = "Run the tests"
    errors = plan_ci_run.ci_run_errors(project, line(sha))
    assert len(errors) == 1
    assert "has no step" in errors[0]


def test_a_run_whose_local_stack_e2e_step_passed_is_accepted(
    stacked: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(stacked)
    ci = served(monkeypatch, sha)
    assert plan_ci_run.ci_run_errors(stacked, line(sha)) == []
    assert "repos/acme/widget/actions/runs/777/jobs?per_page=100" in ci.calls


def test_a_pass_kept_before_the_e2e_step_was_checked_is_asked_again(
    stacked: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sha = head(stacked)
    ci = served(monkeypatch, sha)
    cache = stacked / ".git/hard-eng-cited-runs"
    cache.write_text(f"acme/widget 777 {sha} {sha}\n")
    ci.steps["conclusion"] = "skipped"
    assert plan_ci_run.ci_run_errors(stacked, line(sha)) != []
