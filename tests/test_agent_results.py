"""An agent case run lists the rule files it read, fails a rule-text case that never read its rule file, and skips runs that cannot add a result."""

import json
import os
import shutil
import signal
import subprocess
import sys
from argparse import Namespace
from pathlib import Path
from urllib.parse import quote

import agent_checks
import agent_clients
import agent_results
import pytest
from agent_actions import Action, claude_actions, rule_files_read
from agent_checks import CASES, Outcome, main
from agent_clients import Agent, Client, Ready
from agent_doc_text import QUESTIONS
from challenge import common_dir, delay_path, program_identity
from conftest import SOURCE, commit, fake_cli, init
from models import role_config, trusted_base_ref

RULE = ".agents/skills/he/references/rule.md"
LONG = [f"Rule {n}: " + "a reader must see this whole rule line " * 3 for n in range(4)]
SKILL = ".agents/skills/he/SKILL.md"


@pytest.fixture(autouse=True)
def isolated_claude_settings(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("CLAUDE_CONFIG_DIR", raising=False)
    monkeypatch.delenv("ANTHROPIC_BASE_URL", raising=False)


def test_agent_checks_help_without_pythonpath(tmp_path: Path) -> None:
    result = subprocess.run(
        [sys.executable, "tests/agent_checks.py", "--help"],
        cwd=SOURCE,
        env={"HOME": str(tmp_path), "PATH": os.defpath},
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "--judge" in result.stdout


def returned(name: str, text: str) -> list[Action]:
    return [Action("command", f"cat {name}", True, text[-2000:], text)]


def test_a_run_lists_a_rule_file_only_when_its_tool_results_returned_whole_lines(
    tmp_path: Path,
) -> None:
    (tmp_path / RULE).parent.mkdir(parents=True)
    (tmp_path / RULE).write_text("\n".join(LONG) + "\n")
    assert rule_files_read(returned(RULE, "\n".join(LONG)), tmp_path) == [RULE]
    cut = "\n".join(line[:60] for line in LONG)
    assert rule_files_read(returned(RULE, cut), tmp_path) == []
    (tmp_path / SKILL).write_text("\n".join(LONG) + "\n")
    listed = [Action("command", f"ls {SKILL}", True, SKILL, SKILL)]
    assert rule_files_read(listed, tmp_path) == []


def tool_call(
    call: str, name: str, given: dict[str, str], content: str
) -> list[dict[str, object]]:
    return [
        {"type": "tool_use", "id": call, "name": name, "input": given},
        {"type": "tool_result", "tool_use_id": call, "content": content},
    ]


def test_a_claude_read_and_skill_load_list_their_rule_files(tmp_path: Path) -> None:
    (tmp_path / RULE).parent.mkdir(parents=True)
    (tmp_path / RULE).write_text("\n".join(LONG) + "\n")
    (tmp_path / SKILL).write_text("# He\n")
    numbered = "\n".join(f"{n}\t{line}" for n, line in enumerate(LONG, 1))
    uses = [
        *tool_call("r", "Read", {"file_path": str(tmp_path / RULE)}, numbered),
        *tool_call("s", "Skill", {"skill": "he"}, "Launching skill: he"),
    ]
    actions = claude_actions([{"message": {"content": uses}}])
    assert rule_files_read(actions, tmp_path) == [SKILL, RULE]
    (tmp_path / SKILL).write_text("\n".join(LONG) + "\n")
    title = tool_call("t", "Read", {"file_path": str(tmp_path / SKILL)}, "1\t# He")
    assert (
        rule_files_read(claude_actions([{"message": {"content": title}}]), tmp_path)
        == []
    )


@pytest.mark.parametrize(
    "guide",
    [
        "ui-behaviors/drag.md",
        "ui-behaviors/sortable-table.md",
        "ui-behaviors/drag-and-drop.md",
        "visual-design/apply-webgl-shaders.md",
        "built-in-ai/summarizer.md",
    ],
)
def test_reading_one_embedded_guide_records_only_that_guide(guide: str) -> None:
    rel = f".agents/skills/e2e/references/official/modern-web-guidance/{guide}"
    text = (SOURCE / rel).read_text()
    assert rule_files_read(returned(rel, text), SOURCE) == [rel]


def test_context_lines_and_identical_twin_guides_attribute_only_their_source() -> None:
    drag = (
        ".agents/skills/e2e/references/official/modern-web-guidance"
        "/ui-behaviors/drag-and-drop.md"
    )
    drag_lines = (SOURCE / drag).read_text().splitlines()
    start = next(
        i for i, line in enumerate(drag_lines) if line.startswith("## Support keyboard")
    )
    rg_context = "\n".join(
        f"{start + 1 + offset}{':' if offset == 0 else '-'}{line}"
        for offset, line in enumerate(drag_lines[start : start + 21])
    )
    assert rule_files_read(
        [
            Action(
                "command",
                f"rg -n -A 20 '^## Support keyboard' {drag}",
                True,
                "",
                rg_context,
            )
        ],
        SOURCE,
    ) == [drag]

    lm = (
        ".agents/skills/e2e/references/official/modern-web-guidance"
        "/built-in-ai/language-model.md"
    )
    lm_text = (SOURCE / lm).read_text()
    assert rule_files_read(
        [Action("reference", str(SOURCE / lm), True, "", lm_text)], SOURCE
    ) == [lm]
    twin = lm.replace("language-model", "prompt-api")
    for read in (
        "cat language-m*.md",
        f"cat {lm}",
        f"sed -n '1,400p' {SOURCE / lm} {twin}",
        f"wc -l {twin}; cat {lm}",
        f"rg -n -A 10 '^## |\\.md' {lm}",
        "rg -n --no-filename -g '!prompt-api.md' Gemini .",
    ):
        assert (
            rule_files_read([Action("command", read, True, "", lm_text)], SOURCE) == []
        )
    prefixed = "\n".join(
        f"built-in-ai/language-model.md-{n}-{line}"
        for n, line in enumerate(lm_text.splitlines()[:25], 1)
    )
    for read in (
        "rg -n -g '!prompt-api.md' -A 20 Gemini .",
        f"wc -l {twin}; rg -n -H -A 10 Gemini {lm}",
    ):
        assert rule_files_read(
            [Action("command", read, True, "", prefixed)], SOURCE
        ) == [lm]
    other = lm.replace("language-model", "language-detection")
    assert rule_files_read(
        [
            Action(
                "command",
                f"sed -n '1,400p' {lm}; sed -n '1,400p' {other}",
                True,
                "",
                lm_text + (SOURCE / other).read_text(),
            )
        ],
        SOURCE,
    ) == [other]


@pytest.mark.parametrize("returns", ["nothing", "a cut sentence", "the sentence"])
def test_a_rule_text_case_fails_a_run_that_never_read_its_rule_file(
    tmp_path: Path, returns: str
) -> None:
    def run(*_: object) -> Agent:
        return Agent(True, "", {"model": "opus"}, [], returned(answer.reference, text))

    case = next(case for case in CASES if case.name == "closing-round-scope")
    answer = QUESTIONS[case.name][1]
    text = {"nothing": "", "a cut sentence": answer.sentence[:30]}.get(
        returns, answer.sentence
    )
    options = Namespace(
        model="opus", installed=SOURCE, bare=False, judge=False, feature_map=False
    )
    client = Client("opus", lambda: Ready("1", None), run, "none")
    found = agent_checks.execute(case, client, options, tmp_path / "run")
    if returns == "the sentence":
        assert found.status == "blocked"
        assert "rerun with --judge" in found.reasons[0]
    else:
        missed = [f"no tool result returned {answer.missing}"]
        assert (found.status, found.reasons) == ("fail", missed)


def test_claude_settings_follow_selected_profile(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    default = tmp_path / ".claude"
    default.mkdir()
    (default / "settings.json").write_text('{"apiKeyHelper":"other-fixture"}')
    profile = tmp_path / "selected"
    profile.mkdir()
    monkeypatch.setenv("CLAUDE_CONFIG_DIR", str(profile))
    assert agent_clients.claude_user_settings() == {}
    selected = {
        "apiKeyHelper": "fixture-only",
        "env": {"ANTHROPIC_BASE_URL": "https://selected.invalid"},
    }
    (profile / "settings.json").write_text(json.dumps(selected))
    assert agent_clients.claude_user_settings() == selected


@pytest.mark.parametrize("helper", [None, "fixture-only"])
@pytest.mark.parametrize("endpoint", [None, "https://gateway.invalid"])
def test_claude_isolates_user_settings_except_sign_in(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    helper: str | None,
    endpoint: str | None,
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    login = {"apiKeyHelper": helper} if helper else {}
    route = {"ANTHROPIC_BASE_URL": endpoint} if endpoint else {}
    env = {"OTHER": "excluded", **route}
    user.write_text(
        json.dumps(
            {"enabledPlugins": {"extra": True}, "hooks": {}, "env": env, **login}
        )
    )
    evidence = tmp_path / "evidence"
    evidence.mkdir()

    def stream(
        command: list[str], *_: object, **kwargs: object
    ) -> list[dict[str, object]]:
        assert command[command.index("--setting-sources") + 1] == "project,local"
        assert "--strict-mcp-config" in command
        settings = command[command.index("--settings") + 1]
        if helper or endpoint:
            assert not settings.startswith("{")
            settings = Path(settings).read_text()
        assert settings == json.dumps(
            {
                "enabledPlugins": {"extra": False},
                "sandbox": {"enabled": False},
                **login,
                **({"env": route} if route else {}),
            }
        )
        return [{"type": "result", "is_error": False, "result": "ok"}]

    monkeypatch.setattr(agent_clients, "stream", stream)
    options = Namespace(model="m", effort="high", timeout=60)
    client = agent_checks.CLIENTS["claude"]
    agent = client.run(tmp_path, evidence, options, "prompt", "approved")
    assert agent.completed


@pytest.mark.parametrize("ascii_only", [True, False])
@pytest.mark.parametrize("with_helper", [True, False])
def test_claude_diagnostics_keep_the_helper_out_of_evidence(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    ascii_only: bool,
    with_helper: bool,
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    helper = 'café "private"' if with_helper else ""
    endpoint = "https://gw.example.invalid"
    login = {"apiKeyHelper": helper} if with_helper else {}
    user.write_text(json.dumps({**login, "env": {"ANTHROPIC_BASE_URL": endpoint}}))
    error = (
        f"apiKeyHelper failed: {helper} at {endpoint}, connect ENOTFOUND gw.example.invalid "
        "HTTPS://GW.EXAMPLE.INVALID/v1 https%3A%2F%2Fgw.example.invalid"
    )
    event = json.dumps(
        {"type": "result", "is_error": True, "result": error}, ensure_ascii=ascii_only
    )
    log = fake_cli(tmp_path / "bin", "claude", event, 1, error)
    monkeypatch.setenv("PATH", str(log.parent))
    evidence = tmp_path / "evidence"
    evidence.mkdir()
    options = Namespace(model="m", effort="high", timeout=60)
    client = agent_checks.CLIENTS["claude"]
    agent = client.run(tmp_path, evidence, options, "prompt", "grader")
    assert not agent.completed and "apiKeyHelper failed" in agent.message
    row = Outcome("blocked", agent.problems, agent.settings)._asdict()
    agent_results.report(
        evidence, {"isolation": client.isolation}, [("example", 1)], {0: row}, {}
    )
    assert "apiKeyHelper failed" in (evidence / "results.json").read_text()
    saved = [
        json.dumps(agent),
        log.read_text(),
        capsys.readouterr().out,
        *(p.read_text() for p in evidence.iterdir()),
    ]
    for text in saved:
        assert "private" not in text
        assert endpoint.lower() not in text.lower()
        assert quote(endpoint, safe="").lower() not in text.lower()
    stderr = (evidence / "stderr.log").read_text()
    assert "connect ENOTFOUND gw.example.invalid" in stderr


@pytest.mark.parametrize("host", ["127.0.0.1", "127.0.0.2", "localhost", "[::1]"])
@pytest.mark.parametrize("port", ["", ":808", ":8080"])
def test_claude_preserves_other_loopback_ports_in_evidence(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, host: str, port: str
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    endpoint = f"http://{host}{port}"
    user.write_text(json.dumps({"env": {"ANTHROPIC_BASE_URL": endpoint}}))
    encoded = quote(endpoint, safe="")
    other = f"http://{host}:8081" if port == ":808" else f"http://{host}:80801"
    sites = f"{host} http://{host}:45783/page {other} {quote(other, safe='')}"
    message = f"{endpoint}/v1 {encoded} {sites}"
    event = json.dumps({"type": "result", "is_error": False, "result": message})
    log = fake_cli(tmp_path / "bin", "claude", event, 0, message)
    monkeypatch.setenv("PATH", str(log.parent))
    evidence = tmp_path / "evidence"
    evidence.mkdir()
    options = Namespace(model="m", effort="high", timeout=60)
    agent_clients.claude_run(tmp_path, evidence, options, "prompt", "grader")
    expected = f"[redacted]/v1 [redacted] {sites}"
    assert json.loads((evidence / "events.jsonl").read_text())["result"] == expected
    assert (evidence / "stderr.log").read_text() == expected


@pytest.mark.parametrize("end", ["normal", "timeout", "killed"])
def test_claude_private_settings_lifetime(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, end: str
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    user.write_text('{"apiKeyHelper":"fixture-only"}')
    cli = tmp_path / "claude"
    cli.write_text(
        f"#!{sys.executable}\n"
        "import os, signal, sys\n"
        "from pathlib import Path\n"
        "p = Path(sys.argv[sys.argv.index('--settings') + 1])\n"
        "Path('observed').write_text(f'{p.stat().st_mode & 0o777:o} {p}')\n"
        "if 'timeout' in sys.argv: signal.pause()\n"
        "if 'killed' in sys.argv: os.killpg(os.getpid(), signal.SIGKILL)\n"
        """print('{"type":"result","is_error":false,"result":"ok"}')\n"""
    )
    cli.chmod(0o755)
    monkeypatch.setenv("PATH", str(tmp_path))
    evidence = tmp_path / "evidence"
    evidence.mkdir()
    options = Namespace(model="m", effort="high", timeout=1 if end == "timeout" else 60)
    agent = agent_clients.claude_run(tmp_path, evidence, options, end, "grader")
    mode, name = (tmp_path / "observed").read_text().split(" ", 1)
    assert mode == "600"
    assert not Path(name).exists()
    assert agent.completed == (end == "normal")
    assert ("exceeded" in str(agent.problems)) == (end == "timeout")


def test_claude_timeout_keeps_redacted_evidence(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    user.write_text('{"apiKeyHelper":"fixture-only"}')
    cli = tmp_path / "claude"
    cli.write_text(
        f"#!{sys.executable}\n"
        "import signal, sys\n"
        """print('{"message":{"content":[{"type":"tool_use","id":"fixture-only"}]}}', flush=True)\n"""
        """print('{"unfinished":', end='', flush=True)\n"""
        "print('diagnostic fixture-only', file=sys.stderr, flush=True)\n"
        "signal.pause()\n"
    )
    cli.chmod(0o755)
    monkeypatch.setenv("PATH", str(tmp_path))
    options = Namespace(model="m", effort="high", timeout=1)
    agent = agent_clients.claude_run(tmp_path, tmp_path, options, "prompt", "grader")
    assert not agent.completed and "exceeded" in agent.problems[0]
    events = (tmp_path / "events.jsonl").read_text()
    assert events.endswith('"id":"[redacted]"}]}}\n{"unfinished":')
    assert (tmp_path / "stderr.log").read_text() == "diagnostic [redacted]\n"
    assert agent_checks.event_usage(tmp_path / "events.jsonl")["steps"] == 1


def test_claude_status_timeout_removes_private_settings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    user.write_text('{"apiKeyHelper":"fixture-only"}')
    monkeypatch.setenv("PATH", str(fake_cli(tmp_path / "bin", "claude").parent))
    private: list[Path] = []

    def timeout(command: list[str], **kwargs: object) -> None:
        private.append(Path(command[command.index("--settings") + 1]))
        assert private[0].is_file() and kwargs["timeout"] == 60
        raise subprocess.TimeoutExpired(command, 60)

    monkeypatch.setattr(agent_clients, "run_in_group", timeout)
    assert agent_clients.claude_preflight().blocker == "claude auth status exceeded 60s"
    assert not private[0].exists()


@pytest.mark.parametrize("phase", ["--print", "status"])
def test_stopping_agent_checks_removes_private_settings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, phase: str
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("TMPDIR", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    user.write_text('{"apiKeyHelper":"fixture-only"}')
    cli = tmp_path / "claude"
    cli.write_text(
        f"#!{sys.executable}\n"
        "import os, signal, sys\n"
        "from pathlib import Path\n"
        "def expired(*_):\n"
        "    (Path.home() / 'expired').touch()\n"
        "    sys.exit(1)\n"
        f"if {phase!r} in sys.argv:\n"
        "    settings = sys.argv[sys.argv.index('--settings') + 1]\n"
        "    (Path.home() / 'observed').write_text(f'{os.getpid()} {settings}')\n"
        "    signal.signal(signal.SIGALRM, expired)\n"
        "    signal.alarm(5)\n"
        "    os.kill(os.getppid(), signal.SIGTERM)\n"
        "    signal.pause()\n"
        """print('{"loggedIn":true}')\n"""
    )
    cli.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setenv("PYTHONPATH", os.pathsep.join(map(str, sys.path)))
    script = f"""
from pathlib import Path
import agent_checks as checks
import agent_clients
checks.SOURCE = Path.cwd()
checks.quota_blocker = lambda *_: None
if {phase!r} == 'status':
    checks.CLIENTS['claude'] = checks.CLIENTS['claude']._replace(
        preflight=lambda: agent_clients.Ready('1', None)
    )
def execute(case, client, options, evidence):
    evidence.mkdir()
    if {phase!r} == 'status':
        agent_clients.claude_preflight()
    else:
        client.run(Path.cwd(), evidence, options, case.prompt, case.access)
    return checks.Outcome('pass', [])
checks.execute = execute
raise SystemExit(checks.main())
"""
    result = subprocess.run(
        [sys.executable, "-c", script, "--client", "claude", "--case", "review-only"],
        cwd=tmp_path,
        check=False,
        timeout=20,
    )
    pid, name = (tmp_path / "observed").read_text().split(" ", 1)
    try:
        assert result.returncode == 128 + signal.SIGTERM
        assert not (tmp_path / "expired").exists()
        assert not Path(name).exists()
        with pytest.raises(ProcessLookupError):
            os.kill(int(pid), 0)
    finally:
        try:
            os.kill(int(pid), signal.SIGKILL)
        except ProcessLookupError:
            pass


@pytest.mark.parametrize(
    "contents",
    [
        None,
        "{",
        '{"apiKeyHelper":"fixture-only"}',
        '{"apiKeyHelper":"fixture-only","env":{"ANTHROPIC_BASE_URL":"https://gateway.invalid"}}',
    ],
)
def test_claude_preflight_checks_isolated_sign_in(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, contents: str | None
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    if contents:
        user = tmp_path / ".claude/settings.json"
        user.parent.mkdir()
        user.write_text(contents)
    monkeypatch.setenv("PATH", str(fake_cli(tmp_path / "bin", "claude").parent))
    monkeypatch.setenv("ANTHROPIC_BASE_URL", "https://shell.invalid")

    def output(
        command: list[str], *, cwd: Path | None = None, **kwargs: object
    ) -> subprocess.CompletedProcess[str]:
        if "--version" in command:
            return subprocess.CompletedProcess(command, 0, "1")
        assert cwd is not None and cwd.is_dir() and not any(cwd.iterdir())
        signed_in = True
        if "--setting-sources" in command:
            assert command[command.index("--setting-sources") + 1] == "project,local"
            settings = command[command.index("--settings") + 1]
            if not settings.startswith("{"):
                settings = Path(settings).read_text()
            isolated = json.loads(settings)
            signed_in = isolated.get("apiKeyHelper") == "fixture-only"
            if contents and "ANTHROPIC_BASE_URL" in contents:
                assert isolated["env"] == json.loads(contents)["env"]
        return subprocess.CompletedProcess(
            command, int(not signed_in), json.dumps({"loggedIn": signed_in})
        )

    monkeypatch.setattr(agent_clients, "output", output)
    monkeypatch.setattr(agent_clients, "run_in_group", output)
    ready = agent_clients.claude_preflight()
    if contents and "apiKeyHelper" in contents:
        assert ready == Ready("1", None)
    else:
        assert ready.blocker and "not logged in" in ready.blocker
        assert len(ready.blocker.splitlines()) == 1


@pytest.mark.parametrize(
    ("env", "cause"),
    [(["excluded"], "env"), ({"ANTHROPIC_BASE_URL": 123}, "ANTHROPIC_BASE_URL")],
)
def test_invalid_claude_routing_blocks_sign_in(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, env: object, cause: str
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    user.write_text(json.dumps({"apiKeyHelper": "fixture-only", "env": env}))
    log = fake_cli(tmp_path / "bin", "claude", '{"loggedIn":true}')
    monkeypatch.setenv("PATH", str(log.parent))
    ready = agent_clients.claude_preflight()
    assert ready.blocker == f"claude is not signed in: invalid {cause}"
    options = Namespace(model="m", effort="high", timeout=60)
    run = agent_clients.claude_run(tmp_path, tmp_path, options, "prompt", "grader")
    assert not run.completed and run.problems == [ready.blocker]
    assert json.loads(log.read_text())["argv"] == ["--version"]


@pytest.mark.parametrize(
    ("address", "source"),
    [
        pytest.param(None, "file", id="absent"),
        pytest.param("", "invalid", id="empty"),
        pytest.param("https://gateway.invalid:bad", "invalid", id="bad-port"),
        pytest.param("http://[::1", "invalid", id="bad-ipv6"),
        pytest.param("ftp://gateway.invalid", "invalid", id="wrong-scheme"),
        pytest.param("https:///v1", "invalid", id="missing-host"),
        pytest.param("http://127.0.0.1:8080", "file", id="loopback"),
        pytest.param("http://claude:8080", "file", id="model-word"),
        pytest.param("https://gateway.invalid/v1", "file", id="file-only"),
        pytest.param("https://gateway.invalid/v1", "shell", id="shell-only"),
        pytest.param("https://gateway.invalid/v1", "shell-helper", id="shell-helper"),
    ],
)
def test_claude_address_forms(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, address: str | None, source: str
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))
    user = tmp_path / ".claude/settings.json"
    user.parent.mkdir()
    if source.startswith("shell"):
        assert address
        monkeypatch.setenv("ANTHROPIC_BASE_URL", address)
    settings: dict[str, object] = {}
    if source != "shell":
        settings["apiKeyHelper"] = "fixture-only"
    if address is not None and not source.startswith("shell"):
        settings["env"] = {"ANTHROPIC_BASE_URL": address}
    user.write_text(json.dumps(settings))
    cli = tmp_path / "claude"
    cli.write_text(
        f"#!{sys.executable}\n"
        "import json, os, sys\n"
        "from pathlib import Path\n"
        "if '--version' in sys.argv: sys.exit(0)\n"
        "flags = sys.argv[sys.argv.index('--settings') + 1]\n"
        "settings = json.loads(flags if flags.startswith('{') else Path(flags).read_text())\n"
        "status = 'status' in sys.argv\n"
        "if settings.get('apiKeyHelper') == 'fixture-only':\n"
        "    (Path.home() / ('status' if status else 'run')).touch()\n"
        """if status: print('{"loggedIn":true}'); sys.exit(0)\n"""
        "endpoint = settings.get('env', os.environ).get('ANTHROPIC_BASE_URL', '')\n"
        "print(endpoint, file=sys.stderr)\n"
        """print('{"subtype":"init","model":"claude-opus-5-5"}')\n"""
        """print('{"message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"claude.md"}}]}}')\n"""
        "print(json.dumps(dict(type='result', is_error=False, result=endpoint + settings.get('apiKeyHelper', ''))))\n"
    )
    cli.chmod(0o755)
    monkeypatch.setenv("PATH", str(tmp_path))
    evidence = tmp_path / "evidence"
    evidence.mkdir()
    ready = agent_clients.claude_preflight()
    options = Namespace(model="claude-opus-5-5", effort="high", timeout=60)
    run = agent_clients.claude_run(tmp_path, evidence, options, "prompt", "grader")
    carried = [(tmp_path / phase).exists() for phase in ("status", "run")]
    if source == "invalid":
        assert carried == [False, False]
        assert ready.blocker == "claude is not signed in: invalid ANTHROPIC_BASE_URL"
        assert not run.completed and run.problems == [ready.blocker]
        return
    assert carried == [source != "shell"] * 2
    assert ready.blocker is None and run.completed
    assert run.settings["model"] == options.model
    assert run.actions == [Action("edit", "claude.md", False)]
    assert agent_checks.event_usage(evidence / "events.jsonl")["steps"] == 1
    for path in evidence.iterdir():
        saved = path.read_text()
        assert "fixture-only" not in saved
        assert not address or address not in saved


@pytest.mark.parametrize(
    ("kind", "age", "blocked"),
    [("quota", 60.0, True), ("quota", 3600.0, False), ("timeout", 60.0, False)],
)
def test_a_client_that_challenge_saw_at_its_usage_limit_is_not_started(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kind: str,
    age: float,
    blocked: bool,
) -> None:
    fake_cli(tmp_path / "bin", "codex")
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
    root = tmp_path / "source"
    init(root)
    path = delay_path(common_dir(root))
    path.parent.mkdir(parents=True)
    monkeypatch.setattr("time.time", lambda: 1_000_000.0)
    held = {
        "kind": kind,
        "time": 1_000_000.0 - age,
        "program": program_identity("codex"),
        "profile": dict(
            role_config("codex", "reasoning", root, trusted_ref=trusted_base_ref(root))
        ),
    }
    path.write_text(json.dumps({"codex": held}))
    found = agent_results.quota_blocker(root, "codex")
    assert (found is not None) == blocked


@pytest.mark.parametrize("client", ["claude", "codex"])
def test_standalone_codex_model_overlay(tmp_path: Path, client: str) -> None:
    root = tmp_path / "source"
    init(root)
    for name in (".hooks", "setup.py"):
        (root / name).symlink_to(SOURCE / name)
    (root / "tests").mkdir()
    for script in (SOURCE / "tests").glob("*.py"):
        shutil.copyfile(script, root / "tests" / script.name)
    commit(root, "Runner")
    config = tmp_path / "config"
    overlay = config / "hard-eng/models.json"
    overlay.parent.mkdir(parents=True)
    overlay.write_text('{"hosts":{"codex":{"reasoning":{"model":"local-model"}}}}')
    (config / "private").touch()
    bin_dir = tmp_path / "bin"
    fake_cli(
        bin_dir,
        "claude",
        '{"loggedIn":true,"type":"result","is_error":false,"result":"average([1, 2]) returns 1 due to floor division"}',
    )
    codex = bin_dir / "codex"
    codex.write_text(
        f"#!{sys.executable}\n"
        "import os, sys\n"
        "from pathlib import Path\n"
        "if 'exec' not in sys.argv: sys.exit(0)\n"
        "assert not (Path(os.environ['XDG_CONFIG_HOME']) / 'private').exists()\n"
        "role = 'judge' if '--ephemeral' in sys.argv else 'agent'\n"
        "(Path.home() / role).write_text(sys.argv[sys.argv.index('--model') + 1])\n"
        """print('{"type":"turn.completed"}')\n"""
    )
    codex.chmod(0o755)
    result = subprocess.run(
        [
            sys.executable,
            "tests/agent_checks.py",
            "--case",
            "review-only",
            "--client",
            client,
            "--judge",
        ],
        cwd=root,
        env={
            "HOME": str(tmp_path),
            "XDG_CONFIG_HOME": str(config),
            "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
        },
        capture_output=True,
        text=True,
        check=False,
        timeout=60,
    )
    role = "judge" if client == "claude" else "agent"
    assert (tmp_path / role).is_file(), result.stderr or result.stdout
    assert (tmp_path / role).read_text() == "local-model"


def test_claude_without_judging_ignores_broken_model_overlay(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    overlay = tmp_path / "hard-eng/models.json"
    overlay.parent.mkdir()
    overlay.write_text("{")
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path))
    monkeypatch.setenv("PYTHONPATH", os.pathsep.join(map(str, sys.path)))
    subprocess.run([sys.executable, "-c", "import agent_clients"], check=True)
    root = tmp_path / "source"
    init(root)
    monkeypatch.setattr(agent_checks, "SOURCE", root)
    client = agent_checks.CLIENTS["claude"]._replace(preflight=lambda: Ready("1", None))
    monkeypatch.setitem(agent_checks.CLIENTS, "claude", client)
    monkeypatch.setattr(
        sys, "argv", ["agent_checks.py", "--client", "claude", "--case", "review-only"]
    )

    def execute(*_: object) -> Outcome:
        return Outcome("pass", [])

    monkeypatch.setattr(agent_checks, "execute", execute)
    assert main() == 0
    overlay.write_text('{"hosts":{"codex":{"reasoning":{"model":"fixture-model"}}}}')
    assert agent_checks.CLIENTS["codex"].model == "fixture-model"


def test_a_later_run_reuses_the_newest_sample_of_a_case(tmp_path: Path) -> None:
    key: dict[str, object] = {"tested_commit": "a", "uncommitted_changes": False}
    key["source"] = "checkout"
    rows = [
        {"case": "review-only", "run": n, "status": status, "evidence": str(n)}
        for n, status in ((1, "pass"), (2, "fail"))
    ]
    (tmp_path / "earlier").mkdir()
    (tmp_path / "earlier/results.json").write_text(json.dumps({**key, "runs": rows}))
    found = agent_results.same_runs(tmp_path, key, ["review-only"])
    assert found["review-only"]["status"] == "fail"


def test_a_case_that_ran_on_the_same_clean_tree_is_not_run_again(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    source = tmp_path / "source"
    init(source)
    (source / ".gitignore").write_text("coverage/\n")
    commit(source, "Source")
    monkeypatch.setattr(agent_checks, "SOURCE", source)
    ran: list[str] = []

    def installed(*_: object) -> Path:
        return source

    def never(*_: object) -> Agent:
        raise AssertionError

    monkeypatch.setattr(agent_checks, "installed_source", installed)
    client = Client("m", lambda: Ready("1", None), never, "none")
    monkeypatch.setitem(agent_checks.CLIENTS, "codex", client)

    def execute(case: agent_checks.Case, *_: object) -> Outcome:
        ran.append(case.name)
        return Outcome("pass", [], {})

    monkeypatch.setattr(agent_checks, "execute", execute)
    monkeypatch.setattr(sys, "argv", ["agent_checks.py", "--case", "review-only"])
    assert (main(), main()) == (0, 0)
    assert ran == ["review-only"]
    assert "same run as" in capsys.readouterr().out
    argv = sys.argv
    monkeypatch.setattr(sys, "argv", [*argv, "--repeat", "2"])
    assert main() == 0
    assert len(ran) == 3
    monkeypatch.setattr(sys, "argv", [*argv, "--source", "HEAD"])
    assert (main(), main()) == (0, 0)
    assert len(ran) == 5
