"""A plan line or a message that only names a skip mark records no skip; a real skip line is still held (#1472)."""

import subprocess
import sys
import time
from pathlib import Path

import plan_marks
import pytest
import turn_text
from conftest import SOURCE, commit
from gate_config import JsonObject
from test_turn_text import claude_log, new_plan_line_reason, said
from turn_rules import PATTERNS

HELD = "come from the person's messages"


@pytest.mark.parametrize(
    "line",
    [
        "- The Stop rule checks lines that hold `excluded by the user`.",
        "- The rule reads `N/A — user, <reason>` and nothing else.",
        '- Compare "U" and "excluded by the user".',
        '- Compare "UI" and "excluded by the user".',
        '- Compare "Tab" and "excluded by the user".',
        "- The words “excluded by the user” start the check.",
        "- A span ``with ` and excluded by the user`` in it.",
        '| `a"b` | "excluded by the user" | passes |',
        '- The 7" screen shows "excluded by the user" in grey.',
        "- E2E lines and Sources lines may hold `N/A — user, <reason>`.",
        "- [ ] The rule reads `N/A — user, chat: no device` → `tests/test_a.py::test_b`",
        "- [ ] The rule reads `N/A — user, chat: no device` → HE-REAL-SERVICE-RUN",
        "- [ ] The rule reads `N/A — user, chat: no device` → N/A — text only",
        "- [ ] " * 40 + "it reads `excluded by the user`.",
    ],
)
def test_a_line_that_only_names_the_mark_passes(repository: Path, line: str) -> None:
    assert HELD not in new_plan_line_reason(repository, line)


@pytest.mark.parametrize(
    "line",
    [
        '- Appendix "UI" excluded by the user, see "Scope".',
        '- Appendix "U" excluded by the user, see "S".',
        '- Appendix "Tab" excluded by the user, see "Top".',
        "- Appendix `a` excluded by the user, see `b`.",
        '- The 7" screen is excluded by the user, and the 9" screen too.',
        '- An open quote " and then excluded by the user.',
        "- An open tick ` and then excluded by the user.",
        "- An open tick `` and excluded by the user, then ` closes nothing.",
        '- The `"` key, excluded by the user, and the `"` sign.',
        "- Appendix “UI” excluded by the user, see “Scope”.",
        "- `excluded by the user` is the mark; the brief is excluded by the user.",
        "Sources: brief.pdf, `excluded by the user`",
        'Sources: brief.pdf "excluded by the user"',
        "- **Sources:** brief.pdf `excluded by the user`",
        "- [x] E2E: `N/A — user, chat: no device`",
        "`E2E: N/A — user, chat: no device`",
        "**Real service:** `N/A — user, chat: no account`",
        "* [ ] `Real service: N/A — user, chat: no account`",
        "> Real service: `N/A — user, chat: no account`",
        "1. Real service: `N/A — user, chat: no account`",
        "- [x] The page opens → `N/A — user, chat: no device`",
        '- [x] The page opens → "N/A — user, chat: no device"',
        "* [ ] The page opens (`N/A — user, chat: no device`)",
    ],
)
def test_a_real_skip_is_still_held(repository: Path, line: str) -> None:
    assert HELD in new_plan_line_reason(repository, line)


def test_a_line_with_many_open_quotes_is_read_in_linear_time() -> None:
    line = "“" * 20_000 + " excluded by the user"
    start = time.process_time()
    assert not plan_marks.names_only(line, PATTERNS["user_skip"])
    assert time.process_time() - start < 0.5


LOADED = """
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import subprocess
root = Path(sys.argv[2])
from turn_text import with_turn_problems
log = root.parent / "session.jsonl"
base = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
names = ["features/demo/PLAN.md"] if sys.argv[3] == "plan" else []
payload = {"transcript_path": str(log), "last_assistant_message": sys.argv[4],
           "background_tasks": [], "session_crons": []}
with_turn_problems(payload, {}, root, (base, names, base))
print(sorted({"plan_marks", "turn_promises", "plan_coverage"} & set(sys.modules)))
"""


@pytest.mark.parametrize(
    ("kind", "text", "message", "loaded"),
    [
        ("none", "", "Done.", "[]"),
        ("none", "", "I will not merge it. Checks pass.", "[]"),
        ("plan", "- A plain row.", "Done.", "[]"),
        ("plan", "- It holds `excluded by the user`.", "Done.", "['plan_marks']"),
        ("plan", "- Brief excluded by the user.", "Done.", "['plan_marks']"),
    ],
)
def test_the_readers_load_only_for_their_case(
    repository: Path, kind: str, text: str, message: str, loaded: str
) -> None:
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\n")
    commit(repository, "plan")
    claude_log(repository.parent / "session.jsonl", said("Go on."))
    plan.write_text(f"# Demo\n{text}\n")
    done = subprocess.run(
        [
            sys.executable,
            "-c",
            LOADED,
            str(SOURCE / ".hooks"),
            str(repository),
            kind,
            message,
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.strip() == loaded


@pytest.mark.parametrize(
    "message",
    [
        "The Stop rule now reads `excluded by the user` as a name.",
        'The rule reads "N/A — user, brief" and "UI" as names.',
        'A "UI" label and the mark "excluded by the user" both pass.',
        "The words “excluded by the user” start the check.",
    ],
)
def test_a_message_that_only_names_the_mark_passes(
    tmp_path: Path, message: str
) -> None:
    log = claude_log(tmp_path / "session.jsonl", said("Review the plan."))
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": message,
    }
    assert turn_text.with_turn_problems(payload, {}) == {}
