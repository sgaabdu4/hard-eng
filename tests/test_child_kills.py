"""The kill rule: a kill that reaches only the children of one process passes, and each other kill stays refused (#1794)."""

import sys
import time

import pytest
from conftest import SOURCE

sys.path.insert(0, str(SOURCE / ".hooks"))

from command_guard import decision

KILL_STEP = "killing by name can stop other agents' processes"
CHILD_STEP = (
    "the guard cannot tell that this kill reaches only processes that you started"
)


def refusal(command: str) -> str:
    output = decision({"tool_name": "Bash", "tool_input": {"command": command}})
    return "" if output is None else str(output["hookSpecificOutput"])


@pytest.mark.parametrize(
    "command",
    [
        "pkill -P $$",
        "pkill -P 12345",
        'pkill -P "$server_pid"',
        "pkill -TERM -P 12345",
        "pkill --parent 12345",
        "kill $(pgrep -P $$)",
        "bun dev & L=$!; curl localhost:3000; pkill -P $L; kill $L",
        "bun dev > /tmp/log 2>&1 &\nL=$!\n# wait for it\ncurl -s 'http://x?a=$1'\npkill -P $L\nkill $L",
        "pkill -P $!",
        "pkill -P$$",
        "pkill -P 2",
        "pkill -P ${server_pid}",
        "pkill --parent=$server_pid",
        "pkill -9 -P $L",
        "pkill -SIGTERM -P $L",
        "pkill -P $L -KILL",
        "pkill --signal TERM -P $L",
        "pkill --signal=9 --parent $L",
        "pkill -P $L 2>/dev/null || true",
        "pkill -P $L &>/dev/null; echo $?",
        "sudo pkill -P $L",
        "cd app && pkill -P $L",
        "if pkill -P $L; then echo stopped; fi",
        'kill -9 "$(pgrep -P "$L")"',
        "kill $(pgrep --parent $A) $(pgrep -P $B)",
        "kill -TERM $(pgrep -P $L 2>/dev/null) $L",
        "pgrep -P $L | xargs kill",
        "pgrep -P $L | xargs -r kill -9",
        "pgrep -P $L; pkill -P $L; ps -p $L",
        "set -euo pipefail\npkill -P $L",
        "rc=0; pkill -P $L; exit $rc",
        "CI=1 bun dev & L=$!; pkill -P $L",
        '[ -n "$pid" ] && pkill -P $pid # stop the workers',
        'pkill -P $pid && echo "stopped pid $pid"; rm -f server.pid',
        "for i in 1 2 3; do curl -s 'x?a' && break; sleep 0.5; done; pkill -P $L",
        "nohup npm run dev > d.log 2>&1 &\npid=$!\nsleep 5\nsed -n '1,20p' d.log\npkill -P $pid",
        "pgrep -P $$",
        'kill "$server_pid"',
        "kill -- -12345",
    ],
)
def test_stopping_only_the_children_of_one_process_passes(command: str) -> None:
    assert refusal(command) == ""


# Each value: parts after which a `pkill -P $x` can reach more than the children of one process that the agent started.
SETTINGS = [
    "x=1",
    'x="1"',
    "x=0",
    "x=01",
    "x=$PPID",
    "x=${PPID}",
    "x=1,5",
    "x='5 node'",
    "x='5 --inverse'",
    "x=5; x+=' node'",
    "x=$(cat pid)",
    "x=$(pgrep -f vite)",
    "x=$(p's' ax)",
    "x=$((1))",
    "x=2; ((x--))",
    "let x=2-1",
    "read x < pid",
    "read x <<< 1",
    "printf -v x 1",
    "for x in 0 1; do true; done",
    ": ${x:=1}",
    "export x=1",
    "IFS=2",
    "x=\\1",
    "x\\\n=1",
    "export $1x=1",
    "read $'x' < f",
    ". ./f",
    'echo "$[x=1]"',
    'echo "$*[x=1]"',
    'echo "$~x[x=1]"',
    "set -e -A x 7 node",
    "sed -n '1p; echo '; x=1; echo '; sed -n 1p'",
    "SECONDS=x=1 echo a",
    "x=2; DIRSTACKSIZE=x--; cd .",
    'echo "$y[x=1]"',
    'echo "$#y[x=1]"',
]


@pytest.mark.parametrize(
    "command",
    [
        *(f"{setting}; pkill -P $x" for setting in SETTINGS),
        "pkill -P 1",
        "pkill -P 0",
        "pkill -P 01",
        *(
            f"pkill -P ${name}"
            for name in (
                "PPID",
                "{PPID}",
                "1",
                "{1}",
                "_",
                "SHLVL",
                "LINENO",
                "UID",
                "{EUID}",
                "RANDOM",
                "ZSH_SUBSHELL",
                "OPTARG",
                "MAPFILE",
                "psvar",
                "cdpath",
                "{x:-1}",
                "{!x}",
                "x*",
                "x[1]",
                "x$y",
                "'5 node'",
            )
        ),
        'pkill -P ""',
        "pkill -P",
        "pkill -P 12,13",
        "pkill -P $A -P $B",
        "pkill -P $(cat server.pid)",
        "pkill -P `cat server.pid`",
        "pkill -P {$A,node}",
        "pkill -P $$ node",
        "pkill -P $$ $(cat names)",
        "pkill -P 5 \\\n node",
        "pkill -P 5\\\n,1",
        "pkill -f -P $$",
        "pkill -x -P $$",
        "pkill -u me -P $$",
        "pkill -s TERM -P $$",
        "pkill -TERM -9 -P $$",
        "pkill -P 5 --inverse",
        *(
            f"pkill -P $L {mark} --inverse"
            for mark in (">| out", "> out", "&> out", "2>&1", "<(x)", ">(x)", "<<< x")
        ),
        "pkill -u me",
        "pkill -g 0",
        "pkill -t pts/1",
        "pkill -F server.pid",
        "killall -u me",
        "killall -P $$",
        "echo node | xargs pkill -P $$",
        "echo --inverse | xargs -E { pkill -P 5",
        "echo --inverse | xargs -E do pkill -P 5",
        "echo --inverse | xargs -d\\; pkill -P 5",
        "kill $(pgrep -P 1)",
        "kill $(pgrep -P $PPID)",
        "kill $(pgrep -P $$ node)",
        "kill $(pgrep -9 -P $$)",
        "kill $(pgrep -P $L) -1",
        "kill -- $(pgrep -P $L) -1",
        "kill -9 $(pgrep -P $L) 1",
        "x=-1; kill -9 $x $(pgrep -P $L)",
        "kill $(pgrep -P $L)1",
        "kill $(pgrep -P $L)$x",
        "kill $(pgrep -P $L; cat all)",
        "kill $(pgrep -P $L | cat - all)",
        "kill $(pgrep -P $L) $(cat all)",
        "pgrep -P 5 | xargs kill -1 -1",
        "pgrep -P 5 | xargs kill 1",
        "a=(pkill -P 5); ${a[@]} --inverse",
        "kill() { command kill -9 -1; }; kill $(pgrep -P 5)",
        "alias pkill='pkill --inverse'\npkill -P 5",
        "pkill -P 5" + " " * 20_000,
    ],
)
def test_a_kill_that_can_reach_other_processes_gets_a_true_refusal(
    command: str,
) -> None:
    """The refused command names no process, or not for certain, so its text does not say that it kills by name."""
    text = refusal(command)
    assert CHILD_STEP in text or KILL_STEP in text
    assert KILL_STEP not in text or "pgrep -f" in command


@pytest.mark.parametrize(
    "command",
    [
        "pkill node",
        "pkill -9 node",
        "pkill -TERM node",
        "pkill -u me node",
        "killall node",
        "kill $(pgrep -f vite)",
        "pkill -P $A; pkill -f vite",
        "pkill -P 5 && killall node",
        "kill $(pgrep -P $A) $(pgrep -f vite)",
        "kill $(pgrep -P $A || pgrep -f vite)",
        "(pgrep -f vite; pgrep -P $$) | xargs kill",
    ],
)
def test_a_kill_by_name_keeps_its_refusal(command: str) -> None:
    assert KILL_STEP in refusal(command)


@pytest.mark.parametrize(
    "command",
    [
        "pkill -P 5 # \\\npkill node",
        "pkill -P 5; : $((1<<2))\npkill node",
        "pkill -P 5; >|f pkill node",
        "pkill -P 5; {fd}>f pkill node",
        "pkill -P 5; bash -c 'pkill node'",
        "pkill -P 5; eval p'kill' node",
        "pkill -P 5; timeout 5 pkill node",
        'pkill -P 5; $"pkill" node',
        "pkill -P 5; {pkill,node}",
        "pkill -P 5; pkil[l] node",
        "pkill -P 5; pk\\\nill node",
        "pkill -P 5; echo $'\\'\n#'; pkill node; echo $'\\'\n#'",
        "pkill -P 5; $'pk\\x69ll' node",
        "pkill -P 5; x=ill; pk$x node",
        "pkill -P 5; T=pkill; uv run $T node",
        "pkill -P 5; for t in pkill; do uv run $t node; done",
        "pkill -P 5; kill -9 -1",
        "pkill -P 5; kill 0",
        "pkill -P 5; /bin/kill -9 -1",
        "pkill -P 5; npx kill-port 3000",
        "pkill -P 5; /bin/sh -c 'pk$1ill node'",
        "pkill -P 5; /usr/bin/env /usr/bin/pkil? node",
        "kill 4294967295 $(pgrep -P 5)",
        "pkill -P 5; cat <<E\n$(pkill node)\nE",
    ],
)
def test_a_kill_of_children_does_not_hide_a_second_kill(command: str) -> None:
    assert "Kill refused" in refusal(command)


def test_a_fault_in_the_reading_keeps_the_refusal(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    assert refusal("pkill -P 5") == ""
    monkeypatch.setitem(sys.modules, "child_kills", None)
    assert CHILD_STEP in refusal("pkill -P 5")


def test_a_long_command_is_read_in_time() -> None:
    started = time.monotonic()
    assert refusal("pkill -P 5; echo " + "bin/" * 4970) == ""
    assert time.monotonic() - started < 1
