"""The real-service run record: the command records only a run that exits 0 on a test project, and the Complete check and `ship ready` refuse a new `Real service: Passed` line whose plan has no record (#1011)."""

import hashlib
import json
import os
import subprocess
import sys
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace
from typing import cast

import pytest
from conftest import SOURCE, commit, git, init
from shipping import ShippingPolicy, _PullRequest

PLAN = "features/pay/PLAN.md"
REQUIRED = "Real service: Required — svc: one create call on the test project.\n"
LINES = (
    "Real service: Passed — svc: called create, got 201\n",
    "Real service: Passed — payments API: pending payment was created on the test account.\n",
)
NO_RECORD = (
    f"{PLAN}: no record of this run; run it with "
    f"`python3 .hooks/hard-eng.py real-service --plan {PLAN} --target"
)


def local_run(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("GITHUB_ACTIONS", "CI"):
        monkeypatch.delenv(name, raising=False)


def plan_text(line: str, note: str = "") -> str:
    return f"# Pay\n\nStatus: Complete\n{note}\n## Verification\n\n{line}"


def project(tmp_path: Path, line: str) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    (root / "environments").mkdir()
    for name in ("staging", "local", "production"):
        (root / f"environments/{name}.json").write_text('{"svc": {"url": "x"}}\n')
    (root / PLAN).parent.mkdir(parents=True)
    (root / PLAN).write_text(plan_text(line))
    base = commit(root, "base")
    git(root, "switch", "-qc", "task")
    return root, base


def real_service(root: Path, *words: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "real-service", *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )


def records(root: Path) -> list[dict[str, object]]:
    path = root / ".git/hard-eng/real-service.jsonl"
    return (
        [json.loads(line) for line in path.read_text().splitlines()]
        if path.is_file()
        else []
    )


def record(root: Path, plan: str, at: str) -> None:
    path = root / ".git/hard-eng/real-service.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a") as file:
        file.write(json.dumps({"commit": at, "plan": plan}) + "\n")


@pytest.mark.parametrize("line", LINES)
def test_a_passed_line_needs_a_run_record(
    tmp_path: Path, line: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem, record_problems

    local_run(monkeypatch)
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(line))
    head = commit(root, "the run line says Passed")
    problem = record_problem(root, PLAN, base)
    assert problem is not None and problem.startswith(NO_RECORD)
    assert "the approved test account" in problem
    assert record_problems(root, base) == [problem]
    record(root, "features/other/PLAN.md", head)
    git(root, "switch", "-qc", "elsewhere", base)
    (root / "note.txt").write_text("not on the branch\n")
    record(root, PLAN, commit(root, "a commit that the head does not hold"))
    git(root, "switch", "-q", "-")
    assert record_problem(root, PLAN, base) is not None
    record(root, PLAN, base)
    assert record_problem(root, PLAN, base) is None

    (tmp_path / "old").mkdir()
    old, at = project(tmp_path / "old", line)
    (old / PLAN).write_text(plan_text(line, "An edit that keeps the line.\n"))
    commit(old, "edit")
    assert record_problem(old, PLAN, at) is None


def test_a_moved_line_is_old_and_only_the_verification_line_counts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem

    local_run(monkeypatch)
    (tmp_path / "moved").mkdir()
    root, base = project(tmp_path / "moved", LINES[0])
    archive = "features/archive/PLAN.md"
    (root / archive).parent.mkdir(parents=True)
    git(root, "mv", PLAN, archive)
    assert record_problem(root, archive, base) is None
    commit(root, "archive the plan")
    assert record_problem(root, archive, base) is None

    (tmp_path / "quoted").mkdir()
    root, base = project(tmp_path / "quoted", REQUIRED)
    quote = "```\nReal service: Passed — svc: the issue's own words\n```\n"
    (root / PLAN).write_text(plan_text(LINES[0], quote))
    commit(root, "the plan quotes the issue")
    assert record_problem(root, PLAN, base) is not None
    spaced = plan_text(LINES[0]).replace("## Verification\n", "## Verification \n")
    (root / PLAN).write_text(spaced)
    commit(root, "a space after the heading")
    assert record_problem(root, PLAN, base) is not None


def test_the_command_records_only_a_run_that_exits_0(tmp_path: Path) -> None:
    root, head = project(tmp_path, LINES[0])
    printed = "import os; print('201', os.environ['HARD_ENG_TARGET'])"
    done = real_service(
        root, "--plan", PLAN, "--target", "staging", "--", sys.executable, "-c", printed
    )
    assert done.returncode == 0, done.stderr
    assert "201 environments/staging.json" in done.stdout
    [entry] = records(root)
    assert entry["commit"] == head and entry["plan"] == PLAN
    assert entry["target"] == "staging"
    assert entry["command"] == [sys.executable, "-c", printed]
    assert (
        entry["digest"]
        == hashlib.sha256(b"201 environments/staging.json\n").hexdigest()
    )
    assert isinstance(entry["time"], str) and entry["time"]

    failed = real_service(
        root,
        "--plan",
        PLAN,
        "--target",
        "staging",
        "--",
        sys.executable,
        "-c",
        "raise SystemExit(3)",
    )
    assert failed.returncode == 3
    assert "no record" in failed.stderr
    assert len(records(root)) == 1


def test_a_record_still_counts_after_its_branch_is_rewritten(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem

    local_run(monkeypatch)
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(LINES[0]))
    commit(root, "the run line says Passed")
    run = [sys.executable, "-c", "print('201')"]
    done = real_service(root, "--plan", PLAN, "--target", "staging", "--", *run)
    assert done.returncode == 0, done.stderr
    git(root, "commit", "-q", "--amend", "-m", "the same change, rewritten")
    assert record_problem(root, PLAN, base) is None

    git(root, "switch", "-qc", "other", base)
    (root / PLAN).write_text(plan_text(LINES[1]))
    commit(root, "another task with the same plan path")
    assert record_problem(root, PLAN, base) is not None


@pytest.mark.parametrize("target", ["local", "production", "missing", "../staging"])
def test_the_command_runs_only_against_a_test_project(
    tmp_path: Path, target: str
) -> None:
    root, _ = project(tmp_path, LINES[0])
    marker = root / "ran"
    done = real_service(
        root, "--plan", PLAN, "--target", target, "--", "touch", str(marker)
    )
    assert done.returncode == 2
    assert "environments/" in done.stderr
    assert "the approved test account" in done.stderr
    assert not marker.exists() and records(root) == []


def test_a_linked_test_project_file_is_refused(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    (root / "environments/linked.json").symlink_to("production.json")
    marker = root / "ran"
    done = real_service(
        root, "--plan", PLAN, "--target", "linked", "--", "touch", str(marker)
    )
    assert done.returncode == 2
    assert not marker.exists() and records(root) == []

    (root / "environments/linked.json").unlink()
    (root / "environments").rename(root / "settings")
    (root / "environments").symlink_to("settings")
    done = real_service(
        root, "--plan", PLAN, "--target", "staging", "--", "touch", str(marker)
    )
    assert done.returncode == 2
    assert not marker.exists() and records(root) == []


def test_with_no_test_project_file_the_target_names_the_test_account(
    tmp_path: Path,
) -> None:
    root, _ = project(tmp_path, LINES[0])
    git(root, "rm", "-rq", "environments")
    commit(root, "no hosted environments")
    run = [sys.executable, "-c", "import os; print(os.environ.get('HARD_ENG_TARGET'))"]
    refused = real_service(root, "--plan", PLAN, "--target", "production", "--", *run)
    assert refused.returncode == 2 and records(root) == []
    done = real_service(root, "--plan", PLAN, "--target", "test-patient", "--", *run)
    assert done.returncode == 0, done.stderr
    assert "None" in done.stdout
    assert [entry["target"] for entry in records(root)] == ["test-patient"]


def test_only_the_complete_check_and_ship_ready_read_the_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import ship_scope
    from change_size import deferred_stage
    from real_service import record_problem, record_problems
    from shipping import ShippingError

    local_run(monkeypatch)
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(LINES[0]))
    commit(root, "the run line says Passed")
    for stage, quick, refused in ((None, False, False), ("Complete", True, False)):
        late = deferred_stage(root, None, stage, quick, True)[1]
        assert any("no record of this run" in item for item in late) is refused
    assert any(
        "no record of this run" in item
        for item in deferred_stage(root, None, "Complete", False, True)[1]
    )

    def plan_target(_root: Path, plan: Path) -> tuple[Path, str]:
        return plan, "Merge"

    monkeypatch.setattr(ship_scope, "plan_target", plan_target)
    policy = cast(ShippingPolicy, {"delivery": [], "base": "develop"})

    def fetch() -> _PullRequest:
        return cast(_PullRequest, SimpleNamespace(merged=False))

    ship_scope.resolve_scope(root, root / PLAN, policy, fetch, False)
    with pytest.raises(ShippingError, match="no record of this run"):
        ship_scope.resolve_scope(root, root / PLAN, policy, fetch, True)

    def no_lookup(_root: Path) -> str | None:
        raise AssertionError("CI looked up the branch point")

    for name in ("GITHUB_ACTIONS", "CI"):
        with monkeypatch.context() as ci:
            ci.setenv(name, "true")
            ci.setattr(plans, "default_branch_point", no_lookup)
            assert record_problem(root, PLAN, base) is None
            assert record_problems(root, None) == []


SESSION = "0a1b2c3d-1111-2222-3333-444455556666"
SQL = "mcp__database__execute_sql"
SECRET = "row-secret-8841"
Row = dict[str, object]


LATER = "2999-01-01T00:00:00.000Z"
EARLIER = "2000-01-01T00:00:00.000Z"


def use(call: str, tool: str = SQL, at: str = LATER) -> Row:
    part = {
        "type": "tool_use",
        "id": call,
        "name": tool,
        "input": {"query": SECRET},
    }
    return {"type": "assistant", "timestamp": at, "message": {"content": [part]}}


def result(call: str, **extra: object) -> Row:
    part = {"type": "tool_result", "tool_use_id": call, "content": SECRET, **extra}
    return {"type": "user", "timestamp": LATER, "message": {"content": [part]}}


def said(text: str) -> Row:
    part = {"type": "text", "text": text}
    return {"type": "assistant", "message": {"content": [part]}}


def mcp_record(
    root: Path,
    rows: list[Row] | None,
    tool: str = SQL,
    config: str = ".claude",
    **env: str,
) -> subprocess.CompletedProcess[str]:
    home = root.parent / "home"
    log = home / config / f"projects/repo/{SESSION}.jsonl"
    log.parent.mkdir(parents=True, exist_ok=True)
    log.unlink(missing_ok=True)
    if rows is not None:
        log.write_text("".join(json.dumps(row) + "\n" for row in rows))
    words = ["--plan", PLAN, "--target", "staging", "--", tool]
    return subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "real-service", *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        env=os.environ
        | {
            "HOME": str(home),
            "CLAUDE_CODE_SESSION_ID": SESSION,
            "CLAUDE_CONFIG_DIR": "",
        }
        | env,
    )


def said_passed(tmp_path: Path) -> tuple[Path, str, str]:
    """A task branch whose plan says Passed, with its base and head commits."""
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(LINES[0]))
    return root, base, commit(root, "the run line says Passed")


def test_the_refusal_says_that_a_line_equal_to_the_base_needs_no_record(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem

    local_run(monkeypatch)
    root, base, _ = said_passed(tmp_path)
    problem = record_problem(root, PLAN, base) or ""
    assert "a line equal to the one at the base needs no record" in problem
    assert "-- mcp__<server>__<tool>`" in problem


def test_a_returned_mcp_call_of_the_session_is_recorded(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem

    local_run(monkeypatch)
    root, base, head = said_passed(tmp_path)
    called = use("call-1")
    done = mcp_record(root, [called, result("call-1")])
    assert done.returncode == 0, done.stderr
    [entry] = records(root)
    assert set(entry) == {
        "commit",
        "branch",
        "plan",
        "target",
        "mcp",
        "called",
        "time",
    }
    assert (entry["commit"], entry["mcp"], entry["called"]) == (
        head,
        SQL,
        called["timestamp"],
    )
    stored = (root / ".git/hard-eng/real-service.jsonl").read_text()
    assert SECRET not in stored + done.stdout + done.stderr
    assert record_problem(root, PLAN, base) is None


@pytest.mark.parametrize(
    ("name", "recorded"),
    [("app.py", False), ("new.py", False), (PLAN, True), ("notes.md", True)],
)
def test_a_call_beside_an_uncommitted_code_change_is_not_recorded(
    tmp_path: Path, name: str, recorded: bool
) -> None:
    root, _ = project(tmp_path, LINES[0])
    (root / "app.py").write_text("one = 1\n")
    commit(root, "code")
    with (root / name).open("a") as file:
        file.write("\n")
    done = mcp_record(root, [use("call-1"), result("call-1")])
    assert (done.returncode == 0) is recorded, done
    assert len(records(root)) == recorded
    if not recorded:
        assert f"{name} is not committed" in done.stderr
        assert "commit it if it belongs to the change" in done.stderr


def test_a_renamed_file_is_named_with_both_names(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    (root / "notes.txt").write_text("one note\n" * 9)
    commit(root, "notes")
    git(root, "mv", "notes.txt", "notes.md")
    done = mcp_record(root, [use("call-1"), result("call-1")])
    assert done.returncode == 1 and records(root) == []
    assert "real-service: notes.txt is not committed" in done.stderr


def test_words_and_failed_calls_give_no_record(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    claimed = json.dumps([use("call-1"), result("call-1")])
    cases: dict[str, list[Row] | None] = {
        "failed": [use("call-1"), result("call-1", is_error=True)],
        "failed last": [
            use("call-1"),
            result("call-1"),
            use("call-2"),
            result("call-2", is_error=True),
        ],
        "no result": [use("call-1")],
        "before the head commit": [use("call-1", at=EARLIER), result("call-1")],
        "only words": [said(f"I called {SQL}: {claimed}")],
        "output of a shell": [
            use("call-1", "Bash"),
            result("call-1") | {"toolUseResult": claimed},
        ],
        "another tool": [use("call-1", "mcp__database__list"), result("call-1")],
        "no session log": None,
    }
    for case, rows in cases.items():
        done = mcp_record(root, rows)
        assert done.returncode == 1 and "no record" in done.stderr, (case, done)
        assert records(root) == [], case


MOVED = (
    f'MCP tool "{SQL}" is still running after 120s. It was moved to the background as task t1.',
    f'MCP tool "{SQL}" started server-side task t2, running in the background',
    f'MCP tool "{SQL}" started a task, but it was not moved to the background. A cancel was sent to the server; no result will follow.',
)


@pytest.mark.parametrize("content", [*MOVED, [{"type": "text", "text": MOVED[0]}]])
def test_a_call_that_moved_to_the_background_gives_no_record(
    tmp_path: Path, content: object
) -> None:
    root, _ = project(tmp_path, LINES[0])
    earlier = [use("call-1"), result("call-1")]
    moved = [use("call-2"), result("call-2", content=content)]
    done = mcp_record(root, earlier + moved)
    assert done.returncode == 1 and records(root) == [], done
    assert "moved to the background" in done.stderr
    answer = "the job moved to the background as task t1"
    done = mcp_record(root, moved + [use("call-3"), result("call-3", content=answer)])
    assert done.returncode == 0, done.stderr


def agent_log(
    root: Path, rows: list[Row], name: str = "agent-a1.jsonl", session: str = SESSION
) -> None:
    log = root.parent / f"home/.claude/projects/repo/{session}/subagents/{name}"
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text("".join(json.dumps(row) + "\n" for row in rows))


@pytest.mark.parametrize("name", ["agent-a1.jsonl", "workflows/wf_1/agent-b2.jsonl"])
def test_a_call_of_a_subagent_of_the_session_is_recorded(
    tmp_path: Path, name: str
) -> None:
    root, _, head = said_passed(tmp_path)
    agent_log(root, [use("call-1"), result("call-1")], name)
    done = mcp_record(root, [said("the subagent ran the query")])
    assert done.returncode == 0, done.stderr
    [entry] = records(root)
    assert (entry["commit"], entry["mcp"], entry["called"]) == (head, SQL, LATER)
    stored = (root / ".git/hard-eng/real-service.jsonl").read_text()
    assert SECRET not in stored + done.stdout + done.stderr


def ran(call: str, returned: str, **extra: object) -> list[Row]:
    return [use(call), result(call, **extra) | {"timestamp": returned}]


FIRST = "2999-01-01T00:00:01.000Z"
SECOND = "2999-01-01T00:00:02.000Z"


def test_the_last_returned_call_of_the_session_decides(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    cases: dict[str, tuple[list[Row], list[Row], bool]] = {
        "a subagent failed later": (
            ran("call-1", FIRST),
            ran("call-2", SECOND, is_error=True),
            False,
        ),
        "a subagent failed at the same time": (
            ran("call-1", FIRST),
            ran("call-2", FIRST, is_error=True),
            False,
        ),
        "a subagent's call moved later": (
            ran("call-1", FIRST),
            ran("call-2", SECOND, content=MOVED[1]),
            False,
        ),
        "the session failed later": (
            ran("call-1", SECOND, is_error=True),
            ran("call-2", FIRST),
            False,
        ),
        "a subagent passed later": (
            ran("call-1", FIRST, is_error=True),
            ran("call-2", SECOND),
            True,
        ),
        "the session passed later": (
            ran("call-1", SECOND),
            ran("call-2", FIRST, is_error=True),
            True,
        ),
    }
    for case, (session, agent, recorded) in cases.items():
        (root / ".git/hard-eng/real-service.jsonl").unlink(missing_ok=True)
        agent_log(root, agent)
        done = mcp_record(root, session)
        assert (done.returncode == 0) is recorded, (case, done)
        assert len(records(root)) == recorded, case


def test_a_log_of_another_session_is_not_read(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    other = "9f9f9f9f-1111-2222-3333-444455556666"
    agent_log(root, ran("call-9", SECOND), session=other)
    done = mcp_record(root, [said("no call here")])
    assert done.returncode == 1 and records(root) == [], done
    beside = root.parent / "home/.claude/projects/repo/agent-c3.jsonl"
    beside.write_text("".join(json.dumps(r) + "\n" for r in ran("call-8", SECOND)))
    done = mcp_record(root, [said("no call here")])
    assert done.returncode == 1 and records(root) == [], done
    agent_log(root, ran("call-9", SECOND, is_error=True), session=other)
    done = mcp_record(root, ran("call-1", FIRST))
    assert done.returncode == 0, done.stderr


ROLLOUT = f"sessions/2026/12/24/rollout-2026-12-24T10-00-00-{SESSION}.jsonl"
STARTED = "2998-12-31T23:59:59.000+00:00"


def codex_row(at: str, **payload: object) -> Row:
    return {"timestamp": at, "type": "event_msg", "payload": payload}


def codex_end(
    result: Row | None = None, server: str = "database", at: str = LATER
) -> Row:
    """A `legacy` history row of a finished MCP call."""
    return codex_row(
        at,
        type="mcp_tool_call_end",
        call_id="call-1",
        invocation={"server": server, "tool": "execute_sql", "arguments": [SECRET]},
        duration={"secs": 1, "nanos": 0},
        result=result or {"Ok": {"content": [{"type": "text", "text": SECRET}]}},
    )


def codex_item(
    status: str = "completed", server: str = "database", at: str = LATER
) -> Row:
    """A `paginated` history row of a finished MCP call."""
    item = {
        "type": "McpToolCall",
        "id": "call-1",
        "server": server,
        "tool": "execute_sql",
        "arguments": {"query": SECRET},
        "status": status,
        "result": {"content": [{"type": "text", "text": SECRET}]},
    }
    started = datetime.fromisoformat(at).timestamp() - 1
    return codex_row(
        at, type="item_completed", item=item, started_at_ms=int(started * 1000)
    )


def test_a_call_in_a_moved_claude_config_folder_is_recorded(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    place = str(root.parent / "home/tools")
    rows = [use("call-1"), result("call-1")]
    done = mcp_record(root, rows, config="tools", CLAUDE_CONFIG_DIR=place)
    assert done.returncode == 0, done.stderr
    assert len(records(root)) == 1


def test_an_odd_row_does_not_hide_a_good_call(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    odd = [use("call-9"), result("call-9")]
    odd[0]["message"] = {"content": [{"type": "tool_use", "id": ["a"], "name": SQL}]}
    odd[1]["message"] = {"content": [{"type": "tool_result", "tool_use_id": ["a"]}]}
    good = [use("call-1"), result("call-1")]
    done = mcp_record(root, [*odd, *good])
    assert done.returncode == 0, done.stderr
    log = root.parent / f"home/.claude/projects/repo/{SESSION}/subagents/agent-a.jsonl"
    log.parent.mkdir(parents=True)
    log.write_text('{"tool_result": ' + "[" * 100_000 + "]" * 100_000 + "}\n")
    done = mcp_record(root, good)
    assert done.returncode == 0, done.stderr


def codex_record(
    root: Path, rows: list[Row], tool: str = SQL
) -> subprocess.CompletedProcess[str]:
    home = root.parent / "home"
    log = home / ".codex" / ROLLOUT
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text("".join(json.dumps(row) + "\n" for row in rows))
    words = ["--plan", PLAN, "--target", "staging", "--", tool]
    env = os.environ | {"HOME": str(home), "CODEX_HOME": str(home / ".codex")}
    env.pop("CLAUDE_CODE_SESSION_ID", None)
    return subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "real-service", *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        env=env | {"CODEX_THREAD_ID": SESSION},
    )


@pytest.mark.parametrize(
    ("row", "tool"),
    [
        (codex_end(), SQL),
        (codex_item(), SQL),
        (codex_item(server="my-database"), "mcp__my_database__execute_sql"),
    ],
    ids=["legacy", "paginated", "a name that Codex rewrites"],
)
def test_a_call_in_the_codex_log_of_the_session_is_recorded(
    tmp_path: Path, row: Row, tool: str
) -> None:
    root, _, head = said_passed(tmp_path)
    done = codex_record(root, [row], tool)
    assert done.returncode == 0, done.stderr
    [entry] = records(root)
    assert (entry["commit"], entry["mcp"], entry["called"]) == (head, tool, STARTED)
    stored = (root / ".git/hard-eng/real-service.jsonl").read_text()
    assert SECRET not in stored + done.stdout + done.stderr


@pytest.mark.parametrize(
    "odd",
    [
        {"started_at_ms": 10**20},
        {"duration": {"secs": 10**400, "nanos": 0}},
        {"duration": {"secs": 10**15, "nanos": 0}},
    ],
)
def test_a_codex_row_with_an_impossible_time_does_not_hide_a_good_call(
    tmp_path: Path, odd: Row
) -> None:
    root, _ = project(tmp_path, LINES[0])
    row = codex_end()
    payload = row["payload"]
    assert isinstance(payload, dict)
    broken = row | {"payload": payload | odd}
    done = codex_record(root, [broken])
    assert done.returncode == 1 and "no record" in done.stderr, done
    assert records(root) == []
    done = codex_record(root, [broken, codex_end()])
    assert done.returncode == 0, done.stderr


def test_a_codex_call_that_does_not_count_gives_no_record(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    claimed = json.dumps(codex_end())
    cases: dict[str, list[Row]] = {
        "no reply": [codex_end({"Err": "denied"})],
        "an error reply": [codex_end({"Ok": {"content": [], "isError": True}})],
        "a failed item": [codex_item("failed")],
        "failed last": [codex_end(), codex_item("failed")],
        "another server": [codex_item(server="other")],
        "before the head commit": [codex_end(at=EARLIER)],
        "only words": [
            codex_row(LATER, type="agent_message", message=claimed),
            {"timestamp": LATER, "type": "response_item", "payload": codex_end()},
        ],
    }
    for case, rows in cases.items():
        done = codex_record(root, rows)
        assert done.returncode == 1 and "no record" in done.stderr, (case, done)
        assert records(root) == [], case
