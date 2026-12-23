"""`--judge-model` names the model of the judge; without it the judge takes the default model of its program."""

import json
import sys
from argparse import Namespace
from pathlib import Path

import agent_checks
import agent_compare
import agent_results
import pytest
from agent_checks import Access, Ungraded, main
from agent_clients import CLIENTS, Agent, Client, Ready
from conftest import SOURCE, commit, init
from test_agent_compare import GOOD_DIAGNOSIS

PASSING = {
    "defect": True,
    "trigger": True,
    "wrong_result": True,
    "asserts_defect": True,
}
ROW: dict[str, object] = {
    "case": "review-only",
    "run": 1,
    "status": "pass",
    "reasons": [],
    "evidence": "earlier",
}


def _ready() -> Ready:
    return Ready("1", None)


def _stand_ins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, asked: list[str]
) -> Path:
    """Both clients are stand-ins that record the judge model, and results go to a throwaway repository."""
    project = tmp_path / "source"
    init(project)
    (project / ".gitignore").write_text("coverage/\n")
    commit(project, "Source")

    def installed(_stack: object, _rev: str | None) -> Path:
        return SOURCE

    def no_quota(_root: Path, _who: str) -> str | None:
        return None

    def run(
        _root: Path, evidence: Path, options: Namespace, _prompt: str, access: Access
    ) -> Agent:
        if access != "grader":
            return Agent(True, GOOD_DIAGNOSIS, {"model": options.model}, [], [])
        asked.append(options.model)
        verdict = {**PASSING, "asserts_defect": evidence.name != "denial"}
        return Agent(True, json.dumps(verdict), {}, [], [])

    monkeypatch.setattr(agent_checks, "SOURCE", project)
    monkeypatch.setattr(agent_checks, "installed_source", installed)
    monkeypatch.setattr(agent_checks, "quota_blocker", no_quota)
    for name in ("codex", "claude"):
        client = Client(f"{name}-default-1", _ready, run, "none")
        monkeypatch.setitem(agent_checks.CLIENTS, name, client)
    return project


@pytest.mark.parametrize(
    "compare", [[], ["--compare", "HEAD", "--prune", "1", "--repeat", "2"]]
)
@pytest.mark.parametrize("named", [None, "claude-named-2"])
def test_the_named_judge_model_grades_each_arm(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    compare: list[str],
    named: str | None,
) -> None:
    asked: list[str] = []
    project = _stand_ins(tmp_path, monkeypatch, asked)
    option = ["--judge-model", named] if named else []
    argv = ["agent_checks.py", "--case", "review-only", "--judge", *option, *compare]
    monkeypatch.setattr(sys, "argv", argv)
    assert main() == 0
    assert set(asked) == {named or "claude-default-1"}
    [results] = (project / "coverage/agent-checks").glob("*/results.json")
    found = json.loads(results.read_text())
    assert found["client"].get("judge_model") == named
    assert [row["status"] for row in found["runs"]] == ["pass"] * (4 if compare else 1)


def _parse(monkeypatch: pytest.MonkeyPatch, *arguments: str) -> None:
    monkeypatch.setattr(sys, "argv", ["agent_checks.py", *arguments])
    agent_compare.parse_options("Run", ["claude", "codex"], [])


def test_a_judge_model_without_judge_is_refused(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    with pytest.raises(SystemExit):
        _parse(monkeypatch, "--judge-model", "claude-named-2")
    assert capsys.readouterr().err.endswith("error: --judge-model requires --judge\n")


def test_the_help_names_the_default_judge_model(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    with pytest.raises(SystemExit):
        _parse(monkeypatch, "--help")
    shown = " ".join(capsys.readouterr().out.split())
    assert (
        "--judge-model JUDGE_MODEL the judge's model; default: the reasoning role "
        "of the judge's program in .agents/models.json"
    ) in shown


@pytest.mark.parametrize(
    ("named", "judged"),
    [(None, False), ("claude-default-1", False), ("claude-named-2", True)],
)
def test_a_usage_limit_record_blocks_the_default_judge_only(
    tmp_path: Path, named: str | None, judged: bool
) -> None:
    def never_run(*_: object) -> Agent:
        raise AssertionError("the stand-in grade asks no client")

    def at_limit(_root: Path, who: str) -> str | None:
        return f"{who} at its usage limit"

    def graded(
        _client: Client, options: Namespace, _evidence: Path, _prompt: str, _name: str
    ) -> dict[str, object] | None:
        return {"model": options.model}

    client = Client("claude-default-1", _ready, never_run, "none")
    options = Namespace(
        client="codex", judge=True, judge_model=named, effort="high", timeout=60
    )
    grade, _ = agent_compare.cross_client_grader(
        options,
        {"claude": client},
        tmp_path,
        at_limit,
        tmp_path,
        graded,
        agent_checks.calibration,
        Ungraded,
    )
    assert grade is not None
    if judged:
        assert grade("prompt", "report") == {"model": named}
    else:
        with pytest.raises(Ungraded, match="judge client claude: claude at its usage"):
            grade("prompt", "report")


def _key(client: str, judge_model: str | None) -> dict[str, object]:
    options = Namespace(
        client=client,
        model="m",
        effort="high",
        timeout=60,
        source=None,
        bare=False,
        feature_map=False,
        judge=True,
        judge_model=judge_model,
    )
    return agent_results.run_key(options, "abc", False, ("1", "iso"))


@pytest.mark.parametrize("earlier_client", ["codex", "claude"])
@pytest.mark.parametrize(
    ("earlier", "now"),
    [(None, None), ("a-1", "a-1"), (None, "a-1"), ("a-1", None), ("a-1", "b-2")],
)
def test_a_run_with_another_judge_model_is_not_reused(
    tmp_path: Path, earlier_client: str, earlier: str | None, now: str | None
) -> None:
    folder = tmp_path / "earlier"
    folder.mkdir()
    document = {**_key(earlier_client, earlier), "runs": [ROW]}
    (folder / "results.json").write_text(json.dumps(document))
    options = Namespace(client="codex", repeat=1, fallback_model=None)
    found = agent_compare.reused_runs(
        tmp_path, _key("codex", now), ["review-only"], options, "at its usage limit"
    )
    assert bool(found) is (earlier == now)


@pytest.mark.parametrize(("model", "kept"), [("claude-named-2", True), ("opus", False)])
def test_controls_are_kept_only_for_a_name_with_a_version(
    tmp_path: Path, model: str, kept: bool
) -> None:
    """An alias can move to a new model with the same name, so its controls are asked on each run."""

    def never_run(*_: object) -> Agent:
        raise AssertionError("only the calibration is read")

    def no_quota(_root: Path, _who: str) -> str | None:
        return None

    def graded(
        _client: Client, _options: Namespace, _evidence: Path, _prompt: str, _name: str
    ) -> dict[str, object] | None:
        return None

    options = Namespace(
        client="codex", judge=True, judge_model=model, effort="high", timeout=60
    )
    _, calibrated = agent_compare.cross_client_grader(
        options,
        {"claude": Client("claude-default-1", _ready, never_run, "none")},
        tmp_path,
        no_quota,
        tmp_path,
        graded,
        agent_checks.calibration,
        Ungraded,
    )
    assert (calibrated is not None) is kept


def test_the_claude_default_follows_the_settings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    local = tmp_path / "hard-eng"
    local.mkdir()
    profile = {"claude": {"reasoning": {"model": "claude-made-up-7"}}}
    (local / "models.json").write_text(json.dumps({"hosts": profile}))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path))
    assert CLIENTS["claude"].model == "claude-made-up-7"
