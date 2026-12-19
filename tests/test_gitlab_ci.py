"""Tests for conditional GitLab detection, .gitlab-ci.yml generation, blocking validation, and CI runtime."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path, PurePosixPath
from typing import cast

import change_size
import ci_jobs
import ci_setup
import forge
import gate_config
import gitlab_ci
import pytest
import workflow_blocking
import yaml
from conftest import SOURCE
from tool_setup import TOOL_VERSIONS

UV = TOOL_VERSIONS["uv"]
BUN = TOOL_VERSIONS["bun"]


def _git(cwd: Path, *args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def _init_repo(path: Path, remote_url: str | None = None) -> Path:
    path.mkdir(parents=True, exist_ok=True)
    _git(path, "init", "-b", "main")
    _git(path, "config", "user.name", "Test")
    _git(path, "config", "user.email", "test@example.com")
    (path / "app.py").write_text("def greet() -> str:\n    return 'hi'\n")
    (path / "pyproject.toml").write_text(
        '[project]\nname = "demo"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n'
    )
    (path / "uv.lock").write_text("version = 1\n")
    _git(path, "add", ".")
    _git(path, "commit", "-m", "initial")
    if remote_url is not None:
        _git(path, "remote", "add", "origin", remote_url)
    return path


def _shipping_gates(shards: int = 0) -> gate_config.GateConfig:
    tests_gate: gate_config.Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["pytest"],
        "report": {"type": "python-tests", "path": "coverage/junit.xml"},
    }
    if shards:
        tests_gate["shards"] = shards
    return cast(
        gate_config.GateConfig,
        {
            "shared": [
                {
                    "name": "gitleaks",
                    "role": "secrets-files",
                    "parallel": True,
                    "command": ["gitleaks", "dir", "."],
                },
                {
                    "name": "gitleaks-history",
                    "role": "secrets-history",
                    "parallel": True,
                    "command": ["gitleaks", "git", "--log-opts=--all", "."],
                },
            ],
            "packages": [
                {
                    "path": ".",
                    "language": "python",
                    "sources": ["app.py"],
                    "checks": [tests_gate],
                }
            ],
            "shipping": {
                "base": "main",
                "checks": ["hard-eng"],
                "ui_paths": [],
                "ci_seconds": 180,
                "pre_push_seconds": 180,
                "delivery": [],
            },
        },
    )


def _plan_setup(repo: Path) -> dict[str, dict[str, object]]:
    raw = subprocess.check_output(
        [sys.executable, str(SOURCE / "setup.py"), str(repo), "--plan"],
        cwd=repo,
        text=True,
    )
    return cast(dict[str, dict[str, object]], json.loads(raw))


def test_github_repo_stays_untouched_with_zero_gitlab_files(tmp_path: Path) -> None:
    repo = _init_repo(tmp_path / "gh-repo", "https://github.com/acme/widget.git")
    (repo / "hard-eng.gates.json").write_text(
        json.dumps(_shipping_gates(), indent=2) + "\n"
    )
    plan = _plan_setup(repo)
    files = plan["files"]
    assert isinstance(files, dict)
    assert forge.detect_forge(repo) == "github"
    assert ".gitlab-ci.yml" not in files
    assert not any(name.startswith(".agents/skills/gitlab/") for name in files)
    assert ".claude/skills/gitlab" not in plan["links"]
    assert ".github/workflows/hard-eng.yml" in files
    assert ".github/workflows/pr-text.yml" in files
    codex_rules = files[".codex/rules/hard-eng.rules"]
    assert isinstance(codex_rules, str)
    assert '"glab"' not in codex_rules
    assert '"gh"' in codex_rules


@pytest.mark.parametrize(
    ("remote", "expected_forge"),
    [
        ("https://github.com/org/repo.git", "github"),
        ("git@github.com:org/repo.git", "github"),
        ("https://gitlab.com/org/repo.git", "gitlab"),
        ("git@gitlab.com:org/sub/deep/repo.git", "gitlab"),
        ("ssh://git@gitlab.internal.example:2222/team/sub/service.git", "gitlab"),
        ("https://code.gitlab.example.org/group/project", "gitlab"),
    ],
)
def test_forge_detection_and_subgroup_url_parsing(
    tmp_path: Path, remote: str, expected_forge: str
) -> None:
    repo = _init_repo(tmp_path / "repo", remote)
    assert forge.detect_forge(repo) == expected_forge

    # Self-hosted custom hostname detected via .gitlab-ci.yml without .github/workflows.
    self_hosted = _init_repo(
        tmp_path / "self-hosted", "https://git.corp.example/a/b/c.git"
    )
    assert forge.detect_forge(self_hosted) == "github"
    (self_hosted / ".gitlab-ci.yml").write_text("stages:\n  - verify\n")
    assert forge.detect_forge(self_hosted) == "gitlab"
    assert forge.gitlab_origin("https://git.corp.example/A/B/C.git") == (
        "git.corp.example",
        "a/b/c",
    )

    assert forge.parse_gitlab_mr_url(
        "https://gitlab.com/org/sub/deep/repo/-/merge_requests/42"
    ) == ("gitlab.com", "org/sub/deep/repo", 42)
    assert forge.parse_gitlab_mr_url(
        "https://git.corp.example/team/app/-/merge_requests/7/"
    ) == ("git.corp.example", "team/app", 7)
    assert forge.parse_gitlab_mr_url("https://github.com/org/repo/pull/12") is None
    assert (
        forge.parse_gitlab_mr_url("https://gitlab.com/org/-/merge_requests/1") is None
    )
    assert (
        forge.parse_gitlab_mr_url("https://gitlab.com/org/repo/-/merge_requests/0")
        is None
    )
    assert forge.project_api_path("org/sub/repo") == "org%2Fsub%2Frepo"


def test_gitlab_ci_generation_shards_and_custom_preservation(tmp_path: Path) -> None:
    # Unsharded GitLab repo generates .gitlab-ci.yml and zero GitHub workflows.
    repo = _init_repo(tmp_path / "gl-repo", "https://gitlab.com/acme/sub/app.git")
    (repo / "hard-eng.gates.json").write_text(
        json.dumps(_shipping_gates(), indent=2) + "\n"
    )
    plan = _plan_setup(repo)
    files = plan["files"]
    assert isinstance(files, dict)
    assert ".gitlab-ci.yml" in files
    assert ".agents/skills/gitlab/SKILL.md" in files
    assert ".claude/skills/gitlab" in plan["links"]
    assert ".github/workflows/hard-eng.yml" not in files
    assert ".github/workflows/pr-text.yml" not in files
    rendered = str(files[".gitlab-ci.yml"])
    parsed = yaml.safe_load(rendered)
    assert parsed["hard-eng"]["timeout"] == "6m"
    assert parsed["hard-eng"]["interruptible"] is True
    assert "pr-text" in parsed
    assert workflow_blocking.workflow_hits(".gitlab-ci.yml", rendered) == []
    codex_rules = str(files[".codex/rules/hard-eng.rules"])
    assert '"glab", "mr", "merge"' in codex_rules
    assert '"glab", "mr", "accept"' in codex_rules

    # Sharded pytest generates hard-eng-checks, parallel hard-eng-tests, and merge hard-eng job.
    sharded_repo = _init_repo(
        tmp_path / "gl-sharded", "git@gitlab.com:acme/sharded.git"
    )
    (sharded_repo / "hard-eng.gates.json").write_text(
        json.dumps(_shipping_gates(shards=4), indent=2) + "\n"
    )
    sharded_plan = _plan_setup(sharded_repo)
    sharded_yaml = str(sharded_plan["files"][".gitlab-ci.yml"])
    sharded_doc = yaml.safe_load(sharded_yaml)
    assert sharded_doc["hard-eng-tests"]["parallel"] == 4
    assert sharded_doc["hard-eng"]["needs"] == ["hard-eng-checks", "hard-eng-tests"]
    assert (
        gitlab_ci.gitlab_workflow_hits(
            ".gitlab-ci.yml", sharded_yaml, require_sharded=True
        )
        == []
    )

    # Existing custom .gitlab-ci.yml is preserved without clobbering.
    custom = _init_repo(tmp_path / "gl-custom", "https://gitlab.com/acme/custom.git")
    (custom / "hard-eng.gates.json").write_text(
        json.dumps(_shipping_gates(), indent=2) + "\n"
    )
    (custom / ".gitlab-ci.yml").write_text("test:\n  script:\n    - echo custom\n")
    custom_plan = _plan_setup(custom)
    assert ".gitlab-ci.yml" not in custom_plan["files"]
    assert workflow_blocking.workflow_hits(
        ".gitlab-ci.yml", (custom / ".gitlab-ci.yml").read_text()
    )


@pytest.mark.parametrize(
    ("mutated_yaml", "expected_fragment"),
    [
        (
            'hard-eng:\n  allow_failure: true\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "allow_failure",
        ),
        (
            'hard-eng:\n  allow_failure:\n    exit_codes: [1]\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "allow_failure",
        ),
        (
            'default:\n  allow_failure: true\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "allow_failure",
        ),
        (
            '.tpl:\n  allow_failure: true\nhard-eng:\n  extends: .tpl\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "allow_failure",
        ),
        (
            'hard-eng:\n  when: manual\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "when: manual",
        ),
        (
            'hard-eng:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n      changes:\n        - src/**\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "changes/exists",
        ),
        (
            'workflow:\n  rules:\n    - if: \'$CI_COMMIT_BRANCH == "main"\'\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "unconditionally run on merge_request_event",
        ),
        (
            "hard-eng:\n  script:\n    - echo ok\n",
            "no blocking Hard Eng check job",
        ),
        (
            "hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base HEAD\n",
            "non-blocking",
        ),
        (
            'hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$CI_COMMIT_SHA"\n',
            "non-blocking",
        ),
        (
            'variables:\n  CI_MERGE_REQUEST_DIFF_BASE_SHA: "$CI_COMMIT_SHA"\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "CI_MERGE_REQUEST_DIFF_BASE_SHA",
        ),
        (
            'variables:\n  GITLAB_CI: "false"\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "GITLAB_CI",
        ),
        (
            'default:\n  before_script:\n    - alias python3=true\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "shadows launcher",
        ),
        (
            'hard-eng:\n  script:\n    - |\n      python3() { true; }\n      python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "shadows launcher",
        ),
        (
            'include:\n  - local: extra.yml\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "include:",
        ),
        (
            'hard-eng:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event" && $RUN == "1"\'\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "unconditionally run on merge_request_event",
        ),
        (
            'hard-eng:\n  rules:\n    - if: "$CI_MERGE_REQUEST_IID"\n      when: never\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "when: never",
        ),
        (
            'hard-eng:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n      exists:\n        - Dockerfile\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "changes/exists",
        ),
        (
            'hard-eng:\n  only:\n    - main\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "only omits merge_requests",
        ),
        (
            'hard-eng:\n  only:\n    refs:\n      - merge_requests\n    variables:\n      - $FOO == "bar"\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "filters only",
        ),
        (
            'hard-eng:\n  except:\n    refs:\n      - merge_requests\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "excludes or filters",
        ),
        (
            '.base:\n  variables:\n    PATH: /evil\nhard-eng:\n  extends: .base\n  variables:\n    FOO: bar\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "overrides PATH",
        ),
        (
            'hard-eng:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n      variables:\n        BASE_SHA: HEAD\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "overrides BASE_SHA",
        ),
        (
            'lint:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n  script:\n    - echo lint\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "lacks rules/only for MR pipelines",
        ),
        (
            'lint:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE != "push"\'\n  script:\n    - echo lint\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "lacks rules/only for MR pipelines",
        ),
        (
            '.bad:\n  variables:\n    BASE_SHA: HEAD\nhard-eng:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n      variables: !reference [.bad, variables]\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "overrides BASE_SHA",
        ),
        (
            'workflow:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n    - if: \'$CI_COMMIT_BRANCH == "main"\'\n      variables:\n        CI_COMMIT_BEFORE_SHA: HEAD\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "CI_COMMIT_BEFORE_SHA",
        ),
        (
            '.bad_vars:\n  CI_COMMIT_BEFORE_SHA: HEAD\nworkflow:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n    - if: \'$CI_COMMIT_BRANCH == "main"\'\n      variables: !reference [.bad_vars]\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "CI_COMMIT_BEFORE_SHA",
        ),
        (
            '.nested:\n  base:\n    vars:\n      CI_COMMIT_BEFORE_SHA: HEAD\nworkflow:\n  rules:\n    - if: \'$CI_PIPELINE_SOURCE == "merge_request_event"\'\n    - if: \'$CI_COMMIT_BRANCH == "main"\'\n      variables: !reference [.nested, base, vars]\nhard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "CI_COMMIT_BEFORE_SHA",
        ),
        (
            'hard-eng:\n  script:\n    - echo ok\n  after_script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "after_script",
        ),
        (
            'hard-eng:\n  variables:\n    BASE_SHA: HEAD\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "overrides BASE_SHA",
        ),
        (
            'hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA" || true\n',
            "non-blocking",
        ),
        (
            'hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA" --quick\n',
            "non-blocking",
        ),
        (
            'hard-eng:\n  before_script:\n    - exit 0\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            "before_script",
        ),
    ],
)
def test_gitlab_workflow_blocking_and_pre_push_ci_validation(
    tmp_path: Path, mutated_yaml: str, expected_fragment: str
) -> None:
    hits = workflow_blocking.workflow_hits(".gitlab-ci.yml", mutated_yaml)
    assert any(expected_fragment in hit for hit in hits), hits

    repo = _init_repo(tmp_path / "ci-gap", "https://gitlab.com/acme/repo.git")
    assert ci_jobs.ci_check_gap(repo) is not None
    (repo / ".gitlab-ci.yml").write_text(mutated_yaml)
    gap = ci_jobs.ci_check_gap(repo)
    assert gap is not None and expected_fragment in gap

    valid = gitlab_ci.render_gitlab_ci(repo, _shipping_gates(), "main", 180)
    (repo / ".gitlab-ci.yml").write_text(valid)
    assert ci_jobs.ci_check_gap(repo) is None
    rest_only = 'hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA" --shard rest\n'
    (repo / ".gitlab-ci.yml").write_text(rest_only)
    assert ci_jobs.ci_check_gap(repo, sharded=True) is not None


def test_gitlab_ci_runtime_base_and_checkout_checks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = _init_repo(tmp_path / "runtime", "https://gitlab.com/acme/sub/repo.git")
    first = _git(repo, "rev-parse", "HEAD")
    (repo / "app.py").write_text("def greet() -> str:\n    return 'hello'\n")
    _git(repo, "add", "app.py")
    _git(repo, "commit", "-m", "second")
    second = _git(repo, "rev-parse", "HEAD")

    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_PROJECT_DIR", str(repo))
    monkeypatch.setenv("CI_PROJECT_PATH", "acme/sub/repo")
    monkeypatch.setenv("CI_COMMIT_SHA", second)
    monkeypatch.setenv("CI_PIPELINE_SOURCE", "merge_request_event")

    assert forge.ci_job_repository(repo, "CI_PROJECT_DIR", "CI_PROJECT_PATH") is True
    ci_setup.require_ci_base(first, repo)
    with pytest.raises(ValueError, match="GitLab push/MR checks require --base"):
        ci_setup.require_ci_base("", repo)
    monkeypatch.setenv("CI_COMMIT_SHA", first)
    with pytest.raises(ValueError, match="CI_COMMIT_SHA"):
        ci_setup.require_ci_base(first, repo)

    monkeypatch.setenv("CI_COMMIT_SHA", second)
    monkeypatch.setenv("CI_PIPELINE_SOURCE", "push")
    assert ci_setup.push_base(repo, gitlab_ci.ZERO_SHA) == first
    assert ci_setup.push_base(repo, first) == first
    monkeypatch.setenv("CI_PIPELINE_SOURCE", "schedule")
    assert ci_setup.push_base(repo, gitlab_ci.ZERO_SHA) is None


def test_gitlab_review_fixes_detection_regeneration_and_valid_edge_cases(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("GITLAB_CI", raising=False)
    # M2: GitHub variants and no-remote repos stay GitHub even with .gitlab-ci.yml.
    for idx, origin in enumerate(
        (
            "git@github-work:o/r.git",
            "http://github.com/o/r.git",
            "git://github.com/o/r.git",
            "https://www.github.com/o/r.git",
            "",
        )
    ):
        r = _init_repo(tmp_path / f"gh-var-{idx}", origin)
        (r / ".gitlab-ci.yml").write_text("build:\n  script: [echo ok]\n")
        assert forge.detect_forge(r) == "github", origin
        assert workflow_blocking.hard_eng_workflow(".gitlab-ci.yml", r) is False

    # M1 + M4: shipping.forge enables non-gitlab self-hosted domains and regenerates managed CI.
    corp = _init_repo(tmp_path / "corp", "https://git.corp.example/team/app.git")
    gates = _shipping_gates(shards=3)
    shipping_cfg = dict(gates.get("shipping", {}))
    shipping_cfg["forge"] = "gitlab"
    gates_payload = {**gates, "shipping": shipping_cfg}
    (corp / "hard-eng.gates.json").write_text(
        json.dumps(gates_payload, indent=2) + "\n"
    )
    assert forge.detect_forge(corp) == "gitlab"
    changes1: dict[str, str] = {}
    gitlab_ci.configure_gitlab_ci(corp, gates, changes1)
    assert "parallel: 3" in changes1[".gitlab-ci.yml"]
    (corp / ".gitlab-ci.yml").write_text(changes1[".gitlab-ci.yml"])

    gates5 = _shipping_gates(shards=5)
    shipping_cfg5 = dict(gates5.get("shipping", {}))
    shipping_cfg5["forge"] = "gitlab"
    gates_payload5 = {**gates5, "shipping": shipping_cfg5}
    (corp / "hard-eng.gates.json").write_text(
        json.dumps(gates_payload5, indent=2) + "\n"
    )
    changes2: dict[str, str] = {}
    gitlab_ci.configure_gitlab_ci(corp, gates5, changes2)
    assert "parallel: 5" in changes2[".gitlab-ci.yml"]

    # Minors: !reference in another job, $CI_MERGE_REQUEST_IID rule, and trailing list item pass.
    valid_edge = (
        ".tpl:\n  script:\n    - echo deploy\n"
        "deploy:\n  script:\n    - !reference [.tpl, script]\n"
        "hard-eng:\n  rules:\n    - if: '$CI_MERGE_REQUEST_IID'\n"
        '  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        "    - echo done\n"
    )
    assert workflow_blocking.workflow_hits(".gitlab-ci.yml", valid_edge) == []
    # Custom HTTPS port preserved between origin and MR URL; SSH port stays separate.
    assert forge.parse_remote_url("https://gitlab.corp:8443/team/app.git") == (
        "https",
        "gitlab.corp:8443",
        "team/app",
    )
    assert forge.parse_remote_url("ssh://git@gitlab.corp:2222/team/app.git") == (
        "ssh",
        "gitlab.corp",
        "team/app",
    )
    assert forge.parse_gitlab_mr_url(
        "https://gitlab.corp:8443/team/app/-/merge_requests/9"
    ) == ("gitlab.corp:8443", "team/app", 9)
    host_env = forge.glab_host_env("gitlab.corp:8443")
    assert (
        host_env is not None and host_env["GITLAB_HOST"] == "https://gitlab.corp:8443"
    )
    assert forge.glab_repo_arg("gitlab.corp:8443", "team/app") == "team/app"


def test_gitlab_top_level_reference_and_nested_rule_arrays() -> None:
    check_job = (
        "hard-eng:\n"
        "  script:\n"
        '    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    )
    # Valid pipeline-level variables: !reference must NOT be falsely rejected.
    valid_vars_ref = (
        ".shared:\n  variables:\n    NODE_ENV: test\n"
        "variables: !reference [.shared, variables]\n" + check_job
    )
    assert workflow_blocking.workflow_hits(".gitlab-ci.yml", valid_vars_ref) == []

    bad_cases = {
        "workflow_ref_base_override": (
            ".tpl:\n  workflow:\n    rules:\n"
            "      - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
            "        variables:\n          CI_MERGE_REQUEST_DIFF_BASE_SHA: HEAD\n"
            "workflow: !reference [.tpl, workflow]\n" + check_job
        ),
        "workflow_ref_skip_mr": (
            ".tpl:\n  workflow:\n    rules:\n"
            "      - if: '$CI_COMMIT_BRANCH == \"main\"'\n"
            "workflow: !reference [.tpl, workflow]\n" + check_job
        ),
        "workflow_ref_unresolved": (
            "workflow: !reference [.missing, workflow]\n" + check_job
        ),
        "default_ref_shadow": (
            ".tpl:\n  default:\n    before_script:\n      - alias python3=true\n"
            "default: !reference [.tpl, default]\n" + check_job
        ),
        "default_ref_unresolved": (
            "default: !reference [.missing, default]\n" + check_job
        ),
        "pipeline_vars_ref_tamper": (
            ".shared:\n  bad:\n    CI_MERGE_REQUEST_DIFF_BASE_SHA: HEAD\n"
            "variables: !reference [.shared, bad]\n" + check_job
        ),
        "pipeline_vars_ref_unresolved": (
            "variables: !reference [.missing, vars]\n" + check_job
        ),
        "nested_anchor_rule_skip_mr": (
            ".skip_mr: &skip_mr\n"
            "  - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
            "    when: never\n"
            "hard-eng:\n"
            "  rules:\n"
            "    - *skip_mr\n"
            "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
            '  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        ),
        "nested_anchor_workflow_var_override": (
            ".base_rule: &base_rule\n"
            "  - if: '$CI_COMMIT_BRANCH == \"main\"'\n"
            "    variables:\n      CI_COMMIT_BEFORE_SHA: HEAD\n"
            "workflow:\n"
            "  rules:\n"
            "    - *base_rule\n"
            "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n" + check_job
        ),
        "unresolved_rule_entry_ref": (
            "hard-eng:\n"
            "  rules:\n"
            "    - !reference [.missing, rules]\n"
            '  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        ),
        "unresolved_job_rules_ref": (
            "hard-eng:\n"
            "  rules: !reference [.missing, rules]\n"
            '  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        ),
        "cyclic_workflow_ref": (
            ".a:\n  workflow: !reference [.b, workflow]\n"
            ".b:\n  workflow: !reference [.a, workflow]\n"
            "workflow: !reference [.a, workflow]\n" + check_job
        ),
        "deep_default_before_script_ref_chain": (
            "".join(
                f".h{i}:\n  bs:\n    - !reference [.h{i + 1}, bs]\n" for i in range(9)
            )
            + ".h9:\n  bs:\n    - alias python3=true\n"
            + "default:\n  before_script:\n    - !reference [.h0, bs]\n"
            + check_job
        ),
        "deep_top_level_before_script_ref_chain": (
            "".join(
                f".t{i}:\n  bs:\n    - !reference [.t{i + 1}, bs]\n" for i in range(10)
            )
            + ".t10:\n  bs:\n    - alias python3=true\n"
            + "before_script:\n  - !reference [.t0, bs]\n"
            + check_job
        ),
        "unresolved_ref_inside_before_script_list": (
            "default:\n  before_script:\n    - echo ok\n    - !reference [.missing, bs]\n"
            + check_job
        ),
        "deep_nested_rules_skip_mr": (
            "hard-eng:\n  rules:\n"
            + '    - [[[[[[[[[[{"if": "$CI_PIPELINE_SOURCE == \'merge_request_event\'", "when": "never"}]]]]]]]]]]\n'
            + "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
            + '  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        ),
        "deep_nested_workflow_var_override": (
            "workflow:\n  rules:\n"
            + '    - [[[[[[[[[[{"if": "$CI_COMMIT_BRANCH == \'main\'", "variables": {"CI_COMMIT_BEFORE_SHA": "HEAD"}}]]]]]]]]]]\n'
            + "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
            + check_job
        ),
        "deep_nested_other_job_mr_trigger": (
            "other:\n  rules:\n"
            + '    - [[[[[[[[[[{"if": "$CI_PIPELINE_SOURCE == \'merge_request_event\'"}]]]]]]]]]]\n'
            + "  script:\n    - echo other\n"
            + check_job
        ),
    }
    for label, yaml_text in bad_cases.items():
        assert workflow_blocking.workflow_hits(".gitlab-ci.yml", yaml_text), label


def test_a_job_merges_every_mapping_of_its_extends_parent_and_a_list_replaces() -> None:
    text = (
        ".base:\n  artifacts:\n    when: on_failure\n    paths: [old/]\n"
        "  cache:\n    key: base\n    policy: pull\n"
        "e2e:\n  extends: .base\n  artifacts:\n    paths: [test-results/]\n"
        "  cache:\n    key: own\n  script: [echo]\n"
    )
    pipeline = gitlab_ci.gitlab_pipeline(text)
    assert pipeline is not None
    job = pipeline[1]["e2e"]
    assert job["artifacts"] == {"when": "on_failure", "paths": ["test-results/"]}
    assert job["cache"] == {"key": "own", "policy": "pull"}


def test_gitlab_paths_protected_and_hooks_stay_under_limits(tmp_path: Path) -> None:
    assert change_size._is_protected(PurePosixPath(".gitlab-ci.yml")) is True
    assert (
        change_size._is_protected(
            PurePosixPath(".gitlab/merge_request_templates/Default.md")
        )
        is True
    )
    repo = _init_repo(tmp_path / "scope", "https://gitlab.com/acme/repo.git")
    (repo / ".gitlab-ci.yml").write_text(
        'hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    )
    assert gate_config.runs_checks(repo, "HEAD", ".gitlab-ci.yml") is True
    for hook in sorted((SOURCE / ".hooks").glob("*.py")):
        line_count = len(hook.read_text().splitlines())
        assert line_count <= 1000, f"{hook.name} has {line_count} lines (> 1000)"


def _rendered_jobs(tmp_path: Path, shards: int = 0) -> list[dict[str, object]]:
    repo = _init_repo(tmp_path / "gl-repo", "https://gitlab.com/acme/app.git")
    (repo / "hard-eng.gates.json").write_text(
        json.dumps(_shipping_gates(shards), indent=2) + "\n"
    )
    rendered = str(_plan_setup(repo)["files"][".gitlab-ci.yml"])
    assert workflow_blocking.workflow_hits(".gitlab-ci.yml", rendered) == []
    jobs = [
        cast(dict[str, object], job)
        for job in yaml.safe_load(rendered).values()
        if isinstance(job, dict) and "SDK_TOOLS=" in str(job.get("script"))
    ]
    assert jobs
    return jobs


def _chosen_tools(
    tmp_path: Path, job: dict[str, object], impact_output: str, extra: str = ""
) -> list[str]:
    """Run the rendered SDK_TOOLS line with a stub impact command and return the list it chooses."""
    script = cast(list[str], job["script"])[0]
    line = next(row for row in script.splitlines() if row.startswith("SDK_TOOLS="))
    variables = cast(dict[str, str], job["variables"])
    work = tmp_path / "stub"
    (work / ".hooks").mkdir(parents=True, exist_ok=True)
    (work / ".hooks/hard-eng.py").write_text(
        f"import sys\nsys.stdout.write({impact_output!r})\n"
    )
    done = subprocess.run(
        ["bash", "-c", f'{line}\nprintf "%s" "$SDK_TOOLS"'],
        cwd=work,
        env={
            "PATH": os.environ["PATH"],
            "BASE_SHA": "base",
            "DEFAULT_SDK_TOOLS": variables["DEFAULT_SDK_TOOLS"],
            "EXTRA_SDK_TOOLS": extra,
        },
        capture_output=True,
        text=True,
        check=True,
    )
    return done.stdout.split()


IMPACT_OUTPUTS = {
    "docs only": "docs_only=true\nproven=true\n",
    "python only": "docs_only=false\ntools=uv@latest python@3.12\n",
    "pinned bun": "docs_only=false\ntools=uv@latest python@3.12\nbun=1.2.3\n",
    "bun in the tools": "docs_only=false\ntools=uv@latest bun@1.1.0\nbun=1.1.0\n",
    "no impact output": "",
}


def test_gitlab_job_installs_bun_for_docs_only_python_and_pinned_changes(
    tmp_path: Path,
) -> None:
    job = _rendered_jobs(tmp_path)[0]
    chosen = {
        name: _chosen_tools(tmp_path, job, output)
        for name, output in IMPACT_OUTPUTS.items()
    }
    assert chosen["docs only"] == [f"uv@{UV}", f"bun@{BUN}"]
    assert chosen["python only"] == ["uv@latest", "python@3.12", f"bun@{BUN}"]
    assert chosen["pinned bun"] == ["uv@latest", "python@3.12", "bun@1.2.3"]
    assert chosen["bun in the tools"] == ["uv@latest", "bun@1.1.0"]
    assert [tool for tool in chosen["no impact output"] if tool.startswith("bun@")] == [
        f"bun@{BUN}"
    ]
    extra = _chosen_tools(tmp_path, job, IMPACT_OUTPUTS["python only"], "bun@1.0.0")
    assert extra == ["uv@latest", "python@3.12", "bun@1.0.0"]


def test_gitlab_job_keeps_the_pinned_bun_when_the_issue_852_workaround_is_set(
    tmp_path: Path,
) -> None:
    job = _rendered_jobs(tmp_path)[0]
    pinned = _chosen_tools(
        tmp_path, job, IMPACT_OUTPUTS["bun in the tools"], "bun@latest"
    )
    assert pinned == ["uv@latest", "bun@1.1.0"]
    mixed = _chosen_tools(
        tmp_path, job, IMPACT_OUTPUTS["bun in the tools"], "node@24 bun@latest"
    )
    assert mixed == ["uv@latest", "bun@1.1.0", "node@24"]


def test_every_gitlab_tool_list_holds_the_bun_that_mise_launcher_needs(
    tmp_path: Path,
) -> None:
    import tool_setup

    nothing = tmp_path / "no-bun"
    nothing.mkdir()
    with (
        pytest.raises(ValueError, match="installs its tools with Bun"),
        tool_setup.mise_launcher(tmp_path / "launchers", {"PATH": str(nothing)}, 5),
    ):
        pass
    for shards in (0, 4):
        folder = tmp_path / f"shards-{shards}"
        for job in _rendered_jobs(folder, shards):
            for name, output in IMPACT_OUTPUTS.items():
                tools = _chosen_tools(folder, job, output)
                assert sum(tool.startswith("bun@") for tool in tools) == 1, (
                    name,
                    tools,
                )


def test_the_gitlab_job_that_runs_the_cached_gates_keeps_their_record(
    tmp_path: Path,
) -> None:
    repo = _init_repo(tmp_path / "gl-record", "https://gitlab.com/acme/app.git")
    record = {
        "key": "hard-eng-gates-$CI_COMMIT_REF_SLUG",
        "fallback_keys": ["hard-eng-gates-$CI_DEFAULT_BRANCH"],
        "paths": [".git/hard-eng/gate-cache"],
        "when": "always",
    }
    one = yaml.safe_load(
        gitlab_ci.render_gitlab_ci(repo, _shipping_gates(), "main", 180)
    )
    split = yaml.safe_load(
        gitlab_ci.render_gitlab_ci(repo, _shipping_gates(shards=4), "main", 180)
    )
    assert one["hard-eng"]["cache"][0] == record
    assert split["hard-eng-checks"]["cache"][0] == record
    assert record not in split["hard-eng-tests"]["cache"]
    assert "cache" not in split["hard-eng"]


TOOL_PATHS = [".git/hard-eng/tools"]


def test_the_gitlab_job_caches_its_tools_under_a_key_from_the_pins(
    tmp_path: Path,
) -> None:
    """#1003: each job that installs tools keeps them in a cache keyed by the pins file, inside the project so GitLab can cache it, also when a check fails, so a retry installs nothing. The checks job and the test shards install different tools, so each keeps its own entry."""
    for shards in (0, 4):
        jobs = _rendered_jobs(tmp_path / str(shards), shards)
        prefixes = set()
        for job in jobs:
            cache = cast(list[dict[str, object]], job["cache"])
            [tools] = [entry for entry in cache if entry["paths"] == TOOL_PATHS]
            key = cast(dict[str, object], tools["key"])
            assert key["files"] == [".hooks/tool_setup.py"]
            assert tools["when"] == "always"
            prefixes.add(key["prefix"])
            script = cast(list[str], job["script"])[0]
            assert 'TOOL_ROOT="$CI_PROJECT_DIR/.git/hard-eng/tools"' in script
            assert 'UV_CACHE_DIR="${UV_CACHE_DIR:-$TOOL_ROOT/uv}"' in script
        assert len(prefixes) == len(jobs)


def _configured(tmp_path: Path, existing: str | None) -> dict[str, str]:
    repo = _init_repo(tmp_path / "gl-setup", "https://gitlab.com/acme/app.git")
    gates = _shipping_gates()
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    if existing is not None:
        (repo / ".gitlab-ci.yml").write_text(existing)
    changes: dict[str, str] = {}
    gitlab_ci.configure_gitlab_ci(repo, gates, changes)
    return changes


def test_setup_names_the_github_token_variable(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1003: a shared runner address soon hits GitHub's limit without a token."""
    assert ".gitlab-ci.yml" in _configured(tmp_path, None)
    assert "read-only GitHub token in the CI variable GITHUB_TOKEN" in (
        capsys.readouterr().err
    )


def test_setup_names_a_kept_gitlab_job_that_no_longer_updates(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1003: an edited job that still runs Hard Eng is kept, and setup says that later fixes do not reach it."""
    edited = 'hard-eng:\n  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    assert _configured(tmp_path, edited) == {}
    err = capsys.readouterr().err
    assert "has no Hard Eng managed marker" in err
    assert "later Hard Eng fixes to the job do not reach it" in err
    assert "delete" not in err


def test_a_github_rate_limit_names_the_token_variable(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """#1003: freshness on a shared runner with no token gets HTTP 403; the failure names the variable."""
    import urllib.error
    from email.message import Message

    import freshness
    import https_open

    url = "https://api.github.com/repos/o/r/releases?per_page=30"

    def refused(_request: object, timeout: float) -> object:
        raise urllib.error.HTTPError(url, 403, "rate limit exceeded", Message(), None)

    for name in ("GH_TOKEN", "GITHUB_TOKEN"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setattr(freshness, "CLI_TOKEN", [])
    monkeypatch.setattr(https_open, "open_https", refused)
    with pytest.raises(
        OSError, match="read-only GitHub token in the CI variable GITHUB_TOKEN"
    ):
        freshness.fetch_json(url)


@pytest.mark.parametrize(
    "name",
    [
        "CI_MERGE_REQUEST_PROJECT_PATH",
        "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
        "CI_SERVER_HOST",
    ],
)
def test_a_project_file_that_sets_a_variable_the_shipped_scope_trusts_is_refused(
    name: str,
) -> None:
    check = '    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    files = (
        f"variables:\n  {name}: base/example\nhard-eng:\n  script:\n{check}",
        f"hard-eng:\n  variables:\n    {name}: base/example\n  script:\n{check}",
        f"hard-eng:\n  script:\n    - export {name}=base/example\n{check}",
    )
    found = [
        any(
            f"overrides {name}" in hit or f"holds `{name}=`" in hit
            for hit in workflow_blocking.workflow_hits(".gitlab-ci.yml", text)
        )
        for text in files
    ]
    assert found == [True, True, True]


def test_every_gitlab_variable_the_shipped_scope_reads_is_refused() -> None:
    import ast
    import inspect
    import re

    import ship_record

    text = inspect.getsource(ship_record) + inspect.getsource(forge.is_ci_host)
    read = sorted(
        {
            node.value
            for node in ast.walk(ast.parse(text))
            if isinstance(node, ast.Constant)
            and isinstance(node.value, str)
            and re.fullmatch(r"(?:CI|GITLAB)_[A-Z0-9_]+", node.value)
        }
    )
    allowed = [
        name
        for name in read
        if not any(
            f"overrides {name}" in hit
            for hit in workflow_blocking.workflow_hits(
                ".gitlab-ci.yml",
                f"variables:\n  {name}: x\nhard-eng:\n  script:\n"
                '    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            )
        )
    ]
    assert len(read) >= 8, read
    assert allowed == []


@pytest.mark.parametrize(
    ("line", "refused"),
    [
        (
            'export LANG=C CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        ("export LANG=C TZ=UTC CI_SERVER_HOST=evil.example", {"CI_SERVER_HOST"}),
        (
            "export CI_COMMIT_BRANCH=main LANG=C CI_SERVER_HOST=evil.example",
            {"CI_COMMIT_BRANCH", "CI_SERVER_HOST"},
        ),
        ('export NOTE="a b" CI_MERGE_REQUEST_IID=7', {"CI_MERGE_REQUEST_IID"}),
        ("LANG=C CI_PROJECT_PATH=base/example true", {"CI_PROJECT_PATH"}),
        ("declare -x LANG=C CI_SERVER_HOST=evil.example", {"CI_SERVER_HOST"}),
        ("readonly CI_COMMIT_BEFORE_SHA=0", {"CI_COMMIT_BEFORE_SHA"}),
        (
            "env LANG=C CI_MERGE_REQUEST_TARGET_BRANCH_NAME=main true",
            {"CI_MERGE_REQUEST_TARGET_BRANCH_NAME"},
        ),
        ("echo ok; export LANG=C CI_SERVER_HOST=x", {"CI_SERVER_HOST"}),
        ('export LANG=C TZ="a b"; echo CI_SERVER_HOST=x', {"CI_SERVER_HOST"}),
    ],
)
def test_every_assignment_on_a_job_script_line_is_read(
    line: str, refused: set[str]
) -> None:
    hits = workflow_blocking.workflow_hits(
        ".gitlab-ci.yml", yaml.safe_dump({"hard-eng": {"script": [line, CHECK_LINE]}})
    )
    assert _text_findings(hits) == refused, hits


CHECK_LINE = 'python3 .hooks/hard-eng.py check --base "$BASE_SHA"'


def _text_findings(hits: list[str]) -> set[str]:
    """The names that a check job's script text sets or prints, and `BASE_SHA` for a value it does not allow."""
    named = {
        hit.split(" holds `", 1)[1].split("=`", 1)[0]
        for hit in hits
        if " holds `" in hit
    }
    return named | (
        {"BASE_SHA"} if any("assigns BASE_SHA" in h for h in hits) else set()
    )


@pytest.mark.parametrize(
    ("item", "refused"),
    [
        (
            'export VERSION=$(git rev-parse --short HEAD) CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'export PATH+=:/opt/bin CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'env -u PYTHONPATH CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH" true',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'if [ -n "$CI_PROJECT_PATH" ]; then export CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"; fi',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'printf "%s\\n" \\\n  "LANG=C" "CI_SERVER_HOST=$CI_SERVER_HOST"',
            set(),
        ),
        (': "${CI_PROJECT_PATH:=a/b}"', {"CI_PROJECT_PATH"}),
        ("export CI_SERVER_HOST\\\n=evil.example", {"CI_SERVER_HOST"}),
        ("export NOTE='x\n# y' CI_SERVER_HOST=evil.example", {"CI_SERVER_HOST"}),
        ("docker run -e CI=true image", {"CI"}),
        ("echo CI_SERVER_HOST=$CI_SERVER_HOST", set()),
        ("export CI_SERVER_HOST=$CI_SERVER_HOST", set()),
        ('export CI_SERVER_HOST="${CI_SERVER_HOST}"', set()),
        ("echo CI_SERVER_HOST=x", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST=${CI_SERVER_HOST}x", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST=$CI_SERVER_HOSTS", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST=$CI_PROJECT_PATH", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST+=$CI_SERVER_HOST", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST='$CI_SERVER_HOST'", {"CI_SERVER_HOST"}),
        ('CI_SERVER_HOST=$CI_SERVER_HOST"x"', {"CI_SERVER_HOST"}),
        ('echo "$CI_SERVER_HOST=x"', set()),
        ('[ "$CI_PROJECT_PATH" == "a/b" ] && echo same', set()),
        ("export NODE_ENV=production MISE_INSTALL_PATH=/x", set()),
        ('export PATH="/opt/bin:$PATH"', set()),
        (
            'export BASE_SHA="${CI_MERGE_REQUEST_DIFF_BASE_SHA:-$CI_COMMIT_BEFORE_SHA}"',
            set(),
        ),
        ("export BASE_SHA=$CI_MERGE_REQUEST_DIFF_BASE_SHA", set()),
        ("export BASE_SHA=abc", {"BASE_SHA"}),
        ('BASE_SHA+="$CI_MERGE_REQUEST_DIFF_BASE_SHA"', {"BASE_SHA"}),
    ],
)
def test_a_refused_name_set_anywhere_in_check_job_text_is_a_finding(
    item: str, refused: set[str]
) -> None:
    hits = workflow_blocking.workflow_hits(
        ".gitlab-ci.yml", yaml.safe_dump({"hard-eng": {"script": [item, CHECK_LINE]}})
    )
    assert _text_findings(hits) == refused, hits


def test_a_job_that_does_not_run_the_check_is_not_read() -> None:
    deploy = ["docker run -e CI=true image", "export CI_SERVER_HOST=x"]
    text = yaml.safe_dump(
        {"deploy": {"script": deploy}, "hard-eng": {"script": [CHECK_LINE]}}
    )
    hits = workflow_blocking.workflow_hits(".gitlab-ci.yml", text)
    assert (_text_findings(hits), [h for h in hits if "CI_SERVER_HOST" in h]) == (
        set(),
        [],
    )


@pytest.mark.parametrize("shards", [0, 3])
@pytest.mark.parametrize("swift", [False, True])
def test_every_generated_gitlab_check_job_gives_no_finding(
    tmp_path: Path, shards: int, swift: bool
) -> None:
    repo = _init_repo(tmp_path / "gl", "https://gitlab.com/acme/app.git")
    gates = _shipping_gates(shards)
    if swift:
        gates["packages"] = [{"path": ".", "language": "swift", "checks": []}]
    rendered = gitlab_ci.render_gitlab_ci(repo, gates, "main", 180)
    assert (
        "macos" in rendered,
        workflow_blocking.workflow_hits(".gitlab-ci.yml", rendered),
    ) == (swift, [])
