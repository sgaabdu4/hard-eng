"""A deploy with no Sentry DSN, or outside the release flow, is an old finding once the base has it; a change that causes one still stops."""

import json
from pathlib import Path

import debt
import debt_rules
import debt_update
import pytest
from conftest import commit, git
from env_config import DEPLOYS
from test_debt_schedule import project, updated
from test_update_pr_refusal import setup_deploy_predebt, write_env_plan
from whole_project import validate_whole_project, whole_blocks

__all__ = ["project"]

NO_DSN = "codemagic.yaml deploys to the production environment"
UNTAGGED = '{"sentry": {"dsn": "", "environment": "production"}}\n'


def record_of(root: Path) -> debt.Record:
    return debt.parse(json.loads((root / debt.DEBT_FILE).read_text()))


def deploy_lines(root: Path) -> list[str]:
    found = record_of(root).rules.get("HE-ENV-CONFIG")
    return [line for line in found or () if DEPLOYS in line]


def deploying(root: Path, *, dsn: bool) -> str:
    setup_deploy_predebt(root)
    (root / ".hooks/tool_setup.py").write_text("TOOL_VERSIONS: dict[str, str] = {}\n")
    if dsn:
        write_env_plan(root)
    return commit(root, "deploys to production")


def judged(root: Path, base: str) -> int:
    return debt_update.judge_update(root, base, ([], []), (set(), {}))


def record_in_update(root: Path, base: str) -> None:
    """Take the update, see that the old deploy finding stops only a check with no record, and record it."""
    git(root, "switch", "-qc", "hard-eng/update")
    updated(root)
    commit(root, "Update Hard Eng")
    assert whole_blocks(root, base=base) == []
    with pytest.raises(ValueError, match="deploys to"):
        validate_whole_project(root)
    assert debt.record(root, [], set(), {}, update=True) == 0


def test_an_update_records_a_deploy_the_base_already_has_with_no_dsn(
    project: Path,
) -> None:
    base = deploying(project, dsn=False)
    record_in_update(project, base)
    (line,) = deploy_lines(project)
    assert line.startswith(NO_DSN)
    commit(project, "Record the old findings")
    assert judged(project, base) == 0
    validate_whole_project(project)


@pytest.mark.parametrize("record_first", [False, True])
def test_an_update_that_removes_the_dsn_itself_is_stopped(
    project: Path, record_first: bool
) -> None:
    base = deploying(project, dsn=True)
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    (project / "environments/production.json").write_text(UNTAGGED)
    if record_first:
        assert debt.record(project, [], set(), {}, update=True) == 0
        assert deploy_lines(project) == []
    commit(project, "Remove the DSN")
    assert any(NO_DSN in block for block in whole_blocks(project, base=base))
    if record_first:
        with pytest.raises(ValueError, match="can never record"):
            judged(project, base)


def test_a_change_that_removes_the_dsn_after_the_update_is_stopped(
    project: Path,
) -> None:
    deploying(project, dsn=True)
    updated(project)
    assert debt.record(project, [], set(), {}) == 0
    base = commit(project, "Update Hard Eng")
    validate_whole_project(project)
    (project / "environments/production.json").write_text(UNTAGGED)
    assert any(NO_DSN in block for block in whole_blocks(project, base=base))
    assert debt.record(project, [], set(), {}) == 0
    assert deploy_lines(project) == []


def test_a_second_deploy_with_no_dsn_is_new_beside_a_recorded_one(
    project: Path,
) -> None:
    deploying(project, dsn=False)
    updated(project)
    assert debt.record(project, [], set(), {}) == 0
    base = commit(project, "Update Hard Eng")
    workflow = project / ".github/workflows/staging.yml"
    workflow.parent.mkdir(parents=True, exist_ok=True)
    workflow.write_text(
        "on: push\njobs:\n  ship:\n    runs-on: ubuntu-latest\n"
        "    environment: staging\n    steps:\n      - run: ./ship\n"
    )
    commit(project, "Deploy to staging too")
    (block,) = [b for b in whole_blocks(project, base=base) if DEPLOYS in b]
    assert "staging environment" in block
    assert NO_DSN not in block


def release_lines(root: Path) -> list[str]:
    return list(record_of(root).rules.get("CI production deploy", {}))


def ship_job(root: Path, name: str, branch: str = "main") -> None:
    workflow = root / f".github/workflows/{name}.yml"
    workflow.parent.mkdir(parents=True, exist_ok=True)
    workflow.write_text(
        f"on:\n  push:\n    branches: [{branch}]\njobs:\n  {name}:\n"
        "    runs-on: ubuntu-latest\n    environment: production\n"
        "    steps:\n      - run: ./deploy.sh\n"
    )


def test_an_update_records_a_release_on_each_merge_and_stops_a_second_job(
    project: Path,
) -> None:
    ship_job(project, "ship")
    base = deploying(project, dsn=True)
    record_in_update(project, base)
    (line,) = release_lines(project)
    assert "job `ship` deploys to production" in line
    head = commit(project, "Record the old findings")
    assert judged(project, base) == 0
    validate_whole_project(project)
    ship_job(project, "also")
    commit(project, "Deploy from a second job")
    assert any(
        "job `also` deploys to production" in block
        for block in whole_blocks(project, base=head)
    )


def test_an_update_records_the_release_of_a_default_branch_with_another_name(
    project: Path,
) -> None:
    git(project, "branch", "-m", "main", "trunk")
    gates = project / "hard-eng.gates.json"
    ship_job(project, "ship", "trunk")
    write_env_plan(project)
    setup_deploy_predebt(project)
    held = json.loads(gates.read_text())
    held["shipping"]["base"] = "trunk"
    gates.write_text(json.dumps(held))
    base = commit(project, "deploys to production from trunk")
    git(project, "update-ref", "refs/remotes/origin/trunk", base)
    git(
        project,
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
    )
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    assert debt.record(project, [], set(), {}, update=True) == 0
    (line,) = release_lines(project)
    assert "`shipping.base` is `trunk`" in line


def test_an_update_that_adds_a_release_on_each_merge_itself_is_stopped(
    project: Path,
) -> None:
    base = deploying(project, dsn=True)
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    ship_job(project, "ship")
    commit(project, "Deploy from a new job")
    assert any("CI production deploy" in b for b in whole_blocks(project, base=base))
    assert debt.record(project, [], set(), {}, update=True) == 1
    assert release_lines(project) == []


def test_a_stored_secret_is_still_never_recorded_beside_a_deploy(project: Path) -> None:
    assert debt_rules.never_recorded(
        "HE-ENV-CONFIG",
        "environments/production.json:1 stores a secret value at apiKey",
    )
    assert debt_rules.env_blocking_finding(f"{NO_DSN}, so it must hold a Sentry DSN")
