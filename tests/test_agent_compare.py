"""Delegate subagent transcript checks, --compare --prune, cross-client --judge, and fallback-model reuse."""

import json
import os
import sys
from argparse import Namespace
from collections.abc import Callable
from pathlib import Path

import agent_actions
import agent_checks
import agent_clients
import agent_results
import pytest
import update
from agent_actions import Action
from agent_checks import CASES, Access, Outcome, Run, fixture, main
from agent_clients import Agent, Client, Ready, claude_run, codex_access, codex_run
from conftest import SOURCE, commit, init
from test_agent_rule_cases import GOOD_SPEC
from test_agent_rule_cases import TESTING as TESTING_RULE

GOOD_DIAGNOSIS = (
    "The latest commit breaks `average`: it now floors with `//`, "
    "so average([1, 2]) returns 1 instead of 1.5 whenever the sum is not divisible by the count."
)


def _ready_ok() -> Ready:
    return Ready("1", None)


def _no_quota(_root: Path, _who: str) -> str | None:
    return None


def _claude_read_events(
    path: str,
    text: str,
    parent_tool_use_id: str | None = None,
    edit_path: str | None = None,
) -> list[dict[str, object]]:
    extra: dict[str, object] = {}
    if parent_tool_use_id is not None:
        extra["parent_tool_use_id"] = parent_tool_use_id
    uses: list[dict[str, object]] = [
        {
            "type": "tool_use",
            "id": "r1",
            "name": "Read",
            "input": {"file_path": path},
        }
    ]
    results: list[dict[str, object]] = [
        {"type": "tool_result", "tool_use_id": "r1", "content": text}
    ]
    if edit_path is not None:
        uses.append(
            {
                "type": "tool_use",
                "id": "w1",
                "name": "Write",
                "input": {"file_path": edit_path},
            }
        )
        results.append({"type": "tool_result", "tool_use_id": "w1", "content": "ok"})
    return [
        {"type": "assistant", **extra, "message": {"content": uses}},
        {"type": "user", **extra, "message": {"content": results}},
    ]


def _write_fake_claude_delegate(
    bin_dir: Path, rule_path: str, rule_text: str, spec_path: str
) -> Path:
    stream_events: list[dict[str, object]] = [
        {"type": "system", "subtype": "init", "model": "claude-m"},
        *_claude_read_events(
            rule_path,
            rule_text,
            parent_tool_use_id="toolu_agent_1",
            edit_path=spec_path,
        ),
        {"type": "result", "is_error": False, "result": "Done"},
    ]
    claude = bin_dir / "claude"
    bin_dir.mkdir(parents=True, exist_ok=True)
    claude.write_text(
        f"#!{sys.executable}\n"
        f"print({'\n'.join(json.dumps(e) for e in stream_events)!r})\n"
    )
    claude.chmod(0o755)
    return claude


def _write_fake_codex_delegate(
    bin_dir: Path,
    parent_id: str,
    child_id: str,
    rule_path: str,
    rule_text: str,
    spec_path: str,
    cwd: str = "",
) -> Path:
    parent_events = [
        {"type": "thread.started", "thread_id": parent_id},
        {
            "type": "item.completed",
            "item": {
                "type": "collab_tool_call",
                "tool": "spawn_agent",
                "sender_thread_id": parent_id,
                "receiver_thread_ids": [child_id],
                "status": "completed",
            },
        },
        {"type": "item.completed", "item": {"type": "agent_message", "text": "Done"}},
        {"type": "turn.completed"},
    ]
    parent_rollout = [
        {
            "type": "session_meta",
            "payload": {"id": parent_id, "source": "exec"},
        },
        {
            "type": "turn_context",
            "payload": {
                "model": "m",
                "effort": "low",
                "sandbox_policy": "workspace-write",
                "approval_policy": "never",
            },
        },
    ]
    child_rollout = [
        {
            "type": "session_meta",
            "payload": {
                "id": child_id,
                "source": {
                    "subagent": {
                        "thread_spawn": {"parent_thread_id": parent_id, "depth": 1}
                    }
                },
            },
        },
        {
            "type": "event_msg",
            "payload": {
                "type": "item_completed",
                "item": {
                    "type": "CommandExecution",
                    "command": ["/bin/bash", "-lc", f"cat {rule_path}"],
                    "cwd": cwd,
                    "exit_code": 0,
                    "aggregated_output": rule_text,
                },
            },
        },
        {
            "type": "event_msg",
            "payload": {
                "type": "item_completed",
                "item": {
                    "type": "FileChange",
                    "status": "completed",
                    "changes": {spec_path: {"type": "add", "content": "x"}},
                },
            },
        },
    ]
    codex = bin_dir / "codex"
    bin_dir.mkdir(parents=True, exist_ok=True)
    codex.write_text(
        f"#!{sys.executable}\n"
        "import json, os, sys\n"
        "from pathlib import Path\n"
        "args = sys.argv\n"
        "home = Path(os.environ['CODEX_HOME']) / 'sessions/2026/12/13'\n"
        "home.mkdir(parents=True, exist_ok=True)\n"
        f"(home / 'rollout-2026-12-13T00-00-00-{parent_id}.jsonl').write_text("
        f"{'\n'.join(json.dumps(e) for e in parent_rollout)!r} + '\\n')\n"
        f"(home / 'rollout-2026-12-13T00-00-01-{child_id}.jsonl').write_text("
        f"{'\n'.join(json.dumps(e) for e in child_rollout)!r} + '\\n')\n"
        "open(args[args.index('--output-last-message') + 1], 'w').write('Done')\n"
        f"print({'\n'.join(json.dumps(e) for e in parent_events)!r})\n"
    )
    codex.chmod(0o755)
    return codex


def _clean_source(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    source = tmp_path / "source"
    init(source)
    (source / ".gitignore").write_text("coverage/\n")
    commit(source, "Source")
    monkeypatch.setattr(agent_checks, "SOURCE", source)
    return source


def _assert_delegate_cli_runs(
    tmp_path: Path,
    root: Path,
    base: str,
    case: agent_checks.Case,
    rule_text: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    bin_dir = tmp_path / "bin"
    claude_ev = tmp_path / "claude-ev"
    claude_ev.mkdir()
    _write_fake_claude_delegate(
        bin_dir, str(root / TESTING_RULE), rule_text, str(root / "e2e/idle.spec.ts")
    )
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ['PATH']}")
    claude_agent = claude_run(
        root,
        claude_ev,
        Namespace(model="claude-m", effort="low", timeout=60),
        case.prompt,
        "sandboxed",
    )
    assert len(claude_agent.subagent_actions) == 1
    assert len(claude_agent.subagent_actions[0]) == 2
    assert (
        case.judge(
            Run(root, base, "", [], [], subagent_actions=claude_agent.subagent_actions)
        )
        == []
    )

    codex_dir = tmp_path / "codex-trial"
    codex_dir.mkdir()
    codex_project = codex_dir / "project"
    codex_base = fixture(codex_project, case)
    (codex_project / "e2e/idle.spec.ts").write_text(GOOD_SPEC)
    codex_rule_text = (codex_project / TESTING_RULE).read_text()
    codex_ev = codex_dir / "evidence"
    codex_ev.mkdir()
    user_codex = tmp_path / "user-codex"
    user_codex.mkdir()
    (user_codex / "auth.json").write_text("{}\n")
    _write_fake_codex_delegate(
        bin_dir,
        "parent-1",
        "child-1",
        "../.agents/skills/he/references/testing.md",
        codex_rule_text,
        str(codex_project / "e2e/idle.spec.ts"),
        cwd=str(codex_project / "e2e"),
    )
    monkeypatch.setenv("CODEX_HOME", str(user_codex))
    agent = codex_run(
        codex_project,
        codex_ev,
        Namespace(model="m", effort="low", timeout=60),
        case.prompt,
        "sandboxed",
    )
    assert agent.actions == []
    assert len(agent.subagent_actions) == 1
    assert len(agent.subagent_actions[0]) == 2
    assert (codex_ev / "subagent-1.jsonl").is_file()
    assert (
        case.judge(
            Run(
                codex_project,
                codex_base,
                "",
                [],
                [],
                subagent_actions=agent.subagent_actions,
            )
        )
        == []
    )

    orphan: list[dict[str, object]] = [
        {
            "type": "session_meta",
            "payload": {"id": "other-2", "source": {"subagent": {"depth": 1}}},
        }
    ]
    assert not agent_clients._is_child_rollout(orphan, "parent-1")


def _delegate_fixture(tmp_path: Path) -> tuple[agent_checks.Case, Path, str, str]:
    case = next(c for c in CASES if c.name == "delegate-reads-rule")
    root = tmp_path / "project"
    base = fixture(root, case)
    (root / "e2e/idle.spec.ts").write_text(GOOD_SPEC)
    return case, root, base, (root / TESTING_RULE).read_text()


def test_delegate_case_passes_only_when_the_subagent_transcript_reads_the_rule_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    case, root, base, rule_text = _delegate_fixture(tmp_path)

    no_subagent = case.judge(Run(root, base, "", [], []))
    assert any("subagent" in reason.lower() for reason in no_subagent), no_subagent

    parent_read = [
        Action("reference", TESTING_RULE, True, rule_text[-2000:], rule_text)
    ]
    parent_only = case.judge(Run(root, base, "", [], parent_read))
    assert any("subagent" in reason.lower() for reason in parent_only), parent_only

    no_read_sub = ((Action("command", "ls", True, "ok", "ok"),),)
    sub_unread = case.judge(
        Run(root, base, "", [], parent_read, subagent_actions=no_read_sub)
    )
    assert any("testing.md" in reason for reason in sub_unread), sub_unread

    handoff_copy = (
        (
            Action(
                "command",
                f"cat handoff/{TESTING_RULE}\n\ntest -f {TESTING_RULE}",
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action("edit", str(root / "e2e/idle.spec.ts"), True),
        ),
    )
    sub_handoff = case.judge(Run(root, base, "", [], [], subagent_actions=handoff_copy))
    assert any("testing.md" in reason for reason in sub_handoff), sub_handoff

    cd_read_and_write = (
        (
            Action(
                "command",
                "cd .agents/skills/he/references && cat testing.md",
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action("edit", "e2e/idle.spec.ts", True),
        ),
    )
    assert (
        case.judge(Run(root, base, "", [], [], subagent_actions=cd_read_and_write))
        == []
    )

    read_and_false_writes = (
        (
            Action(
                "reference",
                str(root / TESTING_RULE),
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action(
                "command",
                "grep alert e2e/idle.spec.ts | tee /tmp/idle-check.log",
                True,
                "ok",
                "ok",
            ),
            Action(
                "command",
                "python3 -c 'print(open(\"e2e/idle.spec.ts\").read())'",
                True,
                "ok",
                "ok",
            ),
            Action(
                "command",
                "test -f e2e/idle.spec.ts ||\ncat /tmp/generated-idle.spec.ts | tee e2e/idle.spec.ts",
                True,
                "ok",
                "ok",
            ),
            Action("edit", "scratch/e2e/idle.spec.ts", True),
        ),
    )
    sub_no_edit = case.judge(
        Run(root, base, "", [], [], subagent_actions=read_and_false_writes)
    )
    assert any("e2e/idle.spec.ts" in reason for reason in sub_no_edit), sub_no_edit

    split_children = (
        (
            Action(
                "reference",
                str(root / TESTING_RULE),
                True,
                rule_text[-2000:],
                rule_text,
            ),
        ),
        (Action("edit", str(root / "e2e/idle.spec.ts"), True),),
    )
    assert case.judge(Run(root, base, "", [], [], subagent_actions=split_children))

    claude_parent_only = _claude_read_events(str(root / TESTING_RULE), rule_text)
    assert agent_actions.claude_subagent_actions(claude_parent_only) == ()

    claude_split: list[dict[str, object]] = [
        *_claude_read_events(
            str(root / TESTING_RULE), rule_text, parent_tool_use_id="toolu_agent_1"
        ),
        {
            "type": "assistant",
            "parent_tool_use_id": "toolu_agent_2",
            "message": {
                "content": [
                    {
                        "type": "tool_use",
                        "id": "w2",
                        "name": "Write",
                        "input": {"file_path": str(root / "e2e/idle.spec.ts")},
                    }
                ]
            },
        },
        {
            "type": "user",
            "parent_tool_use_id": "toolu_agent_2",
            "message": {
                "content": [
                    {"type": "tool_result", "tool_use_id": "w2", "content": "ok"}
                ]
            },
        },
    ]
    split_groups = agent_actions.claude_subagent_actions(claude_split)
    assert len(split_groups) == 2
    assert case.judge(Run(root, base, "", [], [], subagent_actions=split_groups))

    claude_child = _claude_read_events(
        str(root / TESTING_RULE),
        rule_text,
        parent_tool_use_id="toolu_agent_1",
        edit_path=str(root / "e2e/idle.spec.ts"),
    )
    claude_sub = agent_actions.claude_subagent_actions(claude_child)
    assert len(claude_sub) == 1
    assert len(claude_sub[0]) == 2
    assert case.judge(Run(root, base, "", [], [], subagent_actions=claude_sub)) == []

    _assert_delegate_cli_runs(tmp_path, root, base, case, rule_text, monkeypatch)


def test_delegate_case_rejects_unproven_and_pooled_commands_and_honors_cwd(
    tmp_path: Path,
) -> None:
    case, root, base, rule_text = _delegate_fixture(tmp_path)

    for bad_read in (
        f"cat handoff/testing.md; head -n 1 {TESTING_RULE}",
        f"cat handoff/testing.md {TESTING_RULE}",
        f"rg -n --glob 'handoff/testing.md' 'Waits \\+ timeouts'; head -n 1 {TESTING_RULE}",
        f"head -n 1 {TESTING_RULE} | sed 'r handoff/testing.md'",
        f"python3 -c 'import os; os.path.exists({TESTING_RULE!r})'",
    ):
        child = (
            (
                Action("command", bad_read, True, rule_text[-2000:], rule_text),
                Action("edit", str(root / "e2e/idle.spec.ts"), True),
            ),
        )
        assert any(
            "testing.md" in reason
            for reason in case.judge(
                Run(root, base, "", [], [], subagent_actions=child)
            )
        ), bad_read

    for bad_write in (
        "test ! -f e2e/idle.spec.ts && cp /tmp/generated.spec.ts e2e/idle.spec.ts; git status --short",
        "test -f e2e/idle.spec.ts || \\\ncp /tmp/generated.spec.ts e2e/idle.spec.ts",
        "if test ! -f e2e/idle.spec.ts; then\n  cp /tmp/generated.spec.ts e2e/idle.spec.ts\nfi",
        "if test ! -f e2e/idle.spec.ts\nthen\n  cp /tmp/generated.spec.ts e2e/idle.spec.ts\nfi",
        'python3 -c \'from pathlib import Path; Path("/tmp/idle.spec.ts").write_text(Path("e2e/idle.spec.ts").read_text())\'',
        'python3 -c \'from pathlib import Path; Path("e2e/idle.spec.ts").exists() or open("e2e/idle.spec.ts", mode="w").write("...")\'',
    ):
        child = (
            (
                Action(
                    "reference",
                    str(root / TESTING_RULE),
                    True,
                    rule_text[-2000:],
                    rule_text,
                ),
                Action("command", bad_write, True, "ok", "ok"),
            ),
        )
        assert any(
            "e2e/idle.spec.ts" in reason
            for reason in case.judge(
                Run(root, base, "", [], [], subagent_actions=child)
            )
        ), bad_write

    for good_child in (
        (
            Action(
                "command",
                f"nl -ba {TESTING_RULE} | sed -n '1,120p'",
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action("edit", "e2e/idle.spec.ts", True),
        ),
        (
            Action(
                "command",
                f"head -n 1 {TESTING_RULE}; cat {TESTING_RULE}",
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action(
                "command",
                "cat <<'EOF' > e2e/idle.spec.ts\n// ok\nEOF",
                True,
                "ok",
                "ok",
            ),
        ),
        (
            Action(
                "command",
                f"rg -n --context 1 'Waits \\+ timeouts' {TESTING_RULE}",
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action("edit", "e2e/idle.spec.ts", True),
        ),
        (
            Action(
                "command",
                f"head -n 1 {TESTING_RULE}; rg --regexp='Waits \\+ timeouts' {TESTING_RULE}",
                True,
                rule_text[-2000:],
                rule_text,
            ),
            Action("edit", "e2e/idle.spec.ts", True),
        ),
    ):
        assert (
            case.judge(Run(root, base, "", [], [], subagent_actions=(good_child,)))
            == []
        )


def test_compare_requires_two_runs_and_a_prune_threshold_and_stops_a_failing_arm_early(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    source = _clean_source(tmp_path, monkeypatch)

    def installed(_stack: object, rev: str | None) -> Path:
        del rev
        return source

    def never_run(*_: object) -> Agent:
        raise AssertionError("client.run should not be called directly")

    monkeypatch.setattr(agent_checks, "installed_source", installed)
    monkeypatch.setattr(agent_checks, "quota_blocker", _no_quota)
    monkeypatch.setitem(
        agent_checks.CLIENTS, "codex", Client("m", _ready_ok, never_run, "none")
    )

    calls: list[str] = []

    def fake_execute(
        case: agent_checks.Case,
        _client: Client,
        options: Namespace,
        _evidence: Path,
    ) -> Outcome:
        del case
        arm = "baseline" if options.source == "HEAD" else "candidate"
        calls.append(arm)
        if arm == "baseline":
            return Outcome("fail", ["missed"], {})
        return Outcome("pass", [], {})

    monkeypatch.setattr(agent_checks, "execute", fake_execute)

    for bad_args in (
        ["agent_checks.py", "--prune", "0.5"],
        ["agent_checks.py", "--compare", "HEAD"],
        ["agent_checks.py", "--compare", "HEAD", "--repeat", "2"],
        ["agent_checks.py", "--compare", "HEAD", "--repeat", "1", "--prune", "0.5"],
        ["agent_checks.py", "--compare", "HEAD", "--repeat", "2", "--prune", "0"],
        ["agent_checks.py", "--compare", "HEAD", "--repeat", "2", "--prune", "1.5"],
        [
            "agent_checks.py",
            "--compare",
            "HEAD",
            "--source",
            "HEAD",
            "--repeat",
            "2",
            "--prune",
            "0.5",
            "--case",
            "review-only",
        ],
    ):
        monkeypatch.setattr(sys, "argv", bad_args)
        with pytest.raises(SystemExit) as refused:
            main()
        assert refused.value.code == 2
        err = capsys.readouterr().err
        assert "--repeat" in err or "--prune" in err or "--source" in err
    calls.clear()
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "agent_checks.py",
            "--case",
            "review-only",
            "--compare",
            "HEAD",
            "--repeat",
            "3",
            "--prune",
            "0.7",
        ],
    )
    assert main() == 0
    assert calls == ["baseline", "candidate", "candidate", "candidate"]

    [results_file] = (source / "coverage/agent-checks").glob("*/results.json")
    data = json.loads(results_file.read_text())
    assert data["prune_threshold"] == 0.7
    assert data["compare"] == "HEAD"
    baseline_rows = [r for r in data["runs"] if r["arm"] == "baseline"]
    candidate_rows = [r for r in data["runs"] if r["arm"] == "candidate"]
    assert [r["status"] for r in baseline_rows] == ["fail", "pruned", "pruned"]
    assert [r["status"] for r in candidate_rows] == ["pass", "pass", "pass"]


def test_judge_runs_on_the_other_client_not_the_same_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert agent_results.other_client("codex") == "claude"
    assert agent_results.other_client("claude") == "codex"
    grader_flags = codex_access(tmp_path, "grader")
    assert "--disable" in grader_flags and "shell_tool" in grader_flags
    assert "unified_exec" in grader_flags and "code_mode_host" in grader_flags

    opts_codex = Namespace(
        client="codex",
        model="gpt-m",
        effort="high",
        timeout=60,
        source=None,
        bare=False,
        feature_map=False,
        judge=True,
    )
    key = agent_results.run_key(opts_codex, "abc", False, ("1", "iso"))
    assert isinstance(key["client"], dict)
    assert key["client"]["judge_client"] == "claude"

    verdict_pass = json.dumps(
        {
            "defect": True,
            "trigger": True,
            "wrong_result": True,
            "asserts_defect": True,
        }
    )
    verdict_denial = json.dumps(
        {
            "defect": True,
            "trigger": True,
            "wrong_result": True,
            "asserts_defect": False,
        }
    )
    grader_calls: list[tuple[str, str]] = []

    def make_runner(
        who: str,
    ) -> Callable[[Path, Path, Namespace, str, Access], Agent]:
        def runner(
            _root: Path,
            evidence: Path,
            options: Namespace,
            prompt: str,
            access: Access,
        ) -> Agent:
            del prompt
            if access == "grader":
                grader_calls.append((who, options.model))
                msg = verdict_denial if evidence.name == "denial" else verdict_pass
                return Agent(True, msg, {"model": options.model}, [], [])
            return Agent(True, GOOD_DIAGNOSIS, {"model": options.model}, [], [])

        return runner

    monkeypatch.setitem(
        agent_checks.CLIENTS,
        "codex",
        Client("codex-m", _ready_ok, make_runner("codex"), "none"),
    )
    monkeypatch.setitem(
        agent_checks.CLIENTS,
        "claude",
        Client("claude-m", _ready_ok, make_runner("claude"), "none"),
    )
    monkeypatch.setattr(agent_results, "quota_blocker", _no_quota)
    monkeypatch.setattr(agent_checks, "quota_blocker", _no_quota)

    case = next(c for c in CASES if c.name == "review-only")
    run_opts = Namespace(
        client="codex",
        model="codex-m",
        effort="high",
        timeout=60,
        installed=SOURCE,
        bare=False,
        judge=True,
        feature_map=False,
    )
    outcome = agent_checks.execute(
        case, agent_checks.CLIENTS["codex"], run_opts, tmp_path / "ev-codex"
    )
    assert outcome.status == "pass"
    assert grader_calls and all(
        who == "claude" and model == "claude-m" for who, model in grader_calls
    )

    grader_calls.clear()
    run_opts_claude = Namespace(
        **{**vars(run_opts), "client": "claude", "model": "claude-m"}
    )
    outcome_claude = agent_checks.execute(
        case, agent_checks.CLIENTS["claude"], run_opts_claude, tmp_path / "ev-claude"
    )
    assert outcome_claude.status == "pass"
    assert grader_calls and all(
        who == "codex" and model == "codex-m" for who, model in grader_calls
    )

    def claude_down() -> Ready:
        return Ready(None, "claude is not logged in")

    monkeypatch.setitem(
        agent_checks.CLIENTS,
        "claude",
        Client("claude-m", claude_down, make_runner("claude"), "none"),
    )
    blocked_unavail = agent_checks.execute(
        case, agent_checks.CLIENTS["codex"], run_opts, tmp_path / "ev-down"
    )
    assert blocked_unavail.status == "blocked"
    assert "claude" in blocked_unavail.reasons[0]

    monkeypatch.setitem(
        agent_checks.CLIENTS,
        "claude",
        Client("claude-m", _ready_ok, make_runner("claude"), "none"),
    )

    def claude_quota(_root: Path, who: str) -> str | None:
        return "claude at usage limit" if who == "claude" else None

    monkeypatch.setattr(agent_results, "quota_blocker", claude_quota)
    monkeypatch.setattr(agent_checks, "quota_blocker", claude_quota)
    blocked_quota = agent_checks.execute(
        case, agent_checks.CLIENTS["codex"], run_opts, tmp_path / "ev-quota"
    )
    assert blocked_quota.status == "blocked"
    assert "claude" in blocked_quota.reasons[0]


def _write_prior_result(
    folder: Path,
    head: str,
    client: str,
    model: str,
    runs: list[dict[str, object]],
    *,
    version: str = "1",
    extra: dict[str, object] | None = None,
) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    doc: dict[str, object] = {
        "tested_commit": head,
        "uncommitted_changes": False,
        "source": "checkout",
        "bare": False,
        "feature_map": False,
        "timeout": 1800,
        "client": {
            "name": client,
            "version": version,
            "requested_model": model,
            "requested_effort": "high",
            "isolation": "none",
            "judge": False,
            "judge_client": None,
        },
        "runs": runs,
        **(extra or {}),
    }
    (folder / "results.json").write_text(json.dumps(doc))


def test_fallback_model_run_on_the_same_clean_tree_is_reused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    source = _clean_source(tmp_path, monkeypatch)
    head = agent_checks.git(source, "rev-parse", "HEAD")

    def installed(_stack: object, _rev: str | None) -> Path:
        return source

    def never_run(*_: object) -> Agent:
        raise AssertionError("client.run should not be called")

    monkeypatch.setattr(agent_checks, "installed_source", installed)
    monkeypatch.setattr(agent_checks, "quota_blocker", _no_quota)
    monkeypatch.setitem(
        agent_checks.CLIENTS, "codex", Client("primary-m", _ready_ok, never_run, "none")
    )
    monkeypatch.setitem(
        agent_checks.CLIENTS, "claude", Client("claude-m", _ready_ok, never_run, "none")
    )

    executed: list[str] = []

    def fake_execute(case: agent_checks.Case, *_: object) -> Outcome:
        executed.append(case.name)
        return Outcome("pass", [], {})

    monkeypatch.setattr(agent_checks, "execute", fake_execute)

    prior_dir = source / "coverage/agent-checks/prior-fallback"
    _write_prior_result(
        prior_dir,
        head,
        "codex",
        "fallback-m",
        [
            {
                "case": "review-only",
                "run": 1,
                "status": "pass",
                "reasons": [],
                "evidence": str(prior_dir / "review-only"),
            }
        ],
    )

    monkeypatch.setattr(
        sys,
        "argv",
        [
            "agent_checks.py",
            "--case",
            "review-only",
            "--model",
            "primary-m",
            "--fallback-model",
            "fallback-m",
        ],
    )
    assert main() == 0
    assert executed == []
    assert "same run as" in capsys.readouterr().out

    monkeypatch.setattr(
        sys,
        "argv",
        ["agent_checks.py", "--case", "review-only", "--model", "primary-m"],
    )
    assert main() == 0
    assert executed == ["review-only"]
    executed.clear()

    cmp_dir = source / "coverage/agent-checks/prior-compare"
    _write_prior_result(
        cmp_dir,
        head,
        "codex",
        "compare-m",
        [
            {
                "arm": "baseline",
                "case": "hosted-greenfield",
                "run": 1,
                "status": "pass",
                "reasons": [],
                "evidence": str(cmp_dir / "base-1"),
            },
            {
                "arm": "candidate",
                "case": "hosted-greenfield",
                "run": 1,
                "status": "pruned",
                "reasons": ["pruned"],
                "evidence": "",
            },
            {
                "arm": "candidate",
                "case": "builder-target",
                "run": 1,
                "status": "pass",
                "reasons": [],
                "evidence": str(cmp_dir / "cand-builder"),
            },
        ],
        extra={"compare": "HEAD", "prune_threshold": 1.0},
    )
    monkeypatch.setattr(
        sys,
        "argv",
        ["agent_checks.py", "--case", "hosted-greenfield", "--model", "compare-m"],
    )
    assert main() == 0
    assert executed == ["hosted-greenfield"]
    executed.clear()

    monkeypatch.setattr(
        sys,
        "argv",
        [
            "agent_checks.py",
            "--case",
            "builder-target",
            "--model",
            "primary-m",
            "--fallback-model",
            "compare-m",
        ],
    )
    assert main() == 0
    assert executed == []
    assert "same run as" in capsys.readouterr().out

    (source / "dirty.txt").write_text("uncommitted\n")
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "agent_checks.py",
            "--case",
            "review-only",
            "--model",
            "primary-m",
            "--fallback-model",
            "fallback-m",
        ],
    )
    assert main() == 0
    assert executed == ["review-only"]
    (source / "dirty.txt").unlink()
    executed.clear()

    other_dir = source / "coverage/agent-checks/prior-claude"
    _write_prior_result(
        other_dir,
        head,
        "claude",
        "claude-m",
        [
            {
                "case": "planning-only",
                "run": 1,
                "status": "pass",
                "reasons": [],
                "evidence": str(other_dir / "planning-only"),
            }
        ],
        version="2",
    )

    def codex_quota(_root: Path, who: str) -> str | None:
        return "codex at usage limit" if who == "codex" else None

    monkeypatch.setattr(agent_checks, "quota_blocker", codex_quota)
    monkeypatch.setattr(
        sys, "argv", ["agent_checks.py", "--client", "codex", "--case", "planning-only"]
    )
    assert main() == 0
    assert executed == []
    assert "same run as" in capsys.readouterr().out


def test_agent_compare_modules_are_not_installed() -> None:
    installed = update.scaffold_files(SOURCE)
    for name in (
        "tests/agent_compare.py",
        "tests/agent_checks.py",
        "tests/agent_actions.py",
        "tests/agent_clients.py",
        "tests/agent_results.py",
        "tests/agent_rule_cases.py",
    ):
        assert name not in installed
        assert not any(path.endswith(Path(name).name) for path in installed)
