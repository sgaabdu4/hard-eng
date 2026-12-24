"""The join of the shards reads the stored test times of the folder that pytest reports from, as the split does."""

import json
from pathlib import Path

import pytest
import shards
from test_shards import cov_json, junit_text, keep_shard, pytest_group, shard_gate


@pytest.mark.parametrize(
    ("name", "named"),
    [("tests/test_a.py", False), ("nested/tests/test_a.py", True)],
    ids=["pytest reports from the package", "pytest reports from the root"],
)
def test_the_join_reads_the_stored_times_of_the_folder_that_pytest_reports_from(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], name: str, named: bool
) -> None:
    (tmp_path / "nested/tests").mkdir(parents=True)
    (tmp_path / "nested/tests/test_a.py").write_text("")
    (tmp_path / "nested/lib.py").write_text("")
    (tmp_path / shards.SHARD_TIMES_FILE).write_text(json.dumps({name: 1000}))
    module = name.removesuffix(".py").replace("/", ".")
    report = junit_text("one").replace(
        "<testcase ", f'<testcase classname="{module}" time="100" '
    )
    keep_shard(tmp_path, 1, "nested", [name], (report, cov_json({1}, 1)))
    gate = shard_gate(1)

    shards.merge_reports(
        tmp_path, pytest_group("nested", [gate]), gate, gate["command"]
    )

    assert ("took much longer" in capsys.readouterr().out) is named
