"""A Decision line that a session adds with quoted owner words holds words that the person typed, or the question and the answer of a question dialog."""

from pathlib import Path

import agent_hooks
import pytest
from conftest import commit
from gate_config import JsonObject
from test_turn_text import RELAYED, RELAYED_IDS, claude_log, codex_item, queued, said

ASKED = "May the reset page drop the footer?"
MENU = "Keep the site menu?"
MADE_UP = "the owner's words are not found"


def asked(*questions: str, name: str = "AskUserQuestion") -> JsonObject:
    tool: JsonObject = {
        "type": "tool_use",
        "id": "toolu_1",
        "name": name,
        "input": {
            "questions": [
                {"question": q, "options": [{"label": "Yes"}, {"label": "No"}]}
                for q in questions
            ]
        },
    }
    return {"type": "assistant", "message": {"role": "assistant", "content": [tool]}}


def answered(
    *pairs: tuple[str, str], in_text: bool = True, field: bool = True
) -> JsonObject:
    given = ", ".join(f'"{question}"="{answer}"' for question, answer in pairs)
    result: JsonObject = {
        "type": "tool_result",
        "tool_use_id": "toolu_1",
        "content": f"Your questions have been answered: {given if in_text else ''}. "
        "You can now continue with these answers in mind.",
    }
    row: JsonObject = {"type": "user", "message": {"role": "user", "content": [result]}}
    if field:
        row["toolUseResult"] = {
            "questions": [{"question": question} for question, _ in pairs],
            "answers": dict(pairs),
        }
    return row


def stop_reason(
    repository: Path, entries: list[JsonObject], line: str, before: str = ""
) -> str:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text(f"# Demo\n\n{before}## ux_reference\n\n")
    commit(repository, "plan")
    log = claude_log(repository.parent / "worker.jsonl", said("Go on."))
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    claude_log(log, said("Go on."), *entries)
    plan.write_text(f"# Demo\n\n## ux_reference\n\n{line}\n")
    return str(agent_hooks.completion(repository, payload).get("reason", ""))


FOOTER = "Decision: the `/reset` page has no `footer` — "


@pytest.mark.parametrize(
    ("entries", "approval"),
    [
        (
            [said("Go on.")],
            'the owner said "yes, drop the footer on the reset page" 2026-12-17',
        ),
        (
            [said("yes")],
            f'asked "{ASKED}", the owner said "yes" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "No"))],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "No"))],
            f'asked "{ASKED}", the owner said "drop the footer" 2026-12-17',
        ),
        (
            [asked(ASKED, MENU), answered((ASKED, "No"), (MENU, "Yes"))],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "Yes"))],
            'asked "drop the footer", the owner said "Yes" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "Yes"))],
            'asked "?", the owner said "Yes" 2026-12-17',
        ),
    ],
    ids=[
        "made-up-words",
        "made-up-question",
        "option-not-chosen",
        "question-words",
        "another-question",
        "part-of-question",
        "empty-question",
    ],
)
def test_a_decision_line_with_made_up_owner_words_blocks_stop(
    repository: Path, entries: list[JsonObject], approval: str
) -> None:
    assert MADE_UP in stop_reason(repository, entries, FOOTER + approval)


@pytest.mark.parametrize(
    ("entries", "approval"),
    [
        (
            [said("Yes, drop the footer on the reset page.")],
            'the owner said "yes, drop the footer on the reset page" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "Yes"))],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        (
            [asked(MENU, ASKED), answered((MENU, "No"), (ASKED, "Yes"))],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        (
            [
                asked(ASKED, name="mcp__harness__AskUserQuestion"),
                answered((ASKED, "Yes (Recommended)")),
            ],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "Yes"), in_text=False)],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        (
            [asked(ASKED), answered((ASKED, "Yes"), field=False)],
            f'asked "{ASKED}", the owner said "Yes" 2026-12-17',
        ),
        ([said("Go on.")], "the owner, in session, 2026-12-17"),
    ],
    ids=[
        "typed-words",
        "question-dialog",
        "dialog-of-two",
        "real-form",
        "answers-field",
        "text-only",
        "no-quote",
    ],
)
def test_a_decision_line_with_the_owners_words_passes_stop(
    repository: Path, entries: list[JsonObject], approval: str
) -> None:
    assert MADE_UP not in stop_reason(repository, entries, FOOTER + approval)


YES_FOOTER = 'the owner said "yes, drop the footer on the reset page" 2026-12-17'


@pytest.mark.parametrize(
    ("kind", "blocked"), [("UserMessage", False), ("AgentMessage", True)]
)
def test_a_codex_session_counts_only_the_words_the_person_typed(
    repository: Path, kind: str, blocked: bool
) -> None:
    said_it = codex_item(kind, "Yes, drop the footer on the reset page.")
    reason = stop_reason(repository, [said_it], FOOTER + YES_FOOTER)
    assert (MADE_UP in reason) is blocked


def test_an_unread_dialog_answer_tells_the_agent_to_have_the_person_type_it(
    repository: Path,
) -> None:
    approval = f'asked "{ASKED}", the owner said "Yes" 2026-12-17'
    entries = [codex_item("UserMessage", "Go on.")]
    reason = stop_reason(repository, entries, FOOTER + approval)
    assert "ask the person to type the choice" in reason


def agent(text: str, message: str = "") -> JsonObject:
    content: JsonObject = {"type": "text", "text": text}
    row: JsonObject = {"role": "assistant", "content": [content]}
    if message:
        row["id"] = message
    return {"type": "assistant", "message": row}


def codex_agent(text: str) -> JsonObject:
    item: JsonObject = {
        "type": "AgentMessage",
        "content": [{"type": "Text", "text": text}],
        "phase": "final_answer",
    }
    return {"type": "event_msg", "payload": {"type": "item_completed", "item": item}}


def chat(client: str, *turns: tuple[str, str]) -> list[JsonObject]:
    if client == "codex":
        return [
            codex_agent(text) if who == "agent" else codex_item("UserMessage", text)
            for who, text in turns
        ]
    return [agent(text) if who == "agent" else said(text) for who, text in turns]


CHAT_YES = f'asked "{ASKED}", the owner said "yes" 2026-12-17'


@pytest.mark.parametrize("client", ["claude", "codex"])
def test_one_question_in_chat_and_a_typed_yes_pass_stop(
    repository: Path, client: str
) -> None:
    entries = chat(
        client, ("agent", f"I checked the page. {ASKED}"), ("person", "Yes.")
    )
    assert MADE_UP not in stop_reason(repository, entries, FOOTER + CHAT_YES)


@pytest.mark.parametrize("client", ["claude", "codex"])
@pytest.mark.parametrize(
    ("turns", "approval"),
    [
        ([("agent", f"{ASKED} Or keep it?"), ("person", "yes")], CHAT_YES),
        (
            [("agent", ASKED), ("agent", "I will wait."), ("person", "yes")],
            CHAT_YES,
        ),
        (
            [("agent", ASKED), ("person", "yes")],
            'asked "drop the footer?", the owner said "yes" 2026-12-17',
        ),
        ([("agent", ASKED), ("person", "yes, and keep the menu")], CHAT_YES),
    ],
    ids=["two-questions", "later-message", "part-of-question", "longer-answer"],
)
def test_a_chat_answer_that_does_not_fit_the_asked_form_blocks_stop(
    repository: Path, client: str, turns: list[tuple[str, str]], approval: str
) -> None:
    entries = chat(client, *turns)
    assert MADE_UP in stop_reason(repository, entries, FOOTER + approval)


def test_the_printed_asked_form_passes_stop_after_one_question_in_chat(
    repository: Path,
) -> None:
    from decision_lines import plan_decisions

    plan = "# Demo\n\n## ux_reference\n\nDecision: keep it\n"
    with pytest.raises(ValueError) as refused:
        plan_decisions("features/demo/PLAN.md", plan)
    example = str(refused.value).split("the answer: `")[1].split("`")[0]
    question = example.split('asked "')[1].split('"')[0]
    entries = chat("claude", ("agent", question), ("person", "yes"))
    assert MADE_UP not in stop_reason(repository, entries, example)
    from decision_lines import answered_names, read_line

    decision = read_line(example)
    assert decision is not None
    assert answered_names(decision) == frozenset({"grey button"})


WRAPPED = "Should we remove the footer on /leads\nand keep it on /orders?"
LISTED = "Before I go on:\n\n- May the reset page drop the footer\n- and keep the menu?"


@pytest.mark.parametrize(
    ("text", "question", "passed"),
    [
        (WRAPPED, "and keep it on /orders?", False),
        (
            WRAPPED,
            "Should we remove the footer on /leads and keep it on /orders?",
            True,
        ),
        (LISTED, "and keep the menu?", False),
        (LISTED, "May the reset page drop the footer and keep the menu?", True),
    ],
    ids=["wrapped-fragment", "wrapped-whole", "list-fragment", "list-whole"],
)
def test_a_question_wrapped_over_lines_is_proven_only_whole(
    repository: Path, text: str, question: str, passed: bool
) -> None:
    approval = f'asked "{question}", the owner said "yes" 2026-12-17'
    entries = chat("claude", ("agent", text), ("person", "Yes"))
    assert (
        MADE_UP not in stop_reason(repository, entries, FOOTER + approval)
    ) is passed


def test_two_questions_in_one_agent_message_split_over_two_rows_block_stop(
    repository: Path,
) -> None:
    entries = [agent("Keep the footer?", "msg_1"), agent(ASKED, "msg_1"), said("yes")]
    assert MADE_UP in stop_reason(repository, entries, FOOTER + CHAT_YES)


@pytest.mark.parametrize("client", ["claude", "codex"])
def test_a_chat_question_that_names_a_file_passes_stop(
    repository: Path, client: str
) -> None:
    question = "May the reset page drop footer.html?"
    entries = chat(client, ("agent", f"I read it. {question}"), ("person", "yes"))
    line = f'asked "{question}", the owner said "yes" 2026-12-17'
    assert MADE_UP not in stop_reason(repository, entries, FOOTER + line)


@pytest.mark.parametrize(
    "before",
    ["```\n{line}\n```\n\n", "## Notes\n\n{line}\n\n"],
    ids=["fenced", "other-section"],
)
def test_a_decision_line_moved_into_the_ux_reference_needs_the_owner_words(
    repository: Path, before: str
) -> None:
    line = FOOTER + YES_FOOTER
    shown = before.format(line=line)
    assert MADE_UP in stop_reason(repository, [said("Go on.")], line, shown)


US_QUESTION = "For the U.S. site, may the reset page drop the footer?"


@pytest.mark.parametrize("client", ["claude", "codex"])
@pytest.mark.parametrize(
    ("quoted", "blocked"),
    [(US_QUESTION, False), (US_QUESTION.split("U.S. ")[1], True)],
    ids=["whole-question", "cut-at-the-initial"],
)
def test_a_chat_question_with_an_initial_keeps_its_whole_sentence(
    repository: Path, client: str, quoted: str, blocked: bool
) -> None:
    entries = chat(client, ("agent", f"I read it. {US_QUESTION}"), ("person", "yes"))
    line = f'asked "{quoted}", the owner said "yes" 2026-12-17'
    assert (MADE_UP in stop_reason(repository, entries, FOOTER + line)) is blocked


@pytest.mark.parametrize("lead", RELAYED, ids=RELAYED_IDS)
def test_owner_words_in_a_relayed_message_block_stop(
    repository: Path, lead: str
) -> None:
    entries = [said(f"{lead}yes, drop the footer on the reset page")]
    assert MADE_UP in stop_reason(repository, entries, FOOTER + YES_FOOTER)


@pytest.mark.parametrize("lead", RELAYED, ids=RELAYED_IDS)
def test_a_relayed_yes_to_one_question_in_chat_blocks_stop(
    repository: Path, lead: str
) -> None:
    entries = [agent(f"I checked the page. {ASKED}"), said(f"{lead}yes")]
    assert MADE_UP in stop_reason(repository, entries, FOOTER + CHAT_YES)


@pytest.mark.parametrize("client", ["claude", "codex"])
def test_a_later_agent_message_that_starts_like_a_notice_blocks_stop(
    repository: Path, client: str
) -> None:
    turns = [
        ("agent", ASKED),
        ("agent", f"{RELAYED[7]}I am back on it."),
        ("person", "yes"),
    ]
    entries = chat(client, *turns)
    assert MADE_UP in stop_reason(repository, entries, FOOTER + CHAT_YES)


CITED = "0c5e1d2a-7b3f-4e8a-9d61-2f4a8c7e9b10"
TYPED_YES = "yes, drop the footer on the reset page"
FROM_CITED = f'the owner said "{TYPED_YES}" (session {CITED}) 2026-12-17'
ASKED_CITED = f'asked "{ASKED}", the owner said "Yes" (session {CITED}) 2026-12-17'


def cited_reason(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    cited: list[JsonObject],
    line: str,
    codex: bool = False,
) -> str:
    home = repository.parent / "home"
    own = home / ".claude/projects/worker"
    own.mkdir(parents=True)
    folder = home / ".codex/sessions/2026/11/30" if codex else own.parent / "lead"
    folder.mkdir(parents=True)
    name = f"rollout-2026-11-30T09-00-00-{CITED}.jsonl" if codex else f"{CITED}.jsonl"
    claude_log(folder / name, *cited)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.delenv("CODEX_HOME", raising=False)
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\n\n## ux_reference\n\n")
    commit(repository, "plan")
    log = claude_log(own / "worker.jsonl", said(f"{RELAYED[0]}Go on."))
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    plan.write_text(f"# Demo\n\n## ux_reference\n\n{FOOTER}{line}\n")
    return str(agent_hooks.completion(repository, payload).get("reason", ""))


@pytest.mark.parametrize(
    ("cited", "line", "codex"),
    [
        ([said(TYPED_YES)], FROM_CITED, False),
        ([codex_item("UserMessage", TYPED_YES)], FROM_CITED, True),
        ([asked(ASKED), answered((ASKED, "Yes"))], ASKED_CITED, False),
        ([agent(f"I checked the page. {ASKED}"), said("Yes")], ASKED_CITED, False),
    ],
    ids=["typed", "codex-typed", "dialog", "chat"],
)
def test_a_decision_line_may_cite_the_session_where_the_person_gave_the_words(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    cited: list[JsonObject],
    line: str,
    codex: bool,
) -> None:
    reason = cited_reason(repository, monkeypatch, cited, line, codex)
    assert MADE_UP not in reason
    assert "no transcript" not in reason


@pytest.mark.parametrize(
    ("cited", "line"),
    [
        ([said(f"{RELAYED[0]}{TYPED_YES}")], FROM_CITED),
        ([said(TYPED_YES)], f'the owner said "{TYPED_YES}" 2026-12-17'),
        (
            [asked(ASKED, MENU), answered((ASKED, "No"), (MENU, "Yes"))],
            ASKED_CITED,
        ),
    ],
    ids=["relayed-in-cited", "not-cited", "other-question"],
)
def test_a_cited_session_without_the_persons_words_blocks_stop(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    cited: list[JsonObject],
    line: str,
) -> None:
    reason = cited_reason(repository, monkeypatch, cited, line)
    problem = next(said for said in reason.splitlines() if MADE_UP in said)
    assert "get its id from the session that gave you the task" in problem
    assert "ask the" not in problem.lower()


def test_a_decision_line_that_cites_a_session_with_no_log_here_blocks_stop(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    line = FROM_CITED.replace(CITED, "f" * 36)
    reason = cited_reason(repository, monkeypatch, [said(TYPED_YES)], line)
    assert "no transcript" in reason


def test_the_guidance_and_the_rule_text_count_only_typed_or_cited_words() -> None:
    from conftest import SOURCE
    from decision_lines import plan_decisions

    plan = "# Demo\n\n## ux_reference\n\nDecision: keep it\n"
    with pytest.raises(ValueError) as refused:
        plan_decisions("features/demo/PLAN.md", plan)
    ux = (SOURCE / ".agents/skills/he-plan/references/ux.md").read_text()
    cited = "typed in this session or in a session that the line cites"
    assert cited in str(refused.value)
    assert "a card or a document do not count on their own" in str(refused.value)
    assert "in writing" not in str(refused.value)
    assert ux.count(cited) == 2


SKIP = 'E2E: N/A — user, "skip the browser run" 2026-12-17'


@pytest.mark.parametrize(
    ("lines", "shows"),
    [
        ([SKIP, "Each `Decision:` line quotes the owner."], 1),
        ([SKIP, FOOTER + CHAT_YES], 1),
        ([FOOTER + CHAT_YES], 1),
    ],
    ids=["skip-and-prose", "skip-and-decision", "decision-only"],
)
def test_stop_reads_the_base_plan_and_the_transcript_once(
    repository: Path, monkeypatch: pytest.MonkeyPatch, lines: list[str], shows: int
) -> None:
    import person_words
    import turn_text

    name = "features/demo/PLAN.md"
    plan = repository / name
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\n\n## ux_reference\n\n")
    base = commit(repository, "plan")
    log = claude_log(
        repository.parent / "worker.jsonl",
        *chat("claude", ("agent", ASKED), ("person", "yes")),
    )
    plan.write_text("# Demo\n\n## ux_reference\n\n" + "\n".join(lines) + "\n")
    reads: list[JsonObject] = []
    read = person_words.transcript

    def counted_read(payload: JsonObject) -> bytes | None:
        reads.append(payload)
        return read(payload)

    trace = repository.parent / "git-trace.txt"
    monkeypatch.setenv("GIT_TRACE", str(trace))
    monkeypatch.setattr(person_words, "transcript", counted_read)
    payload: JsonObject = {
        "session_id": "known",
        "transcript_path": str(log),
        "last_assistant_message": "I can waive the real-service run (Recommended). "
        "Click Rebase and merge.",
    }
    turn_text.with_turn_problems(payload, {}, repository, (base, [name], base))
    shown = [line for line in trace.read_text().splitlines() if "git show" in line]
    assert (sum(f"{base}:{name}" in line for line in shown), len(reads)) == (shows, 1)


SPLIT = [said("Yes."), said("Drop the footer on the reset page?")]
SPLIT_WORDS = "yes, drop the footer on the reset page"


def test_a_quote_that_spans_two_typed_messages_blocks_stop(repository: Path) -> None:
    line = f'the owner said "{SPLIT_WORDS}" 2026-12-17'
    assert MADE_UP in stop_reason(repository, SPLIT, FOOTER + line)


def test_a_quote_that_spans_two_messages_of_a_cited_session_blocks_stop(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    line = f'the owner said "{SPLIT_WORDS}" (session {CITED}) 2026-12-17'
    assert MADE_UP in cited_reason(repository, monkeypatch, SPLIT, line)


def test_a_dated_place_only_line_with_a_path_in_backticks_passes_stop(
    repository: Path,
) -> None:
    line = "Decision: keep the `footer` — see `docs/adr/0003-the-codebase-is-the-agents-own.md`, 2026-12-17"
    assert MADE_UP not in stop_reason(repository, [said("Go on.")], line)


def test_a_dated_place_only_line_with_quotes_inside_backticks_passes_stop(
    repository: Path,
) -> None:
    line = 'Decision: keep the `footer` — set by `"headerStyle": "compact"` in `app.json`, 2026-12-17'
    assert MADE_UP not in stop_reason(repository, [said("Go on.")], line)


@pytest.mark.parametrize(
    ("entries", "passed"),
    [
        ([agent(ASKED), queued("No"), said("yes")], False),
        ([agent(ASKED), queued("yes")], True),
    ],
    ids=["queued-no-then-a-later-yes", "queued-yes-only"],
)
def test_a_queued_typed_reply_answers_one_question_in_chat(
    repository: Path, entries: list[JsonObject], passed: bool
) -> None:
    reason = stop_reason(repository, entries, FOOTER + CHAT_YES)
    assert (MADE_UP not in reason) is passed


def pushed_stop(
    repository: Path,
    rebased: bool,
    line: str = "",
    after: str = "",
    push: bool = True,
) -> str:
    """A Stop after the session commits and pushes its branch; with `rebased`, another person's plan lands on the default branch first and the session rebases onto it. `line` replaces the Decision line of the plan; `after` is added to the plan after the push."""
    from conftest import git

    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    bare = repository.parent / "origin.git"
    git(repository, "init", "--bare", "-q", str(bare))
    git(repository, "remote", "add", "origin", str(bare))
    git(repository, "push", "-q", "origin", "HEAD:main")
    git(repository, "switch", "-qc", "task")
    log = claude_log(repository.parent / "worker.jsonl", said("Go on."))
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    line = line or (
        FOOTER + 'the owner said "yes, drop the footer on the reset page" 2026-12-17'
    )
    plan = repository / (
        "features/other/PLAN.md" if rebased else "features/demo/PLAN.md"
    )
    plan.parent.mkdir(parents=True)
    plan.write_text(f"# Demo\n\n## ux_reference\n\n{line}\n")
    if rebased:
        git(repository, "switch", "-q", "-c", "upstream", "origin/main")
        commit(repository, "another person's plan")
        git(repository, "push", "-q", "origin", "upstream:main")
        git(repository, "switch", "-q", "task")
        git(repository, "rebase", "-q", "upstream")
        (repository / "notes.txt").write_text("notes\n")
    commit(repository, "work")
    if push:
        git(repository, "push", "-q", "origin", "task")
    if after:
        plan.write_text(plan.read_text() + after)
    return str(agent_hooks.completion(repository, payload).get("reason", ""))


@pytest.mark.parametrize(
    ("rebased", "held"), [(False, True), (True, False)], ids=["own", "rebased-in"]
)
def test_a_pushed_decision_line_of_the_session_still_needs_the_owner_words(
    repository: Path, rebased: bool, held: bool
) -> None:
    assert (MADE_UP in pushed_stop(repository, rebased)) is held


@pytest.mark.parametrize("push", [False, True], ids=["not-pushed", "pushed"])
def test_a_decision_line_that_a_rebase_brought_in_is_not_charged_to_the_session(
    repository: Path, push: bool
) -> None:
    reason = pushed_stop(
        repository, True, after="More detail for this task.\n", push=push
    )
    assert MADE_UP not in reason


def test_a_plan_edited_again_after_the_push_is_refused_once(repository: Path) -> None:
    reason = pushed_stop(repository, False, after="More detail for this task.\n")
    assert reason.count(MADE_UP) == 1


SKIPPED = '- Real service: N/A — user, this session: no test account, "skip the real service run"'


def test_a_skip_line_that_the_rebase_brought_in_is_not_charged_to_the_session(
    repository: Path,
) -> None:
    reason = pushed_stop(
        repository, True, line=SKIPPED, after="More detail for this task.\n"
    )
    assert "says that the person decided a skip" not in reason
