"""HE-NO-FOREGROUND-POLL: the Claude shell hook denies foreground sleep waits."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import SOURCE
from test_turn_text import RELAYED, RELAYED_IDS

HOOK = SOURCE / ".hooks/polling.py"


def run(payload: object, hook: Path = HOOK) -> str:
    return subprocess.run(
        [sys.executable, str(hook)],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    ).stdout


def bash(command: str, **extra: object) -> dict[str, object]:
    return {"tool_name": "Bash", "tool_input": {"command": command, **extra}}


@pytest.mark.parametrize(
    "command",
    [
        "until grep -q done log; do sleep 5; done",
        "while kill -0 123; do sleep 1; done; cat out",
        "sleep 600; cat log",
        "sleep 2m && tail log",
        "python3 -c 'import time\nwhile True: time.sleep(5)'",
        "perl -e 'while (1) { select(undef, undef, undef, 3) }'",
        "sleep 25; git status; sleep 25",
        "python3 -c 'import time; time.sleep(600)'",
        "python3 - <<'EOF'\nimport time\ntime.sleep(600)\nEOF",
        'bash -lc "sleep 45"',
        "python3 -c 'import time; time.sleep(20); time.sleep(20)'",
        'ssh build-host "while ! test -f done; do sleep 5; done"',
        'eval "sleep 40"',
        "ssh build-host <<'EOF'\nsleep 40\nEOF",
        "# wait, don't spam\nuntil curl -s localhost; do sleep 2; done\necho 'ready'",
        'out="$(until test -f done; do sleep 2; done)"',
        "python3 - <<'EOF'\n# don't stop\nimport time\ntime.sleep(60)\nprint('done')\nEOF",
        "ruby -e 'sleep 60'",
        "if test -f x; then until test -f done; do sleep 5; done; fi",
        "for i in $(seq 1 50); do gh run view 1 && break; sleep 10; done",
        "for i in {1..50}; do test -f done && break; sleep 10; done",
        "for f in $(ls jobs); do sleep 2; done",
        "for i in $(seq 1 50); do perl -e 'select(undef,undef,undef,10)'; done",
        'for i in "unit" "integration" "e2e"; do sleep 11; done',
        "for i in 1 2 3; do sleep 9; done",
        "for i in 1 2 3; do git push && break; sleep 8; done",
        'for page in $(seq 0 10 40); do gh api "items?page=$page"; sleep 1; done',
    ],
)
def test_foreground_sleep_wait_is_denied(command: str) -> None:
    """HE-NO-FOREGROUND-POLL denies a main-session sleep loop, also a short `for` retry whose body sleeps, or a long wait in total."""
    output = json.loads(run(bash(command)))["hookSpecificOutput"]
    assert output["permissionDecision"] == "deny"
    assert "run_in_background" in output["permissionDecisionReason"]


@pytest.mark.parametrize(
    "payload",
    [
        bash("until grep -q done log; do sleep 5; done", run_in_background=True),
        {**bash("sleep 600; cat log"), "agent_id": "worker"},
        bash("while kill -0 123; do sleep 0.2; done"),
        bash("for f in a b c; do echo $f; done"),
        bash("for i in $(seq 1 50); do echo $i; done"),
        bash("for i in $(seq 1 50); do sleep 10; done", run_in_background=True),
        bash("perl -e 'select(undef,undef,undef,10)'; git status"),
        bash("for f in src/*.py; do wc -l $f; done; sleep 2"),
        bash("sleep 2; for f in src/*.py; do wc -l $f; done"),
        bash("npm start & sleep 3; curl localhost:3000"),
        bash("pytest -x"),
        {"tool_name": "Read", "tool_input": {"file_path": "sleep 600"}},
    ],
)
def test_background_subagent_and_short_waits_pass(payload: object) -> None:
    """A background job, a subagent, a short settle wait or a loop whose body does not sleep is allowed."""
    assert run(payload) == ""


def test_the_subagent_rule_asks_for_a_background_run_and_its_notice() -> None:
    """#993: the installed rule told subagents to poll in a foreground loop first, which this hook refuses a builder in its own thread; the end-notice wait comes first, and a foreground poll stays only for a run with no notice."""
    text = (SOURCE / ".claude/rules/subagents.md").read_text()
    line = next(line for line in text.splitlines() if "long run" in line)
    for words in ("background", "end notice", "never end your turn"):
        assert words in line, words
    clauses = line.split(";")
    waits = [n for n, clause in enumerate(clauses) if "end notice" in clause]
    polls = [n for n, clause in enumerate(clauses) if "poll" in clause]
    assert waits and polls and waits[0] < polls[0]
    for n in polls:
        assert "no notice" in clauses[n], clauses[n]


def test_subagent_rule_forbids_asking_for_secrets() -> None:
    """#1135 item 18: subagents/workers never ask for secrets directly and report missing key files to the coordinator in one short bullet."""
    text = (SOURCE / ".claude/rules/subagents.md").read_text()
    bullets = [line for line in text.splitlines() if line.startswith("- ")]
    found = [
        line
        for line in bullets
        if "secret" in line.lower() and "coordinator" in line.lower()
    ]
    assert len(found) == 1
    lowered = found[0].lower()
    assert "subagent" in lowered and "worker" in lowered
    assert "never ask" in lowered
    assert "key file" in lowered
    assert len(found[0]) <= 180


@pytest.mark.parametrize(
    "command",
    [
        'grep -rn "sleep 600" .hooks',
        'git commit -m "Stop the retry loop; sleep 60 was too long while CI runs"',
        "cat > notes.md <<'EOF'\nuntil the job ends, sleep 600\nEOF",
        "cat > docs/python/notes.md <<'EOF'\nuntil the job ends, sleep 600\nEOF",
        (
            "gh issue create --title \"Fix the bash hook\" --body-file - <<'EOF'\n"
            "The hook denies `while true; do sleep 5; done`.\nEOF"
        ),
        "sleep 2; grep -c while notes.md",
    ],
)
def test_sleep_and_loop_words_as_data_pass(command: str) -> None:
    """A search pattern, a message or a file body that names a wait is not a wait."""
    assert run(bash(command)) == ""


@pytest.mark.parametrize(
    "command",
    ['echo "open quote; sleep 60', "cat <<EOF\nsleep 600"],
)
def test_odd_shell_text_never_crashes_the_hook(command: str) -> None:
    """An open quote or an unclosed heredoc is read as commands, so the wait in it is denied."""
    output = json.loads(run(bash(command)))["hookSpecificOutput"]
    assert output["permissionDecision"] == "deny"


def test_registered_hook_allows_commands_outside_a_repository(tmp_path: Path) -> None:
    """A shell call outside any repository is never blocked by a missing hook script."""
    import agent_hooks

    result = subprocess.run(
        ["sh", "-c", agent_hooks.POLL_COMMAND],
        cwd=tmp_path,
        input=json.dumps(bash("sleep 600")),
        capture_output=True,
        text=True,
        env={"PATH": os.environ["PATH"], "CLAUDE_PROJECT_DIR": str(tmp_path)},
        check=False,
    )
    assert (result.returncode, result.stdout, result.stderr) == (0, "", "")


def test_agy_run_command_foreground_sleep_wait_is_denied() -> None:
    """HE-NO-FOREGROUND-POLL denies Antigravity main-session sleep loops and outputs nothing when allowed."""
    blocked = json.loads(
        run(
            {
                "toolCall": {
                    "id": "call-1",
                    "name": "run_command",
                    "args": {"CommandLine": "while ! test -f done; do sleep 2; done"},
                }
            }
        )
    )
    assert blocked["decision"] == "deny"
    assert "HE-NO-FOREGROUND-POLL" in blocked["reason"]
    assert "Do not poll with sleep" in blocked["reason"]
    assert "WaitMsBeforeAsync" in blocked["reason"]
    assert "run_in_background" not in blocked["reason"]
    for allowed in (
        {
            "toolCall": {
                "id": "call-2",
                "name": "run_command",
                "args": {"CommandLine": "sleep 600", "IsDaemon": True},
            }
        },
        {
            "parentConversationId": "parent-1",
            "toolCall": {
                "id": "call-3",
                "name": "run_command",
                "args": {"CommandLine": "sleep 600"},
            },
        },
        {
            "toolCall": {
                "id": "call-4",
                "name": "run_command",
                "args": {"CommandLine": "pytest -x"},
            }
        },
        {
            "toolCall": {
                "id": "call-5",
                "name": "read_file",
                "args": {"Path": "sleep 600"},
            }
        },
    ):
        assert run(allowed) == ""


def refusal(command: str) -> str:
    output = run(bash(command))
    if not output:
        return ""
    decided = json.loads(output)["hookSpecificOutput"]
    assert decided["permissionDecision"] == "deny"
    return decided["permissionDecisionReason"]


KILL_STEP = (
    "killing by name can stop other agents' processes: stop only the PID or "
    "session you got when you started the process, never a PID that pgrep or ps "
    "found by name."
)


@pytest.mark.parametrize(
    ("command", "refused"),
    [
        ("pkill -f vite", True),
        ("killall node", True),
        ("sudo /usr/bin/pkill -9 node", True),
        ("kill $(pgrep -f capture)", True),
        ("pgrep -f capture | xargs kill", True),
        ('kill "$(pgrep -f vite)"', True),
        ('kill "$( pgrep -f vite)"', True),
        ('kill "$(/usr/bin/pgrep -f vite)"', True),
        ("if pgrep -f vite; then pkill -f vite; fi", True),
        ("kill 1234", False),
        ("pgrep -f vite", False),
        ("grep -rn pkill notes.md", False),
        ("command -v pkill", False),
        ('pgrep -f vite || true; kill "$(cat server.pid)"', False),
        ("kill 1234 # stop this job only; pkill would affect other sessions", False),
        ("cat > report.md <<'EOF'\npkill -f vite was refused\nEOF", False),
    ],
)
def test_killing_by_name_is_refused(command: str, refused: bool) -> None:
    """A kill by name can stop other agents' servers and runs; a kill by PID and a read of the process list pass."""
    assert (KILL_STEP in refusal(command)) is refused
    assert bool(refusal(command)) is refused


@pytest.mark.parametrize(
    ("command", "refused"),
    [
        ("git add -A", True),
        ("git add --all", True),
        ("git add .", True),
        ("git commit -a -m 'wip'", True),
        ("git commit -am 'wip'", True),
        ("cd app && git add -A && git commit -m wip", True),
        ("git add -u", True),
        ("git add -fA", True),
        ("git add ./", True),
        ("git commit --all -m ready", True),
        ("git commit -qam ready", True),
        ("git add -A # include deletions", True),
        ("git commit --amend --no-edit # avoid -a", False),
        ("git add -u -- src/", False),
        ("git add src/a.py", False),
        ("git add ./src/a.py", False),
        ("git commit --amend --no-edit", False),
        ("git commit -m '-a flag notes'", False),
        ('git commit -m"Fix auth in .hooks"', False),
    ],
)
def test_blanket_staging_is_refused(command: str, refused: bool) -> None:
    """Blanket staging picks up other agents' files; staging named paths passes."""
    assert ("stage named paths: `git add <paths>`." in refusal(command)) is refused
    assert bool(refusal(command)) is refused


@pytest.mark.parametrize(
    ("command", "refused"),
    [
        (
            'gh api repos/o/r/issues/1/comments -f body="$(cat reply.md)"',
            True,
        ),
        ("gh api repos/o/r/pulls/2/comments --raw-field body='Thanks'", True),
        ('gh pr comment 12 --body "$(cat reply.md)"', True),
        ("gh issue comment 7 -b 'Done'", True),
        ("gh api repos/o/r/issues/1/comments --raw-field=body=Thanks", True),
        ("gh api repos/o/r/issues/1/comments -fbody=Thanks", True),
        ("gh issue comment 7 -bThanks", True),
        ("gh api repos/o/r/issues/1/comments -f=body=Thanks", True),
        ("gh pr comment 12 --body=api", True),
        ("gh pr -R owner/repo comment 12 --body Thanks", True),
        ("gh api repos/o/r/issues/1/comments -f $'body=First\\nSecond'", True),
        ("gh pr comment 12 --body-file reply.md # avoid --body", False),
        ("gh issue --repo owner/repo comment 12 --body Thanks", True),
        ("gh api repos/o/r/issues/1/comments -F body=@reply.md", False),
        ("gh api repos/o/r/issues/1/comments -Fbody=@reply.md", False),
        ("gh api repos/o/r/issues/1/comments --input reply.json", False),
        ("gh pr comment 12 --body-file reply.md", False),
        ("gh api repos/o/r/issues/1/comments --jq '.[].body'", False),
    ],
)
def test_inline_comment_bodies_are_refused(command: str, refused: bool) -> None:
    """A PR or issue comment body built in shell text is an injection path; a body from a file passes."""
    step = "write the comment from a file: `--input <file>` or `-F body=@<file>`."
    assert (step in refusal(command)) is refused
    assert bool(refusal(command)) is refused


def question(
    tmp_path: Path, person: str, label: str, ask: str = "How do we push?"
) -> dict[str, object]:
    log = tmp_path / "session.jsonl"
    entry = {"type": "user", "message": {"role": "user", "content": person}}
    log.write_text(json.dumps(entry) + "\n")
    options = [
        {"label": label, "description": "Push once."},
        {"label": "Fix the finding", "description": "Then push."},
    ]
    return {
        "tool_name": "AskUserQuestion",
        "transcript_path": str(log),
        "tool_input": {
            "questions": [
                {
                    "question": ask,
                    "header": "Push",
                    "options": options,
                    "multiSelect": False,
                }
            ]
        },
    }


@pytest.mark.parametrize(
    ("person", "label", "ask", "refused"),
    [
        ("Ship the fix.", "Skip local check once", "How do we push?", True),
        ("Ship the fix.", "Fix it first", "Should I skip the push check?", True),
        ("Ship the fix.", "Skip local check once (Recommended)", "Push?", True),
        ("Ship the fix.", "Temporarily skip checks", "How do we push?", True),
        (
            "You may skip the local check today.",
            "Skip local check once",
            "Push?",
            False,
        ),
        ("Ship the fix.", "Push after the fix", "How do we push?", False),
    ],
)
def test_a_question_card_that_offers_a_skip_is_refused(
    tmp_path: Path, person: str, label: str, ask: str, refused: bool
) -> None:
    """The skip rules of the Stop hook apply to the question and each option of a question card."""
    output = run(question(tmp_path, person, label, ask))
    if not refused:
        assert output == ""
        return
    decided = json.loads(output)["hookSpecificOutput"]
    assert decided["permissionDecision"] == "deny"
    assert (
        "offers a skip that the person did not ask for"
        in decided["permissionDecisionReason"]
    )


@pytest.mark.parametrize("lead", RELAYED, ids=RELAYED_IDS)
def test_a_question_card_skip_named_only_in_a_relayed_message_is_refused(
    tmp_path: Path, lead: str
) -> None:
    person = f"{lead}You may skip the local check today."
    output = run(question(tmp_path, person, "Skip local check once", "Push?"))
    decided = json.loads(output)["hookSpecificOutput"]
    assert decided["permissionDecision"] == "deny"


def test_a_question_card_from_a_subagent_is_refused(tmp_path: Path) -> None:
    payload = {**question(tmp_path, "Ship it.", "Push now"), "agent_id": "worker"}
    decided = json.loads(run(payload))["hookSpecificOutput"]
    assert decided["permissionDecision"] == "deny"
    assert (
        "decide the reversible choice and report it to your coordinator."
        in decided["permissionDecisionReason"]
    )
    named = {**payload, "tool_name": "mcp__host__AskUserQuestion"}
    assert run(named) == ""
