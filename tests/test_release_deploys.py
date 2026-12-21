"""Only a push to the release branch starts a production deploy job, in a GitHub workflow or a GitLab pipeline."""

import json
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

import pytest
from conftest import commit, default_policy, git, init
from debt import Record, shrink_problems
from gate_config import DEBT_FILE
from release_deploys import release_hits

WORKFLOW = ".github/workflows/deploy.yml"


def deploy(triggers: str, condition: str = "", environment: str = "production") -> str:
    gate = f"    if: {condition}\n" if condition else ""
    return (
        f"on:\n{triggers}jobs:\n  ship:\n    runs-on: ubuntu-latest\n{gate}"
        f"    environment: {environment}\n    steps:\n      - run: ./deploy.sh\n"
    )


@pytest.fixture
def released(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    monkeypatch.delenv("GITHUB_EVENT_PATH", raising=False)
    monkeypatch.delenv("CI_DEFAULT_BRANCH", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)
    return tmp_path


@pytest.mark.parametrize(
    ("triggers", "condition", "where"),
    [
        ("  push:\n    branches: [develop]\n", "", "a push to `develop`"),
        ("  push:\n    branches: [main, develop]\n", "", "a push to `develop`"),
        ("  push:\n", "", "a push to any branch"),
        ("  push:\n    paths: [src/**]\n", "", "a push to any branch"),
        ("  pull_request:\n", "", "a pull request"),
        (
            "  push:\n    branches: [main, develop]\n",
            "github.ref == 'refs/heads/develop'",
            "a push to `develop`",
        ),
        (
            "  push:\n    branches: [main, develop]\n",
            "github.ref == 'refs/heads/main' || github.ref == 'refs/heads/develop'",
            "a push to `develop`",
        ),
        (
            "  push:\n    branches: [main, develop]\n",
            "github.event_name == 'push'",
            "a push to `develop`",
        ),
        ("  push:\n    branches:\n    - develop\n", "", "a push to `develop`"),
    ],
)
def test_a_production_job_that_another_branch_starts_fails(
    released: Path, triggers: str, condition: str, where: str
) -> None:
    hits = release_hits(released, {WORKFLOW: deploy(triggers, condition)})
    assert hits == [
        f"{WORKFLOW}: job `ship` deploys to production on {where}; only a push to `main` may start it"
    ]


@pytest.mark.parametrize(
    ("triggers", "condition", "environment"),
    [
        ("  push:\n    branches: [main]\n", "", "production"),
        (
            "  push:\n    branches: [main, develop]\n",
            "github.ref == 'refs/heads/main'",
            "production",
        ),
        (
            "  push:\n    branches: [main, develop]\n",
            "github.ref_name == github.event.repository.default_branch",
            "production",
        ),
        ("  push:\n    tags: ['v*']\n", "", "production"),
        ("  workflow_dispatch:\n", "", "production"),
        ("  push:\n    branches: [develop]\n", "", "staging"),
        (
            "  push:\n    branches: [main, develop]\n",
            "needs.check.outputs.ready == 'true'",
            "{name: production, url: 'https://example.com'}",
        ),
        (
            "  push:\n    branches: [main, develop]\n",
            "github.ref != 'refs/heads/develop'",
            "production",
        ),
        (
            "  push:\n    branches: [develop]\n",
            "",
            "{name: staging, url: https://x/production}",
        ),
    ],
)
def test_a_production_job_only_the_release_branch_starts_passes(
    released: Path, triggers: str, condition: str, environment: str
) -> None:
    text = deploy(triggers, condition, environment)
    assert release_hits(released, {WORKFLOW: text}) == []


def test_the_release_branch_is_the_default_branch_that_the_ci_event_names(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    event = tmp_path / "event.json"
    event.write_text(json.dumps({"repository": {"default_branch": "trunk"}}))
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    trunk = deploy("  push:\n    branches: [trunk]\n")
    main = deploy("  push:\n    branches: [main]\n")
    assert release_hits(tmp_path, {WORKFLOW: trunk}) == []
    assert release_hits(tmp_path, {WORKFLOW: main}) == [
        f"{WORKFLOW}: job `ship` deploys to production on a push to `main`; only a push to `trunk` may start it"
    ]


def test_the_release_flow_workflow_passes_with_staging_on_develop(
    released: Path,
) -> None:
    text = (
        "on:\n  push:\n    branches: [main, develop]\n  pull_request:\njobs:\n"
        "  staging:\n    if: github.ref == 'refs/heads/develop'\n"
        "    environment: staging\n    runs-on: ubuntu-latest\n    steps:\n      - run: ./deploy.sh\n"
        "  production:\n    if: github.event_name == 'push' && github.ref == 'refs/heads/main'\n"
        "    environment: production\n    runs-on: ubuntu-latest\n    steps:\n      - run: ./deploy.sh\n"
    )
    assert release_hits(released, {WORKFLOW: text}) == []


@pytest.mark.parametrize(
    ("job", "hits"),
    [
        ("  environment: production\n  script: ./deploy.sh\n", 1),
        (
            "  environment: production\n  script: ./deploy.sh\n"
            + "  rules:\n    - changes: [src/**]\n",
            1,
        ),
        (
            "  environment:\n    name: production\n  script: ./deploy.sh\n"
            + '  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n',
            1,
        ),
        (
            "  environment: production\n  script: ./deploy.sh\n"
            + "  rules:\n    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n",
            0,
        ),
        ("  environment: production\n  script: ./deploy.sh\n  only: [main]\n", 0),
        ("  environment: production\n  extends: .release-only\n", 0),
        ("  environment: production\n  script: ./deploy.sh\n  only: [tags]\n", 0),
        ("  environment: production\n  only: [main, develop]\n", 1),
        ("  environment: production\n  only: [develop, tags]\n", 1),
        ("  environment: production\n  except: [schedules]\n", 1),
        ("  environment: Production\n  script: ./deploy.sh\n", 1),
        ("  environment:\n    name: production\n    action: verify\n", 0),
        (
            "  environment: production\n  rules:\n"
            + "    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n    - when: on_success\n",
            1,
        ),
        (
            "  environment: production\n  rules:\n"
            + '    - if: $CI_COMMIT_BRANCH == "develop"\n      when: never\n'
            + "    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n",
            0,
        ),
    ],
)
def test_a_gitlab_production_job_runs_only_on_the_release_branch(
    released: Path, job: str, hits: int
) -> None:
    text = f"stages: [deploy]\nship:\n  stage: deploy\n{job}"
    assert len(release_hits(released, {".gitlab-ci.yml": text})) == hits


def test_a_gitlab_job_with_no_rules_runs_where_the_pipeline_rules_let_it(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    generated = (
        "workflow:\n  rules:\n"
        "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
        "    - if: '$CI_COMMIT_BRANCH == \"develop\"'\n"
    )
    job = "ship:\n  environment: production\n  script: ./deploy.sh\n"
    image_only = (
        ".base:\n  image: alpine\nship:\n  extends: .base\n  environment: production\n"
    )
    assert release_hits(released, {".gitlab-ci.yml": generated + job}) == [
        ".gitlab-ci.yml: job `ship` deploys to production on a push to `develop`; only a push to `main` may start it"
    ]
    assert len(release_hits(released, {".gitlab-ci.yml": image_only})) == 1
    trunk = "ship:\n  environment: production\n  only: [trunk]\n"
    assert len(release_hits(released, {".gitlab-ci.yml": trunk})) == 1
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_DEFAULT_BRANCH", "trunk")
    assert release_hits(released, {".gitlab-ci.yml": trunk}) == []


@pytest.mark.parametrize(
    ("condition", "environment", "hits"),
    [
        (
            "github.ref == 'refs/heads/develop' || github.ref == 'refs/heads/main'",
            "${{ github.ref == 'refs/heads/develop' && 'staging' || 'production' }}",
            0,
        ),
        ("", "${{ github.ref == 'refs/heads/main' && 'production' || 'staging' }}", 0),
        (
            "",
            "${{ github.ref == 'refs/heads/develop' && 'production' || 'staging' }}",
            1,
        ),
    ],
)
def test_an_environment_expression_limits_where_production_runs(
    released: Path, condition: str, environment: str, hits: int
) -> None:
    text = deploy("  push:\n    branches: [main, develop]\n", condition, environment)
    assert len(release_hits(released, {WORKFLOW: text})) == hits


def test_a_needed_job_limits_a_job_only_when_its_skip_skips_the_job(
    released: Path,
) -> None:
    def workflow(own: str) -> str:
        return (
            "on:\n  push:\n    branches: [main, develop]\njobs:\n"
            "  gate:\n    if: github.ref == 'refs/heads/main'\n    runs-on: ubuntu-latest\n"
            f"  ship:\n    needs: gate\n{own}    environment: production\n"
        )

    assert release_hits(released, {WORKFLOW: workflow("")}) == []
    assert len(release_hits(released, {WORKFLOW: workflow("    if: always()\n")})) == 1


PIPELINE = 'workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == "main"\n    - if: $CI_COMMIT_BRANCH == "develop"\n'


@pytest.mark.parametrize(
    ("jobs", "hits"),
    [
        (
            "ship:\n  environment: production\n  rules:\n    - if: $CI_COMMIT_BRANCH != $CI_DEFAULT_BRANCH\n",
            1,
        ),
        (
            "ship:\n  environment: production\n  rules:\n"
            + '    - if: $CI_COMMIT_BRANCH == "develop"\n      when: never\n    - when: on_success\n',
            0,
        ),
        (
            "ship:\n  environment: production\n  only: [branches]\n  except: [develop]\n",
            0,
        ),
        (
            ".deploy:\n  environment: production\n"
            + 'ship:\n  extends: .deploy\n  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n',
            1,
        ),
        ('ship:\n  environment:\n    name: production\n    action: "verify"\n', 0),
    ],
)
def test_a_gitlab_job_in_a_main_and_develop_pipeline(
    released: Path, jobs: str, hits: int
) -> None:
    assert len(release_hits(released, {".gitlab-ci.yml": PIPELINE + jobs})) == hits


def test_a_pull_request_guard_on_a_needed_job_does_not_hide_a_develop_deploy(
    released: Path,
) -> None:
    text = (
        "on:\n  push:\n    branches: [main, develop]\n  pull_request:\njobs:\n"
        "  build:\n    if: github.event_name != 'pull_request'\n"
        "  ship:\n    needs: build\n    if: github.ref == 'refs/heads/develop'\n"
        "    environment: production\n"
    )
    assert len(release_hits(released, {WORKFLOW: text})) == 1


def test_a_condition_the_reader_cannot_see_passes(released: Path) -> None:
    pipeline = (
        "workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n"
        "ship:\n  environment: production\n  script: ./deploy.sh\n"
    )
    needs = (
        "on:\n  push:\n    branches: [main, develop]\njobs:\n"
        "  gate:\n    if: github.ref == 'refs/heads/main'\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: 'true'\n"
        "  ship:\n    needs: gate\n    environment: production\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: ./deploy.sh\n"
    )
    assert release_hits(released, {".gitlab-ci.yml": pipeline, WORKFLOW: needs}) == []


def test_the_reader_needs_no_yaml_library(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)
    text = deploy("  push:\n    branches: [develop]\n")
    assert len(release_hits(released, {WORKFLOW: text})) == 1


def gates(base: str) -> str:
    return json.dumps(
        {"packages": [], "shared": [], "shipping": {**default_policy(), "base": base}}
    )


MOVE = (
    f"{WORKFLOW}: job `ship` deploys to production, and `shipping.base` is `main`, "
    "so each merge releases. Move to the release flow: 1. create the branch `develop` from `main` "
    "on the forge, on its web page or with its API, as a local push runs this check; "
    "2. on a branch `hotfix/release-flow` from `main`, "
    "set `shipping.base` to `develop` in hard-eng.gates.json, gate each production job on `main`, "
    "make every check named in `shipping.checks` run on `develop` pushes "
    "(workflow push branches and job conditions), "
    "add the PR check on `main` (.agents/skills/he/references/integrations.md, Release flow), "
    "and merge it into `main`; 3. join `main` into `develop` with a PR, then merge work into `develop` "
    "and release with a PR from `develop` into `main`, merged with `ship --stage merge`"
)


@pytest.mark.parametrize(("base", "hits"), [("main", [MOVE]), ("develop", [])])
def test_a_production_project_based_on_its_default_branch_fails(
    released: Path, base: str, hits: list[str]
) -> None:
    text = deploy("  push:\n    branches: [main]\n")
    assert release_hits(released, {WORKFLOW: text}, gates(base)) == hits


TWENTY_FIVE = {"gate": Counter({"a finding": 25})}


def owed_steps(cut: int) -> str:
    return MOVE.replace(
        "Move to the release flow: 1.",
        "Move to the release flow: merge a waiting Hard Eng update PR first, "
        "as it owes no cut, and run this check again; 1.",
    ).replace(
        "2. on a branch `hotfix/release-flow` from `main`, ",
        f"2. on a branch `hotfix/<slug>` from `main` that also fixes the {cut} recorded "
        "findings the next PR into `main` must cut from hard-eng.debt.json "
        "(HE-DEBT-SHRINK-ONLY), ",
    )


def task_branch(root: Path, base: Record, task: Record) -> Path:
    """A task branch from `main`, which the remote holds with the `base` record; the branch holds some work and `task`, the record before or after `adopt`."""
    project = root / "project"
    init(project)
    git(project, "branch", "-M", "main")
    (project / DEBT_FILE).write_text(base.text())
    commit(project, "base")
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    git(project, "switch", "-qc", "task")
    (project / "work.txt").write_text("work\n")
    (project / DEBT_FILE).write_text(task.text())
    commit(project, "work")
    return project


def move_steps_of(project: Path) -> str:
    [steps] = release_hits(
        project, {WORKFLOW: deploy("  push:\n    branches: [main]\n")}, gates("main")
    )
    return steps


@pytest.mark.parametrize("debt", ["{", None], ids=["broken-file", "no-file"])
def test_a_project_with_no_readable_debt_record_gets_the_present_steps(
    released: Path, debt: str | None
) -> None:
    if debt is not None:
        (released / DEBT_FILE).write_text(debt)
    assert move_steps_of(released) == MOVE


def test_a_project_with_no_release_base_ref_gets_the_present_steps(
    released: Path,
) -> None:
    """#1428: with no `origin/<release>` the debt check cannot judge the PR, so the steps name no cut."""
    project = task_branch(
        released, Record(TWENTY_FIVE, {}, [(25, 0)]), Record(TWENTY_FIVE, {}, [(25, 1)])
    )
    git(project, "update-ref", "-d", "refs/remotes/origin/main")
    assert move_steps_of(project) == MOVE


@pytest.mark.parametrize(
    ("base", "task", "asked", "steps"),
    [
        (
            Record(TWENTY_FIVE, {}, [(25, 0)]),
            Record(TWENTY_FIVE, {}, [(25, 0)]),
            ["Fix 2 more recorded findings"],
            owed_steps(2),
        ),
        (
            Record(TWENTY_FIVE, {}, [(25, 0)]),
            Record(TWENTY_FIVE, {}, [(25, 1)]),
            ["Fix 2 more recorded findings"],
            owed_steps(2),
        ),
        (
            Record(TWENTY_FIVE, {}, [(25, 0)], "an update"),
            Record(TWENTY_FIVE, {}, [(25, 0)]),
            [],
            MOVE,
        ),
    ],
    ids=["before-adopt", "after-adopt", "waiting-mark-on-the-release-base"],
)
def test_the_move_steps_name_the_cut_the_next_pr_owes(
    released: Path, base: Record, task: Record, asked: list[str], steps: str
) -> None:
    """#1428: the steps ask the cut that HE-DEBT-SHRINK-ONLY asks of a PR into the release branch: adopt already counts this PR, and the PR that records a waiting update owes none (debt.waiting_problems)."""
    project = task_branch(released, base, task)
    answer = "\n".join(shrink_problems(project, "origin/main", True))
    assert re.findall(r"Fix \d+ more recorded findings", answer) == asked
    assert move_steps_of(project) == steps


def test_a_staging_only_project_keeps_its_base_branch(released: Path) -> None:
    text = deploy("  push:\n    branches: [main]\n", environment="staging")
    assert release_hits(released, {WORKFLOW: text}, gates("main")) == []


def test_a_default_branch_named_develop_releases_from_main(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_DEFAULT_BRANCH", "develop")
    text = deploy(
        "  push:\n    branches: [main, develop]\n", "github.ref == 'refs/heads/main'"
    )
    assert release_hits(released, {WORKFLOW: text}, gates("develop")) == []


@pytest.mark.parametrize(
    ("triggers", "condition", "hits"),
    [
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "github.event_name == 'push'",
            0,
        ),
        (
            "  push:\n    branches: [main]\n",
            "github.ref == format('refs/heads/{0}', x)",
            0,
        ),
        (
            "  push:\n    branches: [main]\n",
            "github.ref == 'refs/heads/main' || github.ref == 'refs/heads/develop'",
            0,
        ),
    ],
)
def test_a_github_condition_that_cannot_run_elsewhere_passes(
    released: Path, triggers: str, condition: str, hits: int
) -> None:
    assert len(release_hits(released, {WORKFLOW: deploy(triggers, condition)})) == hits


@pytest.mark.parametrize(
    ("pipeline", "job", "hits"),
    [
        ("workflow:\n  name: build\n", "", 1),
        (
            PIPELINE,
            "  rules:\n    - if: $CI_COMMIT_BRANCH != $CI_DEFAULT_BRANCH\n      when: never\n"
            + "    - when: on_success\n",
            0,
        ),
        (PIPELINE, "  only: [branches, tags]\n  except: [branches]\n", 0),
        (PIPELINE, "  rules:\n    - if: $CI_COMMIT_BRANCH == $RELEASE_BRANCH\n", 0),
        (
            'workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == "main"\n',
            "  only: [main, develop]\n",
            0,
        ),
    ],
)
def test_a_gitlab_job_reads_the_pipeline_and_its_own_rules(
    released: Path, pipeline: str, job: str, hits: int
) -> None:
    text = f"{pipeline}deploy:production:\n  environment: production\n{job}"
    assert len(release_hits(released, {".gitlab-ci.yml": text})) == hits


def test_an_inline_verify_action_does_not_deploy(released: Path) -> None:
    text = "ship:\n  environment: {name: production, action: verify}\n"
    assert release_hits(released, {".gitlab-ci.yml": text}) == []


def test_a_reftable_clone_still_names_its_default_branch(released: Path) -> None:
    from forge import release_branch

    root = released / "repo"
    git = ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"]
    subprocess.run([*git, "init", "-q", "--ref-format=reftable", str(root)], check=True)
    for step in (
        ["commit", "-q", "--allow-empty", "-m", "start"],
        ["update-ref", "refs/remotes/origin/trunk", "HEAD"],
        ["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"],
    ):
        subprocess.run([*git, "-C", str(root), *step], check=True)
    assert release_branch(root) == "trunk"


def test_a_default_branch_guard_deploys_on_develop_when_develop_is_the_default(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_DEFAULT_BRANCH", "develop")
    text = (
        'workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == "main"\n'
        "    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n"
        "ship:\n  environment: production\n"
        "  rules:\n    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n"
    )
    assert release_hits(released, {".gitlab-ci.yml": text}) == [
        ".gitlab-ci.yml: job `ship` deploys to production on a push to `develop`; only a push to `main` may start it"
    ]


@pytest.mark.parametrize(
    ("triggers", "condition", "where"),
    [
        (
            "  push:\n  pull_request:\n",
            "github.ref == format('refs/heads/{0}', github.event.repository.default_branch)",
            [],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n    types: [closed]\n",
            "github.event_name == 'push' || github.event.pull_request.merged",
            ["a pull request"],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n  workflow_dispatch:\n",
            "github.event_name == 'push' || github.event_name == 'workflow_dispatch'",
            [],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n    types: [closed]\n",
            "github.event_name == 'push' || github.event.action == 'closed'",
            ["a pull request"],
        ),
        ("  push:\n", "github.ref == vars.RELEASE_REF", []),
        (
            "  push:\n    branches: [main, 'release/v[0-9]+']\n",
            "github.ref == 'refs/heads/main' || github.ref == 'refs/heads/develop'",
            [],
        ),
        ("  push:\n    branches: [main, '!old/**']\n", "", []),
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "${{ !(github.event_name == 'workflow_dispatch') }}",
            ["a pull request"],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n  workflow_dispatch:\n",
            "${{ ! (github.event_name == 'workflow_dispatch') }}",
            ["a pull request"],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "${{ ! (github.event_name == 'workflow_dispatch' || github.event_name == 'schedule') }}",
            ["a pull request"],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "${{ github.event_name == 'push' && !(github.event.deleted) }}",
            [],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "${{ github.event_name == 'push' && !(github.event_name == 'push' && github.event.deleted) }}",
            [],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request_target:\n",
            "${{ github.event_name != 'pull_request' && !(github.event.deleted) }}",
            ["a pull request"],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n  pull_request_target:\n",
            "github.event_name != 'pull_request' && github.event_name != 'pull_request_target'",
            [],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "${{ ! (startsWith(github.event.head_commit.message, 'chore(')) && github.event_name == 'push' }}",
            [],
        ),
        (
            "  push:\n    branches: [main]\n  pull_request:\n",
            "${{ ! (startsWith(github.event.head_commit.message, 'Revert \"')) && github.event_name == 'push' }}",
            [],
        ),
    ],
)
def test_a_github_condition_is_read_as_github_runs_it(
    released: Path, triggers: str, condition: str, where: list[str]
) -> None:
    assert release_hits(released, {WORKFLOW: deploy(triggers, condition)}) == [
        f"{WORKFLOW}: job `ship` deploys to production on {way}; only a push to `main` may start it"
        for way in where
    ]


@pytest.mark.parametrize(
    ("job", "where"),
    [
        ("  only: ['/^main$/']\n", []),
        (
            "  rules:\n    - changes: [docs/**/*]\n      when: never\n"
            + "    - when: on_success\n",
            ["a push to any branch"],
        ),
        (
            '  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n'
            + "    - if: $CI_COMMIT_BRANCH != $CI_DEFAULT_BRANCH\n      when: never\n"
            + "    - when: on_success\n",
            ["a push to `develop`"],
        ),
    ],
)
def test_a_gitlab_job_is_read_as_gitlab_runs_it(
    released: Path, job: str, where: list[str]
) -> None:
    text = f"ship:\n  environment: production\n{job}"
    assert release_hits(released, {".gitlab-ci.yml": text}) == [
        f".gitlab-ci.yml: job `ship` deploys to production on {way}; only a push to `main` may start it"
        for way in where
    ]


def test_a_quoted_job_name_keeps_its_colon(released: Path) -> None:
    text = (
        '"deploy: production":\n  environment: production\n  only: [develop]\n'
        '"deploy: staging":\n  environment: staging\n  only: [develop]\n'
    )
    assert release_hits(released, {".gitlab-ci.yml": text}) == [
        ".gitlab-ci.yml: job `deploy: production` deploys to production on a push to `develop`; only a push to `main` may start it"
    ]


def test_split_pr_guards_across_needed_and_deploy_jobs_pass(released: Path) -> None:
    text = (
        "on:\n  push:\n    branches: [main]\n  pull_request:\n  pull_request_target:\n"
        "jobs:\n"
        "  test:\n    if: github.event_name != 'pull_request_target'\n"
        "  ship:\n    needs: test\n    environment: production\n"
        "    if: github.event_name != 'pull_request'\n"
    )
    assert release_hits(released, {WORKFLOW: text}) == []
    rollback = text.replace(
        "if: github.event_name != 'pull_request'\n",
        "if: ${{ !success() && github.event_name != 'pull_request' }}\n",
    )
    unhealthy = text.replace(
        "if: github.event_name != 'pull_request'\n",
        "if: ${{ !(success() && github.event_name != 'workflow_dispatch') && github.event_name != 'pull_request' }}\n",
    )
    for form in (rollback, unhealthy):
        assert release_hits(released, {WORKFLOW: form}) == [
            f"{WORKFLOW}: job `ship` deploys to production on a pull request; only a push to `main` may start it"
        ]


@pytest.mark.parametrize(
    ("name", "text", "way"),
    [
        (
            WORKFLOW,
            (
                "on:\n  push:\n    branches: [main, develop]\njobs:\n  ship:\n"
                "    if: github.ref == 'refs/heads/main'\n"
                "      || github.ref == 'refs/heads/develop'\n"
                "    environment: production\n"
            ),
            "a push to `develop`",
        ),
        (
            WORKFLOW,
            "on: {push: {branches: [develop]}}\njobs:\n  ship:\n    environment: production\n",
            "a push to `develop`",
        ),
        (
            WORKFLOW,
            (
                "on: {push: {branches: [main]}, pull_request: {}}\n"
                "jobs:\n  ship:\n    environment: production\n"
            ),
            "a pull request",
        ),
        (
            ".gitlab-ci.yml",
            (
                "ship:\n  environment: production\n  rules:\n"
                '    - if: $CI_COMMIT_BRANCH == "main"\n'
                '        || $CI_COMMIT_BRANCH == "develop"\n'
            ),
            "a push to `develop`",
        ),
    ],
    ids=[
        "folded-condition",
        "inline-triggers",
        "inline-pull-request",
        "gitlab-folded-rule",
    ],
)
def test_a_folded_condition_or_an_inline_trigger_mapping_is_read_whole(
    released: Path, name: str, text: str, way: str
) -> None:
    assert release_hits(released, {name: text}) == [
        f"{name}: job `ship` deploys to production on {way}; only a push to `main` may start it"
    ]
