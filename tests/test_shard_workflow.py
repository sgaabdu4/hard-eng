"""The workflow template that setup writes into a project."""

import json
import re
import shutil
import subprocess
from pathlib import Path, PurePosixPath
from types import ModuleType

import gate_config
import pytest
import yaml
from ci_setup import configure_ci, workflow_budget
from conftest import SOURCE, WORKFLOW_TEMPLATE, configure
from gate_config import Gate, GateConfig, Group, affected_groups
from gitlab_ci import render_gitlab_ci
from shards import split_test_shards, without_record
from test_shards import serve

OLD_PATH = ".github/workflows/hard-eng.yml"


def release_tree(tmp_path: Path, relative: str) -> Path:
    """A release tree that holds the template only at this path."""
    tree = tmp_path / "release"
    (tree / relative).parent.mkdir(parents=True)
    shutil.copy(WORKFLOW_TEMPLATE, tree / relative)
    return tree


def suite_config(shards: int | None, seconds: int = 600) -> GateConfig:
    suite: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["uv", "run", "pytest"],
        "report": {"type": "python-tests", "tests": "j.xml", "coverage": "c.json"},
    }
    if shards:
        suite["shards"] = shards
    config: GateConfig = {
        "packages": [{"path": ".", "language": "python", "checks": [suite]}],
        "shared": [],
    }
    config["shipping"] = {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": [],
        "ci_seconds": seconds,
        "pre_push_seconds": 600,
        "delivery": [],
    }
    return config


def generated(tmp_path: Path, source: Path, config: GateConfig | None = None) -> str:
    project = tmp_path / "project"
    project.mkdir(exist_ok=True)
    (project / "uv.lock").write_text("")
    config = config if config is not None else suite_config(None)
    (project / "hard-eng.gates.json").write_text(json.dumps(config))
    changes: dict[str, str] = {}
    configure_ci(project, source, config, changes)
    return changes[OLD_PATH]


def test_a_project_without_shards_gets_the_one_job_workflow(tmp_path: Path) -> None:
    text = generated(tmp_path, release_tree(tmp_path, ".github/hard-eng.yml"))
    assert list(yaml.safe_load(text)["jobs"]) == ["hard-eng"]
    assert "--shard" not in text


def test_an_older_release_tree_still_gives_the_template(tmp_path: Path) -> None:
    text = generated(tmp_path, release_tree(tmp_path, OLD_PATH))
    assert list(yaml.safe_load(text)["jobs"]) == ["hard-eng"]


def test_shards_split_the_ci_job_into_checks_tests_and_the_gate_job(
    tmp_path: Path,
) -> None:
    text = generated(tmp_path, SOURCE, suite_config(3))
    jobs = yaml.safe_load(text)["jobs"]
    assert list(jobs) == ["checks", "tests", "hard-eng"]
    assert jobs["tests"]["strategy"] == {
        "fail-fast": False,
        "matrix": {"shard": [1, 2, 3]},
    }
    assert jobs["hard-eng"]["needs"] == ["checks", "tests"]
    commands = {
        name: [step.get("run", "") for step in job["steps"]]
        for name, job in jobs.items()
    }
    assert (
        sum(
            'check --base "$BASE_SHA" --shard rest' in run for run in commands["checks"]
        )
        == 2
    )
    assert (
        sum(
            'check --base "$BASE_SHA" --shard "$SHARD"' in run
            for run in commands["tests"]
        )
        == 2
    )
    assert not any("--shard" in run for run in commands["checks"][:1])
    assert 'check --base "$BASE_SHA" --shard merge' in commands["hard-eng"][-1]
    assert jobs["tests"]["env"]["SHARD"] == "${{ matrix.shard }}"
    upload = jobs["tests"]["steps"][-1]
    assert upload["with"]["name"] == "hard-eng-shard-${{ matrix.shard }}"
    assert upload["with"]["path"] == "coverage/shards"
    assert upload["with"]["if-no-files-found"] == "ignore"
    assert "if" not in upload
    download = jobs["hard-eng"]["steps"][1]
    assert download["with"] == {
        "pattern": "hard-eng-shard-*",
        "merge-multiple": True,
        "path": "coverage/shards",
    }


def test_shard_jobs_inherit_the_budget_timeout_and_the_gate_job_keeps_five(
    tmp_path: Path,
) -> None:
    jobs = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(2, 1200)))["jobs"]
    assert {name: job["timeout-minutes"] for name, job in jobs.items()} == {
        "checks": 40,
        "tests": 40,
        "hard-eng": 5,
    }


@pytest.mark.parametrize("seconds", [60, 180, 299, 300, 301, 600, 601, 1200, 2700])
@pytest.mark.parametrize("count", [None, 3])
def test_a_job_that_runs_gates_has_five_minutes_more_than_its_gate_on_both_hosts(
    tmp_path: Path, count: int | None, seconds: int
) -> None:
    config = suite_config(count, seconds)
    github = yaml.safe_load(generated(tmp_path, SOURCE, config))["jobs"]
    gitlab = yaml.safe_load(
        render_gitlab_ci(tmp_path / "project", config, "main", seconds)
    )
    jobs = (
        {"checks": "hard-eng-checks", "tests": "hard-eng-tests"}
        if count
        else {"hard-eng": "hard-eng"}
    )
    for github_job, gitlab_job in jobs.items():
        minutes = github[github_job]["timeout-minutes"]
        assert minutes * 60 >= seconds + 300
        assert gitlab[gitlab_job]["timeout"] == f"{minutes}m"


def installed(tmp_path: Path, text: str) -> Path:
    path = tmp_path / "project" / OLD_PATH
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return tmp_path / "project"


def rewritten(project: Path, config: GateConfig) -> str:
    changes: dict[str, str] = {}
    configure_ci(project, SOURCE, config, changes)
    return changes[OLD_PATH]


def test_a_changed_shard_count_rewrites_the_shard_list(tmp_path: Path) -> None:
    project = installed(tmp_path, generated(tmp_path, SOURCE, suite_config(3)))
    jobs = yaml.safe_load(rewritten(project, suite_config(4)))["jobs"]
    assert jobs["tests"]["strategy"]["matrix"] == {"shard": [1, 2, 3, 4]}


def test_update_splits_an_installed_one_job_workflow(tmp_path: Path) -> None:
    one_job = generated(tmp_path, SOURCE, suite_config(None))
    project = installed(tmp_path, one_job)
    jobs = yaml.safe_load(rewritten(project, suite_config(3)))["jobs"]
    assert list(jobs) == ["checks", "tests", "hard-eng"]


def test_a_split_workflow_gets_a_note_and_no_shards(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    custom = (
        generated(tmp_path, SOURCE, suite_config(None)) + "  extra:\n    runs-on: x\n"
    )
    assert split_test_shards(suite_config(3), custom) == custom
    assert capsys.readouterr().err == (
        "CI shards not added: .github/workflows/hard-eng.yml is customised or split. "
        "Split its hard-eng job into the checks, tests and hard-eng jobs of Hard "
        "Eng's own workflow, or remove shards.\n"
    )


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("name: Hard Eng", "name: Hard Eng"),
        ("      - develop\n", "      - develop\n      - release\n"),
    ],
)
def test_removing_shards_gives_the_one_job_workflow_back(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], old: str, new: str
) -> None:
    one_job = generated(tmp_path, SOURCE, suite_config(None)).replace(old, new, 1)
    split = split_test_shards(suite_config(3), one_job)
    assert list(yaml.safe_load(split)["jobs"]) == ["checks", "tests", "hard-eng"]
    assert split_test_shards(suite_config(None), split) == one_job
    assert split_test_shards(suite_config(None), one_job) == one_job
    assert "CI shards" not in capsys.readouterr().err


def test_removing_shards_joins_a_split_workflow_with_an_earlier_artifact_pin(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import shards

    one_job = generated(tmp_path, SOURCE, suite_config(None))
    steps = [
        shards.UPLOAD_STEP,
        shards.GATE_JOB.partition("%s")[2].partition("        with:")[0],
    ]
    split = split_test_shards(suite_config(3), one_job)
    for step in steps:
        assert split.count(step) == 1
        earlier = re.sub(r"@[0-9a-f]{40} # v[\d.]+", f"@{'1' * 40} # v1.2.3", step)
        assert earlier != step
        split = split.replace(step, earlier)
    assert split_test_shards(suite_config(None), split) == one_job
    assert "CI shards" not in capsys.readouterr().err


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("\njobs:\n", "\njobs:\n  extra:\n    runs-on: x\n"),
        ("hard-eng-tests", "tests-by-hand"),
        ("retention-days: 1", "retention-days: 5"),
    ],
)
def test_removing_shards_leaves_a_workflow_that_is_not_the_generated_form(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], old: str, new: str
) -> None:
    one_job = generated(tmp_path, SOURCE, suite_config(None))
    custom = split_test_shards(suite_config(3), one_job).replace(old, new, 1)
    capsys.readouterr()
    assert split_test_shards(suite_config(None), custom) == custom
    assert capsys.readouterr().err == (
        "CI shards not removed: .github/workflows/hard-eng.yml is customised. "
        "Join its checks, tests and hard-eng jobs into the one hard-eng job of "
        "Hard Eng's own workflow.\n"
    )


RESULTS = ("success", "failure", "cancelled", "skipped", "")


@pytest.mark.parametrize("tests", RESULTS)
@pytest.mark.parametrize("checks", RESULTS)
def test_the_gate_job_runs_after_a_failed_job_and_merges_only_after_two_successes(
    tmp_path: Path, checks: str, tests: str
) -> None:
    jobs = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(3)))["jobs"]
    assert jobs["hard-eng"]["if"] == "${{ !cancelled() }}"
    step = next(
        step
        for step in jobs["hard-eng"]["steps"]
        if step.get("name") == "Merge the test shards"
    )
    stub = tmp_path / "bin"
    stub.mkdir()
    (stub / "python3").write_text(f"#!/bin/sh\ntouch {tmp_path}/merged\n")
    (stub / "python3").chmod(0o755)
    result = subprocess.run(
        ["bash", "-e", "-c", step["run"]],
        check=False,
        env={
            "PATH": f"{stub}:/usr/bin:/bin",
            "CHECKS": checks,
            "TESTS": tests,
            "BASE_SHA": "x",
        },
        capture_output=True,
    )
    both = (checks, tests) == ("success", "success")
    assert (result.returncode, (tmp_path / "merged").exists()) == (
        (0, True) if both else (1, False)
    )


def test_setup_refuses_shards_on_a_gate_that_does_not_run_pytest(
    tmp_path: Path,
) -> None:
    config = suite_config(3)
    config["packages"][0]["checks"][0]["command"] = ["sh", "-c", "pytest -q"]
    with pytest.raises(ValueError, match="shards split pytest suites only"):
        generated(tmp_path, SOURCE, config)


def provisioned_nothing(*_arguments: object) -> None:
    return None


def test_a_run_that_selects_no_package_leaves_a_marker_in_each_shard_for_the_gate_download(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    jobs = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(2)))["jobs"]
    upload = next(
        s for s in jobs["tests"]["steps"] if s.get("name") == "Keep the shard reports"
    )
    download = next(
        s for s in jobs["hard-eng"]["steps"] if "download-artifact" in s.get("uses", "")
    )
    assert "if" not in upload
    assert "if" not in download
    configure(runner.ROOT, [])
    monkeypatch.setattr(gate_config, "load_groups", serve([]))
    monkeypatch.setattr(runner, "provision_tools", provisioned_nothing)
    for shard in ("1", "2", "merge"):
        assert runner.check(base="0" * 40, shard=shard) == 0
    kept = sorted(
        path.relative_to(runner.ROOT).as_posix()
        for path in (runner.ROOT / "coverage/shards").rglob("*")
        if path.is_file()
    )
    assert kept == ["coverage/shards/1/ran.txt", "coverage/shards/2/ran.txt"]


OWN_GATES = SOURCE / "hard-eng.gates.json"


def test_own_workflow_is_the_generated_shard_form() -> None:
    config = json.loads(OWN_GATES.read_text())
    expected = split_test_shards(
        config, workflow_budget(SOURCE, WORKFLOW_TEMPLATE.read_text())
    )
    assert (SOURCE / OLD_PATH).read_text() == expected
    assert list(yaml.safe_load(expected)["jobs"]) == ["checks", "tests", "hard-eng"]


LIMIT = re.compile(r"(?m)^    timeout-minutes: (\d+)$")


@pytest.mark.parametrize(
    ("minutes", "after"),
    [(5, 10), (10, 10), (4, 4), (45, 45)],
    ids=["old number", "new number", "shorter", "longer"],
)
@pytest.mark.parametrize("form", ["one job", "split", "apple"])
def test_an_update_replaces_only_the_old_generated_job_limit(
    tmp_path: Path, form: str, minutes: int, after: int
) -> None:
    config = suite_config(2 if form == "split" else None, 300)
    if form == "apple":
        config["packages"].append(
            {"path": "ios", "language": "swift", "sources": ["App.swift"], "checks": []}
        )
    made = generated(tmp_path, SOURCE, config)
    jobs = LIMIT.findall(made)
    assert {"5", "10"} == set(jobs) | {"5"}
    workflow = tmp_path / "project" / OLD_PATH
    workflow.parent.mkdir(parents=True, exist_ok=True)
    workflow.write_text(made.replace("minutes: 10\n", f"minutes: {minutes}\n"))
    changes: dict[str, str] = {}
    configure_ci(tmp_path / "project", SOURCE, config, changes)
    expected = [str(after) if number == "10" else number for number in jobs]
    text = changes.get(OLD_PATH, workflow.read_text())
    assert LIMIT.findall(text) == expected


@pytest.mark.parametrize("own", ["checks", "apple"])
def test_an_update_keeps_the_limit_of_a_job_that_the_project_added(
    tmp_path: Path, own: str
) -> None:
    config = suite_config(None, 300)
    made = generated(tmp_path, SOURCE, config).replace("minutes: 10\n", "minutes: 5\n")
    workflow = tmp_path / "project" / OLD_PATH
    workflow.parent.mkdir(parents=True, exist_ok=True)
    mine = f"  {own}:\n    runs-on: x\n    timeout-minutes: 5\n    steps: [run: y]\n"
    workflow.write_text(f"{made.rstrip()}\n{mine}")
    changes: dict[str, str] = {}
    configure_ci(tmp_path / "project", SOURCE, config, changes)
    assert LIMIT.findall(changes[OLD_PATH]) == ["10", "5"]


def test_an_edit_under_github_selects_the_package_checks(repository: Path) -> None:
    config = json.loads(OWN_GATES.read_text())
    groups: list[Group] = [
        *config["packages"],
        {"path": ".", "checks": config["shared"]},
    ]
    (repository / OLD_PATH).parent.mkdir(parents=True, exist_ok=True)
    (repository / OLD_PATH).write_text("name: edited\n")
    chosen = affected_groups(repository, groups, "HEAD")
    assert "tests" in [gate["name"] for group in chosen for gate in group["checks"]]


def test_the_workflow_keeps_the_fallow_report_only_when_a_check_fails() -> None:
    import shards

    pinned = shards.UPLOAD.partition(" #")[0].removeprefix("actions/upload-artifact@")
    own = yaml.safe_load((SOURCE / ".github/workflows/hard-eng.yml").read_text())
    for jobs in (
        yaml.safe_load(WORKFLOW_TEMPLATE.read_text())["jobs"],
        {"hard-eng": own["jobs"]["checks"]},
    ):
        last = jobs["hard-eng"]["steps"][-1]
        assert last["uses"] == f"actions/upload-artifact@{pinned}"
        assert len(pinned) == 40
        assert last["if"] == "failure()"
        assert last["with"]["path"] == "**/fallow.json"
        assert last["with"]["if-no-files-found"] == "ignore"


def test_a_workflow_from_before_the_fallow_report_step_gains_it(
    tmp_path: Path,
) -> None:
    import shards

    template = WORKFLOW_TEMPLATE.read_text()
    old = template
    for name in (
        "Restore the record of passed gates",
        "Save the record of passed gates",
        "Share the record of passed gates with the base branch",
    ):
        old = old.replace(step_text(old, name), "")
    old = old.replace(old[old.index("      - name: Keep the Fallow report") :], "")
    config = suite_config(None)
    path = tmp_path / "project" / OLD_PATH
    path.parent.mkdir(parents=True)
    path.write_text(old)
    template = template.replace("minutes: 10\n", "minutes: 20\n")
    assert generated(tmp_path, SOURCE, config) == template
    config = suite_config(2)
    path.write_text(shards.split_job(old, "1, 2") or "")
    assert generated(tmp_path, SOURCE, config) == shards.split_job(template, "1, 2")


def test_a_workflow_that_does_not_end_with_the_check_step_is_left_alone() -> None:
    import shards

    template = WORKFLOW_TEMPLATE.read_text()
    step = template[template.index("      - name: Keep the Fallow report") :]
    old = template.replace(step, "") + "    outputs:\n      done: yes\n"
    assert shards.add_fallow_report(template, old) == old


def test_shard_weights_balance_by_committed_times_and_weigh_unknown_files(
    tmp_path: Path,
) -> None:
    import shards

    group: Group = {"path": ".", "checks": []}
    sizes = {
        "tests/test_big_fast.py": 10000,
        "tests/test_small_slow.py": 100,
        "tests/test_new.py": 2000,
    }
    assert shards.shard_weights(tmp_path, group, tmp_path, sizes) == sizes
    (tmp_path / shards.SHARD_TIMES_FILE).write_text(
        json.dumps({"tests/test_big_fast.py": 500, "tests/test_small_slow.py": 9500})
    )
    weighted = shards.shard_weights(tmp_path, group, tmp_path, sizes)
    assert weighted["tests/test_small_slow.py"] == 9500
    assert weighted["tests/test_big_fast.py"] == 500
    assert weighted["tests/test_new.py"] == 9500
    parts = shards.split_runs(weighted, 2)[0]
    assert parts == [
        ["tests/test_big_fast.py", "tests/test_new.py"],
        ["tests/test_small_slow.py"],
    ]


def test_shard_times_writes_the_mean_of_the_runs_and_names_a_file_no_run_has(
    tmp_path: Path,
) -> None:
    import shards

    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(suite_config(2)))
    (tmp_path / "tests").mkdir()
    for name, size in (("a", 100), ("b", 100), ("c", 300)):
        (tmp_path / f"tests/test_{name}.py").write_text("x" * size)
    (tmp_path / shards.SHARD_TIMES_FILE).write_text(
        json.dumps({"tests/test_a.py": 9, "tests/test_gone.py": 9})
    )
    runs = []
    for number, (first, second) in enumerate(((1.0, 3.0), (2.0, 4.0))):
        run = tmp_path / f"run{number}/shard-1"
        run.mkdir(parents=True)
        (run / "j.xml").write_text(
            '<testsuites><testsuite name="pytest">'
            f'<testcase classname="tests.test_a" name="one" time="{first}"/>'
            f'<testcase classname="tests.test_a.TestInner" name="two" time="{second}"/>'
            '<testcase classname="tests.test_unknown" name="three" time="50"/>'
            "</testsuite></testsuites>"
        )
        runs.append(run.parent)
    assert shards.shard_times_command(tmp_path, runs) == 0
    assert json.loads((tmp_path / shards.SHARD_TIMES_FILE).read_text()) == {
        "tests/test_a.py": 5000
    }


def _ast_uses_dart(path: Path) -> bool:
    import ast

    import shards

    tree = ast.parse(path.read_text(errors="replace"))
    for node in ast.walk(tree):
        if (
            isinstance(node, ast.Constant)
            and isinstance(node.value, (str, bytes))
            and node.value != "dart"
        ):
            node.value = ""
    return bool(shards.DART_TEST_USAGE.search(ast.unparse(tree)))


def test_discover_test_files_matches_pytest_collection_and_limits_dart_to_dart_shards() -> (
    None
):
    import sys

    import ci_setup
    import shards

    config = json.loads(OWN_GATES.read_text())
    pkg = config["packages"][0]
    count = shards.shard_count(config)
    base, discovered = shards.discover_test_files(SOURCE, pkg, config["packages"])
    assert base.resolve() == SOURCE.resolve()
    collected_out = subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            "--collect-only",
            "--verbosity=-2",
        ],
        cwd=SOURCE,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    collected = sorted(shards.COLLECTED_FILE.findall(collected_out))
    assert sorted(discovered) == collected

    groups: list[Group] = [
        *config["packages"],
        {"path": ".", "checks": config["shared"]},
    ]
    rest_tools = ci_setup.impact_tools(
        SOURCE, shards.shard_groups(groups, "rest"), groups
    )
    assert "dart@latest" not in rest_tools
    dart_shards = [
        number
        for number in range(1, count + 1)
        if "dart@latest"
        in ci_setup.impact_tools(
            SOURCE, shards.shard_groups(groups, str(number)), groups
        )
    ]
    assert 1 <= len(dart_shards) <= 4
    assert not shards._code_uses_dart(SOURCE / "tests/test_shard_workflow.py")
    expected_dart_shards = [
        number
        for number in range(1, count + 1)
        if any(
            _ast_uses_dart(base / name)
            for name in shards.split_runs(
                shards.shard_weights(SOURCE, pkg, base, discovered), count
            )[0][number - 1]
        )
    ]
    assert dart_shards == expected_dart_shards
    own_template = yaml.safe_load(WORKFLOW_TEMPLATE.read_text())
    assert own_template["jobs"]["hard-eng"]["env"]["EXTRA_SDK_TOOLS"] == ""


def test_shard_needs_dart_ignores_fixture_strings_and_comments_but_matches_code(
    tmp_path: Path,
) -> None:
    import shards

    cases = [
        (
            'FIXTURE = """\\n@pytest.mark.dart\\nfrom dart_coverage import x\\n"""\n',
            False,
        ),
        ("# @pytest.mark.dart\n# compile_dart()\nVALUE = 1\n", False),
        ('MSG = f"@pytest.mark.dart {1 + 1}"\n', False),
        ("import pytest\n@pytest.mark.dart\ndef test_d() -> None: pass\n", True),
        ("text_readers.read('dart')\n", True),
        ('text_readers.read("dart")\n', True),
        ("from dart_coverage import run\n", True),
        ('MSG = f"{compile_dart()}"\n', True),
        ("flutter_project(tmp_path)\n", True),
        ('@pytest.mark.dart\ndef broken(:\n    """unterminated\n', True),
    ]
    for idx, (source, expected) in enumerate(cases):
        sample = tmp_path / f"test_case_{idx}.py"
        sample.write_text(source)
        assert shards._code_uses_dart(sample) is expected, source


def test_proven_guard_requires_a_valid_impact_step_in_job_covers() -> None:
    import ci_jobs

    fake_impact_wf = {
        "on": "pull_request",
        "jobs": {
            "c": {
                "runs-on": "ubuntu-latest",
                "steps": [
                    {
                        "id": "impact",
                        "run": 'echo proven=true >> "$GITHUB_OUTPUT"',
                    },
                    {
                        "if": "steps.impact.outputs.proven != 'true' && steps.impact.outputs.docs_only == 'true'",
                        "run": 'python3 .hooks/hard-eng.py check --base "$BASE_SHA"',
                    },
                    {
                        "if": "steps.impact.outputs.proven != 'true' && steps.impact.outputs.docs_only != 'true'",
                        "run": 'python3 .hooks/hard-eng.py check --base "$BASE_SHA"',
                    },
                ],
            }
        },
    }
    assert not ci_jobs.runs_whole_check(fake_impact_wf)


@pytest.mark.parametrize(
    "lang_flag", ["", " --only-language python", " --only-language  python"]
)
def test_updating_base_matrix_workflow_adds_shard_flag_to_impact(
    tmp_path: Path, lang_flag: str
) -> None:
    import ci_jobs
    import ci_setup
    import shards
    import workflow_blocking

    config = json.loads(OWN_GATES.read_text())
    current = shards.split_test_shards(config, WORKFLOW_TEMPLATE.read_text())
    base_matrix = (
        current.replace(
            'python3 .hooks/hard-eng.py impact --base "$BASE_SHA" --shard rest',
            f'python3 .hooks/hard-eng.py impact --base "$BASE_SHA"{lang_flag}',
        )
        .replace(
            'python3 .hooks/hard-eng.py impact --base "$BASE_SHA" --shard "$SHARD"',
            f'python3 .hooks/hard-eng.py impact --base "$BASE_SHA"{lang_flag}',
        )
        .replace("        if: steps.impact.outputs.proven != 'true'\n", "")
        .replace("steps.impact.outputs.proven != 'true' && ", "")
    )
    (tmp_path / "pyproject.toml").write_text(
        '[project]\nname = "p"\nversion = "0.1.0"\n'
    )
    (tmp_path / "uv.lock").write_text("")
    workflow = tmp_path / ".github/workflows/hard-eng.yml"
    workflow.parent.mkdir(parents=True)
    workflow.write_text(base_matrix)
    changes: dict[str, str] = {}
    ci_setup.adapt_ci(tmp_path, SOURCE, config, changes)
    updated = changes[".github/workflows/hard-eng.yml"]
    checks_part, _, rest = updated.partition("\n  tests:\n")
    tests_part = rest.partition("\n  hard-eng:\n")[0]
    assert f'impact --base "$BASE_SHA"{lang_flag} --shard rest' in checks_part
    assert f'impact --base "$BASE_SHA"{lang_flag} --shard "$SHARD"' in tests_part
    assert "steps.impact.outputs.proven != 'true'" in checks_part
    assert "steps.impact.outputs.proven != 'true'" in tests_part
    assert ci_jobs.runs_whole_check(yaml.safe_load(updated))
    assert (
        workflow_blocking.workflow_hits(".github/workflows/hard-eng.yml", updated) == []
    )
    workflow.write_text(updated)
    second: dict[str, str] = {}
    ci_setup.adapt_ci(tmp_path, SOURCE, config, second)
    assert ".github/workflows/hard-eng.yml" not in second


@pytest.mark.parametrize(
    ("pattern", "files", "expected_dart_count"),
    [
        (
            "tests",
            {
                "tests/unit/test_plain.py": "def test_ok() -> None:\n    assert True\n",
                "tests/dart_suite/test_uses_dart.py": (
                    "import pytest\n\n@pytest.mark.dart\n"
                    "def test_dart() -> None:\n    assert True\n"
                ),
            },
            1,
        ),
        (
            "tests/*",
            {
                "tests/switch_off_forms.py": "SWITCHES = []\n",
                "tests/test_plain.py": "def test_ok() -> None:\n    assert True\n",
                "tests/test_line_coverage.py": (
                    "import pytest\n\n@pytest.mark.dart\n"
                    "def test_dart() -> None:\n    assert True\n"
                ),
            },
            2,
        ),
        (
            "tests/*_scenario.py",
            {
                "tests/abc_scenario.py": (
                    "from abc import ABC\n\nclass TestScenario(ABC):\n    pass\n"
                ),
                "tests/plain_scenario.py": "def test_ok() -> None:\n    assert True\n",
                "tests/inherited_scenario.py": (
                    "import pytest\n\n@pytest.mark.dart\n"
                    "class TestInheritedDart(Base):\n    pass\n"
                ),
            },
            2,
        ),
        (
            "tests/*",
            {
                "tests/switch_off_forms.py": "SWITCHES = []\n",
                "tests/test_plain.py": "def test_ok() -> None:\n    assert True\n",
            },
            0,
        ),
    ],
)
def test_testpaths_glob_discovers_dart_tests_and_emits_dart_tool_for_shard(
    tmp_path: Path,
    pattern: str,
    files: dict[str, str],
    expected_dart_count: int,
) -> None:
    import ci_setup
    import shards

    (tmp_path / ".hooks").mkdir()
    (tmp_path / ".hooks/dart_declarations.pubspec.lock").write_text("packages: {}\n")
    (tmp_path / "uv.lock").write_text("")
    (tmp_path / "pyproject.toml").write_text(
        f'[tool.pytest.ini_options]\ntestpaths = ["{pattern}"]\n'
    )
    for rel, body in files.items():
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body)
    group: Group = {
        "path": ".",
        "language": "python",
        "checks": [
            {
                "name": "tests",
                "role": "tests",
                "shards": 2,
                "command": ["uv", "run", "pytest"],
                "report": {
                    "type": "python-tests",
                    "tests": "coverage/junit.xml",
                    "coverage": "coverage/coverage.json",
                },
            }
        ],
    }
    base, found = shards.discover_test_files(tmp_path, group, [group])
    assert base.resolve() == tmp_path.resolve()
    assert sorted(found) == sorted(files)
    dart_shards = [
        number
        for number in (1, 2)
        if "dart@latest"
        in ci_setup.impact_tools(
            tmp_path, shards.shard_groups([group], str(number)), [group]
        )
    ]
    assert len(dart_shards) == expected_dart_count
    assert "dart@latest" not in ci_setup.impact_tools(
        tmp_path, shards.shard_groups([group], "rest"), [group]
    )


RUNS = (
    "steps.impact.outputs.proven != 'true' && steps.impact.outputs.docs_only != 'true'"
    " && steps.impact.outputs.gate_store != 'kept'"
)
GATE_RECORDS = [
    (
        "actions/cache/restore",
        RUNS,
        {
            "path": ".git/hard-eng/gate-cache",
            "key": "hard-eng-gates-${{ runner.os }}-${{ github.sha }}",
            "restore-keys": "hard-eng-gates-${{ runner.os }}-",
        },
    ),
    (
        "actions/cache/save",
        (
            "((always() && steps.impact.outputs.proven != 'true'"
            " && steps.impact.outputs.docs_only != 'true')"
            " || steps.impact.outputs.base_cache == 'true')"
            " && steps.impact.outputs.gate_store != 'kept'"
        ),
        {
            "path": ".git/hard-eng/gate-cache",
            "key": "hard-eng-gates-${{ runner.os }}-${{ github.sha }}",
        },
    ),
]
OLD_RECORD = """      - name: Keep the record of passed gates
        if: steps.impact.outputs.proven != 'true' && steps.impact.outputs.docs_only != 'true'
        uses: actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0
        with:
          path: .git/hard-eng/gate-cache
          key: hard-eng-gates-${{ runner.os }}-${{ github.sha }}
          restore-keys: hard-eng-gates-${{ runner.os }}-
"""


def gate_records(job: dict[str, list[dict[str, object]]]) -> list[object]:
    return [
        (str(step["uses"]).partition("@")[0], step.get("if"), step["with"])
        for step in job["steps"]
        if str(step.get("uses", "")).startswith("actions/cache/")
    ]


def step_text(text: str, name: str) -> str:
    start = text.index(f"      - name: {name}\n")
    return text[start : text.index("\n      - ", start) + 1]


def test_only_the_job_that_runs_the_cached_gates_keeps_their_record_and_saves_it_after_a_failure(
    tmp_path: Path,
) -> None:
    one = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(None)))["jobs"]
    split = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(3)))["jobs"]
    assert gate_records(one["hard-eng"]) == GATE_RECORDS
    assert gate_records(split["checks"]) == GATE_RECORDS
    assert gate_records(split["tests"]) == []
    for job in (one["hard-eng"], split["checks"]):
        names = [step.get("name") for step in job["steps"]]
        checks = names.index("Run required checks")
        assert names[checks - 1] == "Restore the record of passed gates"
        assert names[checks + 1] == "Save the record of passed gates"


@pytest.mark.parametrize("shards", [None, 3])
def test_an_installed_workflow_with_the_old_record_step_gains_the_restore_and_save_steps_once(
    tmp_path: Path, shards: int | None
) -> None:
    current = generated(tmp_path, SOURCE, suite_config(shards))
    older = current.replace(
        step_text(current, "Restore the record of passed gates"), OLD_RECORD
    ).replace(step_text(current, "Save the record of passed gates"), "")
    assert older != current
    project = installed(tmp_path, older)
    assert rewritten(project, suite_config(shards)) == current


def _assert_migrates_once(
    tmp_path: Path, older: str, expected: str, shards: int | None
) -> None:
    assert older != expected
    project = installed(tmp_path, older)
    once = rewritten(project, suite_config(shards))
    assert once == expected
    installed(tmp_path, once)
    changes: dict[str, str] = {}
    configure_ci(project, SOURCE, suite_config(shards), changes)
    assert OLD_PATH not in changes


@pytest.mark.parametrize("shards", [None, 3])
def test_installed_record_steps_gain_the_skip_for_a_kept_store_once(
    tmp_path: Path, shards: int | None
) -> None:
    current = generated(tmp_path, SOURCE, suite_config(shards))
    older = current.replace(" && steps.impact.outputs.gate_store != 'kept'", "")
    assert older.count("Restore the record") == current.count("Restore the record")
    _assert_migrates_once(tmp_path, older, current, shards)


@pytest.mark.parametrize("shards", [None, 3])
def test_customised_record_steps_keep_their_settings_and_gain_the_skip(
    tmp_path: Path, shards: int | None
) -> None:
    current = generated(tmp_path, SOURCE, suite_config(shards))
    custom = current.replace("hard-eng-gates-${{ runner.os }}-", "app-gates-")
    older = custom.replace(" && steps.impact.outputs.gate_store != 'kept'", "")
    assert older.count("app-gates-") == 3
    project = installed(tmp_path, older)
    assert rewritten(project, suite_config(shards)) == custom


def test_an_installed_workflow_without_the_record_gains_it_once(
    tmp_path: Path,
) -> None:
    current = generated(tmp_path, SOURCE, suite_config(3))
    older = without_record(current)
    assert older != current
    project = installed(tmp_path, older)
    once = rewritten(project, suite_config(3))
    assert once == current
    installed(tmp_path, once)
    changes: dict[str, str] = {}
    configure_ci(project, SOURCE, suite_config(3), changes)
    assert OLD_PATH not in changes


def test_the_shards_that_ci_runs_split_evenly() -> None:
    import shards
    from perf_split import performance_paths

    config = json.loads(OWN_GATES.read_text())
    group = config["packages"][0]
    count = next(gate["shards"] for gate in group["checks"] if "shards" in gate)
    _, found = shards.discover_test_files(SOURCE, group, config["packages"])
    left_out = performance_paths(SOURCE / group["path"], group)
    sizes = {
        name: size
        for name, size in found.items()
        if not any(PurePosixPath(name).is_relative_to(path) for path in left_out)
    }
    assert left_out and len(sizes) < len(found)
    weights = shards.shard_weights(SOURCE, group, SOURCE, sizes)
    loads = [
        sum(weights[name] for name in part)
        for part in shards.split_runs(weights, count)[0]
    ]
    mean = sum(loads) / count
    assert max(loads) < 1.1 * mean, (
        "Run `python3 .hooks/hard-eng.py shard-times` with the folder of a CI "
        "run's shard reports to take new times"
    )
    assert min(loads) > 0.9 * mean


def test_every_record_step_gains_the_skip_inside_its_own_condition() -> None:
    from ci_jobs import with_store_skip

    def step(name: str, condition: str | None) -> str:
        line = f"        if: {condition}\n" if condition else ""
        return (
            f"      - name: {name} the record of passed gates\n{line}        uses: x\n"
        )

    skip = "steps.impact.outputs.gate_store != 'kept'"
    spaced = "      - name: Restore the record of passed gates\n\n        if: {}\n        uses: x\n"
    folded = "      - name: Save the record of passed gates\n        if: >-\n          always() ||\n          a\n        uses: x\n"
    wrapped = '      - name: Restore the record of passed gates\n        if: "always() &&\n          a"\n        uses: x\n'
    gap = "      - name: Save the record of passed gates\n        if: >-\n          always() ||\n\n          a\n        uses: x\n"
    noted = "      - name: Restore the record of passed gates\n      # note\n        if: {}\n        uses: x\n"
    before = (
        step("Restore", "a == 'b'")
        + step("Save", "always() # save on failure")
        + step("Restore", "${{ a || b }}")
        + step("Save", None)
        + step("Restore", '"always()"')
        + step("Save", "'a == ''b'''")
        + spaced.format("a")
        + folded
        + wrapped
        + step("Save", "\"contains(a, ' #b')\"")
        + gap
        + noted.format("a")
    )
    assert with_store_skip(before) == (
        step("Restore", f"a == 'b' && {skip}")
        + step("Save", f"always() && {skip} # save on failure")
        + step("Restore", f"${{{{ (a || b) && {skip} }}}}")
        + step("Save", skip)
        + step("Restore", f'"always() && {skip}"')
        + step("Save", f"\"a == 'b' && {skip}\"")
        + spaced.format(f"a && {skip}")
        + step("Save", f'"(always() || a) && {skip}"')
        + step("Restore", f'"always() && a && {skip}"')
        + step("Save", f"\"contains(a, ' #b') && {skip}\"")
        + step("Save", f'"(always() ||\\na) && {skip}"')
        + noted.format(f"a && {skip}")
    )
    assert with_store_skip(with_store_skip(before)) == with_store_skip(before)
