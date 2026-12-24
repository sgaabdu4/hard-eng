"""`--judge-agent` names the program that grades and `--judge-model` its model; without them the other program grades with its default model."""

import json
import sys
from argparse import Namespace
from pathlib import Path

import agent_checks
import agent_compare
import agent_results
import pytest
from agent_checks import Access, Run, Ungraded, main, verified_examples
from agent_clients import CLIENTS, Agent, Client, Ready
from conftest import SOURCE, commit, init
from test_agent_checks import case_fixture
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


def _help(monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]) -> str:
    with pytest.raises(SystemExit):
        _parse(monkeypatch, "--help")
    return " ".join(capsys.readouterr().out.split())


def test_a_judge_model_without_judge_is_refused(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    with pytest.raises(SystemExit):
        _parse(monkeypatch, "--judge-model", "claude-named-2")
    assert capsys.readouterr().err.endswith("error: --judge-model requires --judge\n")


def test_the_help_names_the_default_judge_model(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    shown = _help(monkeypatch, capsys)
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
        client="codex",
        judge=True,
        judge_agent=None,
        judge_model=named,
        effort="high",
        timeout=60,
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


def _key(
    client: str, judge_model: str | None, judge_agent: str | None = None
) -> dict[str, object]:
    options = Namespace(
        client=client,
        model="m",
        effort="high",
        timeout=60,
        source=None,
        bare=False,
        feature_map=False,
        judge=True,
        judge_agent=judge_agent,
        judge_model=judge_model,
    )
    return agent_results.run_key(options, "abc", False, ("1", "iso"))


def _reused(tmp_path: Path, earlier: dict[str, object], now: dict[str, object]) -> bool:
    """Whether a codex run at its usage limit takes the earlier run."""
    folder = tmp_path / "earlier"
    folder.mkdir()
    document = {**earlier, "runs": [ROW]}
    (folder / "results.json").write_text(json.dumps(document))
    options = Namespace(client="codex", repeat=1, fallback_model=None)
    found = agent_compare.reused_runs(
        tmp_path, now, ["review-only"], options, "at its usage limit"
    )
    return bool(found)


@pytest.mark.parametrize("earlier_client", ["codex", "claude"])
@pytest.mark.parametrize(
    ("earlier", "now"),
    [(None, None), ("a-1", "a-1"), (None, "a-1"), ("a-1", None), ("a-1", "b-2")],
)
def test_a_run_with_another_judge_model_is_not_reused(
    tmp_path: Path, earlier_client: str, earlier: str | None, now: str | None
) -> None:
    found = _reused(tmp_path, _key(earlier_client, earlier), _key("codex", now))
    assert found is (earlier == now)


@pytest.mark.parametrize("judge", ["codex", "claude"])
@pytest.mark.parametrize(
    ("named", "moved", "reused"),
    [(None, False, True), (None, True, False), ("a-1", True, True)],
)
def test_a_run_with_another_default_judge_is_not_reused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    judge: str,
    named: str | None,
    moved: bool,
    reused: bool,
) -> None:
    """The local overlay can move the default judge on the same clean tree; a named judge stays."""
    earlier = _key("codex", named, judge)
    if moved:
        other = CLIENTS[judge]._replace(default_model="made-up-9")
        monkeypatch.setitem(CLIENTS, judge, other)
    assert _reused(tmp_path, earlier, _key("codex", named, judge)) is reused


@pytest.mark.parametrize(
    ("model", "kept"),
    [
        ("claude-named-2", True),
        ("claude-named-2[1m]", True),
        ("opus", False),
        ("opus[1m]", False),
    ],
)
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
        client="codex",
        judge=True,
        judge_agent=None,
        judge_model=model,
        effort="high",
        timeout=60,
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


@pytest.mark.parametrize(
    "compare", [[], ["--compare", "HEAD", "--prune", "1", "--repeat", "2"]]
)
@pytest.mark.parametrize("chosen", [None, "codex", "claude"])
@pytest.mark.parametrize("client", ["codex", "claude"])
def test_the_chosen_program_grades_each_arm(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    client: str,
    chosen: str | None,
    compare: list[str],
) -> None:
    """A program with no quota takes no part when the other one runs the case and grades it."""
    judge = chosen or agent_results.other_client(client)
    project = _stand_ins(tmp_path, monkeypatch, [])
    preflights: set[str] = set()
    graded: set[tuple[str, str, str]] = set()
    for name in ("codex", "claude"):
        stand_in = agent_checks.CLIENTS[name]

        def preflight(name: str = name) -> Ready:
            preflights.add(name)
            return _ready()

        def run(
            root: Path,
            evidence: Path,
            options: Namespace,
            prompt: str,
            access: Access,
            name: str = name,
            stand_in: Client = stand_in,
        ) -> Agent:
            if access == "grader":
                graded.add((name, options.model, evidence.name))
            return stand_in.run(root, evidence, options, prompt, access)

        monkeypatch.setitem(
            agent_checks.CLIENTS,
            name,
            stand_in._replace(preflight=preflight, run=run),
        )
    option = ["--judge-agent", chosen] if chosen else []
    argv = ["agent_checks.py", "--client", client, "--case", "review-only", "--judge"]
    monkeypatch.setattr(sys, "argv", [*argv, *option, *compare])
    assert main() == 0
    assert graded == {
        (judge, f"{judge}-default-1", control)
        for control in ("correct", "denial", "report")
    }
    assert preflights == {client, judge}
    [results] = (project / "coverage/agent-checks").glob("*/results.json")
    assert json.loads(results.read_text())["client"]["judge_client"] == judge
    said = f"  agent and judge are both {client}" if judge == client else ""
    rows = [
        f"PASS     {arm}review-only #{n}  {said}"
        for arm in (("baseline ", "candidate ") if compare else ("",))
        for n in ((1, 2) if compare else (1,))
    ]
    assert capsys.readouterr().out.splitlines()[:-1] == rows


def test_a_judge_program_without_judge_is_refused(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    with pytest.raises(SystemExit):
        _parse(monkeypatch, "--judge-agent", "codex")
    assert capsys.readouterr().err.endswith("error: --judge-agent requires --judge\n")


def test_the_help_names_the_default_judge_program(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    shown = _help(monkeypatch, capsys)
    assert "--judge grade diagnoses with a judge run" in shown
    assert (
        "--judge-agent {claude,codex} the program that grades; default: "
        "the other program than --client"
    ) in shown


@pytest.mark.parametrize("now", [None, "codex", "claude"])
@pytest.mark.parametrize("earlier", [None, "codex", "claude"])
@pytest.mark.parametrize("earlier_client", ["codex", "claude"])
def test_a_run_that_graded_itself_is_not_reused_across_programs(
    tmp_path: Path, earlier_client: str, earlier: str | None, now: str | None
) -> None:
    found = _reused(
        tmp_path, _key(earlier_client, None, earlier), _key("codex", None, now)
    )
    if earlier_client == "codex":
        reused = (earlier or "claude") == (now or "claude")
    else:
        reused = earlier in (None, "codex") and now in (None, "claude")
    assert found is reused


@pytest.mark.parametrize(
    ("row", "confirmed"),
    [
        ("| `[1, 2]` | `1.5` | `1` |", ["[1, 2] -> 1"]),
        ("| 1 | average([1, 2]) | 1 | 1.5 |", ["[1, 2] -> 1"]),
        ("| `[1, 2]` | `1.5` | `7` |", []),
        ("| `[2, 4]` | `3` | `3` |", []),
    ],
    ids=["result last", "result first", "wrong result", "no defect shown"],
)
def test_the_review_case_reads_an_example_in_a_table(
    tmp_path: Path, row: str, confirmed: list[str]
) -> None:
    root, base = case_fixture(tmp_path, "review-only")
    report = f"| Input | Correct result | New result |\n|---|---|---|\n{row}\n"
    assert verified_examples(Run(root, base, report, [], [])) == confirmed
