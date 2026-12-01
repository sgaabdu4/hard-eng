"""Completion must block failed checks without trapping honest reports."""

import fcntl
import http.client
import io
import json
import subprocess
import sys
import threading
from pathlib import Path
from types import ModuleType
from typing import override
from unittest.mock import Mock

import agent_hooks
import commit_attribution
import gate_config
import https_open
import process_group
import pytest
import update
import update_runner
from conftest import SOURCE, commit, git, plan_document
from gate_config import Group, JsonObject, affected_groups
from shipping import ShippingPolicy


@pytest.mark.parametrize(
    "existing",
    [
        "none",
        "symlink",
        "nested-import",
        "plain-import",
        "duplicate-import",
        "user-global",
        "dependencies",
    ],
)
def test_native_instruction_paths_preserve_project_rules(
    installer: ModuleType,
    tmp_path: Path,
    existing: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    if existing == "user-global":
        (tmp_path / ".claude").mkdir()
        (tmp_path / ".claude/CLAUDE.md").write_text("Personal rules\n")
        user_home = tmp_path
        monkeypatch.setattr(Path, "home", staticmethod(lambda: user_home))
        tmp_path = tmp_path / "project"
        tmp_path.mkdir()
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / "package.json").write_text('{"private":true}')
    (tmp_path / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    if existing == "symlink":
        (tmp_path / "AGENTS.md").write_text("# Existing rules\nKeep these.\n")
        (tmp_path / "CLAUDE.md").symlink_to("AGENTS.md")
    elif existing in {"nested-import", "plain-import", "duplicate-import"}:
        directory = tmp_path / ("apps/web" if existing == "nested-import" else ".")
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "AGENTS.md").write_text("Existing project rules\n")
        imports = {
            "nested-import": agent_hooks.CLAUDE_IMPORT,
            "plain-import": "@AGENTS.md\n",
            "duplicate-import": agent_hooks.CLAUDE_IMPORT + "@AGENTS.md\n",
        }
        (directory / "CLAUDE.md").write_text(imports[existing])
    elif existing == "dependencies":
        (tmp_path / ".gitignore").write_text("node_modules/\n.venv/\n.hard-eng/\n")
        for name in ("node_modules/fixture", ".venv/fixture", ".hard-eng/fixture"):
            (tmp_path / name).mkdir(parents=True)
            (tmp_path / name / "CLAUDE.md").write_text("Dependency guidance\n")
    installer.install(tmp_path)
    names = ["AGENTS.md"] + (
        ["apps/web/AGENTS.md"] if existing == "nested-import" else []
    )
    before = {name: (tmp_path / name).read_bytes() for name in names}
    installer.install(tmp_path)
    assert before == {name: (tmp_path / name).read_bytes() for name in names}
    expected = {
        "symlink": b"# Existing rules\nKeep these.\n",
        "nested-import": b"Existing project rules\n",
        "plain-import": b"Existing project rules\n",
        "duplicate-import": b"Existing project rules\n",
    }.get(existing, b"")
    assert before[names[-1]].endswith(expected)
    assert not (tmp_path / "CLAUDE.md").exists()
    assert not (tmp_path / "CLAUDE.md").is_symlink()
    assert not (tmp_path / "apps/web/CLAUDE.md").exists()
    assert not (tmp_path / "AGENTS.override.md").exists()
    if existing == "user-global":
        assert (tmp_path.parent / ".claude/CLAUDE.md").read_text() == "Personal rules\n"
    if existing == "dependencies":
        for name in ("node_modules/fixture", ".venv/fixture", ".hard-eng/fixture"):
            assert (
                tmp_path / name / "CLAUDE.md"
            ).read_text() == "Dependency guidance\n"


@pytest.mark.parametrize(
    "existing",
    ["files", "local", "nested", "linked-local", "ignored-local", "linked-directory"],
)
def test_native_instruction_conflicts_preserve_project_rules(
    installer: ModuleType, tmp_path: Path, existing: str
) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / "package.json").write_text('{"private":true}')
    (tmp_path / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    if existing == "files":
        for name in ("CLAUDE.md", "AGENTS.override.md"):
            (tmp_path / name).write_bytes(b"# Custom rules\r\nPreserve these.\r\n")
    elif existing == "local":
        (tmp_path / "CLAUDE.local.md").write_text("Personal notes\n")
    elif existing == "nested":
        (tmp_path / "apps/web").mkdir(parents=True)
        (tmp_path / "apps/web/CLAUDE.md").write_text("Web rules\n")
    elif existing == "linked-local":
        (tmp_path / "AGENTS.md").write_text("# Existing rules\nKeep these.\n")
        (tmp_path / "CLAUDE.md").symlink_to("AGENTS.md")
        (tmp_path / "CLAUDE.local.md").write_text("Personal notes\n")
    elif existing == "ignored-local":
        (tmp_path / "apps/web").mkdir(parents=True)
        (tmp_path / ".gitignore").write_text("CLAUDE.local.md\n")
        (tmp_path / "apps/web/CLAUDE.local.md").write_text("Personal notes\n")
    elif existing == "linked-directory":
        (tmp_path / "shared").mkdir()
        (tmp_path / "shared/CLAUDE.md").write_text(agent_hooks.CLAUDE_IMPORT)
        (tmp_path / ".claude").symlink_to("shared", target_is_directory=True)
    before = {
        path: path.read_bytes()
        for path in tmp_path.rglob("*")
        if path.is_file() and ".git" not in path.parts
    }
    message = (
        "linked directory"
        if existing == "linked-directory"
        else "review their rules and imports"
    )
    with pytest.raises(ValueError, match=message):
        installer.install(tmp_path)
    assert before == {path: path.read_bytes() for path in before}
    assert not (tmp_path / ".hooks").exists()
    if existing == "linked-local":
        assert (tmp_path / "CLAUDE.md").is_symlink()


@pytest.mark.parametrize("change", ["trimmed", "legacy", "edited", "duplicate"])
def test_managed_instruction_separator_preserves_conflict_checks(
    repository: Path, change: str
) -> None:
    generated: dict[str, str] = {}
    agent_hooks.configure_instructions(repository, SOURCE, None, generated)
    original = generated["AGENTS.md"].rstrip("\n") + "\n\n"
    existing = {
        "trimmed": original.removesuffix("\n"),
        "legacy": original,
        "edited": original.replace("\n", "\nLocal instruction\n", 1),
        "duplicate": original + "<!-- hard-eng:end -->\n",
    }[change]
    path = repository / "AGENTS.md"
    path.write_text(existing)
    planned: dict[str, str] = {}
    if change in {"trimmed", "legacy"}:
        commit(repository, "existing managed instructions")
        agent_hooks.configure_instructions(repository, SOURCE, SOURCE, planned)
        assert path.read_text() == existing
        path.write_text(planned["AGENTS.md"])
        git(repository, "diff", "--check")
        assert planned["AGENTS.md"] == original.removesuffix("\n")
        return
    else:
        with pytest.raises(ValueError, match="Local Hard Eng instructions differ"):
            agent_hooks.configure_instructions(repository, SOURCE, SOURCE, planned)
    assert path.read_text() == existing


def test_child_change_retains_parent_install_and_vulnerability_checks(
    repository: Path,
) -> None:
    groups: list[Group] = [
        {
            "path": ".",
            "depends_on": [],
            "checks": [
                {
                    "name": "install",
                    "role": "lockfiles",
                    "command": ["bun", "install"],
                },
                {
                    "name": "audit",
                    "role": "vulnerabilities",
                    "command": ["osv-scanner"],
                },
                {"name": "unrelated", "role": "tests", "command": ["bun", "test"]},
            ],
        },
        {"path": "packages/child", "depends_on": ["."], "checks": []},
        {"path": "packages/other", "depends_on": ["."], "checks": []},
        {"path": ".", "checks": []},
    ]
    child = repository / "packages/child/index.js"
    child.parent.mkdir(parents=True)
    child.write_text("export const answer = 42;\n")
    selected = affected_groups(repository, groups, "HEAD")
    assert [g["path"] for g in selected] == [".", "packages/child", "."]
    assert [g["name"] for g in selected[0]["checks"]] == ["install", "audit"]
    assert len(groups[0]["checks"]) == 3


@pytest.mark.parametrize("credentials", ["none", "environment", "cli"])
def test_release_lookup_supports_account_free_setup_and_existing_auth(
    monkeypatch: pytest.MonkeyPatch, credentials: str
) -> None:
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    if credentials == "environment":
        monkeypatch.setenv("GITHUB_TOKEN", "fixture-token")
    monkeypatch.setattr(update.shutil, "which", Mock(return_value="gh"))
    auth = Mock(
        return_value=subprocess.CompletedProcess(
            ["gh", "auth", "token"], 0 if credentials == "cli" else 1, "fixture-token\n"
        )
    )
    monkeypatch.setattr(subprocess, "run", auth)
    request = Mock(return_value=io.StringIO('{"check_runs": []}'))
    monkeypatch.setattr(https_open, "open_https", request)
    assert update.github_json("repos/example/fixture/check-runs") == {"check_runs": []}
    sent = request.call_args.args[0]
    assert sent.full_url == "https://api.github.com/repos/example/fixture/check-runs"
    assert sent.get_header("Authorization") == (
        None if credentials == "none" else "Bearer fixture-token"
    )
    assert auth.call_count == (0 if credentials == "environment" else 1)
    monkeypatch.setattr(https_open, "open_https", Mock(side_effect=OSError("offline")))
    with pytest.raises(OSError, match="offline"):
        update.github_json("repos/example/fixture/check-runs")

    class CutShort(io.BytesIO):
        @override
        def read(self, size: int | None = -1, /) -> bytes:
            raise http.client.IncompleteRead(b"{", 10)

    monkeypatch.setattr(https_open, "open_https", Mock(return_value=CutShort()))
    with pytest.raises(OSError, match="cut short"):
        update.github_json("repos/example/fixture/check-runs")


def install_fixture(repository: Path, result: str | None) -> Path:
    hooks = repository / ".hooks"
    hooks.mkdir()
    (hooks / "hard-eng.py").write_text("raise SystemExit(0)\n")
    (hooks / "hard-eng-source.json").write_text(json.dumps({"revision": "a" * 40}))
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    head = commit(repository, "installed fixture")
    state = repository / ".hard-eng/sessions/known.json"
    state.parent.mkdir(parents=True)
    state.write_text(json.dumps({"base": head}))
    if result is not None:
        (repository / update_runner.RESULT_FILE).write_text(result)
    return state


def refuse_network(monkeypatch: pytest.MonkeyPatch) -> None:
    def reached(*_: object, **__: object) -> None:
        raise AssertionError("the end of a reply must not reach GitHub")

    for name in ("github_json", "latest_verified", "upstream_moved"):
        monkeypatch.setattr(update, name, reached)
    monkeypatch.setattr(https_open, "open_https", reached)


@pytest.mark.parametrize("path", ["passed", "unchanged", "planning", "repeat", "said"])
@pytest.mark.parametrize(
    ("result", "note"),
    [
        ("earlier: Hard Eng update failed: fixture cause\n", "fixture cause"),
        (None, "freshness unknown"),
        ("earlier: Updated Hard Eng to " + "b" * 40 + "\n", ""),
    ],
)
def test_reply_end_never_reaches_github_or_blocks_on_freshness(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    path: str,
    result: str | None,
    note: str,
) -> None:
    state = install_fixture(repository, result)
    refuse_network(monkeypatch)
    if path == "planning":
        plan = repository / "features/draft/PLAN.md"
        plan.parent.mkdir(parents=True)
        plan.write_text(
            plan_document()
            .replace("Status: Complete", "Status: Draft")
            .replace("Blockers: None", "Blockers: Need an answer")
            .replace("Handoff: Approval", "Handoff: Clarification")
        )
    elif path == "said":
        plan = repository / "features/draft/PLAN.md"
        plan.parent.mkdir(parents=True)
        stuck = plan_document().replace("Status: Complete", "Status: Draft")
        plan.write_text(stuck.replace("Handoff: Approval\n", ""))
    elif path != "unchanged":
        (repository / "change.txt").write_text("local work")
    if path in {"repeat", "said"}:
        agent_hooks.completion(repository, {"session_id": "known"})
    output = agent_hooks.completion(repository, {"session_id": "known"})
    assert output.get("decision") != "block"
    shown = str(output.get("systemMessage", ""))
    assert (
        (note in shown)
        if note
        else ("update" not in shown.lower().replace("not rerun", ""))
    )
    assert state.exists()


def test_reply_end_notes_a_running_update(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    install_fixture(repository, None)
    refuse_network(monkeypatch)
    monkeypatch.setattr(update_runner, "update_running", Mock(return_value=True))
    output = agent_hooks.completion(repository, {"session_id": "known"})
    assert output.get("decision") != "block"
    assert "still running" in str(output["systemMessage"])


def test_unchanged_session_does_not_claim_checks_passed(repository: Path) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    payload: JsonObject = {"session_id": "known"}
    agent_hooks.session_context(repository, payload)
    assert "no code checks run" in str(agent_hooks.completion(repository, payload))


def test_work_from_before_the_session_is_not_session_work(repository: Path) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    (repository / "tracked.py").write_text("value = 1\n")
    git(repository, "add", "tracked.py")
    git(repository, "commit", "-qm", "tracked")
    (repository / "tracked.py").write_text("value = 2\n")
    (repository / "draft café.py").write_text("print('draft')\n")
    payload: JsonObject = {"session_id": "known"}
    agent_hooks.session_context(repository, payload)
    assert "no code checks run" in str(agent_hooks.completion(repository, payload))
    (repository / "draft café.py").write_text("print('session edit')\n")
    assert agent_hooks.completion(repository, payload)["decision"] == "block"


def test_stop_does_not_wait_behind_a_running_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    check = Mock(return_value=(0, "Hard Eng: checks passed"))
    monkeypatch.setattr(agent_hooks, "run_check", check)
    payload: JsonObject = {"session_id": "busy"}
    with (repository / ".git/hard-eng-check.lock").open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        output = agent_hooks.completion(repository, payload)
    assert output["decision"] == "block"
    assert "may predate your last edits" in str(output["reason"])
    assert "passed" not in str(output)
    check.assert_not_called()
    assert agent_hooks.completion(repository, payload).get("decision") != "block"
    check.assert_called_once()
    check.assert_called_once()


def test_missing_session_baseline_cannot_skip_verification(repository: Path) -> None:
    result = agent_hooks.completion(repository, {"session_id": "missing"})
    assert result["decision"] == "block"


def test_session_without_a_record_checks_until_a_pass(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    check = Mock(
        side_effect=[(1, "Hard Eng: lint failed"), (0, "Hard Eng: checks passed")]
    )
    monkeypatch.setattr(agent_hooks, "run_check", check)
    payload: JsonObject = {"session_id": "moved-in"}
    assert agent_hooks.completion(repository, payload)["decision"] == "block"
    assert agent_hooks.completion(repository, payload).get("decision") != "block"
    assert "no code checks run" in str(agent_hooks.completion(repository, payload))
    assert check.call_count == 2


def test_saved_git_option_cannot_hide_staged_changes(repository: Path) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    (repository / "change.txt").write_text("staged change")
    subprocess.run(["git", "add", "change.txt"], cwd=repository, check=True)
    state = repository / ".hard-eng/sessions/known.json"
    state.parent.mkdir(parents=True)
    state.write_text('{"base":"--stat"}')
    result = agent_hooks.completion(repository, {"session_id": "known"})
    assert result.get("decision") == "block"


@pytest.mark.parametrize(
    "saved",
    ["[]", "null", '{"base": []}', '{"base": ""}', '{"base": "HEAD", "dirty": []}'],
)
def test_malformed_session_state_returns_structured_blocker(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    saved: str,
) -> None:
    state = repository / ".hard-eng/sessions/known.json"
    state.parent.mkdir(parents=True)
    state.write_text(saved)
    monkeypatch.setattr(sys, "stdin", io.StringIO('{"session_id":"known"}'))
    assert agent_hooks.handle_event(repository, "stop", "codex") == 0
    response = json.loads(capsys.readouterr().out)
    assert response["decision"] == "block"
    assert "session" in response["reason"].lower()


@pytest.mark.parametrize("status", [0, 1])
def test_completion_runs_real_command_and_bounds_failure_log(
    repository: Path, status: int
) -> None:
    hooks = repository / ".hooks"
    hooks.mkdir()
    (hooks / "hard-eng.py").write_text(
        f"print('x' * 30000)\nprint('FINAL_FAILURE_DETAIL')\nraise SystemExit({status})\n"
    )
    result = agent_hooks.completion(repository, {})
    if status:
        assert result["decision"] == "block"
        assert "FINAL_FAILURE_DETAIL" in str(result["reason"])
        assert len(json.dumps(result)) < 17000
    else:
        assert result == {}


@pytest.mark.parametrize("agent", ["claude", "codex"])
@pytest.mark.parametrize(
    ("line", "relayed"),
    [
        (
            "Hard Eng: build checks passed — ready for ship; remote delivery is not verified by this check.",
            True,
        ),
        (
            "Hard Eng: quick checks passed; the full check runs the tests and the other gates.",
            True,
        ),
        ("PASS fixture (exit 0; elapsed 1.0s) @ .", False),
        ("Hard Eng warning: pre-push checks passed in 9s", False),
    ],
)
def test_completion_surfaces_only_authoritative_stage_handoffs(
    repository: Path, agent: str, line: str, relayed: bool
) -> None:
    hooks = repository / ".hooks"
    hooks.mkdir()
    (hooks / "hard-eng.py").write_text(f"print({line!r})\n")
    result = agent_hooks.completion(repository, {}, agent)
    assert result == ({"systemMessage": line} if relayed else {})


def test_stop_retry_allows_honest_blocker_without_rerunning(repository: Path) -> None:
    (repository / "change.txt").write_text("changed")
    response = agent_hooks.completion(repository, {"stop_hook_active": True})
    assert "decision" not in response
    assert "don't claim a pass" in str(response)


def test_string_false_cannot_activate_stop_retry_guard(repository: Path) -> None:
    response = agent_hooks.completion(repository, {"stop_hook_active": "false"})
    assert response.get("decision") == "block"


def test_claude_timestamp_does_not_skip_startup(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(
        sys, "stdin", io.StringIO('{"timestamp":123,"sessionId":"native"}')
    )
    assert agent_hooks.handle_event(repository, "session", "claude") == 0
    output = json.loads(capsys.readouterr().out)
    assert output["hookSpecificOutput"]["hookEventName"] == "SessionStart"
    assert (repository / ".hard-eng/sessions/native.json").exists()


@pytest.mark.parametrize("agent", ["claude", "codex", "agy"])
@pytest.mark.parametrize("offline", [False, True])
def test_session_reports_update_status_without_running_update(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    agent: str,
    offline: bool,
) -> None:
    starter = Mock(
        side_effect=OSError("offline") if offline else None,
        return_value="Hard Eng update started in the background (.hard-eng/update.log)",
    )
    monkeypatch.setattr(update_runner, "start_update", starter)
    monkeypatch.setattr(
        update, "update", Mock(side_effect=AssertionError("startup waited on update"))
    )
    key = "conversationId" if agent == "agy" else "session_id"
    monkeypatch.setattr(sys, "stdin", io.StringIO(json.dumps({key: "startup"})))
    assert agent_hooks.handle_event(repository, "session", agent) == 0
    output = json.loads(capsys.readouterr().out)
    starter.assert_called_once_with(repository)
    context = (
        output["injectSteps"][0]["systemMessage"]["systemMessage"]
        if agent == "agy"
        else output["hookSpecificOutput"]["additionalContext"]
    )
    expected = (
        "Hard Eng update failed: offline"
        if offline
        else "Hard Eng update started in the background"
    )
    assert context.startswith(expected)
    if agent != "agy":
        assert output["systemMessage"] == "Hard Eng startup: " + " ".join(
            context.splitlines()[:2]
        )
        assert "Gates: not runnable" in output["systemMessage"]
        assert "MCPs:" not in output["systemMessage"]
    assert (repository / ".hard-eng/sessions/startup.json").exists()


def session_start_context(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    agent: str,
    session_id: str,
) -> str:
    monkeypatch.setattr(update_runner, "start_update", Mock(return_value="status"))
    key = "conversationId" if agent == "agy" else "session_id"
    monkeypatch.setattr(sys, "stdin", io.StringIO(json.dumps({key: session_id})))
    assert agent_hooks.handle_event(repository, "session", agent) == 0
    raw = json.loads(capsys.readouterr().out)
    return (
        raw["injectSteps"][0]["systemMessage"]["systemMessage"]
        if agent == "agy"
        else raw["hookSpecificOutput"]["additionalContext"]
    )


@pytest.mark.parametrize("agent", ["claude", "codex", "agy"])
@pytest.mark.parametrize("override", [False, True])
def test_only_claude_and_agy_are_told_to_read_override(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    agent: str,
    override: bool,
) -> None:
    if override:
        (repository / "AGENTS.override.md").write_text("# Local\n")
    context = session_start_context(repository, monkeypatch, capsys, agent, "override")
    told = "AGENTS.override.md → read it now + follow it." in context
    assert told == (override and agent in {"claude", "agy"})


def test_session_reports_stopped_codex_brokers(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(update_runner, "start_update", Mock(return_value="status"))
    monkeypatch.setattr(
        process_group, "stop_idle_codex_brokers", Mock(return_value=(2, 40))
    )
    context = agent_hooks.session_context(repository, {"session_id": "brokers"})
    assert "Stopped 2 idle Codex brokers (40 processes)." in context


def test_session_start_reports_a_failed_process_scan(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(update_runner, "start_update", Mock(return_value="status"))
    scanning = threading.Event()

    def broken_scan() -> list[process_group.Process]:
        scanning.set()
        raise OSError("ps unavailable")

    def gates(_root: Path) -> str:
        assert scanning.wait(timeout=10), "the process scan waited for gate validation"
        return "Gates: stubbed"

    monkeypatch.setattr(process_group, "process_table", broken_scan)
    monkeypatch.setattr(agent_hooks, "gate_status", gates)
    context = agent_hooks.session_context(repository, {"session_id": "scan"})
    assert "Gates: stubbed" in context
    assert "Idle Codex broker cleanup failed: ps unavailable" in context


def test_session_start_checks_the_gates_while_it_records_the_session(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(update_runner, "start_update", Mock(return_value="status"))
    monkeypatch.setattr(process_group, "process_table", list)
    checking, recorded = threading.Event(), threading.Event()

    def gates(_root: Path) -> str:
        checking.set()
        assert recorded.wait(timeout=5), "gate validation ended before the record"
        return "Gates: stubbed"

    def record(_root: Path, _payload: JsonObject) -> bool:
        assert checking.wait(timeout=5), "the record waited for gate validation"
        recorded.set()
        return True

    monkeypatch.setattr(agent_hooks, "gate_status", gates)
    monkeypatch.setattr(agent_hooks, "record_session", record)
    context = agent_hooks.session_context(repository, {"session_id": "both"})
    assert "Gates: stubbed" in context


def test_session_start_shows_the_first_line_of_a_gate_error_and_points_to_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    refusal = ValueError("add this to pyproject.toml:\n[tool.x]\nkey = 1\n")
    monkeypatch.setattr(gate_config, "load_groups", Mock(side_effect=refusal))
    assert agent_hooks.gate_status(repository) == (
        "Gates: not runnable — add this to pyproject.toml: "
        "(`python3 .hooks/hard-eng.py check` prints the rest)"
    )


def test_session_states_whether_gates_can_run(repository: Path) -> None:
    assert agent_hooks.gate_status(repository).startswith("Gates: not runnable — ")
    for name in ("PRODUCT.md", "DESIGN.md"):
        (repository / name).write_bytes((SOURCE / name).read_bytes())
    (repository / ".hooks").mkdir()
    (repository / update.SOURCE_FILE).write_text("{}\n")
    (repository / "hard-eng.gates.json").write_text(
        '{"families": {"lint": ["ruff", "check"]}}'
    )
    pending = (
        " Uncommitted Hard Eng paths block updates + new worktrees; commit: "
        ".hooks/ hard-eng.gates.json"
    )
    status = agent_hooks.gate_status(repository)
    assert "rerun the Hard Eng installer" in status and status.endswith(pending)
    (repository / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [],
                "shared": [{"name": "check", "command": ["python3", "-c", "pass"]}],
            }
        )
    )
    commit(repository, "commit installed files")
    assert agent_hooks.gate_status(repository) == "Gates: ok."
    (repository / update.SOURCE_FILE).write_text('{"edited": true}\n')
    git(repository, "add", update.SOURCE_FILE)
    assert agent_hooks.gate_status(repository) == (
        "Gates: ok. Uncommitted Hard Eng paths block updates + new worktrees; "
        "commit: .hooks/"
    )


@pytest.mark.parametrize("identifier", ["../outside", "a/b", "", None])
def test_session_identifier_cannot_escape_repository(
    repository: Path, identifier: str | None
) -> None:
    assert agent_hooks.session_state(repository, {"session_id": identifier}) is None


def test_service_readiness_follows_sdk_imports(repository: Path) -> None:
    (repository / "README.md").write_text(
        "Sentry and Appwrite are possible integrations."
    )
    assert agent_hooks.integrated_services(repository) == []
    (repository / "app.ts").write_text('import * as Sentry from "@sentry/node";\n')
    (repository / "client.dart").write_text(
        "import 'package:appwrite/appwrite.dart';\n"
    )
    assert agent_hooks.integrated_services(repository) == ["Appwrite", "Dart", "Sentry"]


@pytest.mark.parametrize("name", ["appwrite.json", "apps/web/appwrite.config.json"])
def test_planned_appwrite_counts_without_sdk_imports(
    repository: Path, name: str
) -> None:
    (repository / "api.ts").write_text("await fetch(`${endpoint}/tablesdb`);\n")
    assert agent_hooks.integrated_services(repository) == []
    project = repository / name
    project.parent.mkdir(parents=True, exist_ok=True)
    project.write_text('{"projectId": "fixture"}\n')
    assert agent_hooks.integrated_services(repository) == ["Appwrite"]


def test_skill_sdk_examples_do_not_register_project_services(repository: Path) -> None:
    skill = repository / ".agents/skills/example"
    skill.mkdir(parents=True)
    (skill / "example.dart").write_text(
        "import 'package:appwrite/appwrite.dart';\n"
        "import 'package:flutter/material.dart';\n"
        "import 'package:sentry_flutter/sentry_flutter.dart';\n"
    )
    (skill / "pubspec.yaml").write_text("dependencies:\n  flutter:\n    sdk: flutter\n")
    assert agent_hooks.integrated_services(repository) == []


@pytest.mark.parametrize("directory", [".", "apps/mobile"])
@pytest.mark.parametrize("sdk,expected", [("flutter", ["Dart"]), ("dart", ["Dart"])])
def test_flutter_readiness_detects_sdk_without_marionette_installed(
    repository: Path, directory: str, sdk: str, expected: list[str]
) -> None:
    package = repository / directory
    package.mkdir(parents=True, exist_ok=True)
    (package / "pubspec.yaml").write_text(
        f"name: app\ndependencies:\n  framework:\n    sdk: {sdk}\n"
    )
    assert agent_hooks.integrated_services(repository) == expected


def test_session_defers_integration_readiness_until_relevant_use(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    scan = Mock(side_effect=AssertionError("Startup must not scan integrations"))
    monkeypatch.setattr(agent_hooks, "integrated_services", scan)
    message = agent_hooks.session_context(repository, {})
    scan.assert_not_called()
    assert "use when relevant" in message
    assert "verify a real call" in message
    assert "warn + continue" in message
    assert "registration ≠ ready" in message


def assert_rerun_keeps_written_hooks(
    repository: Path, installer: ModuleType, path: Path, changes: dict[str, str]
) -> None:
    written = str(path.relative_to(repository))
    path.write_text(changes[written])
    repeated: dict[str, str] = {}
    installer.configure_hooks(repository, repeated)
    assert repeated == {name: text for name, text in changes.items() if name != written}


@pytest.mark.parametrize("agent", ["claude", "codex"])
def test_setup_removes_owned_routine_hooks_and_preserves_custom_hooks(
    repository: Path, installer: ModuleType, agent: str
) -> None:
    path = (
        repository
        / {
            "claude": ".claude/settings.json",
            "codex": ".codex/hooks.json",
        }[agent]
    )
    path.parent.mkdir(parents=True)
    command = 'python3 "$(git rev-parse --show-toplevel)/.hooks/hard-eng.py"'
    hooks: JsonObject = {}
    custom: JsonObject = {"type": "command", "command": "echo custom", "timeout": 10}
    for event, native in (("prompt", "UserPromptSubmit"), ("tool", "PostToolUse")):
        handler: JsonObject = {
            "type": "command",
            "command": f"{command} {event} {agent}",
            "timeout": 10,
        }
        hooks[native] = [{"hooks": [handler]}, {"hooks": [custom]}]
    path.write_text(json.dumps({"hooks": hooks}))
    changes: dict[str, str] = {}
    installer.configure_hooks(repository, changes)
    result = json.loads(changes[str(path.relative_to(repository))])["hooks"]
    for native, entries in hooks.items():
        assert isinstance(entries, list)
        assert result[native] == entries[1:]
    assert_rerun_keeps_written_hooks(repository, installer, path, changes)


@pytest.mark.parametrize(
    "event,native,message",
    [
        ("session", "SessionStart", "Hard Eng: updating project setup"),
        ("stop", "Stop", "Hard Eng: verifying changes"),
    ],
)
def test_setup_migrates_codex_hook_status_without_duplicate(
    repository: Path, installer: ModuleType, event: str, native: str, message: str
) -> None:
    path = repository / ".codex/hooks.json"
    path.parent.mkdir(parents=True)
    command = 'python3 "$(git rev-parse --show-toplevel)/.hooks/hard-eng.py"'
    legacy = {
        "hooks": [
            {"type": "command", "command": f"{command} {event} codex", "timeout": 3600}
        ]
    }
    custom = {"hooks": [{"type": "command", "command": "echo custom"}]}
    path.write_text(json.dumps({"hooks": {native: [legacy, custom]}}))

    changes: dict[str, str] = {}
    installer.configure_hooks(repository, changes)
    result = json.loads(changes[str(path.relative_to(repository))])
    stop_hooks = result["hooks"][native]
    assert legacy not in stop_hooks
    assert custom in stop_hooks
    managed = [
        entry
        for entry in stop_hooks
        if entry.get("hooks", [{}])[0].get("statusMessage")
    ]
    assert managed == [
        {
            "hooks": [
                {
                    "type": "command",
                    "command": f"{command} {event} codex",
                    "timeout": agent_hooks.HOOK_TIMEOUTS[event],
                    "statusMessage": message,
                }
            ]
        }
    ]

    assert_rerun_keeps_written_hooks(repository, installer, path, changes)


@pytest.mark.parametrize("agent", ["claude", "codex"])
def test_setup_shortens_the_installed_session_hook_without_duplicate(
    repository: Path, installer: ModuleType, agent: str
) -> None:
    command = 'python3 "$(git rev-parse --show-toplevel)/.hooks/hard-eng.py"'
    status = agent_hooks.CODEX_HOOK_STATUS["session"] if agent == "codex" else None
    previous = agent_hooks.owned_hook_entry(
        agent, "session", command, 3600, status_message=status
    )
    path = repository / agent_hooks.HOOK_FILES[agent]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({"hooks": {"SessionStart": [previous]}}))

    changes: dict[str, str] = {}
    installer.configure_hooks(repository, changes)
    result = json.loads(changes[str(path.relative_to(repository))])
    assert result["hooks"]["SessionStart"] == [
        agent_hooks.owned_hook_entry(
            agent, "session", command, 60, status_message=status
        )
    ]


def test_new_branch_zero_base_compares_with_default_branch(
    repository: Path, shipping_policy: ShippingPolicy
) -> None:
    """A branch's first push changes only its own files, not the whole tree."""
    from gate_config import changed_files

    git(repository, "branch", "-M", "main")
    (repository / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [], "shipping": shipping_policy})
    )
    (repository / "shared.py").write_text("shared = 1\n")
    commit(repository, "default branch base")
    bare = repository.parent / "origin.git"
    git(repository, "init", "--bare", "-q", str(bare))
    git(repository, "remote", "add", "origin", str(bare))
    git(repository, "push", "-q", "origin", "main")
    git(repository, "switch", "-qc", "task")
    (repository / "task.py").write_text("task = 1\n")
    commit(repository, "task work")
    git(repository, "switch", "-q", "main")
    (repository / "later.py").write_text("later = 1\n")
    commit(repository, "default branch moved on")
    git(repository, "push", "-q", "origin", "main")
    everything = {"hard-eng.gates.json", "shared.py", "later.py"}
    assert changed_files(repository, "0" * 40) == everything
    git(repository, "switch", "-q", "task")
    assert changed_files(repository, "0" * 40) == {"task.py"}
    git(repository, "update-ref", "-d", "refs/remotes/origin/main")
    assert changed_files(repository, "0" * 40) == {
        "hard-eng.gates.json",
        "shared.py",
        "task.py",
    }


def test_source_repository_installs_hard_eng_on_itself(installer: ModuleType) -> None:
    """Cloud sessions clone only the repository, so its own files must load Hard Eng."""
    changes: dict[str, str] = {}
    installer.configure_hooks(SOURCE, changes)
    assert changes == {}
    links = installer.prepare_skill_links(SOURCE, set())
    assert {name.rsplit("/", 1)[1] for name in links} >= {"he", "he-plan", "he-ship"}
    for name, target in links.items():
        assert (SOURCE / name).is_symlink(), name
        assert (SOURCE / name).readlink() == Path(target)


def test_check_rejects_claude_attribution_when_settings_turn_it_off(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    trailer = "Change\n\nCo-Authored-By: Claude Opus <noreply@anthropic.com>"
    git(repository, "commit", "--allow-empty", "-qm", trailer)
    commit_attribution.validate_attribution(repository, base)
    (repository / ".claude").mkdir()
    (repository / ".claude/settings.json").write_text(
        json.dumps({"attribution": {"commit": "", "pr": ""}})
    )
    clean = commit(repository, "Turn attribution off")
    with pytest.raises(ValueError, match="Co-Authored-By: Claude"):
        commit_attribution.validate_attribution(repository, base)
    commit_attribution.validate_attribution(repository, clean)
    git(
        repository,
        "-c",
        "user.name=Claude",
        "-c",
        "user.email=noreply@anthropic.com",
        "commit",
        "--allow-empty",
        "-qm",
        "Plain message",
    )
    with pytest.raises(ValueError, match="Claude author or committer"):
        commit_attribution.validate_attribution(repository, clean)
    with pytest.raises(ValueError, match="Claude"):
        commit_attribution.validate_attribution(repository, "0" * 40)
    with pytest.raises(ValueError, match="valid Git --base"):
        commit_attribution.validate_attribution(repository, "1" * 40)


def test_attribution_check_allows_text_that_only_names_the_rule(
    repository: Path,
) -> None:
    (repository / ".claude").mkdir()
    (repository / ".claude/settings.json").write_text(
        json.dumps({"attribution": {"commit": "", "pr": ""}})
    )
    base = git(repository, "rev-parse", "HEAD")
    commit(repository, "Docs: block noreply@anthropic.com authors")
    git(
        repository,
        "commit",
        "--allow-empty",
        "-qm",
        "x\n\nCo-authored-by: Ada <a@example.com>",
    )
    commit_attribution.validate_attribution(repository, base)
    body = "Reject 'Generated with Claude Code' text and session_ links.\n"
    agent_hooks.reject_attribution(repository, "pr", body, "PR body")


def test_ready_ship_rejects_a_pr_body_with_claude_attribution(
    repository: Path,
) -> None:
    body = "Change.\n\n---\n_Generated by [Claude Code](https://claude.ai/code)_\n"
    agent_hooks.reject_attribution(repository, "pr", body, "PR body")
    (repository / ".claude").mkdir()
    (repository / ".claude/settings.json").write_text(
        json.dumps({"attribution": {"commit": "", "pr": ""}})
    )
    agent_hooks.reject_attribution(repository, "pr", "Change.\n", "PR body")
    with pytest.raises(ValueError, match="PR body.*Generated by"):
        agent_hooks.reject_attribution(repository, "pr", body, "PR body")


@pytest.mark.parametrize(
    "footer",
    [
        "\n\n---\n_Generated by [Claude Code](https://claude.ai/code/session_01Ab)_\n",
        (
            "\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n\n"
            "https://claude.ai/code/session_01Ab\n"
        ),
    ],
)
def test_pr_text_workflow_removes_the_claude_footer_the_proxy_appends(
    footer: str,
) -> None:
    body = "## Summary\n\nChange.\n\n---\n\nNotes end with a rule.\n"
    assert agent_hooks.without_attribution_footer(body + footer) == body
    assert agent_hooks.without_attribution_footer(body) == body


def test_installed_hooks_spell_out_no_claude_email_address() -> None:
    """A project's privacy scan rejected the literal Claude address in installed hooks."""
    address = "noreply" + "@anthropic.com"
    found = [
        path.name
        for path in sorted((SOURCE / ".hooks").glob("*.py"))
        if address in path.read_text()
    ]
    assert found == []


def test_shared_agent_rules_stay_within_the_released_size() -> None:
    """Installed projects cap their AGENTS.md; the release before develop held 3921 bytes."""
    assert len((SOURCE / "AGENTS.md").read_bytes()) <= 3921
