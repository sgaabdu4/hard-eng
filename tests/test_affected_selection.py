"""Affected selection checks the packages a change reaches and nothing else."""

import json
import sys
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import gate_config
import pytest
import shipping
import update
from conftest import commit, git, plan_document
from gate_config import Gate, GateConfig, Group, affected_groups, parse_config
from test_updates import select_release


@pytest.mark.parametrize(
    "changed,expected",
    [
        ("lib/a.py", ["lib", "app", "site", "."]),
        ("app/a.py", ["app", "site", "."]),
        ("other/a.py", ["other", "."]),
        ("README.md", ["."]),
        ("AGENTS.md", ["."]),
        ("CLAUDE.md", ["."]),
        (".agents/skills/x.md", ["."]),
        (".agents/skills/he/x.md", ["lib", "app", "site", "other", "."]),
        (".github/dependabot.yml", ["lib", "app", "site", "other", "."]),
        (".github/workflows/x.yml", ["."]),
        ("lib/README.md", ["."]),
        ("docs/notes/x.md", ["."]),
        ("site/content/post.md", ["site", "."]),
        (".hooks/a.py", ["lib", "app", "site", "other", "."]),
        ("PLAN.md", ["."]),
        ("features/task/PLAN.md", ["."]),
        ("docs/PLAN.md", ["."]),
    ],
)
def test_changed_package_includes_transitive_dependents_and_shared(
    repository: Path, changed: str, expected: list[str]
) -> None:
    groups: list[Group] = [
        {"path": "lib", "checks": [], "depends_on": []},
        {"path": "app", "checks": [], "depends_on": ["lib"]},
        {"path": "site", "checks": [], "depends_on": ["app"], "language": "javascript"},
        {"path": "other", "checks": [], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    path = repository / changed
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("change")
    for name in ("PLAN.md", "features/task/PLAN.md"):
        plan = repository / name
        plan.parent.mkdir(parents=True, exist_ok=True)
        plan.write_text("Task plan\n")
    assert [g["path"] for g in affected_groups(repository, groups, "HEAD")] == expected


def test_pre_push_scope_checks_changed_packages_without_dependents(
    repository: Path,
) -> None:
    install: Gate = {"name": "install", "command": ["true"], "role": "lockfiles"}
    groups: list[Group] = [
        {
            "path": ".",
            "checks": [install, {"name": "t", "command": ["true"]}],
            "depends_on": [],
        },
        {"path": "lib", "checks": [], "depends_on": []},
        {"path": "app", "checks": [], "depends_on": ["lib"]},
        {"path": ".", "checks": []},
    ]
    (repository / "lib").mkdir()
    (repository / "lib/a.py").write_text("change")
    assert affected_groups(repository, groups, "HEAD", dependents=False) == [
        {**groups[0], "checks": [install]},
        groups[1],
        groups[-1],
    ]
    assert [g["path"] for g in affected_groups(repository, groups, "HEAD")] == [
        ".",
        "lib",
        "app",
        ".",
    ]


def test_root_dart_analysis_fetches_nested_dart_packages_under_pre_push(
    repository: Path,
) -> None:
    pub: Gate = {"name": "lockfile", "command": ["true"], "role": "lockfiles"}
    tests: Gate = {"name": "tests", "command": ["true"], "role": "tests"}
    groups: list[Group] = [
        {"path": ".", "language": "dart", "checks": [pub, tests], "depends_on": []},
        {"path": "pkg", "language": "dart", "checks": [pub, tests], "depends_on": []},
        {"path": "web", "language": "javascript", "checks": [pub], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    (repository / "lib").mkdir()
    (repository / "lib/main.dart").write_text("void main() {}\n")
    assert affected_groups(repository, groups, "HEAD", dependents=False) == [
        groups[0],
        {**groups[1], "checks": [pub]},
        groups[-1],
    ]


def test_cross_package_fallow_coverage_owner_must_be_selected_with_its_consumer(
    repository: Path,
) -> None:
    groups: list[Group] = [
        {"path": "packages/website", "checks": [], "depends_on": ["packages/api"]},
        {"path": "packages/api", "checks": [], "depends_on": ["packages/website"]},
        {"path": ".", "checks": []},
    ]
    (repository / "packages/api").mkdir(parents=True)
    (repository / "packages/api/change.mjs").write_text(
        "export const changed = true;\n"
    )
    assert [group["path"] for group in affected_groups(repository, groups, "HEAD")] == [
        "packages/website",
        "packages/api",
        ".",
    ]
    assert [
        group["path"]
        for group in affected_groups(repository, groups, "HEAD", dependents=False)
    ] == ["packages/website", "packages/api", "."]
    groups[0]["depends_on"] = []
    assert [group["path"] for group in affected_groups(repository, groups, "HEAD")] == [
        "packages/api",
        ".",
    ]


def test_unknown_base_checks_all_but_missing_dependency_review_fails(
    repository: Path,
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    groups: list[Group] = [
        {"path": "a", "checks": [], "depends_on": []},
        {"path": "b", "checks": [], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    assert affected_groups(repository, groups, "missing-reference") == groups
    del groups[0]["depends_on"]
    changed = repository / "a/change.py"
    changed.parent.mkdir()
    changed.write_text("change")
    config = json.dumps({"packages": groups[:-1], "shared": []})
    with pytest.raises(ValueError, match="Review `depends_on`.*a"):
        parse_config(config)
    assert parse_config(config, require_impact_review=False)["packages"] == groups[:-1]
    for base in (None, "HEAD", "missing-reference"):
        with pytest.raises(ValueError, match="Review `depends_on`.*a"):
            affected_groups(repository, groups, base)
    (repository / "hard-eng.gates.json").write_text(config)
    monkeypatch.setattr(runner, "ROOT", repository)

    def verified(_root: Path, _base: str) -> bool:
        return True

    monkeypatch.setattr(update, "check_scaffold_update", verified)
    with pytest.raises(ValueError, match="Review `depends_on`.*a"):
        runner.check(base="HEAD")


def test_shared_package_paths_cannot_hide_a_declared_document_input(
    repository: Path,
) -> None:
    groups: list[Group] = [
        {
            "path": ".",
            "language": "python",
            "checks": [],
            "depends_on": [],
            "impact_inputs": ["README.md"],
        },
        {"path": ".", "language": "javascript", "checks": [], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    (repository / "README.md").write_text("A build consumes this document.\n")
    assert affected_groups(repository, groups, "HEAD") == groups


def test_a_check_with_no_base_keeps_every_group(repository: Path) -> None:
    groups: list[Group] = [
        {"path": "lib", "checks": [], "depends_on": []},
        {"path": "other", "checks": [], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    (repository / "lib").mkdir()
    (repository / "lib/a.py").write_text("change")
    assert [g["path"] for g in affected_groups(repository, groups, "HEAD")] == [
        "lib",
        ".",
    ]
    assert affected_groups(repository, groups, None) == groups


@pytest.mark.parametrize(
    "docs",
    [
        [],
        ["PLAN.md", "features/task/PLAN.md"],
        ["README.md", "CHANGELOG.md"],
        ["features/task/PLAN.md", "features/task/evidence/shot.png"],
    ],
)
@pytest.mark.parametrize("root", ["a", "."])
def test_docs_only_change_runs_only_the_secret_scan(
    repository: Path, docs: list[str], root: str
) -> None:
    secrets: Gate = {"name": "secrets", "role": "secrets-files", "command": ["x"]}
    workflows: Gate = {"name": "workflows", "role": "workflows", "command": ["x"]}
    groups: list[Group] = [
        {"path": root, "checks": [], "depends_on": []},
        {"path": "b", "checks": [], "depends_on": []},
        {"path": ".", "checks": [secrets, workflows]},
    ]
    for name in docs:
        document = repository / name
        document.parent.mkdir(parents=True, exist_ok=True)
        document.write_text("Documentation\n")
    assert affected_groups(repository, groups, "HEAD") == [
        {"path": ".", "checks": [secrets]}
    ]


def root_and_b_groups(shared: list[Gate]) -> list[Group]:
    return [
        {"path": ".", "checks": [], "depends_on": []},
        {"path": "b", "checks": [], "depends_on": []},
        {"path": ".", "checks": shared},
    ]


@pytest.mark.parametrize("change", ["edited", "deleted", "replaced"])
@pytest.mark.parametrize("runs_checks", [False, True])
def test_only_workflows_that_run_the_checks_select_every_package(
    repository: Path,
    runner: ModuleType,
    capsys: pytest.CaptureFixture[str],
    change: str,
    runs_checks: bool,
) -> None:
    secrets: Gate = {"name": "secrets", "role": "secrets-files", "command": ["x"]}
    lint: Gate = {"name": "lint", "role": "workflows", "command": ["x"]}
    audit: Gate = {"name": "audit", "role": "ci-security", "command": ["x"]}
    shell: Gate = {"name": "shell", "role": "shell", "command": ["x"]}
    groups = root_and_b_groups([secrets, lint, audit, shell])
    (repository / "hard-eng.gates.json").write_text(
        json.dumps({"packages": groups[:-1], "shared": groups[-1]["checks"]})
    )
    workflow = repository / ".github/workflows/deploy.yml"
    workflow.parent.mkdir(parents=True)
    step = "python3 .hooks/hard-eng.py check" if runs_checks else "echo deploy"
    workflow.write_text(f"jobs:\n  deploy:\n    steps:\n      - run: {step}\n")
    commit(repository, "workflow")
    if change == "deleted":
        workflow.unlink()
    elif change == "replaced":
        workflow.write_text("jobs:\n  deploy:\n    steps:\n      - run: echo moved\n")
    else:
        workflow.write_text(workflow.read_text() + "# reviewed\n")
    selected = affected_groups(repository, groups, "HEAD")
    shared: Group = {"path": ".", "checks": [secrets, lint, audit]}
    assert selected == (groups if runs_checks else [shared])
    assert (
        "Checking every package: .github/workflows/deploy.yml"
        in capsys.readouterr().out
    ) is runs_checks
    runner.__dict__["ROOT"] = repository
    assert runner.impact("HEAD") == 0
    assert f"docs_only={str(not runs_checks).lower()}\n" in capsys.readouterr().out


def test_ci_scripts_keep_their_owner_checks(repository: Path) -> None:
    shell: Gate = {"name": "shell", "role": "shell", "command": ["x"]}
    groups = root_and_b_groups([shell])
    script = repository / ".github/scripts/deploy.sh"
    script.parent.mkdir(parents=True)
    script.write_text("echo deploy\n")
    assert affected_groups(repository, groups, "HEAD") == [groups[0], groups[-1]]


@pytest.mark.parametrize(
    "changed,expected",
    [
        ("apps/app/src/view.ts", ["apps/app", "."]),
        ("pnpm-lock.yaml", ["apps/app", ".", "tools/media"]),
    ],
)
def test_package_outside_a_cycle_reads_the_root_files_it_needs(
    repository: Path, changed: str, expected: list[str]
) -> None:
    packages: list[Group] = [
        {"path": "apps/app", "checks": [], "depends_on": ["."]},
        {"path": ".", "checks": [], "depends_on": ["apps/app"]},
        {"path": "tools/media", "checks": [], "depends_on": ["."]},
    ]
    with pytest.raises(ValueError, match=r"cycle.*: `tools/media` -> `\.`\. Replace"):
        parse_config(json.dumps({"packages": packages, "shared": []}))
    media: Group = {
        "path": "tools/media",
        "checks": [],
        "depends_on": [],
        "impact_inputs": ["pnpm-lock.yaml"],
    }
    packages[2] = media
    assert parse_config(json.dumps({"packages": packages, "shared": []}))
    path = repository / changed
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("change\n")
    groups: list[Group] = [*packages, {"path": ".", "checks": []}]
    assert [group["path"] for group in affected_groups(repository, groups, "HEAD")] == [
        *expected,
        ".",
    ]


def test_single_package_without_dependency_mapping_checks_full_package(
    repository: Path,
) -> None:
    groups: list[Group] = [
        {"path": "app", "checks": []},
        {"path": ".", "checks": []},
    ]
    changed = repository / "app/change.py"
    changed.parent.mkdir()
    changed.write_text("change")
    assert affected_groups(repository, groups, "HEAD") == groups


def test_root_lockfile_change_includes_reviewed_consumers(repository: Path) -> None:
    groups: list[Group] = [
        {"path": ".", "checks": [], "depends_on": []},
        {"path": "packages/app", "checks": [], "depends_on": ["."]},
        {"path": "packages/site", "checks": [], "depends_on": ["."]},
        {"path": ".", "checks": []},
    ]
    (repository / "pnpm-lock.yaml").write_text("lockfileVersion: '9.0'\n")
    assert [group["path"] for group in affected_groups(repository, groups, "HEAD")] == [
        ".",
        "packages/app",
        "packages/site",
        ".",
    ]


@pytest.mark.parametrize(
    "changed,expected",
    [
        ("contracts/schema.json", ["contracts", "app", "site", "."]),
        ("shared/schema.json", ["app", "site", "."]),
        ("CONTRACT.md", ["app", "site", "."]),
        ("features/contracts/PLAN.md", ["app", "site", "."]),
        ("README.md", ["."]),
        ("other/notes.md", ["."]),
        ("contracts/notes.md", ["contracts", "app", "site", "."]),
        ("shared/schema.json.old", ["contracts", "app", "site", "other", "."]),
        (".github/workflows/check.yml", ["app", "site", "."]),
    ],
)
def test_explicit_inputs_select_consumers_before_docs_filtering(
    repository: Path,
    runner: ModuleType,
    capsys: pytest.CaptureFixture[str],
    changed: str,
    expected: list[str],
) -> None:
    groups: list[Group] = [
        {"path": "contracts", "checks": [], "depends_on": []},
        {
            "path": "app",
            "checks": [],
            "depends_on": [],
            "impact_inputs": [
                "contracts/",
                "shared/schema.json",
                "CONTRACT.md",
                "features/contracts/PLAN.md",
                ".github/",
            ],
        },
        {"path": "site", "checks": [], "depends_on": ["app"]},
        {"path": "other", "checks": [], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    (repository / "hard-eng.gates.json").write_text(
        json.dumps({"packages": groups[:-1], "shared": []})
    )
    commit(repository, "input configuration")
    path = repository / changed
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("change\n")
    assert [
        group["path"] for group in affected_groups(repository, groups, "HEAD")
    ] == expected
    runner.__dict__["ROOT"] = repository
    assert runner.impact("HEAD") == 0
    assert (
        f"docs_only={str(changed in {'README.md', 'other/notes.md'}).lower()}\n"
        in capsys.readouterr().out
    )


@pytest.mark.parametrize("change", ["deleted", "renamed", "staged", "untracked"])
def test_input_selection_reads_native_git_paths(repository: Path, change: str) -> None:
    groups: list[Group] = [
        {"path": "contracts", "checks": [], "depends_on": []},
        {
            "path": "app",
            "checks": [],
            "depends_on": [],
            "impact_inputs": ["contracts/old schema.json"],
        },
        {"path": "other", "checks": [], "depends_on": []},
        {"path": ".", "checks": []},
    ]
    source = repository / "contracts/old schema.json"
    source.parent.mkdir()
    source.write_text("baseline\n")
    if change != "untracked":
        commit(repository, "shared contract")
    if change == "deleted":
        source.unlink()
    elif change == "renamed":
        (repository / "other").mkdir()
        git(repository, "mv", str(source), "other/new schema.json")
    elif change == "staged":
        source.write_text("changed\n")
        git(repository, "add", str(source))
    expected = ["contracts", "app"]
    if change == "renamed":
        expected.append("other")
    assert [group["path"] for group in affected_groups(repository, groups, "HEAD")] == [
        *expected,
        ".",
    ]


def _no_requirements(
    _root: Path,
    _config: object,
    _listed: object = None,
    _starting: bool = False,
    _relative: object = None,
) -> None:
    return None


@pytest.mark.parametrize(
    ("plan_stage", "point", "failed"),
    [("Draft", True, False), ("Draft", False, True), (None, True, True)],
)
def test_plan_stage_check_skips_packages_unchanged_since_a_passed_branch_point(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    plan_stage: str | None,
    point: bool,
    failed: bool,
) -> None:
    failing = {
        "name": "fails",
        "command": [sys.executable, "-c", "raise SystemExit(2)"],
    }
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg/source.py").write_text("value = 1\n")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [{"path": "pkg", "checks": [failing], "depends_on": []}],
                "shared": [],
            }
        )
    )
    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    head = commit(tmp_path, "main")
    (tmp_path / "features/task/evidence").mkdir(parents=True)
    (tmp_path / "features/task/PLAN.md").write_text(
        plan_document().replace("Complete", "Draft", 1)
    )
    (tmp_path / "features/task/evidence/shot.png").write_bytes(b"\x89PNG")

    def passed(_root: Path) -> str | None:
        return head if point else None

    monkeypatch.setattr(shipping, "passed_branch_point", passed)
    assert runner.check(plan_stage=plan_stage) == int(failed)
    assert ("FAIL fails" in capsys.readouterr().out) is failed


@pytest.mark.parametrize("event", ["push", "pull_request"])
def test_force_push_base_outside_history_compares_with_parent(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    event: str,
) -> None:
    proof = [sys.executable, "-c", "open('ran', 'w').close()"]
    gates = {"name": "proof", "command": proof}
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [gates]})
    )
    (tmp_path / ".gitignore").write_text("ran\n")
    with (tmp_path / ".git/config").open("a") as config:
        config.write("[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n")
    commit(tmp_path, "parent")
    (tmp_path / "notes.txt").write_text("rewritten\n")
    commit(tmp_path, "rewritten head")
    rewritten_away = "b" * 40
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    if event == "pull_request":
        with pytest.raises(ValueError, match="Cannot verify plan scope"):
            runner.check(base=rewritten_away)
        return
    assert runner.impact(rewritten_away) == 0
    assert runner.check(base=rewritten_away) == 0
    assert (tmp_path / "ran").is_file()
    assert "not in this history" in capsys.readouterr().err


@pytest.mark.parametrize(
    ("changed", "expected"),
    [
        ("mobile/tool/gen.py", {".", "mobile"}),
        ("mobile/lib/main.dart", {"mobile"}),
    ],
)
def test_a_file_of_another_language_also_selects_the_group_that_reads_it(
    repository: Path, changed: str, expected: set[str]
) -> None:
    packages: list[Group] = [
        {"path": ".", "language": "python", "checks": [], "depends_on": []},
        {"path": "mobile", "language": "dart", "checks": [], "depends_on": []},
    ]
    path = repository / changed
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("change\n")
    groups: list[Group] = [*packages, {"path": ".", "checks": []}]
    selected = affected_groups(repository, groups, "HEAD")
    assert {group["path"] for group in selected[:-1]} == expected


DEBT_SECRETS: Gate = {"name": "secrets", "role": "secrets-files", "command": ["x"]}
DEBT_LEGACY: Gate = {"name": "legacy", "role": "types", "command": ["x"]}
DEBT_SHARED: Group = {"path": ".", "checks": [DEBT_SECRETS, DEBT_LEGACY]}
SECRET_SCAN: Group = {"path": ".", "checks": [DEBT_SECRETS]}


def debt_groups(root: str) -> list[Group]:
    return [
        {"path": root, "checks": [], "depends_on": []},
        {"path": "b", "checks": [], "depends_on": []},
        DEBT_SHARED,
    ]


def debt_record(gates: dict[str, dict[str, int]], rules: dict[str, int]) -> str:
    lines = sum(n for found in gates.values() for n in found.values()) + sum(
        rules.values()
    )
    return json.dumps(
        {
            "version": 1,
            "schedules": [{"total": lines, "prs": 0}],
            "gates": gates,
            "rules": {"HE-COMMENT-LINES": rules},
        }
    )


def debt_change(
    repository: Path,
    after: dict[str, dict[str, int]],
    rules: dict[str, int] | None = None,
) -> None:
    before = {"b/lint": {"b.py:N bad": 1}, "./legacy": {"a.py:N bad": 1}}
    (repository / "hard-eng.debt.json").write_text(
        debt_record(before, {"x.py:N holds a TODO marker": 1})
    )
    commit(repository, "record")
    (repository / "hard-eng.debt.json").write_text(
        debt_record(after, rules or {"x.py:N holds a TODO marker": 1})
    )


@pytest.mark.parametrize("root", ["a", "."])
def test_a_debt_only_change_with_no_gate_line_change_runs_only_the_secret_scan(
    repository: Path, root: str
) -> None:
    same = {"b/lint": {"b.py:N bad": 1}, "./legacy": {"a.py:N bad": 1}}
    debt_change(repository, same, {"y.py:N holds a TODO marker": 1})
    assert affected_groups(repository, debt_groups(root), "HEAD") == [SECRET_SCAN]


@pytest.mark.parametrize("root", ["a", "."])
def test_a_debt_change_to_a_package_gate_line_selects_that_package_and_the_shared_group(
    repository: Path, root: str
) -> None:
    debt_change(repository, {"./legacy": {"a.py:N bad": 1}})
    selected = affected_groups(repository, debt_groups(root), "HEAD")
    assert [group["path"] for group in selected] == ["b", "."]
    assert selected[-1] == DEBT_SHARED


@pytest.mark.parametrize("root", ["a", "."])
def test_a_debt_change_to_a_shared_gate_line_runs_the_shared_group(
    repository: Path, root: str
) -> None:
    debt_change(repository, {"b/lint": {"b.py:N bad": 1}})
    selected = affected_groups(repository, debt_groups(root), "HEAD")
    assert selected[-1] == DEBT_SHARED
    assert [group["path"] for group in selected[:-1]] == ([] if root == "a" else ["."])


UV_SYNC: Gate = {"name": "install", "role": "lockfiles", "command": ["uv", "sync"]}
POD_INSTALL: Gate = {
    "name": "pods-locked",
    "role": "lockfiles",
    "command": [
        "sh",
        "-c",
        'flutter precache --"$(basename "$PWD")" && pod install --deployment',
    ],
}
SHARED_MYPY: Gate = {
    "name": "legacy",
    "role": "types",
    "command": ["uv", "run", "--no-sync", "mypy", "src"],
}
PUB_GET: Gate = {
    "name": "pub",
    "role": "lockfiles",
    "command": ["flutter", "pub", "get"],
}
SHARED_SHELL: Gate = {
    "name": "format",
    "role": "format",
    "command": ["sh", "-c", "flutter analyze"],
}


BUN_INSTALL: Gate = {
    "name": "install",
    "role": "lockfiles",
    "command": ["bun", "install", "--frozen-lockfile"],
}


def install_groups(shared: Group) -> list[Group]:
    return [
        {"path": "a", "checks": [UV_SYNC, DEBT_LEGACY], "depends_on": []},
        {"path": "b", "checks": [UV_SYNC], "depends_on": []},
        {"path": "ios", "checks": [POD_INSTALL], "depends_on": []},
        {"path": "app", "checks": [PUB_GET], "depends_on": []},
        {"path": "web", "checks": [BUN_INSTALL], "depends_on": []},
        shared,
    ]


@pytest.mark.parametrize("shared_line", [True, False])
def test_shared_checks_with_no_package_selected_run_each_package_install(
    repository: Path, shared_line: bool
) -> None:
    shared: Group = {"path": ".", "checks": [DEBT_SECRETS, SHARED_MYPY, SHARED_SHELL]}
    groups = install_groups(shared)
    if shared_line:
        debt_change(repository, {"b/lint": {"b.py:N bad": 1}})
    else:
        same = {"b/lint": {"b.py:N bad": 1}, "./legacy": {"a.py:N bad": 1}}
        debt_change(repository, same, {"y.py:N holds a TODO marker": 1})
    installs: list[Group] = [
        {"path": path, "checks": [UV_SYNC], "depends_on": []} for path in ("a", "b")
    ]
    flutter: Group = {"path": "app", "checks": [PUB_GET], "depends_on": []}
    expected = [*installs, flutter, shared] if shared_line else [SECRET_SCAN]
    assert affected_groups(repository, groups, "HEAD") == expected


@pytest.mark.parametrize(
    "command,installed",
    [
        (["sh", "-c", "uv run --no-sync mypy src"], ["a", "b"]),
        (["sh", "-c", '"uv" run --no-sync mypy src'], ["a", "b"]),
        (
            [
                "sh",
                "-c",
                "uv run --no-sync sqlfluff lint - <<'SQL'\n-- Check the user's report\nSQL",
            ],
            ["a", "b"],
        ),
        (["sh", "-c", "uv</dev/null run --no-sync mypy src"], ["a", "b"]),
        (["sh", "-c", "uv\\\n  run --no-sync mypy src"], ["a", "b"]),
        (["bash", "-c", "flutter analyze"], ["app"]),
        (["bash", "-c", "# types\nflutter analyze"], ["app"]),
        (["bunx", "eslint", "."], ["web"]),
        (["bun", "x", "tsc", "--noEmit"], ["web"]),
    ],
)
def test_a_shared_gate_started_through_a_launcher_runs_after_its_install(
    repository: Path, command: list[str], installed: list[str]
) -> None:
    gate: Gate = {"name": "hand-added", "role": "types", "command": command}
    shared: Group = {"path": ".", "checks": [DEBT_SECRETS, gate]}
    debt_change(repository, {"b/lint": {"b.py:N bad": 1}})
    selected = affected_groups(repository, install_groups(shared), "HEAD")
    assert [group["path"] for group in selected] == [*installed, "."]
    assert all(
        [check["role"] for check in group["checks"]] == ["lockfiles"]
        for group in selected[:-1]
    )


@pytest.mark.parametrize(
    "other,expected",
    [("b/x.py", ["b", "."]), ("README.md", ["."]), ("a/x.py", ["a", "."])],
)
def test_the_debt_file_beside_an_ordinary_file_selects_what_that_file_selects(
    repository: Path,
    tmp_path_factory: pytest.TempPathFactory,
    other: str,
    expected: list[str],
) -> None:
    alone = tmp_path_factory.mktemp("alone")
    git(alone, "init", "-q")
    git(alone, "config", "user.name", "Fixture")
    git(alone, "config", "user.email", "fixture@example.invalid")
    for root in (repository, alone):
        (root / other).parent.mkdir(parents=True, exist_ok=True)
        (root / other).write_text("before\n")
        commit(root, "base")
    same = {"b/lint": {"b.py:N bad": 1}, "./legacy": {"a.py:N bad": 1}}
    debt_change(repository, same, {"y.py:N holds a TODO marker": 1})
    for root in (repository, alone):
        (root / other).write_text("after\n")
    with_debt = affected_groups(repository, debt_groups("a"), "HEAD")
    assert with_debt == affected_groups(alone, debt_groups("a"), "HEAD")
    assert [group["path"] for group in with_debt] == expected


RULE_FILE_REASON = (
    ".agents/skills/he/references/workflow.md changes how every package is checked."
)
OWN_REASON = (
    "the project's own changes reach every package, apps/api/page.txt among them."
)
ROOT_REASON = "no package owns settings.txt."
BOTH_APPS = ("README.md", "apps/web/page.txt", "apps/api/page.txt")


def updated_branch(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    changed: dict[str, str],
    proven: bool,
) -> tuple[Path, str, Mock]:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    for name, text in changed.items():
        (target / name).parent.mkdir(parents=True, exist_ok=True)
        (target / name).write_text(text)
    commit(target, "project change on the updated branch")
    proof = Mock(return_value=proven)
    monkeypatch.setattr(update, "verified_revision", proof)
    return target, base, proof


@pytest.mark.parametrize(
    ("changed", "proven", "reason", "proof_runs"),
    [
        (BOTH_APPS, True, OWN_REASON, False),
        (BOTH_APPS, False, OWN_REASON, False),
        (("settings.txt",), True, ROOT_REASON, False),
        (("apps/web/page.txt",), False, RULE_FILE_REASON, True),
    ],
)
def test_the_reason_after_an_update_names_the_change_that_reaches_every_package(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    changed: tuple[str, ...],
    proven: bool,
    reason: str,
    proof_runs: bool,
) -> None:
    target, base, proof = updated_branch(
        release, monkeypatch, dict.fromkeys(changed, "project change\n"), proven
    )
    groups: list[Group] = [
        {"path": path, "checks": [], "depends_on": []}
        for path in ("apps/web", "apps/api")
    ]
    groups.append({"path": ".", "checks": []})
    capfd.readouterr()
    assert affected_groups(target, groups, base, prove_update=True) == groups
    assert capfd.readouterr().out == f"Checking every package: {reason}\n"
    assert proof.called is proof_runs


def entry(path: str, *depends_on: str, word: str = "x", reads: str = "") -> Group:
    check: Gate = {"name": "lint", "role": "lint", "command": [word]}
    group: Group = {"path": path, "checks": [check], "depends_on": list(depends_on)}
    return {**group, "impact_inputs": [reads]} if reads else group


GATES = "hard-eng.gates.json"
ENTRIES = [entry("a"), entry("b", "a"), entry("c")]
READER = entry("r", reads=GATES)
AS_ON_THE_BASE = f"{GATES} changes how every package is checked."


def gates_text(packages: list[Group], **settings: object) -> str:
    return json.dumps({"packages": packages, "shared": [DEBT_SECRETS], **settings})


def gates_change(
    repository: Path, before: str | None, after: str, packages: list[Group]
) -> list[Group]:
    if before is not None:
        (repository / GATES).write_text(before)
        commit(repository, "gates file")
    (repository / GATES).write_text(after)
    return [*packages, {"path": ".", "checks": [DEBT_SECRETS]}]


@pytest.mark.parametrize(
    ("before", "after", "expected"),
    [
        (ENTRIES, [*ENTRIES[:2], entry("c", word="y")], ["c"]),
        (ENTRIES, [*ENTRIES[:2], {**ENTRIES[2], "name": "new"}], ["c"]),
        (ENTRIES, [entry("a", word="y"), *ENTRIES[1:]], ["a", "b"]),
        (ENTRIES, [*ENTRIES[:2], entry("c", "b")], ["c"]),
        (ENTRIES, [ENTRIES[0], entry("b"), ENTRIES[2]], ["b"]),
        (ENTRIES, [entry("d"), *ENTRIES], ["d"]),
        (
            [entry("."), *ENTRIES],
            [entry("."), *ENTRIES[:2], entry("c", word="y")],
            [".", "c"],
        ),
        (
            [*ENTRIES, READER],
            [*ENTRIES[:2], entry("c", word="y"), READER],
            ["c", "r"],
        ),
    ],
)
@pytest.mark.parametrize("reordered", [False, True])
def test_a_gates_file_change_selects_the_packages_whose_own_entries_changed(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    before: list[Group],
    after: list[Group],
    expected: list[str],
    reordered: bool,
) -> None:
    text = gates_text(after)
    if reordered:
        text = json.dumps(json.loads(text), indent=4, sort_keys=True)
    groups = gates_change(repository, gates_text(before), text, after)
    selected = affected_groups(repository, groups, "HEAD")
    assert [group["path"] for group in selected] == [*expected, "."]
    assert (
        capsys.readouterr().out
        == f"Affected packages and dependents: {', '.join(expected)}\n"
    )


@pytest.mark.parametrize(
    ("before", "after", "reason"),
    [
        (gates_text(ENTRIES), gates_text(ENTRIES[:2]), f"{GATES} no longer lists c."),
        (
            gates_text(ENTRIES),
            gates_text([ENTRIES[0], entry("d"), entry("e")]),
            f"{GATES} no longer lists b, c.",
        ),
        (
            gates_text(ENTRIES),
            gates_text([ENTRIES[0], ENTRIES[0], ENTRIES[1]]),
            f"{GATES} no longer lists c.",
        ),
        (
            gates_text(ENTRIES, unlisted={"x": 1}),
            gates_text([*ENTRIES, entry("d")], unlisted={"x": 1}),
            f"{GATES} holds a setting with no package scope: unlisted.",
        ),
        (
            gates_text(ENTRIES),
            gates_text(ENTRIES, nightly_e2e={"enabled": False}, e2e=None),
            f"{GATES} changes a setting of every package: e2e, nightly_e2e.",
        ),
        (None, gates_text(ENTRIES), f"{GATES} cannot be read at the base."),
        ("{", gates_text(ENTRIES), f"{GATES} cannot be read at the base."),
        (
            '{"families": []}',
            gates_text(ENTRIES),
            f"{GATES} cannot be read at the base.",
        ),
        (
            '{"packages": [{"checks": []}], "shared": []}',
            gates_text(ENTRIES),
            f"{GATES} cannot be read at the base.",
        ),
        (gates_text(ENTRIES), "{", f"{GATES} cannot be read."),
        (
            gates_text([ENTRIES[0], *ENTRIES]),
            gates_text([*ENTRIES, entry("d")]),
            AS_ON_THE_BASE,
        ),
        (gates_text(ENTRIES), gates_text(ENTRIES[::-1]), AS_ON_THE_BASE),
        (gates_text(ENTRIES), gates_text(ENTRIES) + "\n", AS_ON_THE_BASE),
    ],
)
def test_a_gates_file_change_that_can_reach_every_package_says_what_changed(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    before: str | None,
    after: str,
    reason: str,
) -> None:
    groups = gates_change(repository, before, after, ENTRIES)
    assert affected_groups(repository, groups, "HEAD") == groups
    assert capsys.readouterr().out == f"Checking every package: {reason}\n"


SETTING_CLASSES = {
    "packages": "one package",
    "shared": "all",
    "version": "all",
    "scan_git_history": "all",
    "shipping": "all",
    "browser": "all",
    "e2e": "all",
    "file_size_exceptions": "all",
    "nightly_e2e": "all",
    "text_walls": "all",
}


@pytest.mark.parametrize(
    "setting", sorted(GateConfig.__annotations__.keys() | SETTING_CLASSES.keys())
)
def test_each_setting_of_the_gates_file_has_a_class(
    repository: Path, capsys: pytest.CaptureFixture[str], setting: str
) -> None:
    changed = [*ENTRIES[:2], entry("c", word="y")]
    values: dict[str, object] = {"packages": changed, "shared": []}
    after = json.loads(gates_text(ENTRIES)) | {setting: values.get(setting, {"x": 1})}
    groups = gates_change(
        repository, gates_text(ENTRIES), json.dumps(after), after["packages"]
    )
    selected = affected_groups(repository, groups, "HEAD")
    if SETTING_CLASSES[setting] == "one package":
        assert [group["path"] for group in selected] == ["c", "."]
        return
    assert selected == groups
    assert capsys.readouterr().out == (
        f"Checking every package: {GATES} changes a setting of every package: {setting}.\n"
    )


@pytest.mark.parametrize("setting", sorted(SETTING_CLASSES.keys() - {"packages"}))
def test_an_unchanged_setting_does_not_stop_the_selection_by_entry(
    repository: Path, setting: str
) -> None:
    changed = [*ENTRIES[:2], entry("c", word="y")]
    before, after = (
        gates_text(entries, **{setting: [] if setting == "shared" else {"x": 1}})
        for entries in (ENTRIES, changed)
    )
    groups = gates_change(repository, before, after, changed)
    selected = affected_groups(repository, groups, "HEAD")
    assert [group["path"] for group in selected] == ["c", "."]
