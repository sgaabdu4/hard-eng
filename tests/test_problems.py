"""Agents report an environment problem in one append-only file per checkout; the Stop hook and `check` show it until it is closed."""

import io
import json
import re
import shlex
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import agent_hooks
import failed_gates
import failures
import pytest
from conftest import SOURCE, commit, configure, gate
from gate_config import JsonObject
from project_files import PROBLEMS_FILE
from test_stop_checks import install_check


def entries(root: Path) -> list[JsonObject]:
    return [
        json.loads(line) for line in (root / PROBLEMS_FILE).read_text().splitlines()
    ]


def test_add_and_close_append_lines(tmp_path: Path) -> None:
    assert failures.add_problem(tmp_path, "credential", "no deploy token") == 1
    assert failures.add_problem(tmp_path, "blocked", "waiting on the owner") == 2
    failures.close_problem(tmp_path, 1)
    assert entries(tmp_path) == [
        {"id": 1, "kind": "credential", "text": "no deploy token"},
        {"id": 2, "kind": "blocked", "text": "waiting on the owner"},
        {"close": 1},
    ]
    assert [entry["id"] for entry in failures.open_problems(tmp_path)] == [2]
    assert "task" not in entries(tmp_path)[0]


def test_an_unknown_kind_or_number_is_refused(tmp_path: Path) -> None:
    refused: list[list[str]] = [[], ["remove", "1"]]
    for argv in refused:
        with pytest.raises(ValueError, match="problem takes `add <kind> <text>`"):
            failures.problem_command(tmp_path, argv)
    for argv in (["add", "weather", "rain"], ["add", "credential", "no", "key"]):
        with pytest.raises(ValueError, match="takes a kind"):
            failures.problem_command(tmp_path, argv)
    with pytest.raises(ValueError, match="one problem number"):
        failures.problem_command(tmp_path, ["close", "first"])
    failures.add_problem(tmp_path, "missing-file", "no .env.local")
    with pytest.raises(ValueError, match="no open problem 7"):
        failures.close_problem(tmp_path, 7)
    failures.close_problem(tmp_path, 1)
    with pytest.raises(ValueError, match="no open problem 1"):
        failures.close_problem(tmp_path, 1)


def test_the_command_line_adds_and_closes_a_problem(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_runner

    monkeypatch.setattr(gate_runner, "ROOT", tmp_path)
    for argv in (["add", "credential", "no signing key"], ["close", "1"]):
        monkeypatch.setattr(sys, "argv", ["hard-eng.py", "problem", *argv])
        assert gate_runner.main() == 0
    assert entries(tmp_path) == [
        {"id": 1, "kind": "credential", "text": "no signing key"},
        {"close": 1},
    ]


def test_two_processes_get_different_numbers(tmp_path: Path) -> None:
    start = tmp_path / "start"
    adder = (
        "import sys, time, pathlib\n"
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        "import failures\n"
        f"while not pathlib.Path({str(start)!r}).exists():\n"
        "    time.sleep(0.001)\n"
        f"failures.add_problem(pathlib.Path({str(tmp_path)!r}), 'blocked', sys.argv[1])\n"
    )
    runs = [
        subprocess.Popen([sys.executable, "-c", adder, text]) for text in ("a", "b")
    ]
    start.touch()
    assert [run.wait(timeout=60) for run in runs] == [0, 0]
    assert [entry["id"] for entry in entries(tmp_path)] in ([1, 2], [2, 1])


def stop_output(repository: Path, agent: str, monkeypatch: pytest.MonkeyPatch) -> str:
    monkeypatch.setattr(sys, "stdin", io.StringIO(json.dumps({"session_id": agent})))
    out = io.StringIO()
    monkeypatch.setattr(sys, "stdout", out)
    assert agent_hooks.handle_event(repository, "stop", agent) == 0
    return out.getvalue()


@pytest.mark.parametrize("agent", ["claude", "codex"])
def test_the_stop_hook_shows_open_problems_for_each_agent(
    repository: Path, agent: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    install_check(repository, "raise SystemExit(0)\n")
    assert agent_hooks.record_session(repository, {"session_id": agent})
    failures.add_problem(
        repository, "silent-tool-failure", "the linter printed nothing"
    )
    output = json.loads(stop_output(repository, agent, monkeypatch))
    assert "decision" not in output
    assert (
        "1 [silent-tool-failure] the linter printed nothing" in output["systemMessage"]
    )


def test_an_open_problem_is_not_a_repeat_failure(repository: Path) -> None:
    script = "print('OUTPUT ./lint')\nprint('bad line')\nprint('FAIL lint (exit 1; elapsed 1.0s) @ .')\n"
    log = "OUTPUT ./lint\nbad line\nFAIL lint (exit 1; elapsed 1.0s) @ .\n"
    failures.add_problem(
        repository, "silent-tool-failure", "the linter printed nothing"
    )
    noted = log + failures.problem_notice(repository)
    assert failed_gates.failure_summary(noted) == failed_gates.failure_summary(log)
    install_check(
        repository,
        script
        + f"print({failures.problem_notice(repository)!r})\nraise SystemExit(1)\n",
    )
    assert agent_hooks.record_session(repository, {"session_id": "repeat"})
    (repository / "work.py").write_text("value = 1\n")
    agent_hooks.completion(repository, {"session_id": "repeat"})
    seen = json.loads((repository / ".hard-eng/failures.json").read_text())
    other = repository.parent / "plain"
    other.mkdir()
    failures.repeat_note(other, failed_gates.failure_summary(log))
    assert (
        seen.keys()
        == json.loads((other / ".hard-eng/failures.json").read_text()).keys()
    )


def test_the_stop_message_shows_a_problem_once(repository: Path) -> None:
    failures.add_problem(repository, "blocked", "the staging account is locked")
    install_check(
        repository,
        f"print('broken without a gate line')\nprint({failures.problem_notice(repository)!r})\nraise SystemExit(1)\n",
    )
    assert agent_hooks.record_session(repository, {"session_id": "once"})
    (repository / "work.py").write_text("value = 1\n")
    output = agent_hooks.completion(repository, {"session_id": "once"})
    assert output["decision"] == "block"
    assert json.dumps(output).count("the staging account is locked") == 1


def test_the_stop_message_keeps_a_refusal_printed_after_the_problems(
    repository: Path,
) -> None:
    failures.add_problem(repository, "blocked", "the staging account is locked")
    install_check(
        repository,
        f"print({failures.problem_notice(repository)!r})\n"
        "print('Hard Eng: repository changes need an applicable PLAN.md')\n"
        "raise SystemExit(1)\n",
    )
    assert agent_hooks.record_session(repository, {"session_id": "refused"})
    (repository / "work.py").write_text("value = 1\n")
    output = json.dumps(agent_hooks.completion(repository, {"session_id": "refused"}))
    assert "repository changes need an applicable PLAN.md" in output
    assert output.count("the staging account is locked") == 1


def test_check_prints_open_problems(
    runner: ModuleType,
    capfd: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(runner.ROOT, [gate("passes", "print('ok')")])
    failures.add_problem(runner.ROOT, "credential", "no signing key")
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    with pytest.raises(SystemExit) as ended:
        runner.run()
    assert ended.value.code == 0
    out = capfd.readouterr().out
    assert out.rstrip().endswith("1 [credential] no signing key"), out


def test_the_build_skill_names_the_problem_command(tmp_path: Path) -> None:
    route = "../research/references/troubleshooting.md"
    assert route in (SOURCE / ".agents/skills/he-build/SKILL.md").read_text()
    skill = (
        SOURCE / ".agents/skills/research/references/troubleshooting.md"
    ).read_text()
    commands = re.findall(r"`python3 \.hooks/hard-eng\.py (problem [^`]+)`", skill)
    assert commands
    for command in commands:
        filled = {"<kind>": "blocked", "<number>": "1"}
        words = [filled.get(word, word) for word in shlex.split(command)]
        assert words[0] == "problem"
        assert failures.problem_command(tmp_path, words[1:]) == 0
    assert entries(tmp_path) == [
        {"id": 1, "kind": "blocked", "text": "<what is missing, where>"},
        {"close": 1},
    ]


def test_a_row_cut_short_does_not_swallow_the_next_entry(tmp_path: Path) -> None:
    path = tmp_path / PROBLEMS_FILE
    path.parent.mkdir(parents=True)
    path.write_text('{"id": 1, "kind": "blocked", "te')
    number = failures.add_problem(tmp_path, "credential", "no signing key")
    assert [entry["text"] for entry in failures.open_problems(tmp_path)] == [
        "no signing key"
    ]
    assert number == 1


def test_check_prints_open_problems_when_it_refuses(
    runner: ModuleType,
    capfd: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(runner.ROOT, [gate("passes", "print('ok')")])
    with (runner.ROOT / ".git/config").open("a") as config:
        config.write("[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n")
    commit(runner.ROOT, "base")
    failures.add_problem(runner.ROOT, "credential", "no signing key")
    (runner.ROOT / "AGENTS.md").write_text("# Rules\n\nNEVER push; ALWAYS ask\n")
    monkeypatch.setattr(
        sys, "argv", ["hard-eng.py", "check", "--quick", "--base", "HEAD"]
    )
    monkeypatch.setattr(sys, "stderr", sys.stdout)
    with pytest.raises(SystemExit) as ended:
        runner.run()
    assert ended.value.code == 1
    out = capfd.readouterr().out
    assert "Hard Eng: " in out
    assert out.rstrip().endswith("1 [credential] no signing key"), out


def test_the_continuation_stop_shows_open_problems(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failures.add_problem(repository, "credential", "no signing key")
    payload = {"session_id": "claude", "stop_hook_active": True}
    monkeypatch.setattr(sys, "stdin", io.StringIO(json.dumps(payload)))
    out = io.StringIO()
    monkeypatch.setattr(sys, "stdout", out)
    assert agent_hooks.handle_event(repository, "stop", "claude") == 0
    output = json.loads(out.getvalue())
    assert "decision" not in output
    assert "no stop-hook loop" in output["systemMessage"]
    assert "1 [credential] no signing key" in output["systemMessage"]
