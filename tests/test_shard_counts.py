"""Each reader of the shard count works for each count that this repository may use."""

import json
import re
from pathlib import Path
from types import ModuleType

import pytest
import shards
import test_shards
import yaml
from conftest import SOURCE, WORKFLOW_TEMPLATE
from gate_config import Gate, GateConfig, Group, config_groups
from test_shard_workflow import suite_config
from test_shards import cov_json, junit_text, keep_shard, merge_group, run_merge

COUNTS = (12, 14, 16)
merge_project = test_shards.merge_project


def own_config(count: int) -> tuple[GateConfig, Group, Gate]:
    config: GateConfig = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    group = config["packages"][0]
    gate = next(gate for gate in group["checks"] if "shards" in gate)
    gate["shards"] = count
    return config, group, gate


@pytest.mark.parametrize("count", COUNTS)
def test_each_count_works_at_every_reader(count: int) -> None:
    import ci_setup

    config, group, _ = own_config(count)
    groups = config_groups(config)
    base, sizes = shards.discover_test_files(SOURCE, group, config["packages"])
    parts = shards.split_runs(shards.shard_weights(SOURCE, group, base, sizes), count)[
        0
    ]
    assert len(parts) == count
    assert all(parts)
    assert sorted(name for part in parts for name in part) == sorted(sizes)
    dart = [any(shards._code_uses_dart(base / name) for name in part) for part in parts]
    numbers = [str(number) for number in range(1, count + 1)]
    for number, uses_dart in zip(numbers, dart, strict=True):
        chosen = shards.shard_groups(groups, number)
        assert [gate.get("part") for found in chosen for gate in found["checks"]].count(
            number
        ) == 1
        tools = ci_setup.impact_tools(SOURCE, chosen, groups)
        assert ("dart@latest" in tools) is uses_dart
    assert shards.shard_groups(groups, str(count + 1)) == []
    workflow = yaml.safe_load(
        shards.split_test_shards(config, WORKFLOW_TEMPLATE.read_text())
    )
    listed = workflow["jobs"]["tests"]["strategy"]["matrix"]["shard"]
    assert [str(number) for number in listed] == numbers


@pytest.mark.parametrize("count", COUNTS)
def test_the_join_needs_the_report_of_each_shard(
    runner: ModuleType,
    merge_project: Path,
    capsys: pytest.CaptureFixture[str],
    count: int,
) -> None:
    for number in range(1, count + 1):
        reports = (junit_text(f"case_{number}"), cov_json({number}, count))
        keep_shard(merge_project, number, ".", [f"tests/test_{number}.py"], reports)
    groups = merge_group(".", count)
    assert run_merge(runner, groups) is False
    joined = (merge_project / "j.xml").read_text()
    assert sorted(re.findall(r"case_(\d+)", joined), key=int) == [
        str(number) for number in range(1, count + 1)
    ]
    covered = json.loads((merge_project / "c.json").read_text())["files"]["lib.py"]
    assert covered["executed_lines"] == list(range(1, count + 1))
    (merge_project / f"coverage/shards/{count}/j.xml").unlink()
    capsys.readouterr()
    assert run_merge(runner, groups) is True
    assert (
        f"Shard {count} of {count} for ./tests sent no reports"
        in capsys.readouterr().out
    )


def test_the_job_list_the_gates_file_and_the_join_agree(tmp_path: Path) -> None:
    config: GateConfig = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    workflow = yaml.safe_load((SOURCE / ".github/workflows/hard-eng.yml").read_text())
    listed = workflow["jobs"]["tests"]["strategy"]["matrix"]["shard"]
    [group] = shards.shard_groups(config_groups(config), "merge")
    [gate] = group["checks"]
    assert listed == list(range(1, gate["shards"] + 1))
    for number in listed:
        folder = shards.shard_folder(tmp_path, str(number), group)
        for name, text in (
            ("shard-files.txt", f"tests/test_{number}.py\n"),
            (gate["report"]["tests"], junit_text(f"case_{number}")),
            (gate["report"]["coverage"], cov_json({number}, len(listed))),
        ):
            (folder / name).parent.mkdir(parents=True, exist_ok=True)
            (folder / name).write_text(text)
    shards.merge_reports(tmp_path, group, gate, gate["command"])
    joined = (tmp_path / gate["report"]["tests"]).read_text()
    assert [int(number) for number in re.findall(r"case_(\d+)", joined)] == listed
    covered = json.loads((tmp_path / gate["report"]["coverage"]).read_text())
    assert covered["files"]["lib.py"]["executed_lines"] == listed


@pytest.mark.parametrize("count", COUNTS)
def test_the_stored_times_read_the_report_of_each_shard(
    tmp_path: Path, count: int
) -> None:
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(suite_config(count)))
    (tmp_path / "tests").mkdir()
    for number in range(1, count + 1):
        (tmp_path / f"tests/test_{number}.py").write_text("")
        report = tmp_path / f"run/hard-eng-shard-{number}/{number}/j.xml"
        report.parent.mkdir(parents=True)
        report.write_text(
            f'<testsuite><testcase classname="tests.test_{number}" name="one" time="{number}"/></testsuite>'
        )
    assert shards.shard_times_command(tmp_path, [tmp_path / "run"]) == 0
    assert json.loads((tmp_path / shards.SHARD_TIMES_FILE).read_text()) == {
        f"tests/test_{number}.py": number * 1000 for number in range(1, count + 1)
    }


def test_no_installed_file_sets_a_shard_count() -> None:
    fixed = re.compile(r"""["']shards["']\s*:\s*\d""")
    files = [
        path
        for folder in (".agents/skills/he/templates", ".agents/starters", ".hooks")
        for path in (SOURCE / folder).rglob("*")
        if path.suffix in {".json", ".py", ".yml"} and path.is_file()
    ]
    files.append(SOURCE / "setup.py")
    assert len(files) > 100
    assert [path.name for path in files if fixed.search(path.read_text())] == []
