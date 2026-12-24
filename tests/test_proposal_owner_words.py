"""A new `Proposal` row with a yes of the user quotes words that the person gave (#1728)."""

import subprocess
import sys
from pathlib import Path

import agent_hooks
import plan_coverage
import pytest
from conftest import SOURCE, commit
from gate_config import JsonObject
from test_decision_owner_words import answered, asked
from test_turn_text import claude_log, said

ROW = "- Header font: Proposal — use one font for the header; yes — "
ASKED = "Use one font for the header?"
OTHER = "11111111-1111-4111-8111-111111111111"
UNQUOTED = "holds no words in double quotes on this line"
MADE_UP = "does not stand, word for word,"


def stop_reason(
    repository: Path, entries: list[JsonObject], row: str, before: str = ""
) -> str:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text(f"# Demo\n\n## Sources + coverage\n\n{before}\n")
    commit(repository, "plan")
    logs = repository.parent / "logs/demo"
    logs.mkdir(parents=True)
    claude_log(logs / f"{OTHER}.jsonl", said("Yes, one font is fine."))
    log = claude_log(logs / "worker.jsonl", said("Go on."), *entries)
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    plan.write_text(f"# Demo\n\n## Sources + coverage\n\n{row}\n")
    return str(agent_hooks.completion(repository, payload).get("reason", ""))


@pytest.mark.parametrize(
    ("entries", "answer", "problem"),
    [
        ([], "user, chat of 4 March", UNQUOTED),
        ([], "User, chat of 4 March", UNQUOTED),
        ([], "user (the owner), chat of 4 March", UNQUOTED),
        ([], "user, chat of 4 March, `yes, one font`", UNQUOTED),
        ([], 'user, chat of 4 March, asked "Use one font?"', UNQUOTED),
        ([], 'user, chat of 4 March, "yes, one font"', MADE_UP),
        ([said("yes")], f'user, chat, asked "{ASKED}", the user said "yes"', MADE_UP),
        (
            [asked(ASKED), answered((ASKED, "No"))],
            f'user, chat, asked "{ASKED}", the user said "Yes"',
            MADE_UP,
        ),
        ([], f'user, chat, "two fonts please" (session {OTHER})', MADE_UP),
        ([], "user, chat of 4 March, as AGENTS.md allows", UNQUOTED),
        ([], "user, chat of 4 March (docs/adr/0003-fonts.md)", UNQUOTED),
        ([], "user, my AGENTS.md", UNQUOTED),
        ([], "user, chat of 4 March, 'yes, one font'", UNQUOTED),
        ([], "user, chat of 4 March, „yes, one font“", UNQUOTED),
        ([], 'user, chat of 4 March,\n  "yes, one font"', UNQUOTED),
        ([said("Yes.")], 'user, chat, "yes" and "one font"', MADE_UP),
        ([said("Yes, use one font.")], 'user, chat, "yes ... one font"', MADE_UP),
        ([asked(ASKED), answered((ASKED, "Yes"))], 'user, card, "Yes"', MADE_UP),
        ([said("Yes, one font.")], 'user, chat of 4 March, "yes, one font"', ""),
        ([said("Yes, one font.")], "user, chat of 4 March, “yes, one font”", ""),
        ([said("ok")], 'user, chat of 4 March, "ok"', ""),
        (
            [asked(ASKED), answered((ASKED, "Yes"))],
            f'user, chat, asked "{ASKED}", the user said "Yes"',
            "",
        ),
        ([], f'user, chat, "one font is fine" (session {OTHER})', ""),
        ([], "client (the owner), email of 12 December", ""),
        ([], "user, AGENTS.md", ""),
        ([], 'user, `AGENTS.md`, "Reuse settled approvals"', ""),
        ([], "user, docs/adr/0003-fonts.md", ""),
    ],
)
def test_a_new_yes_of_the_user_is_compared(
    repository: Path, entries: list[JsonObject], answer: str, problem: str
) -> None:
    reason = stop_reason(repository, entries, ROW + answer)
    for text in (UNQUOTED, MADE_UP):
        assert (text in reason) is (text == problem)


@pytest.mark.parametrize(
    "row",
    [
        "- Header font: Proposal — use one font for the header",
        "- Notes: In scope — the example reads `x: Proposal — a; yes — user, chat`",
        "The form is `- a: Proposal — b; yes — user, chat`.",
        "```\n" + ROW + "user, chat\n```",
    ],
)
def test_a_line_that_records_no_yes_is_not_judged(repository: Path, row: str) -> None:
    reason = stop_reason(repository, [], row)
    assert UNQUOTED not in reason and MADE_UP not in reason


def test_the_messages_that_ask_for_a_yes_name_the_words() -> None:
    form = '<place of the answer>, "<their words>"`'
    assert form in plan_coverage.FORMS
    row = "- Header font: Proposal — use one font"
    assert form in str(plan_coverage.row_error(row, [], ""))


def test_a_row_from_before_the_session_is_not_judged(repository: Path) -> None:
    row = ROW + "user, chat of 4 March"
    reason = stop_reason(repository, [], f"{row}\n- More: Open — why?", before=row)
    assert UNQUOTED not in reason


def test_the_refusal_of_other_words_is_true_for_each_case(repository: Path) -> None:
    reason = stop_reason(repository, [said("Yes, one font.")], ROW + 'user, chat, "ye"')
    assert (
        "but a text that it holds in double quotes does not stand, word for word, in "
        "a message that the person typed in this session or in a session that the row "
        "cites, or is not the whole answer to the question that the row quotes after "
        "`asked`. A shortened quote does not match.\n"
    ) in reason


@pytest.mark.parametrize("edited", [False, True])
def test_a_row_that_only_moves_is_not_judged(repository: Path, edited: bool) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    old = repository / "features/demo/PLAN.md"
    old.parent.mkdir(parents=True)
    text = f"# Demo\n\n## Sources + coverage\n\n{ROW}user, chat of 4 March\n"
    old.write_text(text)
    commit(repository, "plan")
    log = claude_log(repository.parent / "session.jsonl", said("Go on."))
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    new = repository / "features/other/PLAN.md"
    new.parent.mkdir(parents=True)
    old.rename(new)
    new.write_text(text.replace("4 March", "5 March") if edited else text)
    reason = str(agent_hooks.completion(repository, payload).get("reason", ""))
    assert ("holds a yes of the user" in reason) is edited


def test_the_refusal_gives_one_step_for_each_case(repository: Path) -> None:
    row = ROW + "user, chat of 4 March"
    assert (
        f"- features/demo/PLAN.md: the row `{row[:80]}` holds a yes of the user, but "
        "it holds no words in double quotes on this line, so the yes cannot be "
        "compared.\n"
        "  - The person typed the yes in this session: end the row with `; yes — "
        'user, <place>, "<the person\'s words>"`. For a short answer, or an answer '
        'in a question dialog, write `; yes — user, <place>, asked "<your whole '
        'question>", the user said "<the whole answer>"`.\n'
        "  - The person typed it in another session on this machine, and you have "
        "the exact words: write it as above and add `(session <that session's ID>)`.\n"
        "  - The person's standing words in `AGENTS.md`, `AGENTS.override.md` or "
        "`docs/adr/` allow it: name that file as the place.\n"
        "  - None of these: remove the `; yes` part, copy the proposal into Blockers "
        "as a question, set the plan to Draft with `Handoff: Approval`, and ask the "
        "person.\n"
        "  Never give words as the person's that the person did not write."
    ) in stop_reason(repository, [], row)


LOADED = """
import subprocess, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from turn_text import with_turn_problems
root = Path(sys.argv[2])
base = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
payload = {"transcript_path": str(root.parent / "session.jsonl")}
with_turn_problems(payload, {}, root, (base, ["features/demo/PLAN.md"], base))
print(sorted({"plan_marks", "plan_coverage", "person_words"} & set(sys.modules)))
"""


def test_a_plan_with_no_yes_loads_no_row_reader(repository: Path) -> None:
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\n\n## Sources + coverage\n\n- Font: Open — which font?\n")
    claude_log(repository.parent / "session.jsonl", said("Go on."))
    done = subprocess.run(
        [sys.executable, "-c", LOADED, str(SOURCE / ".hooks"), str(repository)],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.strip() == "['person_words']"
