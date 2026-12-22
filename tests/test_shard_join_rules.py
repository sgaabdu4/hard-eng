"""The join of the shards in CI leaves the rules to the job of `--shard rest`."""

from pathlib import Path
from types import ModuleType

import gate_config
import pytest
from conftest import configure
from test_shards import provisioned_nothing, serve

FINDING = "a rule finding"


@pytest.mark.parametrize(
    ("shard", "host", "judged"),
    [
        (None, "", True),
        (None, "GITHUB_ACTIONS", True),
        (None, "GITLAB_CI", True),
        ("rest", "", True),
        ("rest", "GITHUB_ACTIONS", True),
        ("rest", "GITLAB_CI", True),
        ("1", "", False),
        ("1", "GITHUB_ACTIONS", False),
        ("1", "GITLAB_CI", False),
        ("merge", "", True),
        ("merge", "GITHUB_ACTIONS", False),
        ("merge", "GITLAB_CI", False),
    ],
)
def test_only_the_rest_job_judges_the_rules_in_ci(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    shard: str | None,
    host: str,
    judged: bool,
) -> None:
    import debt

    def finding(*_arguments: object) -> tuple[set[str], list[str]]:
        return set(), [FINDING]

    configure(runner.ROOT, [])
    monkeypatch.setattr(gate_config, "load_groups", serve([]))
    monkeypatch.setattr(runner, "provision_tools", provisioned_nothing)
    monkeypatch.setattr(runner, "judge_settings", provisioned_nothing)
    monkeypatch.setattr(debt, "checked_rules", finding)
    if host:
        monkeypatch.setenv(host, "true")
    result = runner.check(base="0" * 40, verify_plan=False, shard=shard)
    assert (result, FINDING in capsys.readouterr().err) == (int(judged), judged)


def test_the_join_in_ci_still_judges_the_records_of_the_plans(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans

    def refused(_root: Path, _base: str | None) -> None:
        raise ValueError("a record problem")

    configure(runner.ROOT, [])
    monkeypatch.setattr(gate_config, "load_groups", serve([]))
    monkeypatch.setattr(plans, "validate_records", refused)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    with pytest.raises(ValueError, match="a record problem"):
        runner.check(base="0" * 40, verify_plan=False, shard="merge")
