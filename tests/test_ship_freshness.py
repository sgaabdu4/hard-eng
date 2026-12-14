"""Ship refuses for a Hard Eng release that came before the PR opened, and prints a notice for one that came after."""

import json
import os
import subprocess
from collections.abc import Callable
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock

import pytest
import ship_actions
import shipping
import update
import update_pr
from conftest import commit, git
from shipping import Shipment


@pytest.fixture(autouse=True)
def own_browsers(own_browsers: Path) -> Path:
    return own_browsers


class Reached(Exception):
    pass


def update_pull(*checks: dict[str, str]) -> str:
    pull = {
        "url": "https://github.com/fixture/project/pull/9",
        "title": "Update",
        "isCrossRepository": False,
    }
    return json.dumps([{**pull, "statusCheckRollup": list(checks)}])


def ship_with_marker(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
    newer: Mock | None,
    verified: bool = True,
    installed: str = "a" * 40,
) -> Mock:
    """Run ship with a newer upstream result, or with the real walk when `newer` is None; the run ends with `Reached` once it passes the freshness step."""
    root, shipment = delivered_worktree
    marker = root / ".hooks/hard-eng-source.json"
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(json.dumps({"revision": installed}))
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=verified))
    if newer is not None:
        monkeypatch.setattr(update, "newer_revisions", newer)
    opened = replace(shipment, opened_at="2026-12-05T12:00:00Z")
    proof = Mock(return_value=(opened, False))
    monkeypatch.setattr(ship_actions, "stage_proof", proof)
    monkeypatch.setattr(ship_actions, "pass_review", Mock(side_effect=Reached))
    ship_actions.run(root, "PLAN.md", shipment.pr_url, stage, None, "rebase")
    return proof


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_with_a_release_after_the_pr_opened_prints_one_notice_and_goes_on(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stage: str,
) -> None:
    newer = Mock(return_value=("b" * 40, None))
    with pytest.raises(Reached):
        ship_with_marker(delivered_worktree, monkeypatch, stage, newer)
    notices = [
        line for line in capsys.readouterr().out.splitlines() if "b" * 12 in line
    ]
    assert len(notices) == 1
    assert "update-pr" in notices[0]
    assert newer.call_args.args[1] == "2026-12-05T12:00:00Z"


def stamped(root: Path, time: str, *arguments: str) -> None:
    moment = {"GIT_AUTHOR_DATE": time, "GIT_COMMITTER_DATE": time}
    subprocess.run(
        ["git", *arguments], cwd=root, env={**os.environ, **moment}, check=True
    )


def release_merge(tmp_path: Path, merged: str) -> tuple[str, list[dict[str, object]]]:
    """An upstream whose develop commits, made before the PR opened, reach main through a merge commit at `merged`; the installed base and main's commit listing, as GitHub lists it."""
    upstream = tmp_path / "upstream"
    git(tmp_path, "init", "-q", "-b", "main", str(upstream))
    for key, value in (("user.name", "Fixture"), ("user.email", "f@example.test")):
        git(upstream, "config", key, value)
    stamped(
        upstream, "2026-12-05T09:00:00Z", "commit", "-q", "--allow-empty", "-m", "base"
    )
    base = git(upstream, "rev-parse", "HEAD")
    git(upstream, "checkout", "-qb", "develop")
    for time in ("2026-12-05T10:00:00Z", "2026-12-05T11:00:00Z"):
        stamped(upstream, time, "commit", "-q", "--allow-empty", "-m", time)
    git(upstream, "checkout", "-q", "main")
    stamped(upstream, merged, "merge", "-q", "--no-ff", "-m", "release", "develop")
    listing: list[dict[str, object]] = []
    for line in git(upstream, "log", "--format=%H %cI %P", "main").splitlines():
        sha, date, *parents = line.split()
        listing.append(
            {
                "sha": sha,
                "commit": {"committer": {"date": date}},
                "parents": [{"sha": parent} for parent in parents],
            }
        )
    return base, listing


def walk_github(
    monkeypatch: pytest.MonkeyPatch, listing: list[dict[str, object]]
) -> None:
    pages = {"1": listing}

    def answer(endpoint: str) -> object:
        assert "commits?sha=main" in endpoint
        return pages.get(endpoint.rpartition("&page=")[2], [])

    monkeypatch.setattr(update, "upstream_moved", Mock(return_value=True))
    monkeypatch.setattr(update, "github_json", answer)


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_a_release_merged_after_the_pr_opened_over_older_develop_commits_prints_one_notice(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    tmp_path: Path,
    stage: str,
) -> None:
    base, listing = release_merge(tmp_path, "2026-12-05T13:00:00Z")
    walk_github(monkeypatch, listing)
    with pytest.raises(Reached):
        ship_with_marker(delivered_worktree, monkeypatch, stage, None, installed=base)
    release = str(listing[0]["sha"])[:12]
    notices = [line for line in capsys.readouterr().out.splitlines() if release in line]
    assert len(notices) == 1
    assert "update-pr" in notices[0]


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_a_release_merged_before_the_pr_opened_still_refuses(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    stage: str,
) -> None:
    base, listing = release_merge(tmp_path, "2026-12-05T11:30:00Z")
    walk_github(monkeypatch, listing)
    monkeypatch.setattr(update_pr, "gh", Mock(return_value="[]"))
    with pytest.raises(ValueError, match="before this PR was opened"):
        ship_with_marker(delivered_worktree, monkeypatch, stage, None, installed=base)


@pytest.mark.parametrize(
    ("answer", "instruction"),
    [
        ("[]", "run `python3 .hooks/hard-eng.py update-pr`"),
        (
            update_pull({"status": "COMPLETED", "conclusion": "FAILURE"}),
            "is failing: fix it first. main holds no hard-eng.debt.json yet",
        ),
        (
            update_pull({"status": "IN_PROGRESS", "conclusion": ""}),
            "merges once its checks pass: wait for them",
        ),
        ("merged", "rebase this branch on origin/main"),
    ],
    ids=["no-pr", "failing-pr", "pending-pr", "merged"],
)
@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
    answer: str,
    instruction: str,
) -> None:
    root, _ = delivered_worktree
    if answer == "merged":
        marker = root / ".hooks/hard-eng-source.json"
        marker.parent.mkdir()
        marker.write_text(json.dumps({"revision": "b" * 40}))
        commit(root, "update landed")
        git(root, "push", "-q", "origin", "main")
        answer = "[]"
    monkeypatch.setattr(update_pr, "gh", Mock(return_value=answer))
    with pytest.raises(ValueError, match="freshness") as blocked:
        ship_with_marker(
            delivered_worktree,
            monkeypatch,
            stage,
            Mock(return_value=("c" * 40, "b" * 40)),
        )
    assert instruction in str(blocked.value)
    assert "Shipping stays blocked" in str(blocked.value)
    assert "before this PR was opened" in str(blocked.value)


def push_repair_update(root: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[str, str]:
    """Put the installed revision and debt file on origin/main and push a pure same-revision repair on hard-eng/update."""
    import update_runner

    marker = root / update.SOURCE_FILE
    marker.parent.mkdir(parents=True, exist_ok=True)
    marker.write_text(json.dumps({"revision": "a" * 40}) + "\n")
    (root / ".agents/skills/he/references").mkdir(parents=True, exist_ok=True)
    (root / ".agents/skills/he/references/workflow.md").write_text("base\n")
    debt_record: dict[str, object] = {
        "version": 1,
        "gates": {"ruff": {"a.py: E1": 1}},
        "rules": dict[str, object](),
        "schedules": [{"total": 1, "prs": 0}],
    }
    (root / "hard-eng.debt.json").write_text(json.dumps(debt_record) + "\n")
    commit(root, "install on base")
    git(root, "push", "-q", "origin", "main")
    base_sha = git(root, "rev-parse", "HEAD")
    git(root, "checkout", "-qb", update_runner.UPDATE_BRANCH)
    (root / ".agents/skills/he/references/workflow.md").write_text("repaired\n")
    commit(root, update_runner.REPAIR_SUBJECT)
    head = git(root, "rev-parse", "HEAD")
    git(root, "push", "-q", "origin", update_runner.UPDATE_BRANCH)
    git(root, "checkout", "-q", "main")
    assert git(root, "rev-parse", "HEAD") == base_sha

    def accept_written(
        _root: Path,
        _base: str,
        names: set[str],
        _found: tuple[str, str],
        **_kwargs: object,
    ) -> set[str]:
        return set(names)

    monkeypatch.setattr(update, "update_wrote", accept_written)
    monkeypatch.setattr(
        shipping, "origin_repository", Mock(return_value="fixture/project")
    )
    return base_sha, head


def base_answers(
    base_conclusion: str,
    *more: dict[str, object],
    into: str = "main",
    task: str = "main",
    lint: str = "success",
    total: int = 2,
    base_sha: str = "",
    head: str = "",
) -> Mock:
    """The update PR into `into` fails `ci`, with the `more` checks beside it; the task PR targets `task`; on the base tip `lint` ends with `lint` on the first page of runs, and `ci` ends with `base_conclusion` on the second page, which only a paged, slurped read gets; each page reports `total` runs."""

    def answer(_root: Path, *args: str) -> str:
        if args[:2] == ("pr", "view"):
            return json.dumps(
                {
                    "baseRefName": task,
                    "headRefName": "feature/work",
                    "isCrossRepository": False,
                }
            )
        if args[0] == "api":
            endpoint = args[-1]
            if "/actions/runs" in endpoint:
                runs = (
                    [
                        {
                            "id": 1,
                            "workflow_id": 7,
                            "head_branch": "main",
                            "check_suite_id": 42,
                        }
                    ]
                    if "event=push" in endpoint
                    else [
                        {
                            "id": 2,
                            "workflow_id": 7,
                            "event": "pull_request",
                            "head_branch": "hard-eng/update",
                            "check_suite_id": 50,
                        }
                    ]
                )
                return json.dumps([{"total_count": len(runs), "workflow_runs": runs}])
            if "/status" in endpoint:
                sha = (
                    head if head and f"/commits/{head}/status" in endpoint else base_sha
                )
                return json.dumps([{"sha": sha, "total_count": 0, "statuses": []}])
            if head and f"/commits/{head}/check-runs" in endpoint:
                update_runs: list[dict[str, object]] = [
                    {
                        "id": 100,
                        "name": "ci",
                        "head_sha": head,
                        "status": "completed",
                        "conclusion": "failure",
                        "check_suite": {"id": 50},
                    },
                    *(
                        {"head_sha": head, "check_suite": {"id": 50}, **entry}
                        for entry in more
                    ),
                ]
                return json.dumps(
                    [{"total_count": len(update_runs), "check_runs": update_runs}]
                )
            run = {
                "id": 2,
                "name": "ci",
                "head_sha": base_sha,
                "status": "completed",
                "conclusion": base_conclusion,
                "check_suite": {"id": 42},
            }
            other = {
                "id": 1,
                "name": "lint",
                "head_sha": base_sha,
                "status": "completed",
                "conclusion": lint,
                "check_suite": {"id": 42},
            }
            pages = [
                {"total_count": total, "check_runs": [other]},
                {"total_count": total, "check_runs": [run]},
            ]
            slurped = "--paginate" in args and "--slurp" in args
            return json.dumps(pages if slurped else pages[0])
        failed = {"name": "ci", "status": "COMPLETED", "conclusion": "FAILURE"}
        pulls = json.loads(update_pull(failed))
        pulls[0]["baseRefName"] = into
        pulls[0]["headRefName"] = "hard-eng/update"
        if head:
            pulls[0]["headRefOid"] = head
        return json.dumps(pulls)

    return Mock(side_effect=answer)


SKIPPED_LINT: dict[str, object] = {
    "id": 101,
    "name": "lint",
    "status": "completed",
    "conclusion": "skipped",
}
REFUSALS: dict[str, Callable[[pytest.MonkeyPatch, str, str], Mock]] = {
    "the base passes": lambda monkeypatch, base_sha, head: base_answers(
        "success", base_sha=base_sha, head=head
    ),
    "the update PR targets another base": lambda monkeypatch, base_sha, head: (
        base_answers("failure", into="old", base_sha=base_sha, head=head)
    ),
    "the task PR targets another base": lambda monkeypatch, base_sha, head: (
        base_answers("failure", task="release", base_sha=base_sha, head=head)
    ),
    "a required check is skipped": lambda monkeypatch, base_sha, head: (
        monkeypatch.setattr(
            shipping, "load_policy", Mock(return_value={"checks": ["ci", "lint"]})
        )
        or base_answers("failure", SKIPPED_LINT, base_sha=base_sha, head=head)
    ),
    "a required check is skipped and fails on the base": (
        lambda monkeypatch, base_sha, head: (
            monkeypatch.setattr(
                shipping, "load_policy", Mock(return_value={"checks": ["ci", "lint"]})
            )
            or base_answers(
                "failure", SKIPPED_LINT, lint="failure", base_sha=base_sha, head=head
            )
        )
    ),
    "the base's runs fall short of their total": lambda monkeypatch, base_sha, head: (
        base_answers("failure", total=3, base_sha=base_sha, head=head)
    ),
}


def answer_with(monkeypatch: pytest.MonkeyPatch, fake: Mock) -> None:
    monkeypatch.setattr(update_pr, "gh", fake)
    monkeypatch.setattr(shipping, "gh", fake)


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_goes_on_when_the_update_pr_fails_only_where_the_base_fails(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stage: str,
) -> None:
    base_sha, head = push_repair_update(delivered_worktree[0], monkeypatch)
    answer_with(monkeypatch, base_answers("failure", base_sha=base_sha, head=head))
    newer = Mock(return_value=("c" * 40, "b" * 40))
    with pytest.raises(Reached):
        ship_with_marker(delivered_worktree, monkeypatch, stage, newer)
    out = capsys.readouterr().out
    assert "fails only on checks that also fail on origin/main" in out
    assert "After it merges, run `python3 .hooks/hard-eng.py update-pr`" in out


@pytest.mark.parametrize("cause", REFUSALS)
@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_still_refuses_when_the_update_pr_fails_a_check_the_base_passes(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
    cause: str,
) -> None:
    base_sha, head = push_repair_update(delivered_worktree[0], monkeypatch)
    answer_with(monkeypatch, REFUSALS[cause](monkeypatch, base_sha, head))
    newer = Mock(return_value=("c" * 40, "b" * 40))
    with pytest.raises(ValueError, match="Shipping stays blocked"):
        ship_with_marker(delivered_worktree, monkeypatch, stage, newer)


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_refuses_an_installed_revision_that_is_not_verified(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
) -> None:
    with pytest.raises(ValueError, match="could not be verified"):
        ship_with_marker(
            delivered_worktree,
            monkeypatch,
            stage,
            Mock(return_value=(None, None)),
            verified=False,
        )


def test_a_newer_release_after_the_merge_makes_no_freshness_call_at_delivered_or_cleanup(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree
    marker = root / ".hooks/hard-eng-source.json"
    marker.parent.mkdir()
    marker.write_text(json.dumps({"revision": "a" * 40}))
    newer = Mock(return_value=("b" * 40, "b" * 40))
    monkeypatch.setattr(update, "newer_revisions", newer)
    monkeypatch.setattr(ship_actions, "verify", Mock(return_value=shipment))
    for stage, worktree in (("delivered", None), ("cleanup", str(shipment.root))):
        assert (
            ship_actions.run(root, "PLAN.md", shipment.pr_url, stage, worktree, None)
            == 0
        )
    assert not shipment.root.exists()
    newer.assert_not_called()
